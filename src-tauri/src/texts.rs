//! 창 밖(트레이, 운영체제 알림)에 쓰는 문장. 화면과 같은 문구 파일을 읽는다.

mod format;

use std::collections::HashMap;
use std::sync::LazyLock;

use serde_json::Value;

use crate::contracts::ipc::Locale;

pub use format::Speech;

type Texts = HashMap<String, Value>;

static KO: LazyLock<Texts> = LazyLock::new(|| read(include_str!("../../docs/stage1/locales/ko.json")));
static EN: LazyLock<Texts> = LazyLock::new(|| read(include_str!("../../docs/stage1/locales/en.json")));

fn read(json: &str) -> Texts {
    serde_json::from_str(json).unwrap_or_default()
}

fn texts_of(locale: Locale) -> &'static Texts {
    match locale {
        Locale::Ko => &KO,
        Locale::En => &EN,
    }
}

/// 이 키의 문장이 있는지. 두 언어의 키는 같다.
pub fn has(key: &str) -> bool {
    KO.contains_key(key)
}

/// 채울 자리가 없는 문장만 쓴다. 값을 채울 문장은 Speech가 만든다. 없는 키는 키를 그대로 보여 눈에 띄게 한다.
pub fn text(locale: Locale, key: &'static str) -> &'static str {
    texts_of(locale).get(key).and_then(Value::as_str).unwrap_or(key)
}

#[cfg(test)]
mod tests {
    use super::text;
    use crate::contracts::ipc::Locale;

    #[test]
    fn every_sentence_used_outside_the_window_exists_in_both_languages() {
        let own = [crate::tray::NO_SERVICE, crate::tray::OPEN, crate::tray::QUIT, crate::window::STILL_OPEN_TITLE, crate::window::STILL_OPEN_BODY];
        let dialogs = [crate::dialog::NO_WINDOW, crate::dialog::NOT_STARTED];
        for key in own.into_iter().chain(dialogs).chain(crate::menu::KEYS) {
            for locale in [Locale::Ko, Locale::En] {
                let found = text(locale, key);
                assert!(found != key && !found.contains('{'), "{key}");
            }
        }
    }
}
