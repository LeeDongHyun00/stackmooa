//! 받아 둔 판을 어떻게 할지, 언제 다시 확인할지 정한다.

use std::time::{Duration, SystemTime};

use semver::Version;

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const AFTER_SUCCESS: Duration = Duration::from_secs(24 * HOUR);
/// 로그인 직후에는 네트워크가 아직 없을 때가 많다. 짧게 시작해 늘려 간다.
const AFTER_FAILURE: [Duration; 5] = [
    Duration::from_secs(MINUTE),
    Duration::from_secs(5 * MINUTE),
    Duration::from_secs(30 * MINUTE),
    Duration::from_secs(2 * HOUR),
    Duration::from_secs(6 * HOUR),
];

#[derive(Debug, PartialEq, Eq)]
pub enum Next {
    /// 받아 둔 것이 서버의 것과 같다.
    Keep,
    /// 새 판이 없다. 받아 둔 것은 배포자가 거둬들인 것이다.
    Drop,
    /// 받는 동안에는 받아 둔 것을 그대로 쓸 수 있다.
    Download,
    /// 받아 둔 것보다 옛 판을 준다. 받아 둔 것을 거둬들인 것이라 먼저 버린다.
    DropAndDownload,
}

pub fn decide(kept: Option<&str>, offered: Option<&str>) -> Next {
    let Some(offered) = offered else { return Next::Drop };
    let Some(kept) = kept else { return Next::Download };
    if kept == offered {
        return Next::Keep;
    }
    match (Version::parse(kept), Version::parse(offered)) {
        (Ok(kept), Ok(offered)) if offered > kept => Next::Download,
        _ => Next::DropAndDownload,
    }
}

/// 잇달아 실패한 횟수로 다음 확인까지 기다릴 시간을 정한다. 0이면 성공한 것이다.
pub fn wait(failures: usize) -> Duration {
    match failures {
        0 => AFTER_SUCCESS,
        _ => AFTER_FAILURE[(failures - 1).min(AFTER_FAILURE.len() - 1)],
    }
}

/// 기다릴 시간이 지났는지. macOS는 잠자는 동안 awake의 시간이 흐르지 않아 벽시계도 본다. 벽시계가 뒤로 가면 awake만 본다.
pub fn is_due(wait: Duration, awake: Duration, since: SystemTime, now: SystemTime) -> bool {
    awake >= wait || now.duration_since(since).is_ok_and(|passed| passed >= wait)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_what_the_server_still_offers() {
        assert_eq!(decide(Some("0.0.2"), Some("0.0.2")), Next::Keep);
        assert_eq!(decide(Some("0.0.2"), None), Next::Drop);
        assert_eq!(decide(Some("0.0.9"), Some("0.0.10")), Next::Download);
        assert_eq!(decide(Some("0.0.3"), Some("0.0.2")), Next::DropAndDownload);
        assert_eq!(decide(None, Some("0.0.2")), Next::Download);
    }

    #[test]
    fn counts_the_time_spent_asleep_and_survives_a_clock_set_back() {
        let (day, minute) = (wait(0), Duration::from_secs(MINUTE));
        let since = SystemTime::UNIX_EPOCH + day * 1000;
        assert!(!is_due(day, minute, since, since + minute));
        assert!(is_due(day, minute, since, since + day), "잠자는 동안 하루가 지났다");
        assert!(is_due(wait(1), Duration::ZERO, since, since + minute));
        assert!(!is_due(day, minute, since, since - day * 9));
        assert!(is_due(day, day, since, since - day * 9), "시계가 뒤로 가도 멈추지 않는다");
    }

    #[test]
    fn looks_again_soon_after_a_failure_and_daily_after_a_success() {
        let waits: Vec<u64> = (1..=6).map(|failures| wait(failures).as_secs() / MINUTE).collect();
        assert_eq!(waits, [1, 5, 30, 120, 360, 360]);
        assert_eq!(wait(0).as_secs(), 24 * HOUR);
    }
}
