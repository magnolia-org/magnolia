//! which second of a video is where in its file, read from the index that players seek with. the
//! bitrate varies, so a downloaded half of the file is rarely half of the video.

use librqbit::ManagedTorrent;
use std::io::{Read, Seek, SeekFrom};
use std::ops::Range;
use std::sync::{Arc, Mutex};

use super::cancellation::SessionFile;
use super::status::{downloaded_parts, file_path, with_file};

/// far more than the index of any video needs.
const MAX_INDEX_BYTES: u64 = 64 * 1024 * 1024;
/// enough for the start of an element or box.
const HEADER_BYTES: u64 = 16;
/// how many elements or boxes to look at before giving up.
const MAX_ELEMENTS: usize = 1000;

type KnownIndex = (SessionFile, Arc<TimeIndex>);

/// the index of the file that was asked for last.
#[derive(Clone, Default)]
pub(super) struct TimeIndexes(Arc<Mutex<Option<KnownIndex>>>);

impl TimeIndexes {
    /// none when it can't be read, or not yet.
    pub async fn get(&self, torrent: &ManagedTorrent, file: SessionFile) -> Option<Arc<TimeIndex>> {
        if let Some((_, index)) = self.0.lock().unwrap().as_ref().filter(|(known, _)| *known == file) {
            return Some(index.clone());
        }
        let path = file_path(torrent, file.file_index).ok()?;
        let size = with_file(torrent, file.file_index, |file, _| file.len).ok()?;
        let parts = downloaded_parts(torrent, file.file_index).ok()?;
        let read = move || TimeIndex::read(std::fs::File::open(path).ok()?, size, &parts);
        let index = Arc::new(tokio::task::spawn_blocking(read).await.ok()??);
        *self.0.lock().unwrap() = Some((file, index.clone()));
        Some(index)
    }
}

#[derive(Debug, PartialEq)]
pub(super) struct TimeIndex {
    /// bytes and seconds, both growing. the last one is the end of the video
    points: Vec<(u64, f64)>,
    /// how many seconds before a position the player can start to read
    margin: f64,
}

impl TimeIndex {
    /// none when the format isn't known, or its index isn't downloaded yet.
    pub fn read(file: impl Read + Seek, size: u64, downloaded: &[(u64, u64)]) -> Option<Self> {
        let mut source = Source { file, size, downloaded };
        let (margin, (mut points, duration)) = match source.read(0, HEADER_BYTES)?.as_slice() {
            [0x1a, 0x45, 0xdf, 0xa3, ..] => (1.0, read_matroska(&mut source)?),
            [_, _, _, _, b'f', b't', b'y', b'p', ..] => {
                // its chunks don't say which of them start with a whole picture
                (10.0, read_mp4(&mut source)?)
            },
            _ => return None,
        };
        points.sort_by(|a, b| a.1.total_cmp(&b.1));
        points.retain(|(byte, seconds)| *byte < size && *seconds < duration);
        // several can point to the same place, and only the first of them is where it starts
        let mut furthest = None;
        points.retain(|(byte, _)| {
            let is_further = furthest.is_none_or(|before| before < *byte);
            furthest = furthest.max(Some(*byte));
            is_further
        });
        if points.is_empty() {
            return None;
        }
        points.push((size, duration));
        Some(Self { points, margin })
    }

    /// what can play from these parts of the file, as shares of the video from 0 to 1. each one
    /// starts at the first place the index knows in it.
    pub fn playable(&self, downloaded: &[(u64, u64)]) -> Vec<(f64, f64)> {
        let duration = self.points[self.points.len() - 1].1;
        let shares = downloaded.iter().filter_map(|(start, end)| {
            let first = self.points.partition_point(|(byte, _)| byte < start);
            let start = if first == 0 { 0.0 } else { self.points.get(first)?.1 };
            let end = self.time_at(*end);
            (start < end).then_some((start / duration, end / duration))
        });
        shares.collect()
    }

