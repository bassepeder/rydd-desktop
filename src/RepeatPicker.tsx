import { createSignal, For, onSettled, Show } from "solid-js";
import { Portal } from "@solidjs/web";
import { api } from "./api";
import { Key, locale, t } from "./i18n";
import { RepeatIcon } from "./icons";
import { firstDayOfWeek } from "./WhenPicker";

export type Unit = "DAY" | "WEEK" | "MONTH" | "YEAR";
// which day a monthly repeat lands on. "" is the start date's day, and FIRST to LAST are of the weekday in days
export type MonthDay = "" | "LAST_DAY" | "FIRST" | "SECOND" | "THIRD" | "FOURTH" | "LAST";
export type Rule = { after: boolean; unit: Unit; every: number; days: number[]; monthDay: MonthDay };

const units: Unit[] = ["DAY", "WEEK", "MONTH", "YEAR"];
const unitKeys: Record<Unit, [Key, Key]> = {
  DAY: ["unitDay", "unitDays"],
  WEEK: ["unitWeek", "unitWeeks"],
  MONTH: ["unitMonth", "unitMonths"],
  YEAR: ["unitYear", "unitYears"],
};
const monthDays: [MonthDay, Key][] = [
  ["", "sameDate"],
  ["LAST_DAY", "lastDay"],
  ["FIRST", "first"],
  ["SECOND", "second"],
  ["THIRD", "third"],
  ["FOURTH", "fourth"],
  ["LAST", "last"],
];
const everyKeys: Record<Unit, [Key, Key]> = {
  DAY: ["everyDay", "everyDays"],
  WEEK: ["everyWeek", "everyWeeks"],
  MONTH: ["everyMonth", "everyMonths"],
  YEAR: ["everyYear", "everyYears"],
};

export function decode(value: string | null | undefined): Rule | null {
  const parts = value?.split("|");
  if (!parts || (parts.length !== 4 && parts.length !== 5)) return null;
  return {
    after: parts[0] === "A",
    unit: units.find((u) => u === parts[1]) ?? "WEEK",
    every: Math.max(1, parseInt(parts[2]) || 1),
    days: parts[3].split(",").map(Number).filter((d) => d >= 1 && d <= 7),
    monthDay: monthDays.find(([m]) => m === parts[4])?.[0] ?? "",
  };
}

const weekly = (r: Rule) => r.unit === "WEEK" && !r.after;
const monthly = (r: Rule) => r.unit === "MONTH" && !r.after;
const onAWeekday = (r: Rule) => monthly(r) && r.monthDay !== "" && r.monthDay !== "LAST_DAY";

export function encode(r: Rule): string {
  let days: number[] = [];
  if (weekly(r)) days = [...new Set(r.days)].sort();
  if (onAWeekday(r)) days = r.days.slice(0, 1);
  const monthDay = monthly(r) ? r.monthDay : "";
  return `${r.after ? "A" : "S"}|${r.unit}|${r.every}|${days.join(",")}|${monthDay}`;
}

// 1 is Monday, and 1 January 2024 was one
const dayName = (day: number, weekday: "narrow" | "short" | "long") =>
  new Intl.DateTimeFormat(locale, { weekday }).format(new Date(2024, 0, day)).replace(".", "");

const week = () => (firstDayOfWeek() === 0 ? [7, 1, 2, 3, 4, 5, 6] : [1, 2, 3, 4, 5, 6, 7]);

export function summary(r: Rule): string {
  const [one, many] = everyKeys[r.unit];
  const every = r.every === 1 ? t(one) : t(many, r.every);
  if (r.after) return t("repeatAfter", every);
  if (onAWeekday(r)) {
    const which = t(monthDays.find(([m]) => m === r.monthDay)![1]).toLocaleLowerCase(locale);
    return t("repeatOnThe", every, `${which} ${dayName(r.days[0] ?? 1, "long")}`);
  }
  if (monthly(r) && r.monthDay === "LAST_DAY") return t("repeatOnThe", every, t("lastDay").toLocaleLowerCase(locale));
  if (!weekly(r) || !r.days.length) return every;
  const days = week().filter((d) => r.days.includes(d)).map((d) => dayName(d, "short"));
  return t("repeatOnDays", every, days.join(", "));
}

type Repeating = { uids: string[]; rule: Rule | null; x: number; y: number };

export const [repeating, setRepeating] = createSignal<Repeating | null>(null);
// an open to-do reloads when it's one of these
export const [repeatSet, setRepeatSet] = createSignal<string[]>([]);

