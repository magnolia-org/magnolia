import { invoke } from "@tauri-apps/api/core";

const MAX_LOG_LENGTH = 500;
const LEVELS = { log: "INFO", info: "INFO", warn: "WARN", error: "ERROR" } as const;

function truncate(text: string): string {
  const extra = text.length - MAX_LOG_LENGTH;
  return extra > 0 ? `${text.slice(0, MAX_LOG_LENGTH)}... (truncated ${extra} chars)` : text;
}

function describe(value: unknown): string {
  if (typeof value !== "object") return truncate(String(value));
  try {
    return truncate(value instanceof Error ? (value.stack ?? value.message) : JSON.stringify(value));
  } catch {
    return String(value);
  }
}

/** copies everything written to the console into the app's log file */
export function setupLogging() {
  const reportFailure = console.error;
  for (const [method, level] of Object.entries(LEVELS) as [keyof typeof LEVELS, string][]) {
    const original = console[method];
    console[method] = (...args: unknown[]) => {
      original(...args);
      const message = args.map(describe).join(" ");
      invoke("log_message", { level, message }).catch((err) => reportFailure("failed to log to backend:", err));
    };
  }
}
