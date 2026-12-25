/** 3725 -> "1:02:05" */
export function formatTime(seconds: number | null | undefined): string {
  if (!seconds || !isFinite(seconds)) return "0:00";
  const h = Math.floor(seconds / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  const s = String(Math.floor(seconds % 60)).padStart(2, "0");
  return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${s}` : `${m}:${s}`;
}

/** 97 -> "1h 37m" */
export function formatMinutes(minutes: number): string {
  const hours = Math.floor(minutes / 60);
  return hours > 0 ? `${hours}h ${minutes % 60}m` : `${minutes}m`;
}

/** 1140 -> "19m left" */
export function formatTimeLeft(seconds: number): string {
  return `${formatMinutes(Math.max(1, Math.round(seconds / 60)))} left`;
}

/** "2021-11-06" -> "November 6, 2021", or "Nov 6, 2021" when short */
export function formatDate(date: string, month: "long" | "short" = "long"): string {
  // tmdb dates carry no time zone, so read them as utc or they slip a day in the americas
  return new Date(date).toLocaleDateString("en-US", { year: "numeric", month, day: "numeric", timeZone: "UTC" });
}

export function releaseYear(item: { release_date?: string; first_air_date?: string }): number | null {
  const year = parseInt(item.release_date || item.first_air_date || "");
  return Number.isFinite(year) ? year : null;
}

export function formatMoney(amount: number): string {
  return amount.toLocaleString("en-US", { style: "currency", currency: "USD", maximumFractionDigits: 0 });
}

/** 3400000 -> "3.4 MB/s" */
export function formatSpeed(bytesPerSecond: number): string {
  const megabytes = bytesPerSecond / 1_000_000;
  return megabytes >= 1 ? `${megabytes.toFixed(1)} MB/s` : `${Math.round(bytesPerSecond / 1000)} KB/s`;
}

export function plural(count: number, noun: string): string {
  return `${count} ${noun}${count === 1 ? "" : "s"}`;
}

/** 2254857830 -> "2.1 GB" */
export function formatBytes(bytes: number): string {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let unit = 0;
  while (bytes >= 1024 && unit < units.length - 1) {
    bytes /= 1024;
    unit++;
  }
  return `${bytes.toFixed(unit === 0 || bytes >= 100 ? 0 : 1)} ${units[unit]}`;
}

/** such as "1.7/7.4 GB", or "800 MB/7.4 GB" when the units differ */
export function formatBytesOf(bytes: number, total: number): string {
  const [amount, unit] = formatBytes(bytes).split(" ");
  const whole = formatBytes(total);
  return whole.endsWith(` ${unit}`) ? `${amount}/${whole}` : `${amount} ${unit}/${whole}`;
}
