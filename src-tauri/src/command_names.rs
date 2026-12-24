// 창이 부를 수 있는 우리 명령. build.rs와 시험이 함께 읽는다. 여기 없는 명령은 권한이 만들어지지 않는다.
pub const COMMAND_NAMES: &[&str] = &[
    "app_start",
    "settings_set",
    "update_check",
    "update_install",
    "still_open_seen",
    "demo_list",
    "demo_start",
    "demo_control",
    "demo_stop",
    "home_subscribe",
    "target_detail",
    "finding_fold",
    "intent_answer",
    "ai_preview",
    "link_open",
];
