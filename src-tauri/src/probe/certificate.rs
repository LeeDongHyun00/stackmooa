//! The certificate a site shows. Whether it is good is for the system to say, as for a browser. Here it is only written down
//! what was shown and what the system said, because a connection that is refused tells neither.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use rustls::client::Resumption;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, ring};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{CertificateError, ClientConfig, DigitallySignedStruct, Error, SignatureScheme};
use rustls_platform_verifier::Verifier;
use x509_parser::prelude::{FromDer, X509Certificate};

use super::NoProbe;

const DAY_MS: f64 = 86_400_000.0;

/// What is wrong with a certificate, in the words of the fact `tls.problem`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flaw {
    Expired,
    Hostname,
    Chain,
}

impl Flaw {
    pub fn name(self) -> &'static str {
        match self {
            Self::Expired => "expired",
            Self::Hostname => "hostname",
            Self::Chain => "chain",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shown {
    /// None if its end can't be read
    pub days_left: Option<f64>,
    pub flaw: Option<Flaw>,
}

/// The judge of the system, shared by all connections
#[derive(Clone)]
pub struct Judge {
    verifier: Arc<Verifier>,
    crypto: Arc<CryptoProvider>,
}

/// The same crypto module as in `net/http.rs`, with the same reason for the `allow`
#[allow(deprecated)]
pub(super) fn crypto() -> CryptoProvider {
    ring::default_provider()
}

impl Judge {
    pub fn new() -> Result<Self, NoProbe> {
        let crypto = Arc::new(crypto());
        let verifier = Verifier::new(Arc::clone(&crypto)).map_err(|_| NoProbe)?;
        Ok(Self { verifier: Arc::new(verifier), crypto })
    }

    /// Also trusts `root`, besides everything the system trusts.
    #[cfg(test)]
    pub fn for_tests(root: CertificateDer<'static>) -> Self {
        let crypto = Arc::new(crypto());
        let verifier = Verifier::new_with_extra_roots([root], Arc::clone(&crypto)).unwrap();
        Self { verifier: Arc::new(verifier), crypto }
    }

    /// For one connection. `now_ms`: the right time. The clock of this PC may be wrong, and then every certificate would look run out.
    pub fn witness(&self, now_ms: i64) -> Result<(Arc<Witness>, ClientConfig), NoProbe> {
        let witness = Arc::new(Witness { judge: Arc::clone(&self.verifier), now_ms, shown: Mutex::new(None) });
        let builder = ClientConfig::builder_with_provider(Arc::clone(&self.crypto)).with_safe_default_protocol_versions().map_err(|_| NoProbe)?;
        let judge = Arc::clone(&witness) as Arc<dyn ServerCertVerifier>;
        let mut config = builder.dangerous().with_custom_certificate_verifier(judge).with_no_client_auth();
        // A connection that goes on where an earlier one stopped shows no certificate.
        config.resumption = Resumption::disabled();
        config.alpn_protocols = vec![b"http/1.1".to_vec()];
        Ok((witness, config))
    }
}

/// Passes every question on to the system and its answer back, unchanged.
#[derive(Debug)]
pub struct Witness {
    judge: Arc<Verifier>,
    now_ms: i64,
    shown: Mutex<Option<Shown>>,
}

impl Witness {
    pub fn shown(&self) -> Option<Shown> {
        *self.shown.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl ServerCertVerifier for Witness {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        let now = UnixTime::since_unix_epoch(Duration::from_millis(u64::try_from(self.now_ms).unwrap_or(0)));
        let said = self.judge.verify_server_cert(end_entity, intermediates, server_name, ocsp_response, now);
        let shown = Shown { days_left: days_left(end_entity, self.now_ms), flaw: said.as_ref().err().map(flaw) };
        *self.shown.lock().unwrap_or_else(PoisonError::into_inner) = Some(shown);
        said
    }

    fn verify_tls12_signature(&self, message: &[u8], cert: &CertificateDer<'_>, dss: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        self.judge.verify_tls12_signature(message, cert, dss)
    }

    fn verify_tls13_signature(&self, message: &[u8], cert: &CertificateDer<'_>, dss: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        self.judge.verify_tls13_signature(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.judge.supported_verify_schemes()
    }
}

fn flaw(error: &Error) -> Flaw {
    match error {
        Error::InvalidCertificate(CertificateError::Expired | CertificateError::ExpiredContext { .. }) => Flaw::Expired,
        Error::InvalidCertificate(CertificateError::NotValidForName | CertificateError::NotValidForNameContext { .. }) => Flaw::Hostname,
        _ => Flaw::Chain,
    }
}

fn days_left(certificate: &CertificateDer<'_>, now_ms: i64) -> Option<f64> {
    let (_, certificate) = X509Certificate::from_der(certificate).ok()?;
    let end_ms = certificate.validity().not_after.timestamp().checked_mul(1000)?;
    // Whole days, rounded down: "ends in 3 days" must not be said a day too late.
    #[expect(clippy::cast_precision_loss, reason = "a length of time in milliseconds is far below 2^52")]
    Some((end_ms.checked_sub(now_ms)? as f64 / DAY_MS).floor())
}
