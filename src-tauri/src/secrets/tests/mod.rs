mod held;
mod system;
mod traces;
mod value;
mod vault;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD;
use keyring_core::{Error, Result};
use secrecy::{ExposeSecret, SecretString};

use super::name::{Name, Owner};
use super::shelf::Shelf;
use super::{Refused, Secret, Vault};

pub const APP: &str = "io.example.app";

/// Has the shape of a Supabase token and belongs to nobody.
pub fn made_up_token() -> String {
    format!("sbp_{}", "0a1b2c3d4e".repeat(4))
}

pub fn accept(text: &str) -> std::result::Result<Secret, Refused> {
    Secret::accept(&SecretString::from(text))
}

pub fn secret(text: &str) -> Secret {
    accept(text).unwrap()
}

pub fn shown(secret: &SecretString) -> &str {
    secret.expose_secret()
}

pub fn jwt(claims: &str) -> String {
    let part = |text: &str| BASE64_URL_SAFE_NO_PAD.encode(text);
    format!("{}.{}.{}", part(r#"{"alg":"HS256","typ":"JWT"}"#), part(claims), "c2lnbmF0dXJl".repeat(3))
}

pub fn wait<T>(work: impl Future<Output = T>) -> T {
    tauri::async_runtime::block_on(work)
}

type Failure = Box<dyn Fn() -> Error + Send>;
type BeforeWork = Box<dyn Fn() + Send>;

/// A store in memory that fails, waits and remembers as a test tells it to.
#[derive(Clone, Default)]
pub struct FakeShelf(Arc<Mutex<Fake>>);

#[derive(Default)]
struct Fake {
    entries: BTreeMap<String, String>,
    calls: Vec<String>,
    failure: Option<Failure>,
}

/// Runs before each call, outside of the lock.
pub struct Slow(pub FakeShelf, pub BeforeWork);

impl FakeShelf {
    pub fn fail_with(&self, failure: impl Fn() -> Error + Send + 'static) {
        self.0.lock().unwrap().failure = Some(Box::new(failure));
    }

    pub fn work_again(&self) {
        self.0.lock().unwrap().failure = None;
    }

    pub fn put(&self, name: &str, value: &str) {
        self.0.lock().unwrap().entries.insert(name.to_owned(), value.to_owned());
    }

    pub fn entries(&self) -> BTreeMap<String, String> {
        self.0.lock().unwrap().entries.clone()
    }

    pub fn calls(&self) -> Vec<String> {
        self.0.lock().unwrap().calls.clone()
    }

    pub fn vault(&self) -> Vault {
        Vault::with_shelf(APP, Box::new(self.clone())).unwrap()
    }

    fn work<T>(&self, call: String, work: impl FnOnce(&mut BTreeMap<String, String>) -> Result<T>) -> Result<T> {
        let mut fake = self.0.lock().unwrap();
        fake.calls.push(call);
        if let Some(failure) = &fake.failure {
            return Err(failure());
        }
        work(&mut fake.entries)
    }
}

impl Shelf for FakeShelf {
    fn write(&self, name: &Name, value: &str) -> Result<()> {
        self.work(format!("write {value}"), |entries| {
            entries.insert(name.to_string(), value.to_owned());
            Ok(())
        })
    }

    fn read(&self, name: &Name) -> Result<String> {
        self.work(format!("read {name}"), |entries| entries.get(&name.to_string()).cloned().ok_or(Error::NoEntry))
    }

    fn remove(&self, name: &Name) -> Result<()> {
        self.work(format!("remove {name}"), |entries| entries.remove(&name.to_string()).map(drop).ok_or(Error::NoEntry))
    }

    fn names(&self, owner: &Owner) -> Result<Vec<Name>> {
        self.work("names".to_owned(), |entries| Ok(entries.keys().filter_map(|name| Name::parse(owner, name)).collect()))
    }
}

impl Slow {
    pub fn vault(self) -> Vault {
        Vault::with_shelf(APP, Box::new(self)).unwrap()
    }
}

impl Shelf for Slow {
    fn write(&self, name: &Name, value: &str) -> Result<()> {
        (self.1)();
        self.0.write(name, value)
    }

    fn read(&self, name: &Name) -> Result<String> {
        (self.1)();
        self.0.read(name)
    }

    fn remove(&self, name: &Name) -> Result<()> {
        (self.1)();
        self.0.remove(name)
    }

    fn names(&self, owner: &Owner) -> Result<Vec<Name>> {
        (self.1)();
        self.0.names(owner)
    }
}
