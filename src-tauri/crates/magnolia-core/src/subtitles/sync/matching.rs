//! finding where subtitles belong by comparing them with where people speak.

use std::collections::VecDeque;

use super::speech::{Speech, STEP};

/// something that is said, in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    pub start: f64,
    pub end: f64,
}

/// where subtitles have to go.
#[derive(Debug, Clone, PartialEq)]
pub struct Timing {
    /// what every time is multiplied with, for videos that run at another frame rate
    speed: f64,
    /// from when on, in the subtitles' own time, and by how many seconds they move after that
    shifts: Vec<(f64, f64)>,
}

/// films are 24 frames a second, 23.976 on discs and 25 on european tv.
const SPEEDS: [f64; 7] = [1.0, 25.0 / 23.976, 23.976 / 25.0, 25.0 / 24.0, 24.0 / 25.0, 24.0 / 23.976, 23.976 / 24.0];
/// how far off subtitles can be, in seconds. cuts add up over a whole film.
const MAX_OFFSET: f64 = 240.0;
/// how far apart the offsets that are tried first are, in steps of `STEP`.
const COARSE: usize = 2;
const OFFSETS: usize = (2.0 * MAX_OFFSET / STEP) as usize / COARSE + 1;
const FINE_STEP: f64 = 0.01;
/// how much better another speed has to explain the speech, since a wrong one does harm later.
const SPEED_ADVANTAGE: f64 = 1.03;
/// seconds of speech that a jump has to explain better, and more for every second it is long.
const JUMP_COST: f64 = 4.0;
const JUMP_COST_PER_SECOND: f64 = 0.4;
/// added for every second that lines land on earlier ones, where they gain from speech that is taken.
const OVERLAP_COST_PER_SECOND: f64 = 0.6;
/// how much better the lines have to fit than ones that only fit by chance.
const MIN_ADVANTAGE: f64 = 1.4;
/// with fewer seconds of sound, too much fits by chance.
const MIN_HEARD: f64 = 340.0;
/// enough to find subtitles that are only a little off, when they fit much better there than elsewhere.
const MIN_HEARD_NEARBY: f64 = 60.0;
/// how far off those can be, in seconds, and how far ahead of any other offset they have to be, in
/// standard deviations.
const NEARBY: [(f64, f64); 2] = [(10.0, 0.5), (30.0, 1.0)];
/// offsets this close are the same place, in seconds.
const SAME_PLACE: f64 = 1.5;
/// how far lines are moved to where they can only fit by chance, in seconds.
const ELSEWHERE: f64 = 600.0;

impl Timing {
    /// where a time of the subtitles belongs in the video.
    pub fn at(&self, time: f64) -> f64 {
        let shift = self.shifts.iter().rev().find(|(from, _)| *from <= time).or(self.shifts.first());
        time * self.speed + shift.map_or(0.0, |(_, offset)| *offset)
    }

    /// the furthest that two timings put a line apart.
    pub fn distance(&self, other: &Self, lines: &[Line]) -> f64 {
        lines.iter().map(|line| (self.at(line.start) - other.at(line.start)).abs()).fold(0.0, f64::max)
    }

    /// the seconds that most lines are moved by, or close to it.
    pub fn typical_shift(&self, lines: &[Line]) -> f64 {
        let mut shifts: Vec<f64> = lines.iter().map(|line| self.at(line.start) - line.start).collect();
        shifts.sort_by(f64::total_cmp);
        shifts.get(shifts.len() / 2).copied().unwrap_or(0.0)
    }

    /// leaves everything where it is.
    pub fn unchanged() -> Self {
        Self::shifted(0.0)
    }

    /// moves everything by as many seconds.
    pub fn shifted(offset: f64) -> Self {
        Self { speed: 1.0, shifts: vec![(0.0, offset)] }
    }

    /// a first answer from much less sound than `find` needs. moves everything by the same time, and
    /// only finds subtitles that aren't far off.
    pub fn find_nearby(lines: &[Line], speech: &Speech) -> Option<Self> {
        if speech.heard() < MIN_HEARD_NEARBY {
            return None;
        }
        let evidence = Evidence::new(speech);
        let mut scores = vec![0.0; OFFSETS];
        for line in lines {
            evidence.add_to(&mut scores, *line);
        }
        let best = best_index(&scores);
        let elsewhere = scores.iter().enumerate().filter(|(index, _)| {
            index.abs_diff(best) as f64 * COARSE as f64 * STEP > SAME_PLACE
        });
        let second = elsewhere.map(|(_, score)| *score).fold(f64::MIN, f64::max);
        let mean = scores.iter().sum::<f64>() / OFFSETS as f64;
        let deviation = (scores.iter().map(|score| (score - mean).powi(2)).sum::<f64>() / OFFSETS as f64).sqrt();

        let offset = coarse_offset(best);
        let (_, min_lead) = NEARBY.into_iter().find(|(reach, _)| offset.abs() <= *reach)?;
        let is_clear = scores[best] - second > min_lead * deviation;
        is_clear.then(|| Self::shifted(evidence.refine(lines, offset)))
    }