export async function openRepeat(uids: string[], anchor: Element | null) {
  if (!uids.length) return;
  const current = (await api.detail(uids[0]))?.task.repeat;
  const r = anchor?.getBoundingClientRect();
  const x = r ? r.left : window.innerWidth / 2 - 136;
  const y = r ? r.bottom + 6 : 120;
  setRepeating({ uids, rule: decode(current), x: Math.max(8, Math.min(x, window.innerWidth - 280)), y });
}

export default function RepeatPicker() {
  const p = () => repeating()!;
  const [rule, setRule] = createSignal<Rule>(p().rule ?? { after: false, unit: "WEEK", every: 1, days: [], monthDay: "" });
  let box: HTMLDivElement | undefined;

  const change = (part: Partial<Rule>) => setRule((r) => ({ ...r, ...part }));
  const toggleDay = (d: number) => change({ days: rule().days.includes(d) ? rule().days.filter((x) => x !== d) : [...rule().days, d] });
  // the weekday menu needs a day picked, so it starts on the first one
  const pickMonthDay = (monthDay: MonthDay) => change({ monthDay, days: rule().days.length ? rule().days.slice(0, 1) : [week()[0]] });

  const set = async (r: Rule | null) => {
    await api.setRepeat(p().uids, r && encode(r));
    setRepeatSet(p().uids);
    setRepeating(null);
  };

  const onDown = (e: MouseEvent) => {
    if (box && !box.contains(e.target as Node)) setRepeating(null);
  };
  onSettled(() => {
    box?.focus();
    const timer = setTimeout(() => document.addEventListener("mousedown", onDown), 0);
    const r = box!.getBoundingClientRect();
    if (r.bottom > window.innerHeight - 8) box!.style.top = `${Math.max(8, window.innerHeight - r.height - 8)}px`;
    return () => {
      clearTimeout(timer);
      document.removeEventListener("mousedown", onDown);
    };
  });

  return (
    <Portal>
      <div
        class="popover repeat-picker"
        ref={(el) => (box = el)}
        tabindex={-1}
        style={{ left: `${p().x}px`, top: `${p().y}px` }}
        onKeyDown={(e) => {
          // or Escape closes the open to-do too
          e.stopPropagation();
          if (e.key === "Escape") setRepeating(null);
          else if (e.key === "Enter") (e.preventDefault(), set(rule()));
        }}
      >
        <div class="segmented">
          <button class={{ on: !rule().after }} onClick={() => change({ after: false })}>
            {t("onSchedule")}
          </button>
          <button class={{ on: rule().after }} onClick={() => change({ after: true })}>
            {t("afterCompletion")}
          </button>
        </div>
        <div class="every">
          {t("every")}
          <div class="stepper">
            <button disabled={rule().every <= 1} onClick={() => change({ every: rule().every - 1 })}>
              −
            </button>
            <span>{rule().every}</span>
            <button disabled={rule().every >= 99} onClick={() => change({ every: rule().every + 1 })}>
              +
            </button>
          </div>
        </div>
        <div class="segmented">
          <For each={units}>
            {(u) => (
              <button class={{ on: rule().unit === u }} onClick={() => change({ unit: u })}>
                {t(unitKeys[u][rule().every === 1 ? 0 : 1])}
              </button>
            )}
          </For>
        </div>
        <Show when={weekly(rule())}>
          <div class="weekdays">
            <For each={week()}>
              {(d) => (
                <button class={{ on: rule().days.includes(d) }} title={dayName(d, "long")} onClick={() => toggleDay(d)}>
                  {dayName(d, "narrow")}
                </button>
              )}
            </For>
          </div>
        </Show>
        <Show when={monthly(rule())}>
          <div class="month-day">
            <select onChange={(e) => pickMonthDay(e.currentTarget.value as MonthDay)}>
              <For each={monthDays}>
                {([m, key]) => (
                  <option value={m} selected={rule().monthDay === m}>
                    {t(key)}
                  </option>
                )}
              </For>
            </select>
            <Show when={onAWeekday(rule())}>
              <select onChange={(e) => change({ days: [Number(e.currentTarget.value)] })}>
                <For each={week()}>
                  {(d) => (
                    <option value={d} selected={rule().days[0] === d}>
                      {dayName(d, "long")}
                    </option>
                  )}
                </For>
              </select>
            </Show>
          </div>
        </Show>
        <div class="repeat-summary">
          <RepeatIcon size={13} />
          {summary(rule())}
        </div>
        <div class="repeat-buttons">
          <Show when={p().rule}>
            <button onClick={() => set(null)}>{t("stopRepeating")}</button>
          </Show>
          <button class="primary" onClick={() => set(rule())}>
            {t("set")}
          </button>
        </div>
      </div>
    </Portal>
  );
}
