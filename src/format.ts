// Display formatting only. Money arrives as integer cents; the cost math lives in Rust.

/** 54000 -> "$540.00", 123456789 -> "$1,234,567.89" (integer math, no float rounding). */
export function formatCents(cents: number): string {
  const sign = cents < 0 ? "-" : "";
  const abs = Math.abs(Math.round(cents));
  const dollars = Math.trunc(abs / 100);
  const rest = String(abs % 100).padStart(2, "0");
  return `${sign}$${dollars.toLocaleString("en-US")}.${rest}`;
}

/** 135_50 -> "135.50", for pre-filling a rate input. */
export function centsToInput(cents: number): string {
  const abs = Math.abs(Math.round(cents));
  return `${cents < 0 ? "-" : ""}${Math.trunc(abs / 100)}.${String(abs % 100).padStart(2, "0")}`;
}

/** 3_725_000 ms -> "01:02:05". Hours are not capped at 99. */
export function formatDuration(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  return [h, m, s].map((n) => String(n).padStart(2, "0")).join(":");
}

/** 5_400_000 ms -> "1h 30m". */
export function formatHoursMinutes(ms: number): string {
  const totalMinutes = Math.max(0, Math.floor(ms / 60_000));
  return `${Math.floor(totalMinutes / 60)}h ${totalMinutes % 60}m`;
}

/** 5_400_000 ms -> "1.5", 0 -> "0" (hours, at most two decimals). */
export function formatHoursDecimal(ms: number): string {
  return Number((Math.max(0, ms) / 3_600_000).toFixed(2)).toString();
}

export function formatDateTime(ms: number): string {
  return new Date(ms).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
}

/** Offset into the meeting, e.g. "+00:20:41". */
export function formatOffset(ms: number): string {
  return `+${formatDuration(ms)}`;
}