    /// the part of the file that plays `seconds` from a point of the video, given from 0 to 1.
    pub fn bytes_from(&self, fraction: f64, seconds: f64) -> Range<u64> {
        let (size, duration) = self.points[self.points.len() - 1];
        let time = duration * fraction;
        let before = self.points.partition_point(|(_, other)| *other <= time - self.margin);
        let after = self.points.partition_point(|(_, other)| *other < time + seconds);
        let start = before.checked_sub(1).map_or(0, |index| self.points[index].0);
        start..self.points.get(after).map_or(size, |(byte, _)| *byte)
    }

    fn time_at(&self, byte: u64) -> f64 {
        let next = self.points.partition_point(|(other, _)| *other <= byte);
        let Some(before) = next.checked_sub(1).map(|index| self.points[index]) else { return 0.0 };
        let Some(after) = self.points.get(next) else { return before.1 };
        before.1 + (after.1 - before.1) * (byte - before.0) as f64 / (after.0 - before.0) as f64
    }
}

/// a file with holes, which would read as zeros.
struct Source<'a, F> {
    file: F,
    size: u64,
    downloaded: &'a [(u64, u64)],
}

impl<F: Read + Seek> Source<'_, F> {
    /// less than `length` only at the end of the file.
    fn read(&mut self, start: u64, length: u64) -> Option<Vec<u8>> {
        let end = start.checked_add(length)?.min(self.size);
        let is_there = self.downloaded.iter().any(|(from, to)| *from <= start && end <= *to);
        if !is_there || start >= end || end - start > MAX_INDEX_BYTES {
            return None;
        }
        let mut bytes = vec![0; (end - start) as usize];
        self.file.seek(SeekFrom::Start(start)).ok()?;
        self.file.read_exact(&mut bytes).ok()?;
        Some(bytes)
    }
}

type Points = Vec<(u64, f64)>;

fn read_number(bytes: &[u8]) -> u64 {
    bytes.iter().take(8).fold(0, |number, byte| number << 8 | u64::from(*byte))
}

const SEGMENT: u64 = 0x18538067;
const SEEK_HEAD: u64 = 0x114d9b74;
const INFO: u64 = 0x1549a966;
const CLUSTER: u64 = 0x1f43b675;
const CUES: u64 = 0x1c53bb6b;

/// the cues of a matroska file say where each of its clusters is.
fn read_matroska<F: Read + Seek>(source: &mut Source<F>) -> Option<(Points, f64)> {
    let mut position = 0;
    let segment = loop {
        let element = read_element_at(source, position)?;
        if element.id == SEGMENT {
            break element.start;
        }
        position = element.end()?;
    };

    let (mut info, mut cues) = (None, None);
    let mut position = segment;
    for _ in 0..MAX_ELEMENTS {
        let element = read_element_at(source, position)?;
        match element.id {
            SEEK_HEAD => {
                let content = source.read(element.start, element.length?)?;
                cues = cues.or_else(|| find_cues(&content));
            }
            INFO => info = Some(source.read(element.start, element.length?)?),
            CUES => cues = Some(position - segment),
            CLUSTER => break,
            _ => {}
        }
        if info.is_some() && cues.is_some() {
            break;
        }
        position = element.end()?;
    }

    let info = info?;
    let scale = child(&info, 0x2ad7b1).map_or(1_000_000, read_number) as f64 / 1e9;
    let duration = match child(&info, 0x4489)? {
        bytes if bytes.len() == 4 => f64::from(f32::from_be_bytes(bytes.try_into().ok()?)),
        bytes => f64::from_be_bytes(bytes.try_into().ok()?),
    };
    let element = read_element_at(source, segment.checked_add(cues?)?).filter(|element| element.id == CUES)?;
    let cues = source.read(element.start, element.length?)?;
    let points = children(&cues).filter(|(id, _)| *id == 0xbb).filter_map(|(_, cue)| {
        let time = read_number(child(cue, 0xb3)?);
        let cluster = read_number(child(child(cue, 0xb7)?, 0xf1)?);
        Some((segment.checked_add(cluster)?, time as f64 * scale))
    });
    Some((points.collect(), duration * scale))
}

/// where the cues are, from the start of the segment.
fn find_cues(seek_head: &[u8]) -> Option<u64> {
    let mut seeks = children(seek_head).filter(|(id, _)| *id == 0x4dbb).map(|(_, seek)| seek);
    let seek = seeks.find(|seek| child(seek, 0x53ab).map(read_number) == Some(CUES))?;
    child(seek, 0x53ac).map(read_number)
}

