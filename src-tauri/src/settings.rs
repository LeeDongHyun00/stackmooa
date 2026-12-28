//! 앱 설정. 저장된 것이 없으면 운영체제의 언어와 기본값을 쓴다.

use serde_json::{Value, json};

use crate::contracts::ipc::{Locale, Motion, Settings, SettingsChange, Theme};
use crate::store::{Store, StoreError, Stored};

const LOCALE: &str = "locale";
const THEME: &str = "theme";
const MOTION: &str = "motion";
const AUTOSTART: &str = "autostart";
const OS_NOTIFICATIONS: &str = "os_notifications";
const EDGE_WINDOW: &str = "edge_window";

/// 운영체제의 언어가 한국어면 한국어, 그 밖에는 영어
pub fn locale_from(system: Option<&str>) -> Locale {
    let is_korean = system.is_some_and(|tag| tag.split(['-', '_']).next().is_some_and(|language| language.eq_ignore_ascii_case("ko")));
    if is_korean { Locale::Ko } else { Locale::En }
}

pub fn defaults(system_locale: Option<&str>) -> Settings {
    Settings { locale: locale_from(system_locale), theme: Theme::System, motion: Motion::System, autostart: true, os_notifications: true, edge_window: true }
}

pub fn load(store: &Store, system_locale: Option<&str>) -> Result<Settings, StoreError> {
    let other = defaults(system_locale);
    Ok(Settings {
        locale: store.setting(LOCALE)?.unwrap_or(other.locale),
        theme: store.setting(THEME)?.unwrap_or(other.theme),
        motion: store.setting(MOTION)?.unwrap_or(other.motion),
        autostart: store.setting(AUTOSTART)?.unwrap_or(other.autostart),
        os_notifications: store.setting(OS_NOTIFICATIONS)?.unwrap_or(other.os_notifications),
        // What can't be understood may have been "off".
        edge_window: match store.stored(EDGE_WINDOW)? {
            Stored::Never => other.edge_window,
            Stored::Unclear => false,
            Stored::Value(wanted) => wanted,
        },
    })
}

/// 로그인할 때 켜기를 바라는가. 고른 적이 없으면 바란다. 읽을 수 없는 값이면 껐을 수도 있어 바라지 않는 것으로 본다.
pub fn wants_autostart(store: &Store) -> Result<bool, StoreError> {
    Ok(match store.stored(AUTOSTART)? {
        Stored::Never => true,
        Stored::Unclear => false,
        Stored::Value(wanted) => wanted,
    })
}

/// 사용자가 바꾼 칸만 적는다.
pub fn save(store: &Store, change: &SettingsChange) -> Result<(), StoreError> {
    let values: Vec<(&str, Value)> = [
        (LOCALE, change.locale.map(|value| json!(value))),
        (THEME, change.theme.map(|value| json!(value))),
        (MOTION, change.motion.map(|value| json!(value))),
        (AUTOSTART, change.autostart.map(|value| json!(value))),
        (OS_NOTIFICATIONS, change.os_notifications.map(|value| json!(value))),
        (EDGE_WINDOW, change.edge_window.map(|value| json!(value))),
    ]
    .into_iter()
    .filter_map(|(name, value)| value.map(|value| (name, value)))
    .collect();
    store.save_settings(&values)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{load, locale_from, save, wants_autostart};
    use crate::contracts::ipc::{Locale, SettingsChange, Theme};
    use crate::store::Store;
    use crate::testing::TempDir;

    #[test]
    fn picks_korean_only_for_a_korean_system() {
        assert_eq!(locale_from(Some("ko-KR")), Locale::Ko);
        assert_eq!(locale_from(Some("ko_KR")), Locale::Ko);
        assert_eq!(locale_from(Some("kok-IN")), Locale::En);
        assert_eq!(locale_from(None), Locale::En);
    }

    #[test]
    fn starts_with_defaults_and_keeps_only_what_was_changed() {
        let dir = TempDir::new();
        let store = Store::open(&dir.path().join("a.db")).unwrap();
        let first = load(&store, Some("ko-KR")).unwrap();
        assert!(first.autostart && first.os_notifications);
        assert_eq!((first.locale, first.theme), (Locale::Ko, Theme::System));

        save(&store, &SettingsChange { theme: Some(Theme::Dark), ..SettingsChange::default() }).unwrap();

        let next = load(&store, Some("en-US")).unwrap();
        assert_eq!(next.theme, Theme::Dark);
        assert_eq!(next.locale, Locale::En, "고르지 않은 언어는 운영체제를 따른다");
    }

    #[test]
    fn one_setting_that_cannot_be_understood_leaves_the_others_alone() {
        let dir = TempDir::new();
        let store = Store::open(&dir.path().join("a.db")).unwrap();
        save(&store, &SettingsChange { theme: Some(Theme::Dark), os_notifications: Some(false), ..SettingsChange::default() }).unwrap();
        store.save_setting("locale", &"a language of a later version").unwrap();
        let settings = load(&store, Some("ko-KR")).unwrap();
        assert_eq!((settings.theme, settings.os_notifications, settings.locale), (Theme::Dark, false, Locale::Ko));
    }

    /// The person may have switched it off.
    #[test]
    fn the_small_window_is_there_unless_it_was_switched_off_or_nobody_knows() {
        let dir = TempDir::new();
        let store = Store::open(&dir.path().join("a.db")).unwrap();
        let is_on = || load(&store, None).unwrap().edge_window;
        assert!(is_on(), "never chosen");
        for wanted in [false, true] {
            save(&store, &SettingsChange { edge_window: Some(wanted), ..SettingsChange::default() }).unwrap();
            assert_eq!(is_on(), wanted);
        }
        store.save_setting("edge_window", &"a value of a later version").unwrap();
        assert!(!is_on());
    }

    /// The person may have switched it off.
    #[test]
    fn registers_at_login_only_if_the_stored_wish_is_understood() {
        let dir = TempDir::new();
        let store = Store::open(&dir.path().join("a.db")).unwrap();
        assert!(wants_autostart(&store).unwrap(), "never chosen");
        for (stored, wanted) in [(json!(true), true), (json!(false), false), (json!("off"), false), (json!(0), false), (json!(null), false)] {
            store.save_setting("autostart", &stored).unwrap();
            assert_eq!(wants_autostart(&store).unwrap(), wanted, "{stored}");
        }
    }
}