    /// compares lines with what was heard. none as long as it isn't clear where they belong.
    pub fn find(lines: &[Line], speech: &Speech) -> Option<Self> {
        if speech.heard() < MIN_HEARD {
            return None;
        }
        let evidence = Evidence::new(speech);
        let paths = in_parallel(SPEEDS.map(|speed| at_speed(lines, speed)), &evidence);
        let (speed, path) = SPEEDS.into_iter().zip(paths).max_by(|a, b| {
            let score = |(speed, path): &(f64, Path)| path.score * if *speed == 1.0 { SPEED_ADVANTAGE } else { 1.0 };
            score(a).total_cmp(&score(b))
        })?;
        let chances = in_parallel(misplaced(&path.lines, &evidence), &evidence);
        let best_chance = chances.iter().map(|path| path.score).fold(0.0, f64::max);
        if path.parts.is_empty() || path.score <= best_chance * MIN_ADVANTAGE {
            return None;
        }
        let ends = path.parts.iter().skip(1).map(|(first, _)| *first).chain([path.lines.len()]);
        let shifts = path.parts.iter().zip(ends).map(|((first, offset), end)| {
            let lines = &path.lines[*first..end];
            (lines[0].start / speed, evidence.refine(lines, *offset))
        });
        Some(Self { speed, shifts: shifts.collect() })
    }
}

impl Line {
    fn moved(self, speed: f64, offset: f64) -> Self {
        Self { start: self.start * speed + offset, end: self.end * speed + offset }
    }
}

fn at_speed(lines: &[Line], speed: f64) -> Vec<Line> {
    lines.iter().map(|line| line.moved(speed, 0.0)).collect()
}

/// the lines where they can only fit by chance: from the last to the first, and at other times.
fn misplaced(lines: &[Line], evidence: &Evidence) -> [Vec<Line>; 3] {
    let ends = evidence.heard.0 + evidence.heard.1;
    let mirrored = lines.iter().rev().map(|line| Line { start: ends - line.end, end: ends - line.start }).collect();
    let elsewhere = |offset: f64| lines.iter().map(|line| line.moved(1.0, offset)).collect();
    [mirrored, elsewhere(-ELSEWHERE), elsewhere(ELSEWHERE)]
}

fn in_parallel<const COUNT: usize>(versions: [Vec<Line>; COUNT], evidence: &Evidence) -> [Path; COUNT] {
    std::thread::scope(|scope| {
        let threads = versions.map(|lines| scope.spawn(move || Path::find(lines, evidence)));
        threads.map(|thread| thread.join().expect("comparing lines doesn't panic"))
    })
}

/// how much more is spoken than usual, summed up so any time span takes two lookups.
struct Evidence {
    sums: Vec<f64>,
    /// between which seconds something was heard
    heard: (f64, f64),
    /// how much was heard in between, from 0 to 1
    share: f64,
}

impl Evidence {
    fn new(speech: &Speech) -> Self {
        let steps = speech.steps();
        let known = steps.iter().flatten().count().max(1) as f64;
        let usual = steps.iter().flatten().map(|step| f64::from(*step)).sum::<f64>() / known;
        let mut sum = 0.0;
        let sums = std::iter::once(0.0)
            .chain(steps.iter().map(|step| {
                sum += step.map_or(0.0, |step| (f64::from(step) - usual) * STEP);
                sum
            }))
            .collect();
        let first = steps.iter().position(Option::is_some).unwrap_or(0);
        let heard = (first as f64 * STEP, steps.len() as f64 * STEP);
        let share = known * STEP / (heard.1 - heard.0).max(STEP);
        Self { sums, heard, share }
    }

    fn until(&self, time: f64) -> f64 {
        let position = (time / STEP).clamp(0.0, (self.sums.len() - 1) as f64);
        let index = position as usize;
        let next = self.sums[(index + 1).min(self.sums.len() - 1)];
        self.sums[index] + (next - self.sums[index]) * position.fract()
    }

    /// seconds of speech in a span, less what is usual.
    fn within(&self, line: Line) -> f64 {
        self.until(line.end) - self.until(line.start)
    }

