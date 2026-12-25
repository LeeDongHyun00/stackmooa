//! 앱 로그(05-security.md 8장). 오류와 코드만 남기고 5MB 두 개까지만 둔다.
//! 토큰, 주소의 `?` 뒤, 응답 본문, 사용자 폴더의 경로는 어느 라이브러리가 적으려 해도 파일에 닿기 전에 지운다.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, PoisonError};

use log::{Level, LevelFilter, Log, Metadata, Record};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

const HIDDEN: &str = "(가림)";
const FILE: &str = "stackmooa.log";
const OLD_FILE: &str = "stackmooa.old.log";
const MAX_BYTES: u64 = 5 * 1024 * 1024;
const MAX_LINE: usize = 600;
/// 이만큼 길고 글자와 숫자가 섞였으면 토큰으로 본다. 오류 코드와 파일 이름은 이보다 짧다.
const SECRET_LENGTH: usize = 32;
/// 글자와 숫자만 이어진 것은 더 짧아도 토큰으로 본다. Vercel 토큰이 24글자다.
const PLAIN_SECRET_LENGTH: usize = 20;
/// 이 말로 끝나는 이름 뒤의 값은 길이와 상관없이 지운다.
const SECRET_NAMES: [&str; 5] = ["token", "key", "secret", "password", "authorization"];

/// 경로에 사용자 이름이 들어 있는 폴더. Windows의 임시 폴더는 이름을 줄여 적기도 해(HONGGI~1) 따로 본다.
static PERSONAL_FOLDERS: LazyLock<Vec<String>> = LazyLock::new(|| {
    let folders = [Some(std::env::temp_dir()), dirs::home_dir()];
    folders.into_iter().flatten().filter_map(|folder| folder.to_str().map(|path| path.trim_end_matches(['/', '\\']).to_owned())).collect()
});

struct Files {
    folder: PathBuf,
    max_bytes: u64,
    now: Option<(File, u64)>,
}

impl Files {
    fn new(folder: &Path, max_bytes: u64) -> Self {
        Self { folder: folder.to_owned(), max_bytes, now: None }
    }

    fn write(&mut self, line: &str) -> io::Result<()> {
        let length = line.len() as u64;
        let (mut file, size) = match self.now.take() {
            Some(open) => open,
            None => self.open()?,
        };
        let (mut file, size) = if size > 0 && size + length > self.max_bytes {
            drop(file);
            let path = self.folder.join(FILE);
            // 다른 프로그램이 붙들고 있어 옮기지 못하면 비우고 이어 적는다. 크기는 넘기지 않는다.
            if fs::rename(&path, self.folder.join(OLD_FILE)).is_err() {
                File::create(&path)?;
            }
            self.open()?
        } else {
            file.flush()?;
            (file, size)
        };
        file.write_all(line.as_bytes())?;
        self.now = Some((file, size + length));
        Ok(())
    }

    fn open(&self) -> io::Result<(File, u64)> {
        fs::create_dir_all(&self.folder)?;
        let file = OpenOptions::new().create(true).append(true).open(self.folder.join(FILE))?;
        let size = file.metadata()?.len();
        Ok((file, size))
    }
}

struct FileLog(Mutex<Files>);

impl Log for FileLog {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.level() <= max_level(metadata.target())
    }

    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = line(OffsetDateTime::now_utc(), record.level(), record.target(), &record.args().to_string());
        if cfg!(debug_assertions) {
            // 로그를 적지 못한 것을 적을 곳은 없다.
            let _ = io::stderr().write_all(line.as_bytes());
        }
        let _ = self.0.lock().unwrap_or_else(PoisonError::into_inner).write(&line);
    }

    fn flush(&self) {}
}

/// 다른 라이브러리의 debug 기록에는 응답 본문이 들어 있다.
fn max_level(target: &str) -> LevelFilter {
    match target.split("::").next() {
        Some("stackmooa" | "stackmooa_lib") => LevelFilter::Info,
        Some("tauri_plugin_updater") => LevelFilter::Warn,
        _ => LevelFilter::Error,
    }
}

fn line(at: OffsetDateTime, level: Level, target: &str, message: &str) -> String {
    let at = at.format(&Rfc3339).unwrap_or_default();
    format!("{at} {level} {target} {}\n", clean(message))
}

fn clean(message: &str) -> String {
    let message = hide_folders(message, &PERSONAL_FOLDERS);
    let mut follows_scheme = false;
    let words = message.split_inclusive(is_edge).map(|word| {
        let edge = word.chars().next_back().filter(|last| is_edge(*last));
        let body = edge.map_or(word, |last| &word[..word.len() - last.len_utf8()]);
        let edge = edge.map_or(String::new(), |last| if last.is_control() { " ".to_owned() } else { last.to_string() });
        let shown = if follows_scheme && !body.is_empty() { HIDDEN.to_owned() } else { hide_secrets(without_query(body)) };
        follows_scheme = ["bearer", "basic"].iter().any(|scheme| body.to_ascii_lowercase().ends_with(scheme));
        shown + &edge
    });
    words.collect::<String>().chars().take(MAX_LINE).collect()
}

