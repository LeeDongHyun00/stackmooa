use std::collections::HashSet;
use std::sync::mpsc;
use std::thread;

use secrecy::zeroize::Zeroize;
use secrecy::{ExposeSecret, SecretString};
use tokio::sync::oneshot;

use super::name::{Name, Owner};
use super::shelf::{Shelf, SystemShelf};
use super::{Secret, SecretError, SecretKind};

type Job = Box<dyn FnOnce(&mut Worker) + Send>;

/// The app's entries in the vault of the operating system.
///
/// One thread does all the work in the order of the calls. The store promises no order for the same entry,
/// and macOS may show a dialog and wait for the person; only the callers of the vault wait with it.
/// A call is in line as soon as it is made. Removing is also done when nobody waits for the answer.
#[derive(Debug)]
pub struct Vault {
    jobs: mpsc::Sender<Job>,
}

/// What became of the entries that no row refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cleanup {
    /// Without the complete list of names nothing is removed.
    ListUnknown,
    /// `failed` entries stay until the next time.
    Done { removed: usize, failed: usize },
}

struct Worker {
    shelf: Box<dyn Shelf>,
    owner: Owner,
    /// Entries of this start of the app. Their row may be on its way.
    written: HashSet<String>,
    /// Entries that may exist although nobody got their name: saving failed, or the caller was gone. They are removed
    /// right away, and if that fails, with the next save or cleaning. This list ends with the app. After that an AI key
    /// can stay, because the database has no place for its name yet; the log then says so.
    unsaved: Vec<Name>,
}

/// Whether a job is still done when its caller has stopped waiting
#[derive(Clone, Copy, PartialEq, Eq)]
enum Unheard {
    Do,
    /// On macOS it could open a dialog for nobody, and the name of a new entry would be lost.
    Skip,
}

impl Vault {
    /// `identifier` is the one of the app. Open it once: only the vault that wrote an entry knows that it is new.
    pub fn open(identifier: &str) -> Result<Self, SecretError> {
        Self::with_shelf(identifier, Box::new(SystemShelf::open()?))
    }

    pub(super) fn with_shelf(identifier: &str, shelf: Box<dyn Shelf>) -> Result<Self, SecretError> {
        let mut worker = Worker { shelf, owner: Owner::new(identifier)?, written: HashSet::new(), unsaved: Vec::new() };
        let (jobs, line) = mpsc::channel::<Job>();
        let work = move || line.into_iter().for_each(|job| job(&mut worker));
        let started = thread::Builder::new().name("secrets".to_owned()).spawn(work);
        started.map_err(|_| SecretError::Internal("the thread for the secure storage didn't start"))?;
        Ok(Self { jobs })
    }

    /// Always writes a new entry and returns its name, the `secret_ref`. To replace a token, save the new one,
    /// change the row, then remove the old entry. If nobody waits for the name any more, no entry stays.
    pub fn save(&self, kind: SecretKind, secret: &Secret) -> impl Future<Output = Result<String, SecretError>> + Send + use<> {
        let value = secret.value().clone();
        self.submit_and_then(
            Unheard::Skip,
            move |worker| worker.save(kind, &value),
            |worker, unheard| {
                worker.unsaved.extend(unheard.and_then(|name| Name::parse(&worker.owner, &name)));
                worker.remove_unsaved();
            },
        )
    }

    pub fn read(&self, name: &str) -> impl Future<Output = Result<SecretString, SecretError>> + Send + use<> {
        let name = name.to_owned();
        self.submit(Unheard::Skip, move |worker| worker.read(&name))
    }

    /// Call it before the row is deleted. An entry that is already gone is no error.
    pub fn remove(&self, name: &str) -> impl Future<Output = Result<(), SecretError>> + Send + use<> {
        let name = name.to_owned();
        self.submit(Unheard::Do, move |worker| worker.remove(&name))
    }

    /// The names of all entries of this app, without their values.
    pub fn list(&self) -> impl Future<Output = Result<Vec<String>, SecretError>> + Send + use<> {
        self.submit(Unheard::Skip, |worker| Ok(worker.names()?.iter().map(ToString::to_string).collect()))
    }

    /// Removes entries that were written before a crash and never got their row. `in_use` is every `secret_ref`
    /// of the database, or `None` if it couldn't be read completely.
    /// Entries of this start stay, and AI keys too: the database has no place for their names yet.
    pub fn remove_leftovers(&self, in_use: Option<Vec<String>>) -> impl Future<Output = Result<Cleanup, SecretError>> + Send + use<> {
        self.submit(Unheard::Do, move |worker| in_use.map_or(Ok(Cleanup::ListUnknown), |in_use| worker.remove_leftovers(&in_use)))
    }

