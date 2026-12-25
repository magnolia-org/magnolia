//! finding the ads that subtitle sites put between the lines of a file.

use regex::bytes::Regex;
use std::collections::HashSet;
use std::sync::OnceLock;

use super::cues;

/// how many lines at the start and the end of a file any web address is an ad in.
const EDGE_CUES: usize = 3;

struct Patterns {
    /// never said by anyone in a movie
    ad: Regex,
    address: Regex,
    /// makes an address an ad wherever it is. a movie can mention one too
    promotion: Regex,
    markup: Regex,
}

fn patterns() -> &'static Patterns {
    static PATTERNS: OnceLock<Patterns> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        let re = |pattern: &str| Regex::new(pattern).unwrap();
        Patterns {
            ad: re(concat!(
                r"(?i-u)open[^a-z0-9]{0,3}subtitles|osdb\.link|\byts[^a-z0-9]{1,3}(?:mx|am|lt|ag|bz|pe)\b|\byify\b",
                r"|\bsubscene\b|addic7ed|podnapisi|\bsubdl\.com|tvsubtitles|moviesubtitles",
                r"|support us and become (?:a )?vip|advertise your product or brand|please rate this subtitle",
                r"|help other users to choose the best subtitles",
            )),
            address: re(concat!(
                r"(?i-u)https?://\S|\bwww\.[a-z0-9-]+\.|\bt\.me/\w",
                r"|\b[a-z0-9-]{2,}\.(?:com|net|org|info|tv|cc|co|io|app|link|xyz|site|online|club|vip|bet|casino|mx)\b",
            )),
            promotion: re(concat!(
                r"(?i-u)\bsubtitles?\b|\bsubs\b|\bsync(?:ed|hronized)?\b|\bcaption(?:s|ed)\b|\btranslated by\b",
                r"|\b(?:free|watch|stream)\b.{0,40}\b(?:movies?|series|films?|episodes?)\b",
                r"|\btelegram\b|\bcasino\b|\bbetting\b|\bpromo code\b|\bcoupon\b|\badvertis|\bsponsored\b|\bjoin us\b",
            )),
            markup: re(r"(?-u)<[^>\n]*>|\{[^}\n]*\}"),
        }
    })
}

/// the file without its ads and how many there were. none when there were none.
pub(super) fn remove(content: &[u8], extension: &str) -> Option<(Vec<u8>, usize)> {
    let mut cues = cues::read(content, extension)?;
    let mut starts: Vec<u64> = cues.iter().map(|cue| cue.start).collect();
    starts.sort_unstable();
    starts.dedup();
    let edges: HashSet<u64> = starts.iter().take(EDGE_CUES).chain(starts.iter().rev().take(EDGE_CUES)).copied().collect();

    cues.retain(|cue| is_ad(&cue.text, edges.contains(&cue.start)));
    if cues.is_empty() {
        return None;
    }
    Some((cues::without(content, &cues), cues.len()))
}

fn is_ad(text: &[u8], at_edge: bool) -> bool {
    let p = patterns();
    let text = p.markup.replace_all(text, &b""[..]);
    // sentences go on in the next line
    let text: Vec<u8> = text.iter().map(|byte| if matches!(byte, b'\r' | b'\n') { b' ' } else { *byte }).collect();
    p.ad.is_match(&text) || (p.address.is_match(&text) && (at_edge || p.promotion.is_match(&text)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn srt(lines: &[&str]) -> String {
        let cue = |(i, text): (usize, &&str)| format!("{0}\r\n00:00:{0:02},000 --> 00:00:{0:02},900\r\n{text}\r\n\r\n", i + 1);
        lines.iter().enumerate().map(cue).collect()
    }

    fn removed(lines: &[&str]) -> usize {
        remove(srt(lines).as_bytes(), "srt").map_or(0, |(_, count)| count)
    }

    const TALK: &str = "I said no.";

    fn in_the_middle(line: &str) -> usize {
        removed(&[TALK, TALK, TALK, TALK, line, TALK, TALK, TALK, TALK])
    }

    #[test]
    fn known_ads_go_wherever_they_are() {
        for ad in [
            "Advertise your product or brand here\r\ncontact www.OpenSubtitles.org today",
            "Support us and become VIP member\r\nto remove all ads from www.OpenSubtitles.org",
            "<font color=\"#ffff00\">-== [ www.OpenSubtitles.com ] ==-</font>",
            "Please rate this subtitle at www.osdb.link/a1b2c\r\nHelp other users to choose the best subtitles",
            "Watch any video online with Open-SUBTITLES\r\nFree Browser extension: osdb.link/ext",
            "Downloaded from\r\nYTS.MX",
            "Official YIFY movies site:\r\nYTS.LT",
            "Synced and corrected by someone\r\nwww.addic7ed.com",
            "Watch free movies and series at\r\nwww.example.com",
            "Join us on Telegram: t.me/example",
        ] {
            assert_eq!(in_the_middle(ad), 1, "{ad}");
        }
    }

    #[test]
    fn what_people_say_stays() {
        for line in [
            "I put it on www.thefacebook.com last night.",
            "Just go to buymore.com.",
            "We should open the vault.",
            "He never watches movies.",
            "Join us, or die.",
            "[casino music playing]",
            "Subtitles by Jane Doe",
        ] {
            assert_eq!(in_the_middle(line), 0, "{line}");
        }
        assert_eq!(removed(&["Subtitles by Jane Doe", TALK]), 0);
    }

    #[test]
    fn addresses_at_the_edges_are_ads() {
        assert_eq!(removed(&["play. 200+ games: tryray.app", TALK, TALK, TALK, TALK, TALK, TALK, "www.example.net"]), 2);
    }

    #[test]
    fn the_rest_of_the_file_is_untouched() {
        let ad = "www.OpenSubtitles.org";
        let file = format!("\u{feff}{}", srt(&[ad, "Caf\u{e9}", ad]));
        let (cleaned, count) = remove(file.as_bytes(), "srt").unwrap();
        assert_eq!(count, 2);
        assert_eq!(String::from_utf8(cleaned).unwrap(), "\u{feff}2\r\n00:00:02,000 --> 00:00:02,900\r\nCaf\u{e9}\r\n\r\n");
        // latin-1, which isn't valid utf-8
        let (cleaned, _) = remove(b"1\n00:00:01,000 --> 00:00:02,000\nCaf\xe9\n\n2\n00:00:03,000 --> 00:00:04,000\nyify\n", "srt").unwrap();
        assert_eq!(cleaned, b"1\n00:00:01,000 --> 00:00:02,000\nCaf\xe9\n\n");
    }

    #[test]
    fn other_formats_work_too() {
        let vtt = "WEBVTT\n\n00:01.000 --> 00:02.000\nHi.\n\n00:03.000 --> 00:04.000 align:start\nosdb.link/vpn\n";
        assert_eq!(remove(vtt.as_bytes(), "vtt").unwrap().0, b"WEBVTT\n\n00:01.000 --> 00:02.000\nHi.\n\n");

        let ass = "[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n\
            Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,Hi, you.\n\
            Dialogue: 0,0:00:03.00,0:00:04.00,Default,,0,0,0,,{\\b1}Open{\\b0}Subtitles\\Nrecommends a vpn\n";
        let (cleaned, count) = remove(ass.as_bytes(), "ass").unwrap();
        assert_eq!(count, 1);
        assert!(ass.as_bytes().starts_with(&cleaned) && cleaned.ends_with(b"Hi, you.\n"));
        assert!(remove(b"\x00\x01www.example.com", "sub").is_none());
    }
}
