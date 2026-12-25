//! 시험에서만 쓰는 도구

use std::cell::RefCell;
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::Once;
use std::sync::atomic::{AtomicU32, Ordering};

use log::{LevelFilter, Log, Metadata, Record};

thread_local! {
    static LINES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// The logger belongs to the whole process, the lines to the thread of the test.
struct ByThread;

impl Log for ByThread {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &Record<'_>) {
        LINES.with_borrow_mut(|lines| lines.push(record.args().to_string()));
    }

    fn flush(&self) {}
}

/// What this thread writes to the app log meanwhile.
pub fn logged(run: impl FnOnce()) -> Vec<String> {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        log::set_logger(&ByThread).unwrap();
        log::set_max_level(LevelFilter::Info);
    });
    LINES.take();
    run();
    LINES.take()
}

/// 시험이 끝나면 지워지는 폴더
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let names = std::iter::repeat_with(|| format!("stackmooa-test-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        let path = create_first_free(&std::env::temp_dir(), names);
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        // 지우지 못해도 시험의 결과는 달라지지 않는다.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// 이미 있는 폴더는 건너뛴다. Windows는 열려 있는 저장소를 지우지 못해 폴더가 남고, 프로세스 번호는 다시 쓰인다.
/// 남은 폴더를 이어 쓰면 새 시험이 옛 저장소에서 시작한다.
fn create_first_free(folder: &Path, names: impl IntoIterator<Item = String>) -> PathBuf {
    for name in names {
        let path = folder.join(name);
        match std::fs::create_dir(&path) {
            Ok(()) => return path,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => panic!("시험 폴더를 만들지 못했다: {error}"),
        }
    }
    panic!("비어 있는 이름이 없다");
}

/// 이 PC 안에서만 듣는 작은 HTTP 서버를 켜고 주소를 돌려준다. 시험이 끝나면 프로세스와 함께 꺼진다.
pub fn serve(answer: impl Fn(&str, &str) -> (u16, String) + Send + 'static) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let own = base.clone();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut request = BufReader::new(stream.try_clone().unwrap());
            let mut first = String::new();
            request.read_line(&mut first).unwrap();
            let mut line = String::new();
            while request.read_line(&mut line).unwrap() > 2 {
                line.clear();
            }
            let (status, body) = answer(first.split(' ').nth(1).unwrap_or("/"), &own);
            // 받는 쪽이 먼저 끊어도 시험의 결과는 달라지지 않는다.
            let _ = write!(stream, "HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
        }
    });
    base
}

#[test]
fn a_folder_left_by_an_earlier_process_is_not_used_again() {
    let dir = TempDir::new();
    let left = dir.path().join("left");
    std::fs::create_dir(&left).unwrap();
    let path = create_first_free(dir.path(), ["left", "free"].map(str::to_owned));
    assert_eq!(path, dir.path().join("free"));
    assert!(path.is_dir());
}
