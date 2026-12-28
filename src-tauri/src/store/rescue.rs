//! Starting over after the file broke. The broken file is put aside with everything that belongs to it, never deleted or written to.
//!
//! The new file is made complete under another name first. From the moment it is called `.fresh-…` the change is decided,
//! and `finish` carries it out, also at the next start if the app died in between. The old `-wal` is moved before the new
//! file takes the place: SQLite would mix the two.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rusqlite::{Connection, ErrorCode, OpenFlags};
use rusqlite_migration::Migrations;
use serde::{Deserialize, Serialize};

use super::copy::copy_table;
use super::full::{GivenUp, size_of};
use super::removal::SECRETS_LOST;
use super::shape::is_of_version;
use super::take_in::{Incoming, TakeInError};
use super::{Store, StoreError, check_head, is_empty, keep_wal, latest_version, locked, migrations, step, tell_damaged};

/// What the user set up or answered, parents first. Everything else can be read again or is history.
const CARRIED: [&str; 11] = ["service", "connection", "resource", "channel", "ai_setup", "setting", "intent_answer", "rule_off", "finding_ack", "node", "edge"];
/// Without these it is not known which secrets are still needed. `setting` remembers that this was so before.
const NAMES_SECRETS: [&str; 4] = ["connection", "channel", "ai_setup", "setting"];
/// The first migration as the two builds of 2026-12-24 had it. They are the only ones that never had a table for the AI.
pub(super) const BUILDS_WITHOUT_AI: [&str; 2] = [include_str!("builds/2026-12-24-first.sql"), include_str!("builds/2026-12-24-second.sql")];
const REPORT: &str = "records.started_over";
/// Everything that belongs to a file. The main file is moved last and back first, so its journals never lie beside a foreign one.
const PARTS: [&str; 4] = ["-wal", "-journal", "-shm", ""];

/// What could be carried over into the new file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartedOver {
    pub at_ms: i64,
    /// The name the broken file has now, in the same folder.
    pub aside: String,
    pub tables: Vec<TableKept>,
    /// What had been waiting for room on the disk. Zero if the app died in between: the memory is gone then.
    #[serde(default)]
    pub waited: Waited,
}

/// What became of the batches that had been waiting in memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Waited {
    pub batches: usize,
    pub values: usize,
    /// How many of these batches could not be taken along, for example because their service was lost.
    pub lost_batches: usize,
}

/// The batches a closed store could not write because the disk was full.
#[derive(Debug, Default)]
pub struct Waiting {
    batches: Vec<Arc<Incoming>>,
    /// What the store had given up before without anybody being told.
    given_up: Vec<GivenUp>,
}

