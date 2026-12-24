//! Rust 타입에서 `docs/stage1/contracts`의 파일을 만든다. 시험에서만 쓴다.

mod files;
mod json;
mod typescript;

use std::path::{Path, PathBuf};

pub use files::generate;

pub fn stage1_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/stage1")
}

/// 만들어 낸 파일 하나. path는 `docs/stage1/contracts`에서의 위치다.
pub struct Generated {
    pub path: String,
    pub text: String,
}
