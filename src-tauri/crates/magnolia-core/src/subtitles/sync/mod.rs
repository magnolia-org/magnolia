//! moves subtitles to where people speak, for those made for another release of the video.

mod matching;
mod speech;

use super::cues;
pub use matching::{Line, Timing};
pub use speech::{Speech, SAMPLE_RATE};

/// the lines of a subtitle file that somebody says.
pub fn spoken_lines(content: &[u8], extension: &str) -> Vec<Line> {
    let cues = cues::read(content, extension).unwrap_or_default();
    let seconds = |time: u64| time as f64 / 1000.0;
    let mut lines: Vec<Line> = cues
        .iter()
        .filter(|cue| cue.end > cue.start && is_spoken(&cue.text))
        .map(|cue| Line { start: seconds(cue.start), end: seconds(cue.end) })
        .collect();
    lines.sort_by(|a, b| a.start.total_cmp(&b.start));
    lines.dedup();
    lines
}

/// the file with its cues where `timing` puts them.
pub fn apply(content: &[u8], extension: &str, timing: &Timing) -> Option<Vec<u8>> {
    cues::retimed(content, extension, |time| (timing.at(time as f64 / 1000.0) * 1000.0).round() as i64)
}

/// false for sounds in brackets, songs and empty lines.
fn is_spoken(text: &[u8]) -> bool {
    let mut depth = 0;
    let mut has_words = false;
    for byte in text {
        match byte {
            b'<' | b'{' | b'[' | b'(' => depth += 1,
            b'>' | b'}' | b']' | b')' => depth -= 1,
            _ => has_words |= depth <= 0 && (byte.is_ascii_alphanumeric() || !byte.is_ascii()),
        }
    }
    let is_song = text.contains(&b'#') || text.windows(3).any(|note| note == "♪".as_bytes() || note == "♫".as_bytes());
    has_words && !is_song
}

#[cfg(test)]
mod tests {
    use super::*;

    /// lines at irregular times, as in a real conversation.
    fn conversation() -> Vec<Line> {
        let mut seed = 7u32;
        let mut random = |most: f64| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            f64::from(seed >> 16 & 0x7fff) / 32_768.0 * most
        };
        let mut time = 40.0;
        std::iter::repeat_with(|| {
            let start = time + 0.3 + random(6.0);
            time = start + 0.8 + random(3.0);
            Line { start, end: time }
        })
        .take(300)
        .collect()
    }

    /// what is heard when the lines are said, between two times.
    fn heard(lines: &[Line], from: f64, to: f64) -> Speech {
        let is_said = |time: f64| lines.iter().any(|line| (line.start..line.end).contains(&time));
        let steps = ((to - from) / speech::STEP) as usize;
        let probabilities: Vec<f32> =
            (0..steps).map(|step| if is_said(from + step as f64 * speech::STEP) { 0.9 } else { 0.1 }).collect();
        let mut speech = Speech::default();
        speech.add(from, &probabilities);
        speech
    }

    fn moved(lines: &[Line], to: impl Fn(f64) -> f64) -> Vec<Line> {
        lines.iter().map(|line| Line { start: to(line.start), end: to(line.end) }).collect()
    }

    /// the share of lines that end up where they are said.
    fn in_time(timing: &Timing, lines: &[Line], subtitles: &[Line]) -> f64 {
        let pairs = lines.iter().zip(subtitles);
        let count = pairs.filter(|(line, subtitle)| (timing.at(subtitle.start) - line.start).abs() < 0.2).count();
        count as f64 / lines.len() as f64
    }

    #[test]
    fn offsets_speeds_and_breaks_are_found() {
        let lines = conversation();
        let speech = heard(&lines, 0.0, lines.last().unwrap().end + 30.0);
        let cases: [(&str, fn(f64) -> f64); 5] = [
            ("in time", |time| time),
            ("late", |time| time + 47.3),
            ("pal", |time| time * 23.976 / 25.0 - 2.0),
            ("an ad break", |time| if time > 700.0 { time + 65.0 } else { time }),
            ("something was cut", |time| if time > 500.0 { time - 8.0 } else { time }),
        ];
        for (name, change) in cases {
            let subtitles = moved(&lines, change);
            let timing = Timing::find(&subtitles, &speech).expect(name);
            assert!(in_time(&timing, &lines, &subtitles) > 0.97, "{name}: {timing:?}");
        }
    }

    #[test]
    fn a_part_of_the_sound_is_enough() {
        let lines = conversation();
        let subtitles = moved(&lines, |time| time - 12.0);
        let timing = Timing::find(&subtitles, &heard(&lines, 320.0, 680.0)).unwrap();
        assert!(in_time(&timing, &lines, &subtitles) > 0.97, "{timing:?}");
        assert!((timing.typical_shift(&subtitles) - 12.0).abs() < 0.2, "{timing:?}");
        assert_eq!(Timing::find(&subtitles, &heard(&lines, 320.0, 440.0)), None);
        assert_eq!(Timing::find(&[], &heard(&lines, 320.0, 680.0)), None);
    }

    #[test]
    fn small_offsets_need_less_sound() {
        let lines = conversation();
        let speech = heard(&lines, 320.0, 440.0);
        for offset in [-4.0, 0.0, 22.0] {
            let subtitles = moved(&lines, |time| time + offset);
            let timing = Timing::find_nearby(&subtitles, &speech).unwrap();
            assert!(in_time(&timing, &lines, &subtitles) > 0.97, "{timing:?}");
        }
        assert_eq!(Timing::find_nearby(&moved(&lines, |time| time + 70.0), &speech), None);
        assert_eq!(Timing::find_nearby(&lines, &heard(&lines, 320.0, 360.0)), None);
        assert_eq!(Timing::find_nearby(&[], &speech), None);
    }

    #[test]
    fn lines_after_the_heard_part_stay_behind_it() {
        // a slow start and then a lot of talking, where lines that nobody heard yet could fit too
        let slow = conversation().into_iter().step_by(4).take(60);
        let lines: Vec<Line> = slow.chain((0..600).map(|index| {
            let start = 1500.0 + f64::from(index) * 3.0 + f64::from(index * 7 % 5) * 0.1;
            Line { start, end: start + 2.2 }
        })).collect();
        for end in [1700.0, 1900.0, 2100.0] {
            let timing = Timing::find(&lines, &heard(&lines, 0.0, end)).unwrap();
            assert!(in_time(&timing, &lines, &lines) > 0.97, "{end}: {timing:?}");
        }
    }

    #[test]
    fn subtitles_of_something_else_stay() {
        let lines = conversation();
        let end = lines.last().unwrap().end;
        let mut other: Vec<Line> = lines.iter().map(|line| Line { start: end - line.end, end: end - line.start }).collect();
        other.reverse();
        assert_eq!(Timing::find(&other, &heard(&lines, 0.0, end)), None);
    }

    #[test]
    fn only_what_is_said_counts() {
        let said = |text: &str| is_spoken(text.as_bytes());
        assert!(said("<i>Hello?</i>") && said("[sighs] No.") && said("Привет"));
        assert!(!said("[door slams]") && !said("♪ La la ♪") && !said("(MUSIC)\r\n") && !said("<i></i>\r\n") && !said("- ..."));
    }

    #[test]
    fn silence_is_no_speech() {
        let mut speech = Speech::default();
        speech.listen(32.0, &vec![0.0; SAMPLE_RATE * 10]).unwrap();
        assert!((speech.heard() - 10.0).abs() < 0.1);
        assert!(speech.steps().iter().flatten().all(|step| *step < 0.2));
    }
}