struct Element {
    id: u64,
    /// where its content starts
    start: u64,
    /// none when the file doesn't say
    length: Option<u64>,
}

impl Element {
    fn end(&self) -> Option<u64> {
        self.start.checked_add(self.length?)
    }
}

fn read_element_at<F: Read + Seek>(source: &mut Source<F>, position: u64) -> Option<Element> {
    let element = read_element(&source.read(position, HEADER_BYTES)?)?;
    Some(Element { start: position + element.start, ..element })
}

fn read_element(bytes: &[u8]) -> Option<Element> {
    let id_length = bytes.first()?.leading_zeros() as usize + 1;
    let length_bytes = bytes.get(id_length)?.leading_zeros() as usize + 1;
    if id_length > 4 || length_bytes > 8 {
        return None;
    }
    let start = id_length + length_bytes;
    let id = read_number(&bytes[..id_length]);
    // the first bit that is set only says how many bytes there are
    let mask = (1 << (7 * length_bytes)) - 1;
    let length = read_number(bytes.get(id_length..start)?) & mask;
    Some(Element { id, start: start as u64, length: (length != mask).then_some(length) })
}

fn children(mut bytes: &[u8]) -> impl Iterator<Item = (u64, &[u8])> {
    std::iter::from_fn(move || {
        let element = read_element(bytes)?;
        let content = bytes.get(element.start as usize..element.end()? as usize)?;
        bytes = &bytes[element.end()? as usize..];
        Some((element.id, content))
    })
}

fn child(bytes: &[u8], id: u64) -> Option<&[u8]> {
    children(bytes).find(|(other, _)| *other == id).map(|(_, content)| content)
}

/// the video track of an mp4 lists its chunks, and how long each picture in them is shown.
fn read_mp4<F: Read + Seek>(source: &mut Source<F>) -> Option<(Points, f64)> {
    let mut position = 0;
    for _ in 0..MAX_ELEMENTS {
        let (name, start, length) = read_box(&source.read(position, HEADER_BYTES)?, source.size - position)?;
        if &name == b"moov" {
            let content = source.read(position + start, length.checked_sub(start)?)?;
            return boxes(&content).filter(|(name, _)| name == b"trak").find_map(|(_, track)| read_track(track));
        }
        position = position.checked_add(length)?;
    }
    None
}

fn read_track(track: &[u8]) -> Option<(Points, f64)> {
    let media = find_box(track, b"mdia")?;
    if find_box(media, b"hdlr")?.get(8..12)? != b"vide" {
        return None;
    }
    let header = find_box(media, b"mdhd")?;
    // version 1 has longer dates before it
    let scale = read_number(if header.first() == Some(&1) { header.get(20..24)? } else { header.get(12..16)? }) as f64;
    let table = find_box(find_box(media, b"minf")?, b"stbl")?;

    let offsets: Vec<u64> = match find_box(table, b"stco") {
        Some(offsets) => entries(offsets, 4)?.map(read_number).collect(),
        None => entries(find_box(table, b"co64")?, 8)?.map(read_number).collect(),
    };
    let pair = |entry: &[u8]| (read_number(&entry[..4]), read_number(&entry[4..8]));
    // the first chunk, counted from 1, that has this many pictures
    let mut groups = entries(find_box(table, b"stsc")?, 12)?.map(pair).peekable();
    // how many pictures follow that are shown this long
    let mut lengths = entries(find_box(table, b"stts")?, 8)?.map(pair);

    let (mut time, mut pictures_per_chunk) = (0, 0);
    let mut current = (0, 0);
    let mut points = Vec::with_capacity(offsets.len());
    for (chunk, offset) in (1..).zip(offsets) {
        while let Some((_, pictures)) = groups.next_if(|(first, _)| *first <= chunk) {
            pictures_per_chunk = pictures;
        }
        points.push((offset, time as f64 / scale));
        let mut left = pictures_per_chunk;
        while left > 0 {
            if current.0 == 0 {
                let Some(next) = lengths.next() else { break };
                current = next;
                continue;
            }
            let count = left.min(current.0);
            time = count.checked_mul(current.1)?.checked_add(time)?;
            current.0 -= count;
            left -= count;
        }
    }
    Some((points, time as f64 / scale)).filter(|(_, duration)| duration.is_finite())
}

