//! What was seen, in the messages of the contract. Only what is known is said: a value nobody could find out is left out, and the
//! coverage gives the reason.

use std::collections::BTreeMap;

use super::certificate::Flaw;
use super::files::File;
use super::site::{Failure, Leads, Opening, Seen};
use crate::contracts::common::TargetId;
use crate::contracts::ingest::{
    FactTag, FactUpdate, IngestItem, InventoryObject, MetricSeries, MetricTag, ObjectLevel, ObjectSet, ObjectsTag, Quality, Scalar,
};
use crate::store::{StoreError, iso};

const MINUTE_SEC: u32 = 60;
const HOUR_SEC: u32 = 3600;

/// Collects the messages about one place at one time.
pub struct Told<'a> {
    pub items: Vec<IngestItem>,
    target: &'a TargetId,
    /// None for the main domain
    domain: Option<&'a str>,
    /// When the look began. All its values belong to that minute.
    at_ms: i64,
}

impl<'a> Told<'a> {
    pub fn about(target: &'a TargetId, domain: Option<&'a str>, at_ms: i64) -> Self {
        Self { items: Vec::new(), target, domain, at_ms }
    }

    /// `is_online`: the internet of this PC works. Without that nothing that failed is the site's fault.
    pub fn seen(&mut self, seen: &Seen, is_online: bool) -> Result<(), StoreError> {
        self.opening(seen, is_online)?;
        self.certificate(seen, is_online)?;
        self.leads(seen, is_online)
    }

    fn opening(&mut self, seen: &Seen, is_online: bool) -> Result<(), StoreError> {
        match seen.opening {
            Opening::Up => {
                self.value("probe.ok", 1.0)?;
                self.fact("probe.failure", None)?;
            }
            Opening::Down(failure) if is_online => {
                self.value("probe.ok", 0.0)?;
                self.fact("probe.failure", Some(failure.name()))?;
            }
            Opening::Down(_) | Opening::Unknown(_) => return Ok(()),
        }
        // How long an error takes says nothing about how fast the site is.
        if matches!(seen.opening, Opening::Up | Opening::Down(Failure::Keyword)) {
            self.value("probe.total_ms", seen.phases.total())?;
            let phases = seen.phases;
            for (name, ms) in [("dns", phases.dns), ("connect", phases.connect), ("tls", phases.tls), ("first_byte", phases.first_byte)] {
                if let Some(ms) = ms {
                    self.metric("probe.phase_ms", Some(("phase", name)), MINUTE_SEC, ms)?;
                }
            }
        }
        Ok(())
    }

    /// Only of a look that is about the site. Somebody in between who reads along shows a certificate of their own.
    fn certificate(&mut self, seen: &Seen, is_online: bool) -> Result<(), StoreError> {
        let Some(shown) = seen.shown.filter(|_| is_online) else { return Ok(()) };
        self.fact("tls.problem", shown.flaw.map(Flaw::name))?;
        // One that belongs to somebody else has an end that is not the end of this one.
        if let Some(days) = shown.days_left.filter(|_| matches!(shown.flaw, None | Some(Flaw::Expired))) {
            self.metric("tls.days_left", None, HOUR_SEC, days)?;
        }
        Ok(())
    }

    fn leads(&mut self, seen: &Seen, is_online: bool) -> Result<(), StoreError> {
        match seen.leads {
            Ok(leads) if is_online || leads != Leads::Nowhere => self.fact("dns.status", Some(leads.name())),
            _ => Ok(()),
        }
    }

    pub fn yes_or_no(&mut self, metric: &str, is_so: bool) -> Result<(), StoreError> {
        self.value(metric, if is_so { 1.0 } else { 0.0 })
    }

    pub fn has_health_path(&mut self, is_so: bool) -> Result<(), StoreError> {
        self.scalar("probe.has_health_url", Some(Scalar::Bool(is_so)))
    }

    /// `is_complete`: every file could be judged, so one that is missing here is closed.
    pub fn files(&mut self, open: &[&File], is_complete: bool) -> Result<(), StoreError> {
        let object = |file: &&File| InventoryObject {
            key: file.path.to_owned(),
            group_key: file.group.to_owned(),
            level: ObjectLevel::Error,
            label: file.path.to_owned(),
            attrs: None,
        };
        self.items.push(IngestItem::Objects(ObjectSet {
            tag: ObjectsTag,
            set: "exposed.files".to_owned(),
            target: self.target.clone(),
            as_of: iso(self.at_ms)?,
            complete: is_complete,
            objects: open.iter().map(object).collect(),
        }));
        Ok(())
    }

    fn value(&mut self, metric: &str, value: f64) -> Result<(), StoreError> {
        self.metric(metric, None, MINUTE_SEC, value)
    }

    fn metric(&mut self, metric: &str, label: Option<(&str, &str)>, step_sec: u32, value: f64) -> Result<(), StoreError> {
        let step_ms = i64::from(step_sec) * 1000;
        let labels = label.into_iter().chain(self.domain.map(|domain| ("domain", domain)));
        let dims: BTreeMap<String, String> = labels.map(|(name, value)| (name.to_owned(), value.to_owned())).collect();
        self.items.push(IngestItem::Metric(MetricSeries {
            tag: MetricTag,
            metric: metric.to_owned(),
            target: self.target.clone(),
            dims: (!dims.is_empty()).then_some(dims),
            start: iso(self.at_ms.div_euclid(step_ms) * step_ms)?,
            step_sec,
            values: vec![Some(value)],
            quality: Quality::Measured,
        }));
        Ok(())
    }

    fn fact(&mut self, name: &str, value: Option<&str>) -> Result<(), StoreError> {
        self.scalar(name, value.map(|value| Scalar::Text(value.to_owned())))
    }

    fn scalar(&mut self, name: &str, value: Option<Scalar>) -> Result<(), StoreError> {
        let domain = self.domain.map(str::to_owned);
        let at = iso(self.at_ms)?;
        self.items.push(IngestItem::Fact(FactUpdate { tag: FactTag, fact: name.to_owned(), target: self.target.clone(), value, at, domain }));
        Ok(())
    }
}