    fn submit<T, W>(&self, unheard: Unheard, work: W) -> impl Future<Output = Result<T, SecretError>> + Send + use<T, W>
    where
        T: Send + 'static,
        W: FnOnce(&mut Worker) -> Result<T, SecretError> + Send + 'static,
    {
        self.submit_and_then(unheard, work, |_, _| {})
    }

    /// `then` runs after the answer, so nobody waits for it. It gets the result if the caller was gone. If the caller goes
    /// between the answer and reading it, `then` runs once more, with the result.
    fn submit_and_then<T, W, A>(&self, unheard: Unheard, work: W, then: A) -> impl Future<Output = Result<T, SecretError>> + Send + use<T, W, A>
    where
        T: Send + 'static,
        W: FnOnce(&mut Worker) -> Result<T, SecretError> + Send + 'static,
        A: FnOnce(&mut Worker, Option<T>) + Clone + Send + 'static,
    {
        let (reply, answer) = oneshot::channel();
        let late = then.clone();
        let job = move |worker: &mut Worker| {
            if unheard == Unheard::Skip && reply.is_closed() {
                return;
            }
            let result = work(worker);
            if let Err(error @ (SecretError::Unavailable(_) | SecretError::NotOurs | SecretError::Internal(_))) = &result {
                log::error!("{error}");
            }
            let unheard = reply.send(result).err().and_then(Result::ok);
            then(worker, unheard);
        };
        // If the thread is gone, the job is dropped together with `reply`, and `answer` tells.
        let _ = self.jobs.send(Box::new(job));
        let mut answer = Unread { answer, jobs: self.jobs.clone(), then: Some(late) };
        async move {
            (&mut answer.answer).await.unwrap_or_else(|_| {
                log::error!("{}", SecretError::Stopped);
                Err(SecretError::Stopped)
            })
        }
    }
}

/// The caller's end of the line. Dropped with an answer that nobody has read, it gives the result to `then`.
struct Unread<T: Send + 'static, A: FnOnce(&mut Worker, Option<T>) + Send + 'static> {
    answer: oneshot::Receiver<Result<T, SecretError>>,
    jobs: mpsc::Sender<Job>,
    then: Option<A>,
}

impl<T: Send + 'static, A: FnOnce(&mut Worker, Option<T>) + Send + 'static> Drop for Unread<T, A> {
    fn drop(&mut self) {
        // From here on the worker sees that the caller is gone, so exactly one side has the result.
        self.answer.close();
        if let (Ok(Ok(value)), Some(then)) = (self.answer.try_recv(), self.then.take()) {
            let _ = self.jobs.send(Box::new(move |worker| then(worker, Some(value))));
        }
    }
}

impl Worker {
    fn save(&mut self, kind: SecretKind, value: &SecretString) -> Result<String, SecretError> {
        let name = Name::new(&self.owner, kind)?;
        if let Err(error) = self.shelf.write(&name, value.expose_secret()) {
            // The value may be there all the same, for example if only looking at it failed.
            self.unsaved.push(name);
            return Err(error.into());
        }
        self.written.insert(name.to_string());
        Ok(name.to_string())
    }

    /// One attempt for each. An entry that was never written counts as removed.
    fn remove_unsaved(&mut self) {
        for name in std::mem::take(&mut self.unsaved) {
            if let Err(error) = self.remove(&name.to_string()) {
                log::error!("the entry of a failed save may still be there, {}: {error}", name.short());
                self.unsaved.push(name);
            }
        }
    }

    fn read(&self, name: &str) -> Result<SecretString, SecretError> {
        let mut value = self.shelf.read(&self.ours(name)?)?;
        // Turning the String itself into a SecretString may move it and leave a copy behind.
        let secret = SecretString::from(value.as_str());
        value.zeroize();
        Ok(secret)
    }

    fn remove(&self, name: &str) -> Result<(), SecretError> {
        match self.shelf.remove(&self.ours(name)?).map_err(SecretError::from) {
            Err(SecretError::NotFound) => Ok(()),
            result => result,
        }
    }

    fn names(&self) -> Result<Vec<Name>, SecretError> {
        Ok(self.shelf.names(&self.owner)?)
    }

    fn remove_leftovers(&mut self, in_use: &[String]) -> Result<Cleanup, SecretError> {
        self.remove_unsaved();
        let (mut removed, mut failed) = (0, 0);
        for name in self.names()?.into_iter().filter(|name| name.kind != SecretKind::Ai).map(|name| name.to_string()) {
            if in_use.contains(&name) || self.written.contains(&name) {
                continue;
            }
            match self.remove(&name) {
                Ok(()) => removed += 1,
                Err(error) => {
                    log::error!("a leftover stays: {error}");
                    failed += 1;
                }
            }
        }
        Ok(Cleanup::Done { removed, failed })
    }

    /// A name from a broken or foreign database must not reach an entry of another program.
    fn ours(&self, name: &str) -> Result<Name, SecretError> {
        Name::parse(&self.owner, name).ok_or(SecretError::NotOurs)
    }
}