impl Waiting {
    pub fn is_empty(&self) -> bool {
        self.batches.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableKept {
    pub table: String,
    pub rows: usize,
    /// False if rows are missing, or may be.
    pub is_complete: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum StartOverError {
    #[error("the file is not broken")]
    NotBroken,
    /// A newer app wrote it. That app can still read it.
    #[error("the file was written by a newer version of the app")]
    Newer,
    /// A store of this app still has the file open and would write on into the broken one.
    #[error("the file is still open")]
    StillOpen,
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl Store {
    /// Closes the file without writing to it, for `start_over`. What waits in memory comes out.
    ///
    /// If something waits, only its batches do: that the app was on meanwhile is forgotten.
    pub fn close(self) -> Waiting {
        if let Err(error) = self.with(|connection| keep_wal(connection, true)) {
            log::warn!("closing the file may write to it: {error}");
        }
        Waiting { batches: self.waiting(), given_up: std::mem::take(&mut *locked(&self.given_up)) }
    }

    /// Takes in what waited in a store that was closed, for example after `start_over` refused and the file was opened again.
    ///
    /// To be called before anything else is taken in: these batches are older and would replace what is newer.
    pub fn take_back(&self, waiting: &Waiting, now: i64) -> Waited {
        let mut waited = Waited { batches: waiting.batches.len(), ..Waited::default() };
        // Whatever is given up until the end of this is told by the next call that tells such things.
        let mut given_up = waiting.given_up.clone();
        let mut is_troubled = false;
        for incoming in &waiting.batches {
            waited.values += size_of(&incoming.batch);
            // After trouble with the disk the rest would only meet it again.
            let is_taken = !is_troubled
                && match self.write_or_hold(Arc::clone(incoming), now) {
                    Err(TakeInError::Store(error)) => {
                        log::warn!("what waited in memory can't be taken along: {error}");
                        is_troubled = true;
                        false
                    }
                    Ok(taken) => {
                        given_up.extend(taken.given_up);
                        true
                    }
                    Err(_) => false,
                };
            waited.lost_batches += usize::from(!is_taken);
        }
        let mut untold = locked(&self.given_up);
        given_up.into_iter().for_each(|one| one.add_to(&mut untold));
        drop(untold);
        waited
    }

    /// Puts a broken file aside and starts a new one with what can still be read and what waited in memory.
    ///
    /// Nothing may have the file open: a running store is closed with `close` first. If this fails, `waiting` still has everything.
    /// Nobody calls this by itself: the user decides, because the history is lost.
    pub fn start_over(waiting: &Waiting, path: &Path, now: i64) -> Result<(Self, StartedOver), StartOverError> {
        // Windows refuses to move an open file, macOS doesn't.
        if OpenMark::is_open(path) {
            return Err(StartOverError::StillOpen);
        }
        // A change that an earlier try decided on is carried out now, and what it carried over is told now.
        if !finish(path)? {
            replace(open_broken(path)?, path, now)?;
        }
        let store = Self::open(path)?;
        let report = store.started_over()?.ok_or_else(|| StoreError::Other("the report of starting over is missing".to_owned()))?;
        let report = StartedOver { waited: store.take_back(waiting, now), ..report };
        if !waiting.is_empty()
            && let Err(error) = store.save_setting(REPORT, &report)
        {
            log::warn!("the stored report of starting over lacks what had been waiting: {error}");
        }
        Ok((store, report))
    }

    /// What the last starting over kept and lost. Also there if the app died in between and `open` carried it out. None if it never happened.
    pub fn started_over(&self) -> Result<Option<StartedOver>, StoreError> {
        self.setting(REPORT)
    }
}

/// Puts the file aside and a new one in its place, with what can be read from `source`.
fn replace(source: Source, path: &Path, now: i64) -> Result<(), StoreError> {
    let fresh = prepare(&source.connection, path, now)?;
    drop(source);
    finish(path).map(|_| ()).inspect_err(|_| {
        // Something still has the file open. If this fails as well, the change stays decided and the next start carries it out.
        if let Err(second) = undo(path, &fresh) {
            log::warn!("starting over is only half done: {second}");
        }
    })
}

/// The file is sound, but its tables are not the ones of the version it names. Nobody is asked: this app could never write a record into it.
pub(super) fn put_other_tables_aside(path: &Path, now: i64) -> Result<(), StoreError> {
    log::warn!("the tables of the file are those of another build: it goes aside and a new one begins with what the user set up");
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    replace(Source { connection, _copy: None }, path, now)
}

/// The files that stores of this app have open now.
static OPEN: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// Says that a file is open for as long as it exists.
#[derive(Debug)]
pub(super) struct OpenMark(PathBuf);

impl OpenMark {
    pub(super) fn new(path: &Path) -> Self {
        let path = real(path);
        locked(&OPEN).push(path.clone());
        Self(path)
    }

    pub(super) fn path(&self) -> &Path {
        &self.0
    }

    fn is_open(path: &Path) -> bool {
        locked(&OPEN).contains(&real(path))
    }
}

impl Drop for OpenMark {
    fn drop(&mut self) {
        let mut open = locked(&OPEN);
        if let Some(index) = open.iter().position(|path| *path == self.0) {
            open.swap_remove(index);
        }
    }
}

/// One file has one name here, however it was asked for.
fn real(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_owned())
}

/// A new file that waits to take the place of the broken one.
pub(super) struct Fresh {
    file: PathBuf,
    stamp: i64,
}

impl Fresh {
    pub(super) fn aside_part(&self, path: &Path, part: &str) -> PathBuf {
        beside(path, &format!(".broken-{}{part}", self.stamp))
    }
}

pub(super) fn beside(path: &Path, ending: &str) -> PathBuf {
    let mut name = OsString::from(path);
    name.push(ending);
    PathBuf::from(name)
}

/// The broken file, or a copy of it that is deleted afterwards.
pub(super) struct Source {
    pub(super) connection: Connection,
    /// Dropped after the connection: Windows deletes no open file.
    _copy: Option<Copy>,
}

struct Copy(PathBuf);

impl Copy {
    fn delete(&self) -> Result<(), StoreError> {
        PARTS.iter().try_for_each(|part| remove_if_there(&beside(&self.0, part)))
    }
}

impl Drop for Copy {
    fn drop(&mut self) {
        // The next starting over uses the same name and deletes it first.
        if let Err(error) = self.delete() {
            log::warn!("a copy of the broken file could not be deleted: {error}");
        }
    }
}

/// Opens a copy, on which the unfinished change is undone. If even that fails it is read as it is.
fn open_copy(path: &Path) -> Result<Source, StoreError> {
    let copy = Copy(beside(path, ".reading"));
    copy.delete()?;
    for part in ["-wal", "-journal", ""] {
        if beside(path, part).try_exists()? {
            fs::copy(beside(path, part), beside(&copy.0, part))?;
        }
    }
    let connection = Connection::open(&copy.0)?;
    match connection.query_row("SELECT count(*) FROM sqlite_schema", [], |_| Ok(())).map_err(StoreError::from) {
        Ok(()) => return Ok(Source { connection, _copy: Some(copy) }),
        Err(StoreError::Corrupt(_)) => {}
        Err(error) => return Err(error),
    }
    drop(connection);
    remove_if_there(&beside(&copy.0, "-journal"))?;
    Ok(Source { connection: Connection::open(&copy.0)?, _copy: Some(copy) })
}

/// An empty source for a file of no bytes. SQLite takes that for a sound new database, and deletes a `-wal` beside it.
fn nothing_left() -> Result<Source, StoreError> {
    Ok(Source { connection: Connection::open_in_memory()?, _copy: None })
}

/// The file is gone, but a journal of it is still there. That goes aside like a broken file: it may hold the last writes, and the names
/// of the secrets were in the lost file. False if nothing was left.
pub(super) fn put_leftovers_aside(path: &Path, now: i64) -> Result<bool, StoreError> {
    let mut is_left = false;
    for part in ["-wal", "-journal"] {
        is_left |= match fs::metadata(beside(path, part)) {
            Ok(file) => file.len() > 0,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
            Err(error) => return Err(error.into()),
        };
    }
    if !is_left {
        return Ok(false);
    }
    log::warn!("the file with everything stored is gone: what was left of it goes aside and a new one begins");
    prepare(&nothing_left()?.connection, path, now)?;
    finish(path)
}

/// What `Store::open` refuses although every page is sound. Whether SQLite would write shows only on a connection that may; nothing is written.
fn has_sound_head(path: &Path) -> Result<bool, StoreError> {
    let connection = Connection::open(path)?;
    keep_wal(&connection, true)?;
    connection.query_row("PRAGMA user_version", [], |_| Ok(()))?;
    match check_head(&connection, path) {
        Err(StoreError::Corrupt(_)) => Ok(false),
        result => result.map(|()| true),
    }
}

/// Opened for reading only, so that nothing is written into the broken file or its `-wal`. The `-shm` holds no data, only an index that SQLite renews.
pub(super) fn open_broken(path: &Path) -> Result<Source, StartOverError> {
    if is_empty(path)? {
        return Ok(nothing_left()?);
    }
    let mut source = Source { connection: Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(StoreError::from)?, _copy: None };
    let read_version = |source: &Source| source.connection.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0));
    let mut version = read_version(&source);
    // An unfinished `-journal` lies beside it. SQLite reads nothing before that change is undone, and undoing it means writing.
    if version.as_ref().is_err_and(|error| error.sqlite_error_code() == Some(ErrorCode::ReadOnly)) {
        source = open_copy(path)?;
        version = read_version(&source);
    }
    let known = latest_version(&migrations())?;
    if version.is_ok_and(|version| usize::try_from(version).is_ok_and(|version| version > known)) {
        return Err(StartOverError::Newer);
    }
    match source.connection.query_row("PRAGMA integrity_check(1)", [], |row| row.get::<_, String>(0)).map_err(|error| tell_damaged(error.into(), path)) {
        Ok(result) if result == "ok" => {
            if has_sound_head(path)? {
                Err(StartOverError::NotBroken)
            } else {
                Ok(source)
            }
        }
        Ok(_) | Err(StoreError::Corrupt(_)) => Ok(source),
        // Not being able to read it now, for example because it is locked, doesn't make it broken.
        Err(error) => Err(error.into()),
    }
}

/// Makes the new file. Up to the renaming at its end nothing has changed.
pub(super) fn prepare(source: &Connection, path: &Path, now: i64) -> Result<Fresh, StoreError> {
    let unfinished = beside(path, ".unfinished");
    for part in ["", "-journal"] {
        remove_if_there(&beside(&unfinished, part))?;
    }
    let mut stamp = now;
    while PARTS.iter().any(|part| beside(path, &format!(".broken-{stamp}{part}")).exists()) {
        stamp += 1;
    }
    let fresh = Fresh { file: beside(path, &format!(".fresh-{stamp}")), stamp };
    fill(source, &unfinished, &fresh.aside_part(path, ""), now)?;
    move_file(&unfinished, &fresh.file)?;
    Ok(fresh)
}

/// On Windows a virus scanner or an indexer can hold a file for a moment after it was closed.
pub(super) fn move_file(from: &Path, to: &Path) -> Result<(), StoreError> {
    const TRIES: u32 = 10;
    const PAUSE: Duration = Duration::from_millis(50);
    for _ in 1..TRIES {
        if fs::rename(from, to).is_ok() {
            return Ok(());
        }
        std::thread::sleep(PAUSE);
    }
    Ok(fs::rename(from, to)?)
}

pub(super) fn remove_if_there(file: &Path) -> Result<(), StoreError> {
    match fs::remove_file(file) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

fn fill(source: &Connection, target: &Path, aside: &Path, now: i64) -> Result<(), StoreError> {
    let mut new = Connection::open(target)?;
    migrations().to_latest(&mut new)?;
    new.pragma_update(None, "foreign_keys", "ON")?;
    let transaction = new.transaction()?;
    let tables = CARRIED.iter().map(|table| carry_over(source, &transaction, table)).collect::<Result<Vec<_>, _>>()?;
    let was_lost =
        transaction.query_row("SELECT count(*) FROM setting WHERE name = ?1 AND value_json <> 'false'", [SECRETS_LOST], |row| row.get::<_, i64>(0))? > 0;
    let is_lost = was_lost || tables.iter().any(|kept| !kept.is_complete && NAMES_SECRETS.contains(&kept.table.as_str()));
    let aside = aside.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let report =
        serde_json::to_string(&StartedOver { at_ms: now, aside, tables, waited: Waited::default() }).map_err(|error| StoreError::Other(error.to_string()))?;
    // Notes of the store about the old data mean nothing for the new file.
    transaction.execute("DELETE FROM setting WHERE name LIKE 'records.%'", [])?;
    for (name, value) in [(SECRETS_LOST, is_lost.to_string()), (REPORT, report)] {
        transaction.execute("INSERT INTO setting (name, value_json) VALUES (?1, ?2)", [name, &value])?;
    }
    transaction.commit()?;
    new.close().map_err(|(_, error)| error.into())
}

fn carry_over(source: &Connection, target: &Connection, table: &str) -> Result<TableKept, StoreError> {
    if table == "ai_setup" && never_had_ai(source) {
        return Ok(TableKept { table: table.to_owned(), rows: 0, is_complete: true });
    }
    let copied = copy_table(source, target, table)?;
    // Damage can also hide rows without an error while reading.
    let is_sound = source.query_row(&format!("PRAGMA quick_check({table})"), [], |row| row.get::<_, String>(0)).is_ok_and(|result| result == "ok");
    Ok(TableKept { table: table.to_owned(), rows: copied.rows, is_complete: copied.trouble.is_none() && is_sound })
}

/// Whether the file is one of a build without a table for the AI. That the table is missing doesn't say it: it may have been lost, and with it
/// the name of a key. So all tables have to be the ones of such a build. If that can't be found out, the table counts as lost.
fn never_had_ai(source: &Connection) -> bool {
    let is_sound = source.query_row("PRAGMA quick_check(1)", [], |row| row.get::<_, String>(0)).is_ok_and(|result| result == "ok");
    is_sound && BUILDS_WITHOUT_AI.iter().any(|build| is_of_version(source, 1, &Migrations::new(vec![step(build)])).unwrap_or(false))
}

/// Carries out a decided change. True if there was one. Can be repeated after dying at any point.
pub(super) fn finish(path: &Path) -> Result<bool, StoreError> {
    let Some(fresh) = decided(path)? else { return Ok(false) };
    for part in PARTS {
        let (from, to) = (beside(path, part), fresh.aside_part(path, part));
        if !from.try_exists()? {
            continue;
        }
        if to.try_exists()? {
            return Err(StoreError::Other("a file with the name for the broken one is already there".to_owned()));
        }
        move_file(&from, &to)?;
    }
    move_file(&fresh.file, path)?;
    Ok(true)
}

/// Moves everything back. The new file goes last: until then the change can still be carried out.
fn undo(path: &Path, fresh: &Fresh) -> Result<(), StoreError> {
    for part in PARTS.iter().rev() {
        let (from, to) = (fresh.aside_part(path, part), beside(path, part));
        if from.try_exists()? && !to.try_exists()? {
            move_file(&from, &to)?;
        }
    }
    remove_if_there(&fresh.file)
}

fn decided(path: &Path) -> Result<Option<Fresh>, StoreError> {
    let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else { return Ok(None) };
    let start = format!("{}.fresh-", name.to_string_lossy());
    let folder = if folder.as_os_str().is_empty() { Path::new(".") } else { folder };
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if let Some(stamp) = entry.file_name().to_string_lossy().strip_prefix(&start).and_then(|stamp| stamp.parse().ok()) {
            return Ok(Some(Fresh { file: entry.path(), stamp }));
        }
    }
    Ok(None)
}
