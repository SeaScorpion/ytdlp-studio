import type { Item } from "./types";

const DAY = 86400000;
const parse = (d: string) => Date.UTC(+d.slice(0, 4), +d.slice(4, 6) - 1, +d.slice(6));

/**
 * YouTube lists dates as "3 years ago", which yt-dlp turns into the latest day
 * that could mean. The real date may be up to one more unit earlier.
 */
function earliest(i: Item, now: number): number {
  const t = parse(i.upload_date);
  if (!i.approx_date) return t;
  const age = (now - t) / DAY;
  return t - (age < 7 ? 1 : age < 31 ? 7 : age < 364 ? 31 : 366) * DAY;
}

export type DateMatch = "yes" | "no" | "unsure" | "none";
/** Both ends are included. Dates are "YYYY-MM-DD", or empty for no limit. */
export function inRange(i: Item, from: string, to: string, now = Date.now()): DateMatch {
  if (i.upload_date.length !== 8) return "none";
  const a = from ? parse(from.replaceAll("-", "")) : -Infinity, b = to ? parse(to.replaceAll("-", "")) : Infinity;
  const lo = earliest(i, now), hi = parse(i.upload_date);
  return lo >= a && hi <= b ? "yes" : hi < a || lo > b ? "no" : "unsure";
}
