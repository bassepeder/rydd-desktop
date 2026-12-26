import { createEffect, createSignal, onSettled, Show } from "solid-js";
import { api, TaskDetail } from "./api";
import { deadlineText, shortDay, todayString } from "./format";
import { t } from "./i18n";
import { ChecklistIcon, FlagIcon, MoonIcon, RepeatIcon, TagIcon, TodayIcon, SomedayIcon, CalendarIcon } from "./icons";
import { keep, setEditing } from "./state";
import { Checkbox } from "./TaskRow";
import Checklist from "./Checklist";
import Tags from "./Tags";
import Notes from "./Notes";
import { openPicker } from "./WhenPicker";
import { decode, openRepeat, repeatSet, summary } from "./RepeatPicker";

export default function TaskEditor(props: { uid: string }) {
  const [detail, setDetail] = createSignal<TaskDetail | null>(null);
  const [title, setTitle] = createSignal("");
  const [notes, setNotes] = createSignal("");
  const [editingTags, setEditingTags] = createSignal(false);
  let titleEl: HTMLInputElement | undefined;
  let saved = { title: "", notes: "" };

  const load = async () => {
    const d = await api.detail(props.uid);
    if (!d) return;
    setDetail(d);
    return d;
  };

  createEffect(
    () => repeatSet(),
    (uids) => {
      if (uids.includes(props.uid)) load();
    },
  );

  onSettled(() => {
    load().then((d) => {
      if (!d) return;
      saved = { title: d.task.title, notes: d.task.notes };
      setTitle(d.task.title);
      setNotes(d.task.notes);
      requestAnimationFrame(() => {
        titleEl?.focus();
        titleEl?.setSelectionRange(titleEl.value.length, titleEl.value.length);
      });
    });
    return () => {
      save();
      if (!title().trim() && !notes().trim() && !detail()?.checklist.length) api.deleteIfBlank(props.uid);
    };
  });

  const addChecklist = async () => {
    const items = detail()?.checklist ?? [];
    const uid = items.length ? items[items.length - 1].uid : await api.addItem(props.uid, null, "");
    await load();
    requestAnimationFrame(() => document.querySelector<HTMLInputElement>(`.checklist input[data-uid="${uid}"]`)?.focus());
  };

  const save = () => {
    if (title() !== saved.title) api.setTitle(props.uid, title());
    if (notes() !== saved.notes) api.setNotes(props.uid, notes());
    saved = { title: title(), notes: notes() };
  };

  const close = () => setEditing(null);
  const withTime = (day: string, time: string | null) => (time ? t("whenAt", day, time.slice(0, 5)) : day);
  const task = () => detail()?.task;
  const today = todayString();

  return (
    <div class="card" data-uid={props.uid} onMouseDown={(e) => e.stopPropagation()}>
      <div class="card-title">
        <Checkbox
          status={task()?.status ?? "OPEN"}
          onToggle={() => {
            const next = task()?.status === "OPEN" ? "COMPLETED" : "OPEN";
            if (next !== "OPEN") keep([props.uid]);
            api.setStatus([props.uid], next).then(load);
          }}
        />
        <input
          ref={(el) => (titleEl = el)}
          value={title()}
          placeholder={t("newTodo")}
          onInput={(e) => setTitle(e.currentTarget.value)}
          onBlur={save}
          onKeyDown={(e) => {
            if (e.key === "Enter" || e.key === "Escape") {
              e.preventDefault();
              close();
            }
          }}
        />
      </div>
      <Notes
        class="card-notes"
        value={notes()}
        placeholder={t("notes")}
        onInput={setNotes}
        onBlur={save}
        onKeyDown={(e) => {
          if (e.key === "Escape") close();
        }}
      />
      <Show when={detail()}>
        {(d) => (
          <>
            <Checklist task={props.uid} items={d().checklist} reload={load} />
            <Show when={d().tags.length || editingTags()}>
              <Tags uid={props.uid} tags={d().tags} editing={editingTags()} onDone={() => setEditingTags(false)} reload={load} />
            </Show>
          </>
        )}
      </Show>
      <div class="card-footer">
        <div class="card-badges">
          <Show when={task()}>
            {(tk) => (
              <>
                <Show when={tk().start === "SOMEDAY"}>
                  <span class="badge" onClick={(e) => openPicker("when", [props.uid], e.currentTarget)}>
                    <SomedayIcon size={13} />
                    {t("someday")}
                  </span>
                </Show>
                <Show when={tk().start !== "SOMEDAY" && tk().startDate}>
                  <span class="badge" onClick={(e) => openPicker("when", [props.uid], e.currentTarget)}>
                    {tk().startDate! <= today ? tk().evening ? <MoonIcon size={13} /> : <TodayIcon size={13} /> : <CalendarIcon size={13} />}
                    {withTime(tk().startDate! <= today ? (tk().evening ? t("thisEvening") : t("today")) : shortDay(tk().startDate!), tk().reminder)}
                  </span>
                </Show>
                <Show when={tk().deadline}>
                  <span class={["badge", { due: tk().deadline! <= today }]} onClick={(e) => openPicker("deadline", [props.uid], e.currentTarget)}>
                    <FlagIcon size={12} />
                    {t("deadlineOn", deadlineText(tk().deadline!))}
                  </span>
                </Show>
                <Show when={decode(tk().repeat)}>
                  {(r) => (
                    <span class="badge" onClick={(e) => openRepeat([props.uid], e.currentTarget)}>
                      <RepeatIcon size={12} />
                      {summary(r())}
                    </span>
                  )}
                </Show>
              </>
            )}
          </Show>
        </div>
        <div class="card-actions">
          <Show when={!task()?.startDate && task()?.start !== "SOMEDAY"}>
            <button title={t("when")} onClick={(e) => openPicker("when", [props.uid], e.currentTarget)}>
              <CalendarIcon size={15} />
            </button>
          </Show>
          <Show when={!detail()?.tags.length}>
            <button title={t("tags")} onClick={() => setEditingTags(true)}>
              <TagIcon size={15} />
            </button>
          </Show>
          <Show when={!detail()?.checklist.length}>
            <button title={t("checklist")} onClick={addChecklist}>
              <ChecklistIcon size={15} />
            </button>
          </Show>
          <Show when={!task()?.deadline}>
            <button title={t("deadline")} onClick={(e) => openPicker("deadline", [props.uid], e.currentTarget)}>
              <FlagIcon size={15} />
            </button>
          </Show>
          <Show when={task() && !task()!.repeat && task()!.status === "OPEN"}>
            <button title={t("repeat")} onClick={(e) => openRepeat([props.uid], e.currentTarget)}>
              <RepeatIcon size={15} />
            </button>
          </Show>
        </div>
      </div>
    </div>
  );
}
