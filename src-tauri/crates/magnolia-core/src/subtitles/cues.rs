//! reading and moving the cues of subtitle files. everything works on bytes, so files in an
//! unknown encoding stay as they are.

use regex::bytes::Regex;
use std::ops::Range;
use std::sync::OnceLock;

/// something shown at one time.
pub(super) struct Cue {
    /// all that has to go for it to be gone
    pub span: Range<usize>,
    /// where its start and end are written
    pub times: [Range<usize>; 2],
    /// milliseconds
    pub start: u64,
    pub end: u64,
    pub text: Vec<u8>,
}

/// none for formats that can't be read.
pub(super) fn read(content: &[u8], extension: &str) -> Option<Vec<Cue>> {
    match extension {
        "srt" | "vtt" => Some(timed_cues(content)),
        "ass" | "ssa" => Some(dialogue_cues(content)),
        _ => None,
    }
}

/// the file without some of its cues, which have to be in order.
pub(super) fn without<'a>(content: &[u8], cues: impl IntoIterator<Item = &'a Cue>) -> Vec<u8> {
    replace(content, cues.into_iter().map(|cue| (cue.span.clone(), Vec::new())))
}

/// the file with every cue at the time `moved` returns for its own, in milliseconds. those that
/// would be over before the video starts are left out.
pub(super) fn retimed(content: &[u8], extension: &str, moved: impl Fn(u64) -> i64) -> Option<Vec<u8>> {
    let mut changes = Vec::new();
    for cue in read(content, extension)? {
        let (start, end) = (moved(cue.start), moved(cue.end));
        if end <= 0 {
            changes.push((cue.span, Vec::new()));
            continue;
        }
        for (place, time) in cue.times.into_iter().zip([start, end]) {
            changes.push((place, write_time(time.max(0) as u64, extension).into_bytes()));
        }
    }
    Some(replace(content, changes))
}

fn replace(content: &[u8], changes: impl IntoIterator<Item = (Range<usize>, Vec<u8>)>) -> Vec<u8> {
    let mut changed = Vec::with_capacity(content.len());
    let mut kept_until = 0;
    for (place, text) in changes {
        changed.extend_from_slice(&content[kept_until..place.start]);
        changed.extend_from_slice(&text);
        kept_until = place.end;
    }
    changed.extend_from_slice(&content[kept_until..]);
    changed
}

/// the cues of srt and vtt files, each from its number to the next one.
fn timed_cues(content: &[u8]) -> Vec<Cue> {
    static TIMING: OnceLock<Regex> = OnceLock::new();
    let timing = TIMING.get_or_init(|| {
        let time = r"(?:\d+:)?\d+:\d+[.,]\d+";
        Regex::new(&format!(r"(?m-u)^[ \t]*({time})[ \t]*-->[ \t]*({time})?")).unwrap()
    });
    let headers: Vec<(usize, usize, [Range<usize>; 2])> = timing
        .captures_iter(content)
        .map(|found| {
            let line = found.get(0).unwrap();
            let time = |group| found.get(group).map_or(line.end()..line.end(), |time| time.range());
            (cue_start(content, line.start()), line.end(), [time(1), time(2)])
        })
        .collect();
    let ends: Vec<usize> = headers.iter().skip(1).map(|(start, ..)| *start).chain([content.len()]).collect();
    headers
        .into_iter()
        .zip(ends)
        .map(|((from, header_end, times), to)| {
            // the rest of the line can hold a position
            let text = content.get(header_end..to).unwrap_or_default();
            let text = text.iter().position(|byte| *byte == b'\n').map_or(&[][..], |end| &text[end..]);
            let [start, end] = [&times[0], &times[1]].map(|place| read_time(&content[place.clone()]));
            Cue { span: from..to, times, start, end, text: text.to_vec() }
        })
        .collect()
}

/// where the number above a timing line begins, or the line itself when it has none.
fn cue_start(content: &[u8], timing: usize) -> usize {
    let Some(above) = content[..timing].strip_suffix(b"\n") else { return timing };
    let line = above.iter().rposition(|byte| *byte == b'\n').map_or(0, |end| end + 1);
    // the first line can begin with a byte order mark, which has to stay
    let line = if above[line..].starts_with(b"\xef\xbb\xbf") { line + 3 } else { line };
    let number = above[line..].trim_ascii();
    if !number.is_empty() && number.iter().all(u8::is_ascii_digit) {
        line
    } else {
        timing
    }
}

