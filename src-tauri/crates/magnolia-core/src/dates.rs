//! dates as trackers and databases write them.

use regex::Regex;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) const DAY: i64 = 86_400;

/// unix seconds.
pub(crate) fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64
}

/// days since 1970 of a date.
pub(crate) fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// unix seconds for the dates trackers print: rfc 2822 ("Sat, 17 Oct 2026
/// 15:42:41 -0000"), iso 8601 ("2026-10-17 15:42:41" or with a t), or a bare number.
pub(crate) fn parse_date(text: &str) -> Option<i64> {
    let text = text.trim();
    if let Ok(n) = text.parse::<i64>() {
        return Some(n);
    }
    static RFC: OnceLock<Regex> = OnceLock::new();
    static ISO: OnceLock<Regex> = OnceLock::new();
    let rfc = RFC.get_or_init(|| {
        Regex::new(r"(?i)(\d{1,2})\s+(jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)\w*\s+(\d{4})(?:\s+(\d{1,2}):(\d{2})(?::(\d{2}))?)?(?:\s*([+-])(\d{2}):?(\d{2}))?").unwrap()
    });
    let iso = ISO.get_or_init(|| {
        Regex::new(r"(\d{4})-(\d{2})-(\d{2})(?:[T\s](\d{2}):(\d{2})(?::(\d{2}))?)?(?:\s*(?:Z|([+-])(\d{2}):?(\d{2})))?").unwrap()
    });
    let num = |c: &regex::Captures, i: usize| c.get(i).and_then(|m| m.as_str().parse::<i64>().ok()).unwrap_or(0);
    let (y, mo, d, c) = if let Some(c) = rfc.captures(text) {
        const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
        let mo = MONTHS.iter().position(|m| c[2].eq_ignore_ascii_case(m))? as i64 + 1;
        (num(&c, 3), mo, num(&c, 1), c)
    } else {
        let c = iso.captures(text)?;
        (num(&c, 1), num(&c, 2), num(&c, 3), c)
    };
    let mut secs = days_from_civil(y, mo, d) * 86400 + num(&c, 4) * 3600 + num(&c, 5) * 60 + num(&c, 6);
    if let Some(sign) = c.get(7) {
        let offset = num(&c, 8) * 3600 + num(&c, 9) * 60;
        secs += if sign.as_str() == "-" { offset } else { -offset };
    }
    Some(secs)
}

/// unix seconds for a "yyyy-mm-dd" date.
pub(crate) fn parse_ymd(date: &str) -> Option<i64> {
    let mut parts = date.trim().splitn(3, '-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    Some(days_from_civil(y, m, d) * DAY)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_parse_in_tracker_formats() {
        assert_eq!(parse_date("Sat, 17 Oct 2026 15:42:41 -0000"), Some(1792251761));
        assert_eq!(parse_date("17 Oct 2026 17:42:41 +0200"), Some(1792251761));
        assert_eq!(parse_date("2026-10-17 15:42:41"), Some(1792251761));
        assert_eq!(parse_date("1774118449"), Some(1774118449));
        assert_eq!(parse_date("yesterday"), None);
    }
}
