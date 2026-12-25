//! Every token, address and id here is made up. The IP addresses are the ones kept for documentation.

use super::{KnownProject, MAX_CHARS, MAX_INPUT, Purpose, clean, random, redact, settle};
use crate::contracts::ipc::{MaskCount, MaskKind};

const REF: &str = "abcdefghijklmnopqrst";
const OTHER_REF: &str = "qrstuvwxyzabcdefghij";
const KEY: &str = "0a1B2c3D4e5F6g7H8i9J0k1L";
const PROJECTS: [KnownProject<'_>; 2] = [KnownProject { provider_id: REF, alias: "r1" }, KnownProject { provider_id: "prj_0a1B2c3D4e5F", alias: "r2" }];

fn stored(text: &str) -> String {
    redact(text, Purpose::Store, &PROJECTS).text.to_string()
}

fn sent(text: &str) -> String {
    redact(text, Purpose::Send, &PROJECTS).text.to_string()
}

fn check(cases: &[(String, &str)]) {
    for (text, expected) in cases {
        assert_eq!(stored(text), *expected, "{text:?}");
        assert_eq!(sent(text), *expected, "sent: {text:?}");
    }
}

fn check_unchanged(texts: &[&str]) {
    for text in texts {
        for purpose in [Purpose::Store, Purpose::Send] {
            let masked = redact(text, purpose, &PROJECTS);
            assert_eq!((masked.text.as_str(), masked.masked), (*text, Vec::new()));
        }
    }
}

#[test]
fn removes_what_follows_the_question_mark() {
    check(&[
        ("GET https://example.com/login?next=/home&code=abc 200".into(), "GET https://example.com/login 200"),
        ("GET /rest/v1/orders?select=*&id=eq.7 500".into(), "GET /rest/v1/orders 500"),
        ("https://example.com/#access_token=abc&type=recovery".into(), "https://example.com/"),
        ("(https://example.com/a?b=c)".into(), "(https://example.com/a"),
        ("GET /search?이름=홍길동 200".into(), "GET /search 200"),
        ("callback?code=abc123def failed".into(), "callback failed"),
        ("got ?code=ab12cd34".into(), "got "),
        ("code=ab12cd34&state=xyz".into(), ""),
        // `encodeURIComponent` leaves an apostrophe as it is.
        ("https://example.com/s?q=O'Brien&code=ab12 ok".into(), "https://example.com/s ok"),
        ("'https://example.com/s?q=f('a')&code=ab12' ok".into(), "'https://example.com/s' ok"),
        ("fetch('https://example.com/s?q=a') ok".into(), "fetch('https://example.com/s') ok"),
        ("users?name=eq.'hong' 400".into(), "users 400"),
        (r#"{"url":"https://example.com/cb?state=x y&code=ab12","n":1}"#.into(), r#"{"url":"https://example.com/cb","n":1}"#),
        (r#"{\"url\":\"https:\/\/example.com\/cb?code=ab12\",\"n\":1}"#.into(), r#"{\"url\":\"https:\/\/example.com\/cb\",\"n\":1}"#),
    ]);
}

#[test]
fn masks_tokens_of_every_shape() {
    for prefix in ["sbp_", "sbp_oauth_", "sb_secret_", "sb_publishable_", "vcp_", "vci_", "vca_", "vcr_", "vck_"] {
        check(&[
            (format!("key {prefix}{KEY} used"), "key [토큰] used"),
            // Nothing in front makes a token harmless.
            (format!("x{prefix}{KEY}"), "x[토큰]"),
            (format!("키{prefix}{KEY}입니다"), "키[토큰]입니다"),
        ]);
    }
    check(&[
        ("jwt eyJhbGciOiJIUzI1NiJ9.eyJyb2xlIjoiYW5vbiJ9.c2lnbmF0dXJl end".into(), "jwt [토큰] end"),
        ("half eyJhbGciOiJIUzI1NiJ9.eyJyb2xl".into(), "half [토큰]"),
        (format!("Authorization: Bearer {KEY}"), "Authorization: Bearer [토큰]"),
        ("authorization: Basic dXNlcjpwYXNz".into(), "authorization: Basic [토큰]"),
        ("Basic dXNlcjpwYXNz failed".into(), "Basic [토큰] failed"),
        ("bearer abc123".into(), "bearer [토큰]"),
        (format!("got {KEY}."), "got [토큰]."),
        ("hash 9f86d081-884c7d65-9a2feaa0-c55ad015 end".into(), "hash [토큰] end"),
        ("jwt eyJhbGciOiJIUzI1NiJ9%2EeyJyb2xlIjoiYW5vbiJ9%2Ec2lnbmF0dXJl".into(), "jwt [토큰]"),
        ("sk-proj-0a1B2c3D4e5F6g7H8i9J xoxb-1111-2222-abcDEF ghp_0a1B2c3D4e5F6g7H8i9J AKIAIOSFODNN7EXAMPLE".into(), "[토큰] [토큰] [토큰] [토큰]"),
        ("-----BEGIN PRIVATE KEY-----\nabc\ndef\n-----END PRIVATE KEY----- end".into(), "[토큰] end"),
        ("blob Zm9vYmFy+MTIzNDU2Nzg5MA== end".into(), "blob [토큰] end"),
    ]);
}

#[test]
fn masks_named_secrets_whatever_they_look_like() {
    check(&[
        ("login password=hunter failed".into(), "login password=[토큰] failed"),
        (r#"{"user":"kim","password":"my dog","n":1}"#.into(), r#"{"user":"kim","password":"[토큰]","n":1}"#),
        (r#"{\"apiKey\":\"short\"}"#.into(), r#"{\"apiKey\":\"[토큰]\"}"#),
        ("{ password: 'hunter2' }".into(), "{ password: '[토큰]' }"),
        ("DB_PASSWORD: hunter2".into(), "DB_PASSWORD: [토큰]"),
        ("x-api-key: s3cretValue9".into(), "x-api-key: [토큰]"),
        ("[Error] { token: 'v1abc234' }".into(), "[Error] { token: '[토큰]' }"),
        ("Key (password)=(hunter2) exists".into(), "Key (password)=([토큰]) exists"),
        ("Key (email, password)=(kim, hun ter) exists".into(), "Key (email, password)=([토큰]) exists"),
        ("CREATE ROLE app WITH PASSWORD 'hunter'".into(), "CREATE ROLE app WITH PASSWORD '[토큰]'"),
        ("password%3Dhunter%26x".into(), "password%3D[토큰]"),
        ("password => 'hunter'".into(), "password => '[토큰]'"),
        ("password = hunter".into(), "password = [토큰]"),
        ("password_confirmation=hunter password2=hunter".into(), "password_confirmation=[토큰] password2=[토큰]"),
        ("password==hunter token=>abcdef".into(), "password==[토큰] token=>[토큰]"),
        ("password: P@ssw!rd#x secret: k9(x8y7z6".into(), "password: [토큰] secret: [토큰]"),
        (r#"password=ab"cd9 ok"#.into(), "password=[토큰] ok"),
        (r#"{"secret":{"a":1,"b":"hunter"},"n":1}"#.into(), r#"{"secret":[토큰],"n":1}"#),
        ("Key (password)=(ab)cd9) already exists.".into(), "Key (password)=([토큰]) already exists."),
        ("Key (lower(token))=(hunter) exists".into(), "Key (lower(token))=([토큰]) exists"),
        (r#"{"token":12345,"n":1}"#.into(), r#"{"token":[토큰],"n":1}"#),
    ]);
}

#[test]
fn masks_a_nested_secret_as_a_whole() {
    check(&[
        (r#"{"secret":{"nested":{"x":"first"},"value":"rest"},"n":1}"#.into(), r#"{"secret":[토큰],"n":1}"#),
        (r#"{"token":[["a"],["rest"]],"n":1}"#.into(), r#"{"token":[토큰],"n":1}"#),
        // Brackets and quotes inside a text don't count.
        (r#"{"secret":{"a":"}\"}","b":"rest\\"},"n":1}"#.into(), r#"{"secret":[토큰],"n":1}"#),
        (r#"{\"secret\":{\"a\":\"}\\\"}\",\"b\":\"rest\"},\"n\":1}"#.into(), r#"{\"secret\":[토큰],\"n\":1}"#),
        ("{ secret: { a: { b: '}' }, c: 'rest' }, n: 1 }".into(), "{ secret: [토큰], n: 1 }"),
        // Nobody knows where it ends.
        (r#"{"secret":{"a":{"b":1},"c":"rest"#.into(), r#"{"secret":[토큰]"#),
    ]);
}

/// The first quote, comma or bracket inside a value is not its end.
#[test]
fn masks_a_secret_to_its_end() {
    check(&[
        (r#"{"password":"pa\"ss-rest","n":1}"#.into(), r#"{"password":"[토큰]","n":1}"#),
        (r#"{\"password\":\"pa\\\"ss-rest\",\"n\":1}"#.into(), r#"{\"password\":\"[토큰]\",\"n\":1}"#),
        (r#"{"password":"cut off in the mid"#.into(), r#"{"password":"[토큰]"#),
        ("password=ab)cd;gh,ij ok".into(), "password=[토큰] ok"),
        ("password=[토큰]hunter ok".into(), "password=[토큰] ok"),
        (r#"{"password":"[토큰 my real one"}"#.into(), r#"{"password":"[토큰]"}"#),
    ]);
}

#[test]
fn masks_passwords_in_addresses() {
    for password in [
        "hunter",
        "hun#ter",
        "hun?ter",
        "hun/ter",
        "hun@ter",
        "hun:ter",
        "12345",
        "123#abc",
        "2024/xyz",
        "hun ter",
        "h un ter",
        "h u n t e r",
        "hun'ter",
        "hun\"ter",
    ] {
        check(&[(format!("postgres://app:{password}@db.example.com:5432/main"), "postgres://[토큰]@db.example.com:5432/main")]);
    }
    check(&[
        ("postgres://kim@example.com:hunter@db/main".into(), "postgres://[토큰]@db/main"),
        ("redis://:hunter@cache:6379".into(), "redis://[토큰]@cache:6379"),
        ("https://hunter@example.com/a.git".into(), "https://[토큰]@example.com/a.git"),
    ]);
}

/// Whoever knows the address can write into the channel. Which service it was stays readable.
#[test]
fn masks_webhook_addresses_behind_their_host() {
    check(&[
        (format!("post https://discord.com/api/webhooks/123456789012345678/{KEY}_-x failed"), "post https://discord.com/api/webhooks/[토큰] failed"),
        ("https://discordapp.com/api/v10/webhooks/1/abc".into(), "https://discordapp.com/api/v10/webhooks/[토큰]"),
        ("https://canary.discord.com/api/webhooks/1/abc?wait=true".into(), "https://canary.discord.com/api/webhooks/[토큰]"),
        ("to=https%3A%2F%2Fdiscord.com%2Fapi%2Fwebhooks%2F1%2Fabc".into(), "to=https%3A%2F%2Fdiscord.com%2Fapi%2Fwebhooks%2F[토큰]"),
        ("\"https://hooks.slack.com/services/T000/B000/abc\"".into(), "\"https://hooks.slack.com/[토큰]\""),
        (r"https:\/\/discord.com\/api\/webhooks\/1\/abc".into(), r"https:\/\/discord.com\/api\/webhooks\/[토큰]"),
        ("https://discord.com:443/api/webhooks/1/abc".into(), "https://discord.com:443/api/webhooks/[토큰]"),
        ("https%253A%252F%252Fdiscord.com%252Fapi%252Fwebhooks%252F1%252Fabc".into(), "https%253A%252F%252Fdiscord.com%252Fapi%252Fwebhooks%252F[토큰]"),
        ("https://hooks.slack.com:443/services/T000/B000/abc".into(), "https://hooks.slack.com:443/[토큰]"),
        ("POST /api/webhooks/123456789012345678/abcdefghij-klmnopq_rs 404".into(), "POST /api/webhooks/[id]/[토큰] 404"),
        ("hooks.slack.com/workflows/T000/A000/1/abc".into(), "hooks.slack.com/[토큰]"),
        (
            "https://api.vercel.com/v1/integrations/deploy/prj_9z8Y7x6W5v4U3t2S1r0Q9p8O/AbC123xyz9".into(),
            "https://api.vercel.com/v1/integrations/deploy/[토큰]",
        ),
        ("POST /v1/integrations/deploy/prj_9z8Y7x6W/AbC123xyz9 201".into(), "POST /v1/integrations/deploy/[토큰] 201"),
        ("https://api.telegram.org/bot12345:abc/sendMessage 401".into(), "https://api.telegram.org/bot[토큰] 401"),
    ]);
}

#[test]
fn masks_emails() {
    check(&[
        ("mail to kim.lee+shop@example.co.kr failed".into(), "mail to [이메일] failed"),
        ("kim@example.com으로 보냈어요".into(), "[이메일]으로 보냈어요"),
        ("user=kim%40example.com".into(), "user=[이메일]"),
        ("김철수@예시.한국".into(), "[이메일]"),
        ("홍길동kim@example.com으로 kim홍길동@example.com".into(), "[이메일]으로 [이메일]"),
        ("'kim@example.com'".into(), "'[이메일]'"),
        ("김@example.com으로".into(), "[이메일]으로"),
        ("김철수%40example.com".into(), "[이메일]"),
        ("kim%2540example.com".into(), "[이메일]"),
        (r"kim\u0040example.com".into(), "[이메일]"),
        ("o’brien@example.com".into(), "[이메일]"),
        ("kim@163.com".into(), "[이메일]"),
    ]);
}

#[test]
fn shortens_ips() {
    check(&[
        ("from 203.0.113.77 port 1".into(), "from 203.0.113.0/24 port 1"),
        ("from 203.0.113.77.".into(), "from 203.0.113.0/24."),
        ("203.0.113.77:443".into(), "203.0.113.0/24:443"),
        ("net 203.0.113.77/32".into(), "net 203.0.113.0/24"),
        ("from 2001:db8:1:2:3:4:5:6 ok".into(), "from 2001:db8:1::/48 ok"),
        ("[2001:db8:1:2::9]:443".into(), "[2001:db8:1::/48]:443"),
        ("ip:2001:db8:1:2::9".into(), "ip:2001:db8:1::/48"),
        ("::ffff:203.0.113.77".into(), "::ffff:203.0.113.0/24"),
        ("fe80::1c2:3ff:fe04:506%eth0".into(), "fe80::/48%eth0"),
        ("2001:db8:1:2::203.0.113.77 64:ff9b::203.0.113.77".into(), "2001:db8:1::/48 64:ff9b::203.0.113.0/24"),
        ("addr2001:db8:1:2:3:4:5:6".into(), "addr2001:db8:1::/48"),
        ("2001%3Adb8%3A1%3A2%3A%3A9 203%2E0%2E113%2E77".into(), "2001:db8:1::/48 203.0.113.0/24"),
        ("ip-203-0-113-77.ec2.internal".into(), "ip-203.0.113.0/24.ec2.internal"),
    ]);
}

#[test]
fn masks_ids_in_paths() {
    check(&[
        ("GET /orders/0f8fad5b-d9cb-469f-a165-70867728950e/items".into(), "GET /orders/[id]/items"),
        ("GET /users/1234567/orders 404".into(), "GET /users/[id]/orders 404"),
        ("GET /12345/67890".into(), "GET /[id]/[id]"),
    ]);
}

#[test]
fn a_known_project_gets_its_alias_only_when_sending() {
    let text = format!("https://{REF}.supabase.co/rest prj_0a1B2c3D4e5F");
    assert_eq!(stored(&text), "https://[프로젝트].supabase.co/rest [프로젝트]");
    assert_eq!(sent(&text), "https://r1.supabase.co/rest r2");
    assert_eq!(sent(&format!("project {REF} is down")), "project r1 is down");
}

#[test]
fn an_unknown_project_never_shows() {
    check(&[
        (format!("https://{OTHER_REF}.supabase.co/rest"), "https://[프로젝트].supabase.co/rest"),
        (format!("db.{OTHER_REF}.supabase.co"), "db.[프로젝트].supabase.co"),
        (format!("키{OTHER_REF}.supabase.co _{OTHER_REF}.supabase.co"), "키[프로젝트].supabase.co _[프로젝트].supabase.co"),
        (format!(r#"{{"ref":"{OTHER_REF}"}}"#), r#"{"ref":"[프로젝트]"}"#),
        (format!("project_id={OTHER_REF}, projectId: '{OTHER_REF}'"), "project_id=[프로젝트], projectId: '[프로젝트]'"),
        (format!("cookie sb-{OTHER_REF}-auth-token"), "cookie sb-[프로젝트]-auth-token"),
        (format!("project={OTHER_REF} user=postgres"), "project=[프로젝트] user=postgres"),
        (format!("Project {OTHER_REF} is paused"), "Project [프로젝트] is paused"),
        (format!("user postgres.{OTHER_REF}"), "user postgres.[프로젝트]"),
        (format!("/v1/projects/{OTHER_REF}/health"), "/v1/projects/[프로젝트]/health"),
        ("team_aBcDeFgHiJkLmNoPqRsTuVwX".into(), "[프로젝트]"),
        ("prj_9z8Y7x6W5v dpl_9z8Y7x6W5v team_9z8Y7x6W5v".into(), "[프로젝트] [프로젝트] [프로젝트]"),
    ]);
}

#[test]
fn a_known_id_inside_a_longer_word_is_not_that_project() {
    let projects = [
        KnownProject { provider_id: "shop", alias: "r1" },
        KnownProject { provider_id: "shop-api", alias: "r2" },
        KnownProject { provider_id: "", alias: "r3" },
    ];
    let masked = redact("shopping at shop-api and shop", Purpose::Send, &projects);
    assert_eq!(masked.text.as_str(), "shopping at r2 and r1");
}

#[test]
fn ordinary_sentences_stay() {
    check_unchanged(&[
        "",
        "로그인이 안 돼요. 어제(12월 24일) 10:30부터 그랬어요!",
        "주문 1,234건 중 5건이 실패했어요 — 0.4%예요.",
        "이거 왜 이래요? 진짜로요?",
        "The bearer of bad news said: Basic plans are fine.",
        "Token: expired. Is the password wrong? Yes/no?",
        "Authorization: denied for role anon",
        "permission denied for table user_profiles_2024_backup_archive_v2",
        "function public.get_monthly_active_users_by_country() does not exist",
        "select * from team_members join team_permissions using (id)",
        "duplicate key value violates unique constraint \"orders_customer_id_created_at_idx\"",
        "error at line 12:34:56, took 1500ms, 10000/20000 rows",
        "2026-12-24T10:30:00.123Z ERROR std::fmt::Error in crate::store",
        "version 1.2.3.4.5 of the internationalization package",
        "GET /rest/v1/orders 500 in 12ms",
        "see owner/repo#12 and src/app/page.tsx:42",
        "The basic JavaScript setup and Basic PostgreSQL work",
        "const token = await getToken(); if (token === undefined) return",
        "Unexpected token '<', \"<!DOCTYPE \" is not valid JSON",
        "error token: invalid_grant",
        "Chrome/120.0.0.0 at http://0.0.0.0:3000 and http://localhost:3000/@kim",
        "std::a1::b2 a::1 [::1]:3000 crate::feed::dead::add",
        "logo@2x.png, react@18.2.0-canary.abc",
        "my team_Settings and myteam_settings",
        "{\"token\":null}",
    ]);
}

#[test]
fn removes_what_cannot_be_seen_before_masking() {
    check(&[
        ("a\tb\r\nc".into(), "a b  c"),
        ("\x1b[31mERROR\x1b[0m done\0".into(), "ERROR done"),
        ("\u{202e}abc\u{2066}def\u{feff}".into(), "abcdef"),
        (format!("sb\u{200b}p_{KEY}"), "[토큰]"),
        (format!("sb\u{fe0f}p_{KEY} sb\u{3164}p_{KEY}"), "[토큰] [토큰]"),
        ("\x1b(Bdone".into(), "done"),
        ("kim\u{200d}@exam\u{ad}ple.com".into(), "[이메일]"),
    ]);
}

/// Cut first, and the first half of a token would no longer look like one.
#[test]
fn cuts_only_after_masking() {
    let text = format!("{} sbp_{KEY}", "가".repeat(MAX_CHARS - 6));
    let masked = stored(&text);
    assert_eq!(masked.chars().count(), MAX_CHARS - 1);
    assert!(masked.ends_with("가 [토큰]"));
    assert_eq!(stored(&"가 ".repeat(MAX_CHARS)).chars().count(), MAX_CHARS);
}

/// Half a mask would be masked and counted again.
#[test]
fn does_not_cut_a_mask_in_two() {
    let masked = redact(&format!("{} password=hunter", "가".repeat(MAX_CHARS - 12)), Purpose::Store, &[]);
    assert!(masked.text.as_str().ends_with("가 password="));
    assert_eq!(masked.masked, [MaskCount { kind: MaskKind::Token, count: 1 }]);
}

const ODD_PIECES: [&str; 47] = [
    ":",
    "1:",
    "a:",
    "/22222",
    "2001:db8::1:",
    "a@",
    "://a:",
    "password=\"",
    "?a=b&",
    "eyJ",
    "\\",
    "a/",
    "[",
    "%40",
    // Each of these was refused once, and what stands behind it was read again.
    "pwd=[토큰];uid=",
    "password=new.",
    "password=req.",
    "password:new.",
    "password: ",
    "token:to-",
    "token:'a=",
    "secret=f(",
    "pwd=a&pwd=",
    "bearer%20realm=",
    "'pgp_x(",
    "VALUES (",
    "password)(",
    "a:1:b:c:",
    "cookie:a=b;",
    "params: [",
    "failed query: ",
    "weak_password:[",
    "+1 ",
    "010-1234-",
    "phone:1 ",
    "phone ",
    "weak_password:['a",
    "cookie:a=b,",
    "cookie: a ",
    "cookie:{",
    "password: a ",
    "password[0]=1",
    "value:'a',",
    "key:'token',",
    "a:b@",
    "a%3A%2F%2Fa%3A",
    "-----BEGIN PRIVATE KEY-----",
];

/// Without a space nothing would be masked at all, only hidden.
fn odd_line(piece: &str) -> String {
    format!("start {}", piece.repeat(MAX_INPUT / piece.chars().count())).chars().take(MAX_INPUT).collect()
}

/// `cargo test --release --lib redact -- --ignored --nocapture`, with nothing else running
#[test]
#[ignore = "the time of one line counts only in a release build"]
fn no_line_takes_a_second() {
    let times = ODD_PIECES.map(|piece| {
        let line = odd_line(piece);
        let start = std::time::Instant::now();
        stored(&line);
        (start.elapsed(), piece)
    });
    println!("{:?}", times.iter().max());
    for (time, piece) in times {
        assert!(time.as_secs() < 1, "{piece}: {time:?}");
    }
}

/// A line can come from anywhere, so no line may keep the app busy.
#[test]
fn long_and_odd_lines_take_no_time() {
    const ENOUGH: std::time::Duration = std::time::Duration::from_secs(20);
    let start = std::time::Instant::now();
    std::thread::scope(|scope| {
        for (number, piece) in ODD_PIECES.into_iter().enumerate() {
            scope.spawn(move || {
                let line = odd_line(piece);
                assert!(clean::shorten(line.clone()).is_some(), "{piece}");
                let masked = stored(&line);
                assert!(masked.starts_with("start ") && masked.chars().count() <= MAX_CHARS, "{piece} {number}: {masked}");
                assert_eq!(stored(&masked), masked, "{piece}");
            });
        }
    });
    assert!(start.elapsed() < ENOUGH, "{:?}", start.elapsed());
}

/// Nobody reads that far. What is left out can't leak, but the last word may be half a token.
#[test]
fn leaves_out_the_end_of_an_endless_line_without_halving_a_word() {
    let long = "가 ".repeat(MAX_INPUT / 2 - 3);
    assert!(!clean::shorten(format!("{long}sbp_{KEY}")).unwrap().contains("sbp"));
    let long = "가 ".repeat(MAX_INPUT / 2 - 6);
    assert!(!clean::shorten(format!("{long}://a:b c d e f")).unwrap().contains("://"));
    assert_eq!(stored(&"a".repeat(MAX_INPUT + 1)), "[토큰]");
}

#[test]
fn counts_every_kind() {
    let text = format!("a@example.com b@example.com 203.0.113.7 sbp_{KEY} /a?b=c /users/1234567 https://{OTHER_REF}.supabase.co");
    let count = |kind, count| MaskCount { kind, count };
    let mut masked = redact(&text, Purpose::Send, &PROJECTS).masked;
    masked.sort_by_key(|count| format!("{:?}", count.kind));
    let expected = [
        count(MaskKind::Email, 2),
        count(MaskKind::Ip, 1),
        count(MaskKind::PathId, 1),
        count(MaskKind::ProjectId, 1),
        count(MaskKind::Token, 1),
        count(MaskKind::UrlQuery, 1),
    ];
    assert_eq!(masked, expected);
}

#[test]
fn counts_only_what_was_not_masked_yet() {
    let masked = redact(&format!(r#"{{"password":"[토큰]"}} sbp_{KEY}"#), Purpose::Store, &[]).masked;
    assert_eq!(masked, [MaskCount { kind: MaskKind::Token, count: 1 }]);
}

/// The same numbers on every run, so that a failure can be repeated.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 >> 33).unwrap() % sides
    }

    fn pick<'a>(&mut self, choices: &[&'a str]) -> &'a str {
        choices[self.roll(choices.len())]
    }

    fn letters(&mut self, alphabet: &str, length: usize) -> String {
        (0..length).map(|_| char::from(alphabet.as_bytes()[self.roll(alphabet.len())])).collect()
    }

    /// The text to put in, and the part that must not come out.
    fn secret(&mut self) -> (String, String) {
        const SMALL: &str = "abcdefghijklmnopqrstuvwxyz";
        const MIXED: &str = "ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz0123456789";
        // A name or a place says that these are secrets. How a key alone fares, `keys_alone_are_nearly_always_found` counts.
        let key = self.letters(MIXED, 26);
        let name = format!("{}q{}", self.letters(SMALL, 5), self.letters(SMALL, 5));
        let id = self.letters(SMALL, 20);
        let prefix =
            self.pick(&["sbp_", "sbp_oauth_", "sb_secret_", "vcp_", "vci_", "vca_", "vcr_", "vck_", "Bearer ", "password=", "DB_PASS=", "Cookie: session="]);
        match self.roll(34) {
            0 => (format!("eyJ{key}.{key}.{key}"), key),
            1 => (format!("{name}@example.com"), name),
            2 => (format!("https://discord.com/api/webhooks/1/{name}"), name),
            3 => (format!("https://hooks.slack.com/services/{name}"), name),
            4 => (format!("https://{id}.supabase.co"), id),
            5 => (format!("https://example.com/a?b={name}"), name),
            6 => (format!("postgres://app:{name}#{name}@db.example.com/main"), name),
            7 => (format!(r"https:\/\/hooks.slack.com\/services\/{name}"), name),
            8 => (format!("{{ password: '{name}' }}"), name),
            9 => (format!(r#""secret":"{name}\"{name}""#), name),
            10 => (format!("https://example.com/a?b='{name}'&c={name}"), name),
            11 => (format!("postgresql://postgres.{id}:{name}@aws-0-ap.pooler.supabase.com:6543/postgres"), name),
            12 => (format!("postgresql://postgres.{id}:{}/{name}$!@db.example.com:5432/main", self.roll(99_999)), name),
            13 => (format!("redis://:{name}@localhost:6379"), name),
            14 => (format!("https://api.vercel.com/v1/integrations/deploy/prj_{key}/{name}"), name),
            15 | 16 => {
                let ip = format!("203.0.113.{}", 100 + self.roll(156));
                let around = self.pick(&["", ":443", "/2024/report", "/2024-12-24.csv", "/1234567", "/32", "/12/orders", "."]);
                (format!("{}{ip}{around}", self.pick(&["", "http://", "peer=", "::ffff:"])), ip)
            }
            17 => {
                let part = |dice: &mut Self, length| dice.letters("0123456789abcdef", length);
                let uuid = format!("{}-{}-4{}-a{}-{}", part(self, 8), part(self, 4), part(self, 3), part(self, 3), part(self, 12));
                (format!("/orders/{uuid}{}", self.pick(&["", "/items", "?a=b", ":443"])), uuid)
            }
            18 => (format!("prj_{key}"), key),
            19 => (format!("{}{id}", self.pick(&[" project_ref=", " \"ref\":\"", " Project ", " --project-ref ", " postgres."])), id),
            20 => (format!("{}{id}", self.pick(&[" tenant_id=", " \"external_id\":\"", " SUPABASE_REF=", " tenant ", " db-"])), id),
            21 => (format!("set-cookie: a=1; Path=/; HttpOnly, session={name}; Secure"), name),
            22 => (format!(r#"Cookie: prefs={{"theme":"dark"}}; flag; session={name}"#), name),
            23 => (format!("PRIVATE_KEY=-----BEGIN PRIVATE KEY----- {key} {name} -----END PRIVATE KEY-----"), name),
            24 => (format!(" app:{name}<{name}@tcp(db:3306)/main"), name),
            25 => (format!(" postgres%3A%2F%2Fapp%3A{name}%40db"), name),
            26 => (format!(" JWT_SECRET: my-{name}-key"), name),
            27 => (format!(r#"{{"key":"DB_PASSWORD","type":"plain","value":"{name}"}}"#), name),
            _ => (format!("{prefix}{key}"), key),
        }
    }
}

/// Building without optimization makes the patterns slow, so the rounds are shared out.
fn roll_in_parallel(rounds: usize, seed: u64, play: impl Fn(&mut Dice, usize) + Sync) {
    const PLAYERS: usize = 4;
    std::thread::scope(|scope| {
        for player in 0..PLAYERS {
            let play = &play;
            scope.spawn(move || {
                let mut dice = Dice(seed + player as u64);
                (0..rounds / PLAYERS).for_each(|round| play(&mut dice, round));
            });
        }
    });
}

const WORDS: [&str; 18] = [
    "http://localhost:3000",
    "https://api.example.com:443/health",
    "redis://cache:6379",
    "http://203.0.113.0/24",
    "token:",
    "failed for",
    "주문이",
    "실패했어요",
    "error",
    "at",
    "orders",
    "GET",
    "/api/users",
    "200",
    "12:30",
    "team_members",
    "가",
    "https://example.com/a",
];
const BETWEEN: [&str; 10] = [" ", "\n", ", ", " (", "\"", "'", "\t", " = ", ") ", "<"];

#[test]
fn no_secret_survives_in_random_text() {
    roll_in_parallel(3_000, 0x5eed, |dice, round| {
        let mut text = String::new();
        let mut secrets = Vec::new();
        for _ in 0..1 + dice.roll(12) {
            if dice.roll(3) == 0 {
                let (shape, secret) = dice.secret();
                text += &shape;
                secrets.push(secret);
            } else {
                text += dice.pick(&WORDS);
            }
            text += dice.pick(&BETWEEN);
        }
        for purpose in [Purpose::Store, Purpose::Send] {
            let once = redact(&text, purpose, &PROJECTS).text;
            for secret in &secrets {
                assert!(!once.as_str().contains(secret.as_str()), "round {round}: {secret} in {once}\nfrom {text:?}");
            }
            assert_eq!(redact(once.as_str(), purpose, &PROJECTS).text, once, "round {round}: twice is not once, from {text:?}");
        }
    });
}

/// Nothing says that these are keys. The rule can't be exact: names such as `createOrderWithItemsV2` have to stay.
#[test]
fn keys_alone_are_nearly_always_found() {
    const KEYS: usize = 4_000;
    let mut dice = Dice(0xfeed);
    let mut passed = |alphabet: &str| (0..KEYS).filter(|_| random::is_name(&dice.letters(alphabet, 24))).count();
    let letters = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    let (mixed, only_letters) = (passed(&format!("{letters}0123456789")), passed(letters));
    assert!(mixed * 200 < KEYS, "{mixed} of {KEYS} with digits");
    assert!(only_letters * 25 < KEYS, "{only_letters} of {KEYS} without digits");
}

/// Pieces of every shape in any order, to find texts where one mask makes room for another.
#[test]
fn masking_twice_is_masking_once() {
    const PIECES: [&str; 51] = [
        "a",
        "7",
        "12345",
        "Zz9",
        "/",
        "?",
        "#",
        "=",
        ":",
        "::",
        ".",
        "@",
        "%40",
        "%2F",
        "-",
        "_",
        "+",
        " ",
        "\"",
        "'",
        "\\",
        "&",
        "[",
        "]",
        "://",
        "eyJabcdef",
        "sbp_abcdef",
        "bearer ",
        "password",
        "token=",
        "example.com",
        "203.0.113.9",
        "2001:db8::1",
        "prj_",
        "team_a1B2c3D4",
        "discord.com/api/webhooks/",
        ".supabase.co",
        REF,
        "[토큰]",
        "가",
        "password=",
        "phone:",
        "+82",
        "010-1234-5678",
        ")=(",
        "{",
        ",",
        "ip-203-0-113-9",
        "%3A",
        "&a=",
        "user:x@",
    ];
    roll_in_parallel(6_000, 0xd1ce, |dice, round| {
        let pieces: String = (0..1 + dice.roll(14)).map(|_| dice.pick(&PIECES)).collect();
        // Now and then the cut goes through the middle.
        let text = if round % 20 == 0 { "가 ".repeat(MAX_CHARS / 2 - 8) + &pieces } else { pieces };
        for purpose in [Purpose::Store, Purpose::Send] {
            let once = redact(&text, purpose, &PROJECTS).text;
            let twice = redact(once.as_str(), purpose, &PROJECTS);
            assert_eq!((twice.text.as_str(), twice.masked), (once.as_str(), Vec::new()), "round {round}, from {text:?}");
            assert!(once.as_str().chars().count() <= MAX_CHARS);
        }
    });
}

/// Round 1 of the judges and the check: ports, paths and mail addresses around a secret
#[test]
fn an_address_in_front_hides_no_password() {
    check(&[
        ("http://localhost:3000 failed: postgres://app:hunter@db:5432/main".into(), "http://localhost:3000 failed: postgres://[토큰]@db:5432/main"),
        (
            "proxy http://api.example.com:8080 to postgres://app:hunter@localhost:5432/main".into(),
            "proxy http://api.example.com:8080 to postgres://[토큰]@localhost:5432/main",
        ),
        ("https://api.example.com:443/health, redis://:hunter@cache:6379".into(), "https://api.example.com:443/health, redis://[토큰]@cache:6379"),
        ("connect to redis://cache:6379 failed for kim@example.com".into(), "connect to redis://cache:6379 failed for [이메일]"),
        ("https://api.example.com:443: timeout for kim@example.com".into(), "https://api.example.com:443: timeout for [이메일]"),
        ("https://example.com:443, contact kim@example.com".into(), "https://example.com:443, contact [이메일]"),
        (
            format!("postgresql://postgres.{OTHER_REF}:91827/Zebra$x9!@aws-0-ap.pooler.supabase.com:6543/postgres"),
            "postgresql://[토큰]@aws-0-ap.pooler.supabase.com:6543/postgres",
        ),
        ("mysql://kim.lee:123/abc@db.example.com/shop".into(), "mysql://[토큰]@db.example.com/shop"),
        // Cut off before the host
        ("connect postgres://app:Qw3rty9!".into(), "connect postgres://app:[토큰]"),
        ("token: password: hunter2".into(), "token: password: [토큰]"),
        // A quote is missing
        ("(token:'orders { password: 'hunter' }".into(), "(token:'[토큰]' }"),
    ]);
    check_unchanged(&["postgres://db:5432/main", "redis://cache:6379", "connect postgres://db.example.com:5432 failed"]);
}

#[test]
fn an_ip_shows_neither_before_a_path_nor_in_a_name() {
    check(&[
        ("GET http://203.0.113.77/2024/report 500".into(), "GET http://203.0.113.0/24/2024/report 500"),
        ("fetch http://203.0.113.77/2024-12-24.csv failed".into(), "fetch http://203.0.113.0/24/2024-12-24.csv failed"),
        ("GET 203.0.113.77/1234567 404".into(), "GET 203.0.113.0/24/[id] 404"),
        ("GET 203.0.113.77/12/orders 404".into(), "GET 203.0.113.0/24/12/orders 404"),
        ("PostgreSQL 203.0.113.77 refused".into(), "PostgreSQL 203.0.113.0/24 refused"),
        ("connect to postgres 203.0.113.77 failed".into(), "connect to postgres 203.0.113.0/24 failed"),
        ("at 203-0-113-77.isp.example.net".into(), "at 203.0.113.0/24.isp.example.net"),
    ]);
    check_unchanged(&["PostgreSQL 15.1.0.147 on x86_64", "Next.js version 14.2.3.1", "connect ECONNREFUSED 127.0.0.1:5432", "done 10000/20000 rows"]);
}

#[test]
fn names_and_error_words_stay() {
    check_unchanged(&[
        "handleStripeWebhookV2Event is not a function",
        "createOrderWithItemsV2 is not a function",
        "convertBase64ToArrayBuffer is not a function",
        "TypeError: (0 , _lib_supabaseServer__WEBPACK_IMPORTED_MODULE_2__.createClient) is not a function",
        "index idx_b2b_orders_customer_id_created_at is broken",
        "enable_2fa_for_all_users_by_country",
        "table orders_2024q4_archive_backup_table",
        "constraint api_keys_hashed_secret_workspace_id_key",
        "syntax error, unexpected token: { at line 3, relation orders",
        "Unexpected token: 'export'",
        "token=null token=undefined {\"token\":undefined}",
        "Authorization: token expired",
        "Authorization: Bearer undefined",
        "password: must be longer",
        "비밀번호: 8자 이상이어야 합니다",
        "{\"password\":[\"is too short\"]}",
        "{\"weak_password\":{\"reasons\":[\"length\"]}}",
        "select id from sessions where token = $1",
        "status=500&retry=1",
        "update user_credentials set password_hash=?, password_updated_at=? where id=?",
        "Read more at https://errors.authjs.dev#missingsecret",
        "https://myapp-7x9k2m1qp-myteam.vercel.app/api/users",
        "static/chunks/4bd1b696-9a2f3c4d5e6f7a8b.js",
        "https://next-auth.js.org/errors#jwt_session_error",
        "resetPassword: sendResetEmail failed",
        "verifyToken: JsonWebTokenError",
        "forgotPassword: TypeError: fetch failed",
        "refreshToken: AuthApiError: Invalid Refresh Token",
        "refreshToken: RefreshTokenError: nope",
        "verify_token: PGRST116",
        "function dpl_base64encode() does not exist",
        "table team_memberships2fa_settings",
        "password: '' and {\"password\":\"\",\"name\":\"kim\"}",
        "set password = crypt(new.password, gen_salt(10))",
        "hashPassword: bcryptjs not installed",
        "Error: Invalid token: TokenExpiredError",
        "Error: Request failed: apiKey: InvalidApiKeyError",
        "signingKey: getSigningKey is not a function",
        "errors: { password: [ 'Invalid input' ], email: [ 'Invalid email' ] }",
        "{ password: ['비밀번호는 8자 이상이어야 해요'] }",
        "{ credentials: 'include' } { sid: 'connect.sid' }",
        "{ params: { slug: 'my-first-post' } }",
        "/_next/static/chunks/app/invite/page-9a2f3c4d5e6f7a8b.js",
        "psql -h db -p 5432 -U postgres",
        "docker run -p \"8080:80\" app",
        "/_next/static/chunks/app/page-9a2f3c4d5e6f7a8b9c0d1e2f.js",
        "Bearer realm=\"api\", error=\"invalid_token\"",
    ]);
}

#[test]
fn masks_secrets_behind_less_usual_names() {
    check(&[
        ("password: hunter".into(), "password: [토큰]"),
        ("DB_PASSWORD: correcthorse".into(), "DB_PASSWORD: [토큰]"),
        ("password = hunter failed".into(), "password = [토큰] failed"),
        ("Bearer abcdefghijkl".into(), "Bearer [토큰]"),
        ("Bearer my-secret-token-value".into(), "Bearer [토큰]"),
        ("DB_PASS=hunter SMTP_PASS: 'hunter'".into(), "DB_PASS=[토큰] SMTP_PASS: '[토큰]'"),
        (r#"{"pass":"hunter2","otp":"482913"}"#.into(), r#"{"pass":"[토큰]","otp":"[토큰]"}"#),
        ("FormData { pw → 'bada#Kong55', pwConfirm → 'bada#Kong55' }".into(), "FormData { pw → '[토큰]', pwConfirm → '[토큰]' }"),
        ("비밀번호: Qw3rty9".into(), "비밀번호: [토큰]"),
        ("비밀번호: 사랑해1234".into(), "비밀번호: [토큰]"),
        ("비밀번호는 Qw3rty9".into(), "비밀번호는 [토큰]"),
        ("the password is Qw3rty9".into(), "the password is [토큰]"),
        ("Cookie: session=abc123def; theme=dark".into(), "Cookie: [토큰]"),
        ("Set-Cookie: sid=abc123def; Path=/; HttpOnly; SameSite=Lax -- called outside".into(), "Set-Cookie: [토큰] -- called outside"),
        (r#"{"cookie":"session=abc"}"#.into(), r#"{"cookie":"[토큰]"}"#),
        ("code=ab12cd34".into(), "code=[토큰]"),
        ("password%22%3A%22hunter%22".into(), "password%22%3A%22[토큰]%22"),
        ("Server=db;Password=my Qw3%7=rty9 dog;Database=x".into(), "Server=db;Password=[토큰];Database=x"),
        (r#"{"key":"DB_PASSWORD","value":"hunter"}"#.into(), r#"{"key":"DB_PASSWORD","value":"[토큰]"}"#),
        (r#"[["apikey","Qw3rty9"]]"#.into(), r#"[["apikey","[토큰]"]]"#),
        (
            "INSERT INTO users (email, password) VALUES ('kim', 'hun)ter'), ('lee', 'x') failed".into(),
            "INSERT INTO users (email, password) VALUES ([토큰]) failed",
        ),
        ("curl -u kim:hunter http://db".into(), "curl -u kim:[토큰] http://db"),
        ("curl -u kim:12345 --token 482913".into(), "curl -u kim:[토큰] --token [토큰]"),
        ("ALTER ROLE app PASSWORD 'my''Zebra word' LOGIN".into(), "ALTER ROLE app PASSWORD '[토큰]' LOGIN"),
        ("password: Summer(2024)!x".into(), "password: [토큰]"),
        ("password=Zebra(99)xx".into(), "password=[토큰]"),
        ("password=this.Zebra99x!".into(), "password=[토큰]"),
        ("pw: hunter pass: hunter DB_PW: hunter PASWORD: hunter".into(), "pw: [토큰] pass: [토큰] DB_PW: [토큰] PASWORD: [토큰]"),
        ("Cookie: HttpOnly; refresh=abc".into(), "Cookie: [토큰]"),
        ("Cookie: a=\"xx Zebra\"; b=2 end".into(), "Cookie: [토큰] end"),
        ("Authorization: MyScheme Zebra99xQQ".into(), "Authorization: MyScheme [토큰]"),
        ("Authorization: abc123def failed".into(), "Authorization: [토큰] failed"),
        ("PGPASSWORD=Moss&Pine31 pg_dump".into(), "PGPASSWORD=[토큰] pg_dump"),
        ("resetPassword: hunter2".into(), "resetPassword: [토큰]"),
        ("command: { name: 'auth', args: [ 'default', 'hunter' ] }".into(), "command: { name: 'auth', args: [토큰] }"),
        (r"_header: 'GET / HTTP/1.1\r\nCookie: a=1111aaaa; b=2222bbbb'".into(), r"_header: 'GET / HTTP/1.1\r\nCookie: [토큰]'"),
        ("set-cookie: [ 'token=s3; Path=/', 'session=zz11; Path=/' ]".into(), "set-cookie: [토큰]"),
        ("set-cookie: a=1; Path=/, session=zz11; Path=/; HttpOnly".into(), "set-cookie: [토큰]"),
        ("CREATE ROLE x PASSWORD E'hunter' LOGIN".into(), "CREATE ROLE x PASSWORD E'[토큰]' LOGIN"),
        ("CREATE USER x IDENTIFIED BY 'hunter'".into(), "CREATE USER x IDENTIFIED BY '[토큰]'"),
        ("Authorization: ApiKey 9a8b7c6d5e4f".into(), "Authorization: ApiKey [토큰]"),
        ("GET /api/reset-password/8f3kq9zLm2Pq4Rt6 404".into(), "GET /api/reset-password/[토큰] 404"),
        ("supabase link -p 'Harbor^Mist*62'".into(), "supabase link -p '[토큰]'"),
        (r"PGPASSWORD=quartz\&Moss31 pg_restore".into(), "PGPASSWORD=[토큰] pg_restore"),
        ("line 3: db.example.com:5432:postgres:app:Pine;Cone~4410".into(), "line 3: db.example.com:5432:postgres:app:[토큰]"),
        ("인증번호는 482913 입니다".into(), "인증번호는 [토큰] 입니다"),
        ("Your login code is 482913.".into(), "Your login code is [토큰]."),
        ("ALTER ROLE app PASWORD 'hunter' VALID".into(), "ALTER ROLE app PASWORD '[토큰]' VALID"),
        ("SELECT pgp_sym_encrypt('my note', 'hunter') FROM a".into(), "SELECT pgp_sym_encrypt('[토큰]', '[토큰]') FROM a"),
        ("hash $2b$10$abcdefghijklmnopqrstuv".into(), "hash [토큰]"),
    ]);
}

/// Without the names of the columns nobody knows which value is the password.
#[test]
fn masks_values_without_their_names() {
    check(&[
        (
            "Failed query: insert into \"users\" (\"name\") values ($1, $2) params: kim,hunter     at async run (a.js:1:2)".into(),
            "Failed query: insert into \"users\" (\"name\") values ($1, $2) params: [토큰]     at async run (a.js:1:2)",
        ),
        ("query failed, params: [ 'hunter', 7 ] code 23505".into(), "query failed, params: [토큰] code 23505"),
        ("DETAIL: parameters: $1 = 'hun''ter', $2 = NULL".into(), "DETAIL: parameters: $1 = '[토큰]', $2 = NULL"),
        ("DETAIL: Failing row contains (12, kim, hunter, null).".into(), "DETAIL: Failing row contains ([토큰])."),
    ]);
}

#[test]
fn masks_long_keys_with_slashes_or_without_digits() {
    check(&[
        ("key wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY end".into(), "key [토큰] end"),
        ("token aBcDeFgHiJkLmNoPqRsTuVwX used".into(), "token [토큰] used"),
        ("whsec_MfKQ9r8G/KYqrTwjUPD8ILPZ/Io2LaLaSw".into(), "[토큰]"),
    ]);
    check_unchanged(&["/var/task/node_modules/@supabase/auth-js/dist/main/GoTrueClient.js", "/src/app/api/v2/orders/GetUsersByCountry/route.ts"]);
}

#[test]
fn removes_an_odd_query_too() {
    check(&[
        ("GET /search?홍길동 200".into(), "GET /search 200"),
        (r#"GET /cb?{"code":"ab12"} 200"#.into(), "GET /cb 200"),
        ("redirect /login%3Fcode%3Dab12cd".into(), "redirect /login"),
    ]);
}

#[test]
fn an_endless_word_counts_as_hidden() {
    let masked = redact(&"a1/x".repeat(MAX_INPUT), Purpose::Store, &[]);
    assert_eq!((masked.text.as_str(), masked.masked), ("[토큰]", vec![MaskCount { kind: MaskKind::Token, count: 1 }]));
}

#[test]
fn a_line_that_never_settles_is_hidden() {
    let masked = settle("a".to_owned(), |text, _| format!("{text}a"));
    assert_eq!((masked.text.as_str(), masked.masked), ("[토큰]", vec![MaskCount { kind: MaskKind::Token, count: 1 }]));
}

#[test]
fn hides_a_private_key_whose_end_was_cut_off() {
    check(&[("-----BEGIN RSA PRIVATE KEY----- MIIabc/def/ghi".into(), "[토큰]")]);
}

#[test]
fn masks_phone_numbers() {
    let numbers = "+821012345678 +82-10-1234-5678 +82(0)10-1234-5678 +1-555-123-4567 +1(555)123-4567 +4917123456789 +12345678 +123456789012345 \
        %2B821012345678 82-10-1234-5678 010-1234-5678 010.1234.5678 010-12345678 01012345678 011-234-5678 02-123-4567 031-123-4567 (02)123-4567 \
        070-1234-5678 0171-2345678 555-123-4567 1-555-123-4567 555.123.4567";
    for number in numbers.split_whitespace() {
        for (before, after) in [("", ""), ("call ", " 200 45ms"), ("(", ")"), ("번호", "로"), ("\"", "\","), ("line\\n", ".")] {
            assert_eq!(stored(&format!("{before}{number}{after}")), format!("{before}[전화번호]{after}"), "{number}");
        }
    }
    check(&[
        ("+82 10 1234 5678 200".into(), "[전화번호] 200"),
        ("+82 10-1234-5678 2024-05-01".into(), "[전화번호] 2024-05-01"),
        ("+82 010 1234 5678 200".into(), "[전화번호] 200"),
        ("+44 20 7946 0958 failed".into(), "[전화번호] failed"),
        ("+1 (555) 123-4567 failed".into(), "[전화번호] failed"),
        ("kim+821012345678".into(), "kim[전화번호]"),
        ("010 1234 5678, 010 - 1234 - 5678".into(), "[전화번호], [전화번호]"),
        ("06 12 34 56 78 and (555) 123-4567".into(), "[전화번호] and [전화번호]"),
    ]);
    assert_eq!(redact("010-1234-5678", Purpose::Store, &[]).masked, [MaskCount { kind: MaskKind::Token, count: 1 }]);
}

#[test]
fn masks_whatever_is_called_a_phone_number() {
    for name in [
        "phone",
        "phoneNumber",
        "phone_number",
        "user_phone",
        "telephone",
        "tel",
        "user_tel",
        "userTel",
        "mobile",
        "mobile_no",
        "전화",
        "전화번호",
        "휴대폰",
        "휴대폰 번호",
    ] {
        for (before, value, after) in [
            ("\":\"", "5551234567", "\""),
            (": ", "12345678", " 200"),
            ("=", "1234567", ""),
            (": ", "123 4567", ""),
            (" = '", "1588-1234", "'"),
            (" ", "5551234567", ""),
        ] {
            assert_eq!(stored(&format!("{name}{before}{value}{after}")), format!("{name}{before}[전화번호]{after}"));
        }
    }
    check(&[
        ("Key (phone)=(5551234567) already exists.".into(), "Key (phone)=([전화번호]) already exists."),
        ("전화번호는 5551234567".into(), "전화번호는 [전화번호]"),
        ("phone: 5551234567 2024-05-01".into(), "phone: [전화번호] 2024-05-01"),
        ("phone: 5551234567abc".into(), "phone: [전화번호]abc"),
    ]);
}

#[test]
fn numbers_that_are_no_phone_numbers_stay() {
    check_unchanged(&[
        "2024-05-01T10:11:12.345+09:00 2024-05-01 10:11:12,345 +0900 GMT+9 2024-05-01",
        "at 1714557072345 and 1714557072 and 20240501101112 and 20240501-101112",
        "0.01012345678 1.01012345678 took 12.010 s",
        "GET /orders 200 123 4567",
        "(200) 123 4567",
        "order 12345678901 and 1234-5678-9012 and 1588-1234",
        "order a01012345678 and 101012345678 and 010123456789",
        "id 0123-4567-8901abcd",
        "v16.2.1234 1.2.0+20240501 1.2.0-beta+20240501 1e+12345678 Chrome/120.0.0.0",
        "0912 20240501 and +15 2024-05-01",
        "203.0.113.0/24 127.0.0.1:5432 2001:db8:1::/48",
        "+1234567890123456 rows",
        "phone_confirmed_at: 2024-05-01 phone: 2024-05-01 tel: 10:11:12",
        "mobile: 1250ms mobile: 0.1234 mobile: 120.0.6099.230 mobile: 375x812 isMobile=1 mobile 1250 users",
        "hotel: 12345678 telemetry: 12345678 phone: null",
    ]);
}

#[test]
fn hides_every_cookie_of_a_list() {
    check(&[
        ("set-cookie: a=1; Path=/; HttpOnly, session=zz11; Path=/ end".into(), "set-cookie: [토큰] end"),
        ("set-cookie: a=1; Path=/; Secure, session=zz11".into(), "set-cookie: [토큰]"),
        ("set-cookie: a=1; expires=Wed, 21 Oct 2026 07:28:00 GMT; Secure, b=2; Expires=Wed, 21 Oct 2026 07:28:00 GMT end".into(), "set-cookie: [토큰] end"),
        ("'set-cookie': [ 'a=1; HttpOnly', 'session=zz11' ]".into(), "'set-cookie': [토큰]"),
        (r#"Cookie: prefs={"theme":"dark"}; session=abc123def"#.into(), "Cookie: [토큰]"),
        ("Cookie: a=1; flag; session=abc123def".into(), "Cookie: [토큰]"),
        ("Cookie: theme=dark mode; session=abc123def".into(), "Cookie: [토큰]"),
        ("Cookie: theme=dark session=abc123def failed".into(), "Cookie: [토큰] failed"),
        ("curl -b 'theme=dark; session=abc' https://shop".into(), "curl -b '[토큰]' https://shop"),
        ("rawHeaders: [ 'Cookie', 'session=abc' ]".into(), "rawHeaders: [ 'Cookie', '[토큰]' ]"),
        (r#"{"cookies":{"session":"abc"}}"#.into(), r#"{"cookies":[토큰]}"#),
        (r#"{\"cookies\":{\"session\":\"abc\"},\"n\":1}"#.into(), r#"{\"cookies\":[토큰],\"n\":1}"#),
        ("{ name: 'cookie', value: 'session=abc' }".into(), "{ name: 'cookie', value: '[토큰]' }"),
        (r#"{"headers":{"cookie":"a=1; session=abc","host":"shop"}}"#.into(), r#"{"headers":{"cookie":"[토큰]","host":"shop"}}"#),
        (format!("Cookie: a=1, --project-ref {OTHER_REF} end"), "Cookie: [토큰], --project-ref [프로젝트] end"),
        ("Cookie: a=1; session=abc Host: shop; q=1".into(), "Cookie: [토큰] Host: shop; q=1"),
    ]);
    check_unchanged(&["Cookie: missing", "cookies: 3 of 4 set", "no cookie; try again", "headers: [ 'cookie', 'host' ]"]);
}

#[test]
fn hides_a_private_key_behind_a_name() {
    const LINES: &str = "MIIEabc+/9 Zz01xx== kQ9=";
    for kind in ["", "RSA ", "OPENSSH "] {
        for (before, after) in [("PRIVATE_KEY=", ""), ("PRIVATE_KEY=\"", "\""), ("private_key: ", ""), ("secret=", "")] {
            let whole = format!("{before}-----BEGIN {kind}PRIVATE KEY----- {LINES} -----END {kind}PRIVATE KEY-----{after} end");
            check(&[(whole, &format!("{before}[토큰]{after} end"))]);
            check(&[(format!("{before}-----BEGIN {kind}PRIVATE KEY----- {LINES}"), &format!("{before}[토큰]"))]);
        }
    }
    check(&[(format!("-----BEGIN PGP PRIVATE KEY BLOCK----- {LINES} -----END PGP PRIVATE KEY BLOCK----- end"), "[토큰] end")]);
}

#[test]
fn hides_a_password_with_odd_signs_in_an_address() {
    for password in ["Qw3<rty9!", "Qw3>rty9", "Qw3\"!rty9", "Qw3'!rty9", "Qw3`#rty9"] {
        check(&[(format!("postgres://app:{password}@db/main"), "postgres://[토큰]@db/main"), (format!("postgres://app:{password}"), "postgres://app:[토큰]")]);
    }
    check(&[
        ("postgres%3A%2F%2Fapp%3Ahunter%40db.example.com%2Fmain".into(), "postgres%3A%2F%2F[토큰]%40db.example.com%2Fmain"),
        ("postgres%253A%252F%252Fapp%253Ahunter%2540db%252Fmain".into(), "postgres%253A%252F%252F[토큰]%2540db%252Fmain"),
        ("app:hunter@tcp(db:3306)/main".into(), "[토큰]@tcp(db:3306)/main"),
        ("app:hunter@(db:3306)/main or app:hunter@/main".into(), "[토큰]@(db:3306)/main or [토큰]@/main"),
        ("dsn 'app:hun@ter@unix(/tmp/mysql.sock)/main'".into(), "dsn '[토큰]@unix(/tmp/mysql.sock)/main'"),
        (r#"["postgres://app:hunter@db/main","ok"]"#.into(), r#"["postgres://[토큰]@db/main","ok"]"#),
    ]);
    check_unchanged(&["https%3A%2F%2Fexample.com%3A3000%2Fhome", "<a>http://localhost:3000</a>"]);
}

#[test]
fn hides_one_time_codes_under_their_usual_names() {
    check(&[
        ("OTP is 482913".into(), "OTP is [토큰]"),
        ("OTP 482913".into(), "OTP [토큰]"),
        ("2FA code: 482913".into(), "2FA code: [토큰]"),
        ("Use 482913 as your one-time password".into(), "Use [토큰] as your one-time password"),
        ("OTP code: 482913 sent".into(), "OTP code: [토큰] sent"),
        (r#"{"verification_code":"482913"}"#.into(), r#"{"verification_code":"[토큰]"}"#),
        (r#"{"verificationCode":482913}"#.into(), r#"{"verificationCode":[토큰]}"#),
        (r#"{"otp_code":"482913"}"#.into(), r#"{"otp_code":"[토큰]"}"#),
        ("482913 is your verification code".into(), "[토큰] is your verification code"),
        ("482913 is your Shop login code.".into(), "[토큰] is your Shop login code."),
    ]);
    check_unchanged(&["OTP expired", "verification_code: expired", "482913 is your order", "OTP is wrong"]);
}

#[test]
fn hides_an_unknown_project_behind_other_names() {
    for before in [
        "tenant_id=",
        "tenantId: '",
        "\"external_id\":\"",
        "\"identifier\": \"",
        "\"id\":\"",
        "SUPABASE_REF=",
        "SUPABASE_PROJECT_REF=",
        "supabase_project_id: ",
        "tenant ",
        "tenant '",
        "ref ",
        "project_ref => ",
        "project ref ",
        "project '",
        "db-",
    ] {
        check(&[(format!("{before}{OTHER_REF} not found"), &format!("{before}[프로젝트] not found"))]);
    }
    check_unchanged(&["Tenant or user not found", "the tenant internationalizations", "identifier: orders"]);
}

#[test]
fn hides_a_secret_made_of_words() {
    check(&[
        ("JWT_SECRET: my-super-secret-key".into(), "JWT_SECRET: [토큰]"),
        ("JWT_SECRET: my_super_secret_key".into(), "JWT_SECRET: [토큰]"),
        ("x-api-key: my-internal-key".into(), "x-api-key: [토큰]"),
        ("JWT_SECRET: my-secret-key<failed".into(), "JWT_SECRET: [토큰]"),
        ("x-api-key: internal".into(), "x-api-key: [토큰]"),
        ("API_KEY: internal".into(), "API_KEY: [토큰]"),
        ("api_key: my_internal_key".into(), "api_key: [토큰]"),
        ("password = correct horse battery".into(), "password = [토큰]"),
        ("Authorization: my-cron-secret".into(), "Authorization: [토큰]"),
        ("password: correct horse battery".into(), "password: [토큰]"),
        ("password: correct horse battery, user: kim".into(), "password: [토큰], user: kim"),
        ("password: correct horse user=kim".into(), "password: [토큰] user=kim"),
        ("비번: hunter".into(), "비번: [토큰]"),
        ("Bearer: abcdefghijkl".into(), "Bearer: [토큰]"),
        ("Bearer: abc123".into(), "Bearer: [토큰]"),
        ("Bearer <abc123def>".into(), "Bearer <[토큰]>"),
        ("Authorization: Bearer <hunter>".into(), "Authorization: Bearer <[토큰]>"),
    ]);
    check_unchanged(&[
        "JWT_SECRET: missing",
        "SUPABASE_SERVICE_ROLE_KEY: present",
        "MAX_TOKENS: 4096",
        "secret: read-only access",
        "ACCESS_TOKEN: loaded from env",
        "INVALID_TOKEN: jwt",
        "token: refresh_token_not_found",
        "x-api-key: not-found-here",
        "Authorization: missing-or-invalid-header",
        "Bearer <token>",
        "Bearer: missing",
    ]);
}

#[test]
fn hides_secrets_whose_name_stands_in_brackets_or_for_many() {
    check(&[
        (r#"{"tokens":["abc"]}"#.into(), r#"{"tokens":[토큰]}"#),
        (r#"{"passwords":["abc","def"]}"#.into(), r#"{"passwords":[토큰]}"#),
        ("secrets=hunter".into(), "secrets=[토큰]"),
        ("user[password]=hunter".into(), "user[password]=[토큰]"),
        ("user%5Bpassword%5D=hunter".into(), "user%5Bpassword%5D=[토큰]"),
        ("user['password'] = 'hunter'".into(), "user['password'] = '[토큰]'"),
        (r#"{"key":"DB_PASSWORD","type":"plain","value":"hunter"}"#.into(), r#"{"key":"DB_PASSWORD","type":"plain","value":"[토큰]"}"#),
        (r#"{"type":"plain","value":"hunter","key":"DB_PASSWORD"}"#.into(), r#"{"type":"plain","value":"[토큰]","key":"DB_PASSWORD"}"#),
    ]);
    // What a language model used up is no secret.
    check_unchanged(&[
        r#"{"usage":{"total_tokens":1500,"max_tokens": 4096}}"#,
        r#"{"tokens":{"input":1500,"output":20}}"#,
        "max_tokens=4096 tokens: 1500",
        r#"{"key":"REGION","type":"plain","value":"icn1"}"#,
        r#"{"passwords":["must match"]}"#,
    ]);
}

/// Whoever shows the line has to say that it is not the whole one.
#[test]
fn says_when_something_was_left_out() {
    assert!(!redact("start", Purpose::Store, &[]).is_cut);
    let endless = "a".repeat(MAX_INPUT + 10);
    for text in [format!("start {endless}"), format!(" {endless}"), endless.clone(), "가 ".repeat(MAX_CHARS)] {
        assert!(redact(&text, Purpose::Store, &[]).is_cut);
    }
}
