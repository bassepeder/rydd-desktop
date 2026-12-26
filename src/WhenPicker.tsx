import { createSignal, For, onSettled, Show } from "solid-js";
import { Portal } from "@solidjs/web";
import { invoke } from "@tauri-apps/api/core";
import { api, When } from "./api";
import { addDays, dayString, parseDay, shortDay, todayString } from "./format";
import { locale, t } from "./i18n";
import { MoonIcon, SomedayIcon, TodayIcon } from "./icons";

type Suggestion = { choice: When; time: string | null };

export type Picker = {
  mode: "when" | "deadline";
  uids: string[];
  project?: string;
  x: number;
  y: number;
  onPick?: (when: When | null, time: string | null) => void;
};

export const [picker, setPicker] = createSignal<Picker | null>(null);

export function openPicker(
  mode: Picker["mode"],
  uids: string[],
  anchor: Element | null,
  project?: string,
  onPick?: Picker["onPick"],
) {
  const r = anchor?.getBoundingClientRect();
  const x = r ? r.left : window.innerWidth / 2 - 120;
  const y = r ? r.bottom + 6 : 120;
  // stays inside a narrow window
  setPicker({ mode, uids, project, x: Math.max(8, Math.min(x, window.innerWidth - 244)), y, onPick });
}

export function firstDayOfWeek(): number {
  const region = (locale.split(/[-_]/)[1] || "").toUpperCase();
  return ["US", "CA", "MX", "BR", "JP", "KR", "TW", "IL", "PH"].includes(region) ? 0 : 1;
}

async function apply(p: Picker, value: When | null, time: string | null = null) {
  const reminder = time ? time.slice(0, 5) : null;
  if (p.onPick) {
    p.onPick(value, reminder);
  } else if (p.mode === "deadline") {
    const date = value && value.kind === "on" ? value.date : value ? todayString() : null;
    if (p.project) await api.projectDeadline(p.project, date);
    else await api.setDeadline(p.uids, date);
  } else if (p.project) {
    await api.scheduleProject(p.project, value);
  } else {
    await api.schedule(p.uids, value, reminder);
  }
  setPicker(null);
}

function label(s: Suggestion): string {
  const c = s.choice;
  const day = c.kind === "today" ? t("today") : c.kind === "evening" ? t("thisEvening") : c.kind === "someday" ? t("someday") : shortDay(c.date);
  const full = c.kind === "on" ? `${day} · ${new Intl.DateTimeFormat(locale, { weekday: "long", day: "numeric", month: "long" }).format(parseDay(c.date))}` : day;
  return s.time ? `${full}, ${s.time.slice(0, 5)}` : full;
}

function Calendar(props: { onPick: (date: string) => void; selected: () => string | null }) {
  const today = todayString();
  const start = parseDay(today);
  start.setDate(start.getDate() - ((start.getDay() - firstDayOfWeek() + 7) % 7));
  const days = Array.from({ length: 35 }, (_, i) => addDays(dayString(start), i));
  const names = Array.from({ length: 7 }, (_, i) =>
    new Intl.DateTimeFormat(locale, { weekday: "narrow" }).format(parseDay(days[i])),
  );
  return (
    <div class="calendar">
      <For each={names}>{(n) => <span class="weekday">{n}</span>}</For>
      <For each={days}>
        {(d) => (
          <button
            class={["day", { past: d < today, today: d === today, picked: props.selected() === d, first: d.endsWith("-01") }]}
            disabled={d < today}
            onClick={() => props.onPick(d)}
          >
            {d === today ? <TodayIcon size={13} /> : d.endsWith("-01") ? new Intl.DateTimeFormat(locale, { month: "short" }).format(parseDay(d)).replace(".", "") : parseDay(d).getDate()}
          </button>
        )}
      </For>
    </div>
  );
}

export default function WhenPicker() {
  const [text, setText] = createSignal("");
  const [suggestions, setSuggestions] = createSignal<Suggestion[]>([]);
  const [active, setActive] = createSignal(0);
  let input: HTMLInputElement | undefined;
  let box: HTMLDivElement | undefined;
  const p = () => picker()!;

  const onDown = (e: MouseEvent) => {
    if (box && !box.contains(e.target as Node)) setPicker(null);
  };
  onSettled(() => {
    input?.focus();
    const timer = setTimeout(() => document.addEventListener("mousedown", onDown), 0);
    const r = box!.getBoundingClientRect();
    if (r.bottom > window.innerHeight - 8) box!.style.top = `${Math.max(8, window.innerHeight - r.height - 8)}px`;
    if (r.right > window.innerWidth - 8) box!.style.left = `${Math.max(8, window.innerWidth - r.width - 8)}px`;
    return () => {
      clearTimeout(timer);
      document.removeEventListener("mousedown", onDown);
    };
  });

  const search = async (value: string) => {
    setText(value);
    setActive(0);
    if (!value.trim()) return setSuggestions([]);
    let found = await invoke<Suggestion[]>("parse_dates", { text: value });
    if (p().mode === "deadline") found = found.filter((s) => s.choice.kind === "on" || s.choice.kind === "today");
    setSuggestions(found);
  };

  const pick = (w: When | null, time: string | null = null) => apply(p(), w, time);

  return (
    <Portal>
      <div class="popover when-picker" ref={(el) => (box = el)} style={{ left: `${p().x}px`, top: `${p().y}px` }}>
        <input
          ref={(el) => (input = el)}
          class="popover-search"
          autocorrect="off"
          autocapitalize="off"
          spellcheck={false}
          placeholder={p().mode === "when" ? t("when") : t("deadline")}
          value={text()}
          onInput={(e) => search(e.currentTarget.value)}
          onKeyDown={(e) => {
            const list = suggestions();
            if (e.key === "Escape") setPicker(null);
            else if (e.key === "ArrowDown") (e.preventDefault(), setActive((a) => Math.min(a + 1, list.length - 1)));
            else if (e.key === "ArrowUp") (e.preventDefault(), setActive((a) => Math.max(a - 1, 0)));
            else if (e.key === "Enter" && list[active()]) (e.preventDefault(), pick(list[active()].choice, list[active()].time));
          }}
        />
        <Show
          when={text().trim()}
          fallback={
            <>
              <Show when={p().mode === "when"}>
                <button class="option" onClick={() => pick({ kind: "today" })}>
                  <TodayIcon size={14} />
                  {t("today")}
                </button>
                <button class="option" onClick={() => pick({ kind: "evening" })}>
                  <MoonIcon size={14} />
                  {t("thisEvening")}
                </button>
              </Show>
              <Calendar onPick={(date) => pick({ kind: "on", date })} selected={() => null} />
              <Show when={p().mode === "when"}>
                <button class="option" onClick={() => pick({ kind: "someday" })}>
                  <SomedayIcon size={14} />
                  {t("someday")}
                </button>
              </Show>
              <button class="clear" onClick={() => pick(null)}>
                {t("clear")}
              </button>
            </>
          }
        >
          <div class="suggestions">
            <For each={suggestions()} fallback={<div class="nothing">{t("noDates")}</div>}>
              {(s, i) => (
                <button class={["option", { active: i() === active() }]} onMouseEnter={() => setActive(i())} onClick={() => pick(s.choice, s.time)}>
                  {label(s)}
                </button>
              )}
            </For>
          </div>
        </Show>
      </div>
    </Portal>
  );
}