/// the events of ass and ssa files, one on each line.
fn dialogue_cues(content: &[u8]) -> Vec<Cue> {
    let mut cues = Vec::new();
    let mut from = 0;
    for line in content.split_inclusive(|byte| *byte == b'\n') {
        let span = from..from + line.len();
        from = span.end;
        if !line.starts_with(b"Dialogue:") {
            continue;
        }
        let commas: Vec<usize> = (0..line.len()).filter(|at| line[*at] == b',').take(9).collect();
        let [first, second, third, .., last] = commas[..] else { continue };
        if commas.len() < 9 {
            continue;
        }
        let times = [first + 1..second, second + 1..third];
        let [start, end] = [&times[0], &times[1]].map(|place| read_time(&line[place.clone()]));
        let text = String::from_utf8_lossy(&line[last + 1..]);
        let text = text.replace("\\N", " ").replace("\\n", " ").replace("\\h", " ").into_bytes();
        let times = times.map(|place| span.start + place.start..span.start + place.end);
        cues.push(Cue { span, times, start, end, text });
    }
    cues
}

/// "01:02:03,456", "02:03.456" or "1:02:03.45" in milliseconds.
fn read_time(time: &[u8]) -> u64 {
    let time = time.trim_ascii();
    let point = time.iter().position(|byte| matches!(byte, b'.' | b',')).unwrap_or(time.len());
    let seconds = time[..point].split(|byte| *byte == b':').fold(0, |sum, part| sum * 60 + read_number(part));
    let digits = time.get(point + 1..).unwrap_or_default().iter().chain(b"000").take(3).copied();
    seconds * 1000 + read_number(&digits.collect::<Vec<_>>())
}

fn read_number(digits: &[u8]) -> u64 {
    // short enough to never overflow, whatever the file says
    let digits = &digits[..digits.len().min(9)];
    std::str::from_utf8(digits).ok().and_then(|digits| digits.parse().ok()).unwrap_or(0)
}

fn write_time(milliseconds: u64, extension: &str) -> String {
    let seconds = milliseconds / 1000;
    let (hours, minutes, seconds, rest) = (seconds / 3600, seconds / 60 % 60, seconds % 60, milliseconds % 1000);
    match extension {
        "srt" => format!("{hours:02}:{minutes:02}:{seconds:02},{rest:03}"),
        "vtt" => format!("{hours:02}:{minutes:02}:{seconds:02}.{rest:03}"),
        _ => format!("{hours}:{minutes:02}:{seconds:02}.{:02}", rest / 10),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(content: &str, extension: &str, by: i64) -> String {
        String::from_utf8(retimed(content.as_bytes(), extension, |time| time as i64 + by).unwrap()).unwrap()
    }

    #[test]
    fn times_are_read_in_every_format() {
        assert_eq!(read_time(b"01:02:03,456"), 3_723_456);
        assert_eq!(read_time(b" 02:03.456"), 123_456);
        assert_eq!(read_time(b"1:02:03.45"), 3_723_450);
        assert_eq!(read_time(b"00:00:01,5"), 1500);
        assert_eq!(read_time(b""), 0);
        assert_eq!(read_time(b"99999999999999999999:00:00,000"), 999_999_999 * 3_600_000);
    }

    #[test]
    fn cues_move_and_the_rest_stays() {
        let srt = "\u{feff}1\r\n00:00:01,000 --> 00:00:02,500\r\n<i>Hi,</i> 00:00:09,000\r\n\r\n2\r\n01:59:59,900 --> 02:00:01,000 X1:0\r\nBye.\r\n";
        let later = "\u{feff}1\r\n00:00:01,250 --> 00:00:02,750\r\n<i>Hi,</i> 00:00:09,000\r\n\r\n2\r\n02:00:00,150 --> 02:00:01,250 X1:0\r\nBye.\r\n";
        assert_eq!(moved(srt, "srt", 250), later);
        assert_eq!(moved("WEBVTT\n\n00:01.000 --> 00:02.000 line:0\nHi.\n", "vtt", 500), "WEBVTT\n\n00:00:01.500 --> 00:00:02.500 line:0\nHi.\n");
        let ass = "[Events]\nDialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,Hi, you.\n";
        assert_eq!(moved(ass, "ass", 1230), ass.replace("01.00", "02.23").replace("02.00", "03.23"));
        assert!(retimed(b"", "sub", |time| time as i64).is_none());
    }

    #[test]
    fn cues_before_the_start_are_cut() {
        let srt = "1\n00:00:01,000 --> 00:00:02,000\nA\n\n2\n00:00:03,000 --> 00:00:05,000\nB\n";
        assert_eq!(moved(srt, "srt", -4000), "2\n00:00:00,000 --> 00:00:01,000\nB\n");
    }
}
