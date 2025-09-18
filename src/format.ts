import { locale, t } from "./i18n";

export function parseDay(s: string): Date {
  const [y, m, d] = s.split("-").map(Number);
  return new Date(y, m - 1, d);
}

export function dayString(d: Date): string {
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

export function todayString(): string {
  return dayString(new Date());
}

export function addDays(s: string, n: number): string {
  const d = parseDay(s);
  d.setDate(d.getDate() + n);
  return dayString(d);
}

const fmt = (o: Intl.DateTimeFormatOptions) => new Intl.DateTimeFormat(locale, o);
const weekday = fmt({ weekday: "long" });
const shortWeekday = fmt({ weekday: "short" });
const dayMonth = fmt({ day: "numeric", month: "short" });
const monthName = fmt({ month: "long" });
const monthYear = fmt({ month: "long", year: "numeric" });

export const formatWeekday = (s: string) => weekday.format(parseDay(s));
export const formatMonth = (s: string) => capital(monthName.format(parseDay(s)));
export const formatMonthYear = (s: string) => capital(monthYear.format(parseDay(s)));

export function capital(s: string) {
  return s.charAt(0).toUpperCase() + s.slice(1);
}

export function shortDay(s: string): string {
  const today = todayString();
  if (s === today) return t("today");
  if (s === addDays(today, 1)) return t("tomorrow");
  if (s === addDays(today, -1)) return t("yesterday");
  const diff = (parseDay(s).getTime() - parseDay(today).getTime()) / 86400000;
  if (diff > 0 && diff < 7) return capital(shortWeekday.format(parseDay(s)).replace(".", ""));
  return dayMonth.format(parseDay(s));
}

export function deadlineText(s: string): string {
  const today = todayString();
  const diff = Math.round((parseDay(s).getTime() - parseDay(today).getTime()) / 86400000);
  if (diff === -1) return t("dayAgo");
  if (diff < 0) return t("daysAgo", -diff);
  if (diff === 0) return t("today");
  if (diff === 1) return t("dayLeft");
  if (diff < 7) return t("daysLeft", diff);
  return dayMonth.format(parseDay(s));
}
