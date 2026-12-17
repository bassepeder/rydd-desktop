import { createSignal, For, onSettled, Show } from "solid-js";
import { render } from "@solidjs/web";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";
import { api, When } from "./api";
import { deadlineText, shortDay } from "./format";
import { t } from "./i18n";
import { CalendarIcon, FlagIcon, InboxIcon, MoonIcon, SomedayIcon, TagIcon, TodayIcon } from "./icons";
import WhenPicker, { openPicker, picker } from "./WhenPicker";
import { followUndo } from "./undo";
import "./styles/base.scss";
import "./styles/popover.scss";
import "./styles/quick.scss";

const mac = navigator.userAgent.includes("Mac");
if (mac) document.documentElement.classList.add("mac");
// room for the shadow, same as in quick.rs and quick.scss
const edge = mac ? 0 : 16;
if ((window as any).__RYDD_GLASS__) document.documentElement.classList.add("glass");
invoke<string | null>("accent_color").then((rgb) => rgb && document.documentElement.style.setProperty("--accent-rgb", rgb));
document.addEventListener("contextmenu", (e) => e.preventDefault());
followUndo(false);

function whenLabel(w: When) {
  return w.kind === "today" ? t("today") : w.kind === "evening" ? t("thisEvening") : w.kind === "someday" ? t("someday") : shortDay(w.date);
}

function Quick() {
  const [title, setTitle] = createSignal("");
  const [notes, setNotes] = createSignal("");
  const [when, setWhen] = createSignal<When | null>(null);
  const [deadline, setDeadline] = createSignal<string | null>(null);
  const [reminder, setReminder] = createSignal<string | null>(null);
  const [tags, setTags] = createSignal<string[]>([]);
  const [tagText, setTagText] = createSignal<string | null>(null);
  const [shown, setShown] = createSignal(false);
  let titleEl: HTMLInputElement | undefined;
  let box: HTMLDivElement | undefined;
  const win = getCurrentWindow();

  const fit = () =>
    requestAnimationFrame(() => {
      const pop = document.querySelector(".popover")?.getBoundingClientRect();
      const height = Math.max((box?.scrollHeight ?? 132) + 2 * edge, pop ? pop.bottom + 10 : 0);
      win.setSize(new LogicalSize(560 + 2 * edge, Math.ceil(height)));
    });

  const reset = () => {
    setTitle("");
    setNotes("");
    setWhen(null);
    setDeadline(null);
    setReminder(null);
    setTags([]);
    setTagText(null);
  };

  const close = () => {
    reset();
    invoke("close_quick");
  };

  const save = async () => {
    if (!title().trim() && !notes().trim()) return close();
    await api.addTask({ title: title(), notes: notes(), when: when(), reminder: reminder(), deadline: deadline(), tags: tags(), destination: { kind: "inbox" } });
    close();
  };

  onSettled(() => {
    const off = listen("quick-shown", () => {
      titleEl?.focus();
      fit();
      requestAnimationFrame(() => setShown(true));
    });
    const offHide = listen("quick-hide", () => setShown(false));
    titleEl?.focus();
    fit();
    requestAnimationFrame(() => setShown(true));
    return () => {
      off.then((f) => f());
      offHide.then((f) => f());
    };
  });

  const keys = (e: KeyboardEvent) => {
    if (picker()) return;
    if (e.key === "Escape") close();
    if (e.key === "Enter" && (e.metaKey || e.target === titleEl)) {
      e.preventDefault();
      save();
    }
  };

  const pick = (mode: "when" | "deadline", anchor: Element) => {
    openPicker(mode, [], anchor, undefined, (w, time) => {
      if (mode === "when") {
        setWhen(w);
        setReminder(time);
      }
      else setDeadline(w && w.kind === "on" ? w.date : null);
      fit();
      titleEl?.focus();
    });
    fit();
  };

  return (
    <div class={{ "quick-panel": true, shown: shown() }} ref={(el) => (box = el)} onKeyDown={keys}>
      <input ref={(el) => (titleEl = el)} class="quick-title" placeholder={t("newTodo")} value={title()} onInput={(e) => setTitle(e.currentTarget.value)} />
      <textarea
        class="quick-notes"
        rows={2}
        placeholder={t("notes")}
        value={notes()}
        onInput={(e) => setNotes(e.currentTarget.value)}
      />
      <Show when={tags().length || tagText() !== null}>
        <div class="quick-tags">
          <For each={tags()}>{(tag) => <span class="tag-pill">{tag}</span>}</For>
          <Show when={tagText() !== null}>
            <input
              class="quick-tag-input"
              autocorrect="off"
              spellcheck={false}
              placeholder={t("addTag")}
              value={tagText() ?? ""}
              ref={(el) => requestAnimationFrame(() => el.focus())}
              onInput={(e) => setTagText(e.currentTarget.value)}
              onKeyDown={(e) => {
                e.stopPropagation();
                if (e.key === "Enter" && tagText()?.trim()) {
                  setTags([...tags(), tagText()!.trim()]);
                  setTagText("");
                } else if (e.key === "Enter" || e.key === "Escape") {
                  setTagText(null);
                  titleEl?.focus();
                }
              }}
            />
          </Show>
        </div>
      </Show>
      <div class="quick-footer">
        <span class="quick-dest">
          <InboxIcon size={14} />
          {t("inbox")}
        </span>
        <span class="spacer" />
        <Show when={when()}>
          {(w) => (
            <button class="quick-chip" onClick={(e) => pick("when", e.currentTarget)}>
              {w().kind === "today" ? <TodayIcon size={12} /> : w().kind === "evening" ? <MoonIcon size={12} /> : w().kind === "someday" ? <SomedayIcon size={12} /> : <CalendarIcon size={12} />}
              {reminder() ? t("whenAt", whenLabel(w()), reminder()!) : whenLabel(w())}
            </button>
          )}
        </Show>
        <Show when={deadline()}>
          {(d) => (
            <button class="quick-chip" onClick={(e) => pick("deadline", e.currentTarget)}>
              <FlagIcon size={12} />
              {deadlineText(d())}
            </button>
          )}
        </Show>
        <Show when={!when()}>
          <button class="quick-icon" title={t("when")} onClick={(e) => pick("when", e.currentTarget)}>
            <CalendarIcon size={15} />
          </button>
        </Show>
        <button class="quick-icon" title={t("tags")} onClick={() => (setTagText(""), fit())}>
          <TagIcon size={15} />
        </button>
        <Show when={!deadline()}>
          <button class="quick-icon" title={t("deadline")} onClick={(e) => pick("deadline", e.currentTarget)}>
            <FlagIcon size={15} />
          </button>
        </Show>
      </div>
      <Show when={picker()}>
        <WhenPicker />
      </Show>
    </div>
  );
}

render(() => <Quick />, document.getElementById("root")!);