    /// adds the same for a line at every coarse offset.
    fn add_to(&self, scores: &mut [f64], line: Line) {
        let last = self.sums.len() as i64 - 1;
        let step = |time: f64| ((time - MAX_OFFSET) / STEP).round() as i64;
        let (start, end) = (step(line.start), step(line.end));
        for (index, score) in scores.iter_mut().enumerate() {
            let sum = |step: i64| self.sums[(step + (index * COARSE) as i64).clamp(0, last) as usize];
            *score += sum(end) - sum(start);
        }
    }

    /// the best offset for lines that were at the right speed already, close to `offset`.
    fn refine(&self, lines: &[Line], offset: f64) -> f64 {
        let steps = (COARSE as f64 * STEP / FINE_STEP).ceil() as i32;
        let offsets = (-steps..=steps).map(|step| offset + f64::from(step) * FINE_STEP);
        let score = |offset: f64| lines.iter().map(|line| self.within(line.moved(1.0, offset))).sum::<f64>();
        offsets.map(|offset| (offset, score(offset))).max_by(|a, b| a.1.total_cmp(&b.1)).map_or(offset, |best| best.0)
    }
}

fn coarse_offset(index: usize) -> f64 {
    (index * COARSE) as f64 * STEP - MAX_OFFSET
}

fn best_index(scores: &[f64]) -> usize {
    scores.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map_or(0, |(index, _)| index)
}

/// the best offset to come from for every offset, and what is left of its score. `pause` is how far
/// lines can jump back before they overlap, and `seconds` what one offset more counts as.
fn best_jumps(scores: &[f64], pause: usize, seconds: f64) -> Vec<(f64, u16)> {
    let cost = JUMP_COST_PER_SECOND * seconds;
    let cost_of_overlap = cost + OVERLAP_COST_PER_SECOND * seconds;
    let mut best = (f64::MIN, 0);
    let mut jumps: Vec<(f64, u16)> = Vec::with_capacity(scores.len());
    for (index, score) in scores.iter().enumerate() {
        best.0 -= cost;
        if *score > best.0 {
            best = (*score, index as u16);
        }
        jumps.push(best);
    }

    let mut overlapping = (f64::MIN, 0);
    // those within the pause that can still become the best, which is the first
    let mut within: VecDeque<(f64, usize)> = VecDeque::new();
    for index in (0..scores.len()).rev() {
        let score = scores[index] - cost * index as f64;
        while within.back().is_some_and(|(other, _)| *other <= score) {
            within.pop_back();
        }
        within.push_back((score, index));
        while within.front().is_some_and(|(_, from)| *from > index + pause) {
            within.pop_front();
        }
        overlapping.0 -= cost_of_overlap;
        if let Some(score) = scores.get(index + pause).map(|score| score - cost * pause as f64) {
            if score > overlapping.0 {
                overlapping = (score, (index + pause) as u16);
            }
        }
        let (score, from) = within[0];
        for jump in [(score + cost * index as f64, from as u16), overlapping] {
            if jump.0 > jumps[index].0 {
                jumps[index] = jump;
            }
        }
    }
    jumps
}

/// the best offset for every line, where changing it costs something.
struct Path {
    lines: Vec<Line>,
    score: f64,
    /// the first line of each part and its offset
    parts: Vec<(usize, f64)>,
}

impl Path {
    fn find(lines: Vec<Line>, evidence: &Evidence) -> Self {
        let count = OFFSETS;
        // where only samples were heard, there is less speech to make up for a jump
        let discount = evidence.share.sqrt();
        let jump_cost = JUMP_COST * discount;
        let mut scores = vec![0.0; count];
        // for every line, the offset the one before it had
        let mut origins: Vec<u16> = Vec::with_capacity(lines.len() * count);
        let mut spoken_until = f64::MAX;
        for line in &lines {
            let pause = ((line.start - spoken_until) / STEP / COARSE as f64).max(0.0) as usize;
            spoken_until = line.end;
            let jumps = best_jumps(&scores, pause, discount * STEP * COARSE as f64);
            for (index, score) in scores.iter_mut().enumerate() {
                let (after_jump, from) = (jumps[index].0 - jump_cost, jumps[index].1);
                origins.push(if after_jump > *score { from } else { index as u16 });
                *score = score.max(after_jump);
            }
            evidence.add_to(&mut scores, *line);
        }

        let mut current = best_index(&scores);
        let score = scores[current];
        let mut parts = Vec::new();
        for index in (0..lines.len()).rev() {
            let before = usize::from(origins[index * count + current]);
            if before != current || index == 0 {
                parts.push((index, coarse_offset(current)));
            }
            current = before;
        }
        parts.reverse();
        Self { lines, score, parts }
    }
}
