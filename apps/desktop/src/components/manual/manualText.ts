const MONTHS = "janfebmaraprmayjunjulaugsepoctnovdec";
const pad = (value: string | number) => String(value).padStart(2, "0");

export function normalizeName(text: string) {
  return text
    .toLowerCase()
    .replace(/^[^·•]{1,10}[·•]/, "")
    .replace(/[\s「」"“”。，,.！!？?]/g, "");
}

export function shortName(name: string) {
  return name.replace(/^[^·•]{1,10}[·•]/, "");
}

function parseClock(text: string) {
  const match = text.trim().replace(/：/g, ":").match(/^(\d{1,2}):?(\d{2})(?::?(\d{2}))?$/);
  if (!match || +match[1] > 23 || +match[2] > 59 || +(match[3] ?? 0) > 59) return null;
  return `${pad(match[1])}:${match[2]}${match[3] ? `:${match[3]}` : ""}`;
}

export function parseTime(text: string): string | null {
  const value = text.trim();
  let parts = value.match(/^(\d{4})\s?[-/.年]\s?(\d{1,2})\s?[-/.月]\s?(\d{1,2})日?(.*)$/)?.slice(1);
  const english = parts ? null : value.match(/^([a-z]{3})[a-z]*\.? (\d{1,2}), ?(\d{4})(.*)$/i);
  if (english) parts = [english[3], String(MONTHS.indexOf(english[1].toLowerCase()) / 3 + 1), english[2], english[4]];
  if (!parts) return null;
  const date = `${parts[0]}-${pad(parts[1])}-${pad(parts[2])}`;
  const check = new Date(`${date}T00:00:00Z`);
  if (Number.isNaN(check.getTime()) || check.toISOString().slice(0, 10) !== date) return null;
  const rest = parts[3].replace(/^[T\s]+/, "");
  if (!rest) return date;
  const clock = rest.match(/^(上午|下午|午前|午後|[ap]m)?\s*([\d:：]+)\s*([ap]m)?$/i);
  const time = clock && parseClock(clock[2]);
  if (!clock || !time) return null;
  const half = (clock[1] || clock[3] || "").toLowerCase();
  const hour = +time.slice(0, 2);
  const fixed = /下午|午後|pm/.test(half) && hour < 12 ? hour + 12 : /上午|午前|am/.test(half) && hour === 12 ? 0 : hour;
  return `${date} ${pad(fixed)}${time.slice(2)}`;
}

export function withYear(text: string, today: string, from?: string | null, until?: string | null) {
  const day = text.trim().match(/^(\d{1,2})\s?[-/.月]\s?(\d{1,2})(?!\d)/);
  if (!day) return text;
  const date = `-${pad(day[1])}-${pad(day[2])}`;
  const years = [from, until].map((time) => time?.slice(0, 4) ?? "");
  const latest = date <= today.slice(4) ? today.slice(0, 4) : String(+today.slice(0, 4) - 1);
  return `${years.find((year) => inPeriod(from, until, year + date)) ?? latest}/${text.trim()}`;
}

export function apiTime(time: string) {
  return time.length === 16 ? `${time}:00` : time;
}

export function shiftTime(time: string, hours: number) {
  const moved = new Date(Date.parse(`${time.slice(0, 16).replace(" ", "T")}Z`) + hours * 3_600_000);
  return moved.toISOString().slice(0, 16).replace("T", " ") + time.slice(16);
}

export function inPeriod(from: string | null | undefined, until: string | null | undefined, day: string) {
  return Boolean(from) && day >= from!.slice(0, 10) && (!until || day <= until.slice(0, 10));
}

export function shortDate(time: string, withYear = true) {
  return `${withYear ? `${+time.slice(0, 4)}/` : ""}${+time.slice(5, 7)}/${+time.slice(8, 10)}`;
}

export function periodLabel(from: string | null | undefined, until: string | null | undefined, withYear: boolean) {
  if (!from) return "";
  return `${shortDate(from, withYear)}~${until ? shortDate(until, withYear && until.slice(0, 4) !== from.slice(0, 4)) : ""}`;
}

export function diffParts(a: string, b: string) {
  let head = 0;
  while (head < a.length && head < b.length && a[head] === b[head]) head += 1;
  let tail = 0;
  while (tail < a.length - head && tail < b.length - head && a.at(-1 - tail) === b.at(-1 - tail)) tail += 1;
  const split = (text: string) => [text.slice(0, head), text.slice(head, text.length - tail), text.slice(text.length - tail)] as const;
  return { a: split(a), b: split(b) };
}