/// 라이브러리는 경로를 그대로, 역슬래시를 두 개씩, 또는 /로 바꿔 적는다. Windows는 대소문자도 가리지 않는다.
fn hide_folders(message: &str, folders: &[String]) -> String {
    let shapes = folders.iter().filter(|folder| !folder.is_empty()).flat_map(|folder| [folder.replace('\\', r"\\"), folder.clone(), folder.replace('\\', "/")]);
    shapes.fold(message.to_owned(), |text, folder| {
        let starts: Vec<usize> = text.to_ascii_lowercase().match_indices(&folder.to_ascii_lowercase()).map(|(at, _)| at).collect();
        let kept = std::iter::once(0).chain(starts.iter().map(|at| at + folder.len())).zip(starts.iter().copied().chain([text.len()]));
        kept.map(|(from, to)| &text[from..to]).collect::<Vec<_>>().join(HIDDEN)
    })
}

/// 쉼표와 괄호는 주소의 `?` 뒤에도 쓰여 낱말을 가르지 않는다.
fn is_edge(letter: char) -> bool {
    letter.is_whitespace() || "\"`<>".contains(letter)
}

fn without_query(word: &str) -> &str {
    match word.find(['?', '#']) {
        Some(at) if word[..at].contains('/') => &word[..at],
        _ => word,
    }
}

fn hide_secrets(word: &str) -> String {
    let is_part = |letter: char| letter.is_ascii_alphanumeric() || "_-.".contains(letter);
    let mut is_named = false;
    word.split_inclusive(|letter| !is_part(letter))
        .map(|piece| {
            let body = piece.trim_end_matches(|letter| !is_part(letter));
            let mark = &piece[body.len()..];
            let shown = if !body.is_empty() && (is_named || is_secret(body)) { HIDDEN } else { body };
            // key="값"과 key: 값처럼 사이가 뜬 것은 길이로만 가린다.
            is_named = (mark == "=" || mark == ":") && SECRET_NAMES.iter().any(|name| body.to_ascii_lowercase().ends_with(name));
            shown.to_owned() + mark
        })
        .collect()
}

fn is_secret(text: &str) -> bool {
    let is_mixed = |text: &str| text.contains(|letter: char| letter.is_ascii_digit()) && text.contains(|letter: char| letter.is_ascii_alphabetic());
    let is_long = text.len() >= SECRET_LENGTH && is_mixed(text);
    is_long || text.split(['_', '-', '.']).any(|run| run.len() >= PLAIN_SECRET_LENGTH && is_mixed(run))
}

/// Tauri의 app_log_dir와 같은 자리. 앱을 만들다 실패한 까닭도 적으려고 앱이 생기기 전에 구한다.
pub fn folder(identifier: &str) -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        return Some(dirs::home_dir()?.join("Library/Logs").join(identifier));
    }
    Some(dirs::data_local_dir()?.join(identifier).join("logs"))
}

