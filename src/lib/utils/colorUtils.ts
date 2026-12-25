type Rgb = [number, number, number];

const GROUND_BRIGHTNESS = 0.3;

// [rating, r, g, b], with colors easing from one stop into the next
const RATING_STOPS: [number, ...Rgb][] = [
  [0,  214, 93,  177],  // #d65db1 purple
  [5,  255, 107, 107],  // #ff6b6b red
  [6,  255, 163, 104],  // #ffa368 orange
  [7,  245, 217, 90 ],  // #f5d95a yellow
  [8,  107, 219, 143],  // #6bdb8f green
  [9,  95,  237, 216],  // #5fedd8 aqua
  [10, 95,  237, 216],  // #5fedd8 aqua (clamp)
];

/** the color for a rating from 0 to 10 */
export function getRatingColor(rating: number | null | undefined): string {
  const clamped = Math.max(0, Math.min(10, rating || 0));
  const upper = Math.max(1, RATING_STOPS.findIndex(([value]) => value >= clamped));
  const [fromValue, ...from] = RATING_STOPS[upper - 1]!;
  const [toValue, ...to] = RATING_STOPS[upper]!;
  const position = (clamped - fromValue) / (toValue - fromValue);
  const mixed = from.map((channel, i) => Math.round(channel + position * (to[i]! - channel)));
  return `rgb(${mixed.join(', ')})`;
}

// resolves once the image has loaded. img.decode() would be simpler, but chromium holds decodes
// while the window is hidden, which would leave tiles uncoloured until it is shown again
export function loadImage(url: string | null): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    if (!url) return reject(new Error('no image to load'));
    const img = new Image();
    img.crossOrigin = 'Anonymous';
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error(`failed to load ${url}`));
    img.src = url;
    // webkit may not fire onload again for a cached image
    if (img.complete && img.naturalWidth > 0) resolve(img);
  });
}

/** the image's rgba bytes, four per pixel */
export function readPixels(img: HTMLImageElement): Uint8ClampedArray {
  const canvas = document.createElement('canvas');
  canvas.width = img.naturalWidth;
  canvas.height = img.naturalHeight;
  const ctx = canvas.getContext('2d', { willReadFrequently: true });
  if (!ctx) throw new Error('canvas is unavailable');
  ctx.drawImage(img, 0, 0);
  return ctx.getImageData(0, 0, canvas.width, canvas.height).data;
}

/** a very dark, muted version of the artwork's average color, to put a page on */
export async function extractGroundColor(imageUrl: string): Promise<string | null> {
  const data = readPixels(await loadImage(imageUrl));
  const sum: Rgb = [0, 0, 0];
  let count = 0;
  for (let i = 0; i < data.length; i += 40) {
    const [r, g, b] = [data[i]!, data[i + 1]!, data[i + 2]!];
    const brightness = (r + g + b) / 3;
    if (brightness <= 30 || brightness >= 180) continue;
    sum[0] += r;
    sum[1] += g;
    sum[2] += b;
    count++;
  }
  if (count === 0) return null;
  return `rgb(${sum.map((channel) => Math.floor((channel / count) * GROUND_BRIGHTNESS)).join(', ')})`;
}
