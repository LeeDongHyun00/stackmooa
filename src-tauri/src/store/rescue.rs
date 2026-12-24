//! Starting over after the file broke. The broken file is put aside with everything that belongs to it, never deleted or written to.
//!
//! The new file is made complete under another name first. From the moment it is called `.fresh-…` the change is decided,
//! and `finish` carries it out, also at the next start if the app died in between. The old `-wal` is moved before the new
//! file takes the place: SQLite would mix the two.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};

use super::copy::copy_table;
use super::removal::SECRETS_LOST;
use super::{Store, StoreError, keep_wal, latest_version, migrations};

/// What the user set up or answered, parents first. Everything else can be read again or is history.
const CARRIED: [&str; 8] = ["service", "connection", "resource", "channel", "setting", "intent_answer", "rule_off", "finding_ack"];
/// Without these it is not known which secrets are still needed. `setting` remembers that this was so before.
const NAMES_SECRETS: [&str; 3] = ["connection", "channel", "setting"];
const REPORT: &str = "records.started_over";
/// The main file last: without its journals it is only old, but a journal beside a foreign file is harmful.
const PARTS: [&str; 4] = ["-wal", "-journal", "-shm", ""];

/// What could be carried over into the new file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartedOver {
    pub at_ms: i64,
    /// The name the broken file has now, in the same folder.
    pub aside: String,
    pub tables: Vec<TableKept>,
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
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl Store {
    /// Puts a broken file aside and starts a new one with what can still be read. Nothing else may have the file open.
    ///
    /// Nobody calls this by itself: the user decides, because the history is lost.
    pub fn start_over(broken: Option<Self>, path: &Path, now: i64) -> Result<(Self, StartedOver), StartOverError> {
        if let Some(broken) = broken {
            broken.with(|connection| keep_wal(connection, true))?;
        }
        // A change that an earlier try decided on is carried out now, and what it carried over is told now.
        if !finish(path)? {
            let source = open_broken(path)?;
            let fresh = prepare(&source, path, now)?;
            drop(source);
            if let Err(error) = finish(path) {
                // Something still has the file open. If this fails as well, the change stays decided and the next start carries it out.
                if let Err(second) = undo(path, &fresh) {
                    log::warn!("starting over is only half done: {second}");
                }
                return Err(error.into());
            }
        }
        let store = Self::open(path)?;
        let report = store.started_over()?.ok_or_else(|| StoreError::Other("the report of starting over is missing".to_owned()))?;
        Ok((store, report))
    }

    /// What the last starting over kept and lost. Also there if the app died in between and `open` carried it out. None if it never happened.
    pub fn started_over(&self) -> Result<Option<StartedOver>, StoreError> {
        self.setting(REPORT)
    }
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

fn beside(path: &Path, ending: &str) -> PathBuf {
    let mut name = OsString::from(path);
    name.push(ending);
    PathBuf::from(name)
}

/// Opened for reading only, so that nothing is written into the broken file or its `-wal`. The `-shm` holds no data, only an index that SQLite renews.
pub(super) fn open_broken(path: &Path) -> Result<Connection, StartOverError> {
    let source = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(StoreError::from)?;
    let version = source.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0));
    let known = latest_version(&migrations())?;
    if version.is_ok_and(|version| usize::try_from(version).is_ok_and(|version| version > known)) {
        return Err(StartOverError::Newer);
    }
    match source.query_row("PRAGMA integrity_check(1)", [], |row| row.get::<_, String>(0)).map_err(StoreError::from) {
        Ok(result) if result == "ok" => Err(StartOverError::NotBroken),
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

fn remove_if_there(file: &Path) -> Result<(), StoreError> {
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
        transaction.query_row("SELECT count(*) FROM setting WHERE name = ?1 AND value_json = 'true'", [SECRETS_LOST], |row| row.get::<_, i64>(0))? > 0;
    let is_lost = was_lost || tables.iter().any(|kept| !kept.is_complete && NAMES_SECRETS.contains(&kept.table.as_str()));
    let aside = aside.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let report = serde_json::to_string(&StartedOver { at_ms: now, aside, tables }).map_err(|error| StoreError::Other(error.to_string()))?;
    // Notes of the store about the old data mean nothing for the new file.
    transaction.execute("DELETE FROM setting WHERE name LIKE 'records.%'", [])?;
    for (name, value) in [(SECRETS_LOST, is_lost.to_string()), (REPORT, report)] {
        transaction.execute("INSERT INTO setting (name, value_json) VALUES (?1, ?2)", [name, &value])?;
    }
    transaction.commit()?;
    new.close().map_err(|(_, error)| error.into())
}

fn carry_over(source: &Connection, target: &Connection, table: &str) -> Result<TableKept, StoreError> {
    let copied = copy_table(source, target, table)?;
    // Damage can also hide rows without an error while reading.
    let is_sound = source.query_row(&format!("PRAGMA quick_check({table})"), [], |row| row.get::<_, String>(0)).is_ok_and(|result| result == "ok");
    Ok(TableKept { table: table.to_owned(), rows: copied.rows, is_complete: copied.is_complete && is_sound })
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