/// 앱이 멈춘 자리도 남긴다. 까닭에는 값이 섞일 수 있어 자리만 적는다.
pub fn start(folder: &Path) {
    let files = Files::new(folder, MAX_BYTES);
    if log::set_boxed_logger(Box::new(FileLog(Mutex::new(files)))).is_ok() {
        log::set_max_level(LevelFilter::Info);
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |panic| {
            let at = panic.location().map(ToString::to_string).unwrap_or_default();
            log::error!("앱이 멈췄다: {at}");
            before(panic);
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;

    #[test]
    fn keeps_two_files_of_limited_size() {
        let dir = TempDir::new();
        let mut files = Files::new(dir.path(), 100);
        for number in 0..50 {
            files.write(&format!("{number:029}\n")).unwrap();
        }
        let read = |name: &str| fs::read_to_string(dir.path().join(name)).unwrap();
        assert!(read(FILE).len() <= 100 && read(OLD_FILE).len() <= 100);
        assert!(read(FILE).ends_with("49\n"));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    }

    #[test]
    fn keeps_writing_to_the_same_file_after_opening_again() {
        let dir = TempDir::new();
        Files::new(dir.path(), 100).write("one\n").unwrap();
        Files::new(dir.path(), 100).write("two\n").unwrap();
        assert_eq!(fs::read_to_string(dir.path().join(FILE)).unwrap(), "one\ntwo\n");
    }

    #[test]
    fn leaves_out_tokens_and_what_follows_a_question_mark() {
        let token = format!("sbp_{}", "0a1b".repeat(10));
        let jwt = format!("eyJhbGciOiJIUzI1NiJ9.{}.sig", "eyJ1".repeat(8));
        let text = clean(&format!("error for url (https://example.com/latest.json?key=abc&b=2): {token} Bearer {jwt}\nnext, key={token}"));
        assert_eq!(text, "error for url (https://example.com/latest.json (가림) Bearer (가림) next, key=(가림)");
        assert_eq!(clean("정말? 0.0.2 판을 os error 10061"), "정말? 0.0.2 판을 os error 10061");
        assert!(clean(&"가 ".repeat(5000)).chars().count() <= MAX_LINE);
    }

    /// 보관함에 남았을지 모르는 항목은 짧은 이름으로 적는다. 가려지면 어느 항목인지 알 수 없다.
    #[test]
    fn keeps_the_short_name_of_a_vault_entry() {
        let line = "the entry of a failed save may still be there, ai/0a1b2c3d…: locked";
        assert_eq!(clean(line), line);
    }

    #[test]
    fn leaves_out_short_tokens_and_whole_queries() {
        let vercel = "aB3".repeat(8);
        assert_eq!(clean(&format!("got {vercel}, sent")), "got (가림), sent");
        assert_eq!(clean("https://h.example/rest?select=in.(1,2)&apikey=short done"), "https://h.example/rest done");
        assert_eq!(clean("GET /p?token=short and https://h.example/#access=short"), "GET /p and https://h.example/");
        assert_eq!(clean("authorization: Bearer short, token=short;"), "authorization: Bearer (가림) token=(가림);");
        assert_eq!(clean("StackMooa_0.0.2_x64-setup.exe"), "StackMooa_0.0.2_x64-setup.exe");
    }

    #[test]
    fn leaves_out_the_folders_that_carry_the_name_of_the_user() {
        let folders = [r"C:\Users\HONGGI~1\AppData\Local\Temp".to_owned(), r"C:\Users\Hong Gildong".to_owned()];
        let hidden = |message: &str| hide_folders(message, &folders);
        assert_eq!(hidden(r"C:\Users\Hong Gildong\a.db와 c:\users\hong gildong\b"), r"(가림)\a.db와 (가림)\b");
        assert_eq!(hidden(r#"path: "C:\\Users\\Hong Gildong\\a.db""#), r#"path: "(가림)\\a.db""#);
        assert_eq!(hidden("file:///C:/Users/Hong Gildong/a.db"), "file:///(가림)/a.db");
        assert_eq!(hidden(r"C:\Users\HONGGI~1\AppData\Local\Temp\x (os error 5)"), r"(가림)\x (os error 5)");
        assert_eq!(hidden(r"D:\a.db"), r"D:\a.db");
        assert_eq!(hide_folders("/tmp/a", &[String::new()]), "/tmp/a");
    }

    #[test]
    fn leaves_out_the_folders_of_this_computer() {
        for folder in [dirs::home_dir().unwrap(), std::env::temp_dir()] {
            let file = folder.join("a.db");
            let text = clean(&format!("{} {file:?} (os error 5)", file.display()));
            assert!(!text.contains(folder.to_str().unwrap()) && text.matches(HIDDEN).count() == 2 && text.ends_with("(os error 5)"), "{text}");
        }
    }

    /// Windows는 다른 프로그램이 연 파일의 이름을 바꾸지 못하게 할 수 있다.
    #[test]
    #[cfg(windows)]
    fn keeps_logging_when_the_full_file_cannot_be_moved() {
        use std::os::windows::fs::OpenOptionsExt;
        const SHARE_READ_AND_WRITE: u32 = 3;
        let dir = TempDir::new();
        let mut files = Files::new(dir.path(), 20);
        files.write("0123456789012345\n").unwrap();
        let _held = OpenOptions::new().read(true).share_mode(SHARE_READ_AND_WRITE).open(dir.path().join(FILE)).unwrap();
        files.write("next line\n").unwrap();
        assert_eq!(fs::read_to_string(dir.path().join(FILE)).unwrap(), "next line\n");
    }

    #[test]
    fn never_records_the_response_bodies_other_crates_print() {
        assert_eq!(max_level("tauri_plugin_updater::updater"), LevelFilter::Warn);
        assert_eq!(max_level("reqwest::connect"), LevelFilter::Error);
        assert_eq!(max_level("stackmooa_lib::updates"), LevelFilter::Info);
    }

    #[test]
    fn writes_where_the_system_expects_app_logs() {
        use tauri::Manager;
        let mut context = tauri::test::mock_context(tauri::test::noop_assets());
        context.config_mut().identifier = "io.example.app".to_owned();
        let app = tauri::test::mock_builder().build(context).unwrap();
        assert_eq!(folder("io.example.app"), Some(app.path().app_log_dir().unwrap()));
    }

    #[test]
    fn one_line_says_when_how_bad_and_where() {
        let text = line(OffsetDateTime::UNIX_EPOCH, Level::Warn, "stackmooa_lib::updates", "network_down");
        assert_eq!(text, "1970-01-01T00:00:00Z WARN stackmooa_lib::updates network_down\n");
    }
}