/// the name of a box, where its content starts and how long all of it is.
fn read_box(bytes: &[u8], available: u64) -> Option<([u8; 4], u64, u64)> {
    let name = bytes.get(4..8)?.try_into().ok()?;
    let (start, length) = match read_number(&bytes[..4]) {
        0 => (8, available),
        1 => (16, read_number(bytes.get(8..16)?)),
        length => (8, length),
    };
    (length >= start).then_some((name, start, length))
}

fn boxes(mut bytes: &[u8]) -> impl Iterator<Item = ([u8; 4], &[u8])> {
    std::iter::from_fn(move || {
        let (name, start, length) = read_box(bytes, bytes.len() as u64)?;
        let content = bytes.get(start as usize..length as usize)?;
        bytes = &bytes[length as usize..];
        Some((name, content))
    })
}

fn find_box<'a>(bytes: &'a [u8], name: &[u8; 4]) -> Option<&'a [u8]> {
    boxes(bytes).find(|(other, _)| other == name).map(|(_, content)| content)
}

/// the rows of a table, which follow its version and their count.
fn entries(table: &[u8], size: usize) -> Option<impl Iterator<Item = &[u8]>> {
    let count = read_number(table.get(4..8)?) as usize;
    Some(table[8..].chunks_exact(size).take(count))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn element(id: u32, content: &[u8]) -> Vec<u8> {
        let id = id.to_be_bytes().into_iter().skip_while(|byte| *byte == 0);
        let length = (content.len() as u64 | 1 << 56).to_be_bytes();
        id.chain(length).chain(content.iter().copied()).collect()
    }

    /// ten seconds, where the first two take up most of the file.
    fn matroska() -> Vec<u8> {
        let info = element(INFO as u32, &element(0x4489, &10_000f64.to_be_bytes()));
        let clusters = [element(CLUSTER as u32, &[7; 6000]), element(CLUSTER as u32, &[7; 988])];
        let seek_head = |cues: u64| {
            let seek = [element(0x53ab, &(CUES as u32).to_be_bytes()), element(0x53ac, &cues.to_be_bytes())];
            element(SEEK_HEAD as u32, &element(0x4dbb, &seek.concat()))
        };
        let first = (seek_head(0).len() + info.len()) as u64;
        let second = first + clusters[0].len() as u64;
        let cue = |time: u16, cluster: u64| {
            let cue = [element(0xb3, &time.to_be_bytes()), element(0xb7, &element(0xf1, &cluster.to_be_bytes()))];
            element(0xbb, &cue.concat())
        };
        let cues = element(CUES as u32, &[cue(0, first), cue(2000, second)].concat());
        let content = [seek_head(second + clusters[1].len() as u64), info, clusters.concat(), cues].concat();
        [element(0x1a45dfa3, &[0; 4]), element(SEGMENT as u32, &content)].concat()
    }

    fn read(file: &[u8], downloaded: &[(u64, u64)]) -> Option<TimeIndex> {
        TimeIndex::read(Cursor::new(file), file.len() as u64, downloaded)
    }

    #[test]
    fn matroska_parts_become_times() {
        let file = matroska();
        let size = file.len() as u64;
        let index = read(&file, &[(0, size)]).unwrap();
        assert_eq!(index.points.iter().map(|(_, time)| *time).collect::<Vec<_>>(), [0.0, 2.0, 10.0]);
        let (first, second) = (index.points[0].0, index.points[1].0);
        assert_eq!(file[first as usize..][..4], (CLUSTER as u32).to_be_bytes());

        assert_eq!(index.playable(&[(0, size)]), [(0.0, 1.0)]);
        // half of the first cluster is one second, however much of the file that is
        assert_eq!(index.playable(&[(0, (first + second) / 2)]), [(0.0, 0.1)]);
        // nothing plays before the next cluster starts
        assert_eq!(index.playable(&[(first + 1, second - 1)]), []);
        assert_eq!(index.playable(&[(first + 1, size)]), [(0.2, 1.0)]);

        assert_eq!(index.bytes_from(0.1, 0.5), first..second);
        assert_eq!(index.bytes_from(0.1, 1.5), first..size);
        assert_eq!(index.bytes_from(0.25, 1.0), first..size, "it reads a little before the point");
        assert_eq!(index.bytes_from(0.5, 1.0), second..size);
    }

    #[test]
    fn an_index_that_is_not_downloaded_is_not_read() {
        let file = matroska();
        let size = file.len() as u64;
        assert_eq!(read(&file, &[]), None);
        assert_eq!(read(&file, &[(0, size - 100)]), None);
        assert!(read(&file, &[(0, 500), (size - 500, size)]).is_some());
    }

    #[test]
    fn mp4_chunks_become_times() {
        let boxed = |name: &[u8; 4], content: &[u8]| [&(content.len() as u32 + 8).to_be_bytes(), &name[..], content].concat();
        let table = |name: &[u8; 4], width: usize, numbers: &[u32]| {
            let count = (numbers.len() / width) as u32;
            let numbers = [0, count].into_iter().chain(numbers.iter().copied()).flat_map(|number| number.to_be_bytes());
            boxed(name, &numbers.collect::<Vec<_>>())
        };
        let start = boxed(b"ftyp", b"isom");
        let data = boxed(b"mdat", &[0; 1000]);
        // chunks of 2, 2 and 3 pictures, where the first three are shown twice as long
        let tables = [
            table(b"stts", 2, &[3, 200, 4, 100]),
            table(b"stsc", 3, &[1, 2, 1, 3, 3, 1]),
            table(b"stco", 1, &[20, 620, 820]),
        ];
        let header = boxed(b"mdhd", &[0u32, 0, 0, 100, 0].map(u32::to_be_bytes).concat());
        let handler = boxed(b"hdlr", b"\0\0\0\0\0\0\0\0vide");
        let media = [header, handler, boxed(b"minf", &boxed(b"stbl", &tables.concat()))].concat();
        let sound = boxed(b"trak", &boxed(b"mdia", &boxed(b"hdlr", b"\0\0\0\0\0\0\0\0soun")));
        let movie = boxed(b"moov", &[sound, boxed(b"trak", &boxed(b"mdia", &media))].concat());
        let file = [start, data, movie].concat();
        let size = file.len() as u64;
        let index = read(&file, &[(0, size)]).unwrap();
        assert_eq!(index.points, [(20, 0.0), (620, 4.0), (820, 7.0), (size, 10.0)]);
        assert_eq!(index.playable(&[(0, 320)]), [(0.0, 0.2)]);
    }

    #[test]
    fn broken_files_have_no_index() {
        assert_eq!(read(b"RIFF    AVI LIST", &[(0, 16)]), None);
        for file in [matroska(), b"\0\0\0\x08ftyp\0\0\0\x01moov\xff\xff\xff\xff\xff\xff\xff\xff".to_vec()] {
            for position in 0..file.len().min(400) {
                for value in [0, 1, 0x7f, 0xff] {
                    let mut broken = file.clone();
                    broken[position] = value;
                    // whatever it finds, it has to come back
                    if let Some(index) = read(&broken, &[(0, file.len() as u64)]) {
                        index.playable(&[(0, 100), (200, file.len() as u64)]);
                    }
                }
            }
        }
    }

    #[test]
    #[ignore = "reads the video at MAGNOLIA_VIDEO"]
    fn a_video_has_an_index() {
        let file = std::fs::File::open(std::env::var("MAGNOLIA_VIDEO").unwrap()).unwrap();
        let size = file.metadata().unwrap().len();
        let index = TimeIndex::read(file, size, &[(0, 3 << 20), (size - (2 << 20), size)]);
        let index = index.expect("the index is in the parts that are prefetched");
        println!("{} points, the last at {:?}", index.points.len(), index.points.last());
        for (byte, time) in index.points.iter().step_by(index.points.len() / 12) {
            println!("{time:.2}s at {byte}");
        }
        println!("177 MB from the start: {:?}", index.playable(&[(0, 177_000_000)]));
    }
}
