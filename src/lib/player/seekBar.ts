import type { TimeRange } from "../types/mpv";
import type { Chapter } from "./videoState.svelte";

/** a stretch of the bar, from 0 to 1 */
export interface Span {
  start: number;
  end: number;
}

export interface SeekSegment extends Span {
  title: string | null;
}

// chapters too short to draw join the one before
const MIN_SEGMENT = 0.006;
// thinner slivers only flicker while the cache moves
const MIN_AVAILABLE = 0.001;
const JOIN_GAP = 0.0005;

/** one segment per chapter, or a single one without chapters */
export function seekSegments(chapters: Chapter[], duration: number): SeekSegment[] {
  const starts: { start: number; title: string | null }[] = [{ start: 0, title: null }];
  const drawable = duration > 0 ? chapters.filter(({ start, end }) => (end - start) / duration >= MIN_SEGMENT) : [];
  for (const { start: seconds, title } of drawable) {
    const start = seconds / duration;
    const previous = starts.at(-1)!;
    // the first segment always reaches back to the start of the bar
    if (start - previous.start < MIN_SEGMENT) previous.title = title;
    else starts.push({ start, title });
  }
  return starts.map((segment, index) => ({ ...segment, end: starts[index + 1]?.start ?? 1 }));
}

export function toSpans(ranges: TimeRange[], duration: number): Span[] {
  if (!(duration > 0)) return [];
  return ranges.map(({ start, end }) => ({ start: start / duration, end: end / duration }));
}

/** sorted, inside the bar, and without overlaps */
export function mergeSpans(spans: Span[]): Span[] {
  const merged: Span[] = [];
  for (const { start, end } of spans.toSorted((a, b) => a.start - b.start)) {
    const span = { start: Math.max(0, start), end: Math.min(1, end) };
    const last = merged.at(-1);
    if (last && span.start <= last.end + JOIN_GAP) last.end = Math.max(last.end, span.end);
    else merged.push(span);
  }
  return merged.filter(({ start, end }) => end - start >= MIN_AVAILABLE);
}

/** a css gradient that fills the spans with `color`. one background is cheaper than an element per span */
export function spanGradient(spans: Span[], color: string): string {
  const percent = (part: number) => `${(part * 100).toFixed(2)}%`;
  const stops = spans.flatMap(({ start, end }) => [
    `transparent ${percent(start)}`,
    `${color} ${percent(start)} ${percent(end)}`,
    `transparent ${percent(end)}`,
  ]);
  return stops.length > 0 ? `linear-gradient(90deg, ${stops.join(", ")})` : "none";
}
