import { createSignal, onCleanup, onMount, Show } from "solid-js";
import { api, TaskDetail } from "./api";
import { deadlineText, shortDay, todayString } from "./format";
import { t } from "./i18n";
import { ChecklistIcon, FlagIcon, MoonIcon, TagIcon, TodayIcon, SomedayIcon, CalendarIcon } from "./icons";
import { keep, setEditing } from "./state";
import { Checkbox } from "./TaskRow";
import Checklist from "./Checklist";
import Tags from "./Tags";
import { openPicker } from "./WhenPicker";

export default function TaskEditor(props: { uid: string }) {
  const [detail, setDetail] = createSignal<TaskDetail | null>(null);
  const [title, setTitle] = createSignal("");
  const [notes, setNotes] = createSignal("");
  const [addingItem, setAddingItem] = createSignal(false);
  const [editingTags, setEditingTags] = createSignal(false);
  let titleEl!: HTMLInputElement;
  let notesEl!: HTMLTextAreaElement;
  let saved = { title: "", notes: "" };

  const load = async () => {
    const d = await api.detail(props.uid);
    if (!d) return;
    setDetail(d);
    return d;
  };

  onMount(async () => {
    const d = await load();
    if (!d) return;
    saved = { title: d.task.title, notes: d.task.notes };
    setTitle(d.task.title);
    setNotes(d.task.notes);
    queueMicrotask(() => {
      grow();
      titleEl.focus();
      titleEl.setSelectionRange(titleEl.value.length, titleEl.value.length);
    });
  });

  const save = () => {
    if (title() !== saved.title) api.setTitle(props.uid, title());
    if (notes() !== saved.notes) api.setNotes(props.uid, notes());
    saved = { title: title(), notes: notes() };
  };

  onCleanup(() => {
    save();
    if (!title().trim() && !notes().trim() && !detail()?.checklist.length) api.deleteIfBlank(props.uid);
  });

  const grow = () => {
    notesEl.style.height = "auto";
    notesEl.style.height = notesEl.scrollHeight + "px";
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
          ref={titleEl}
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
      <textarea
        ref={notesEl}
        class="card-notes"
        rows={1}
        value={notes()}
        placeholder={t("notes")}
        onInput={(e) => {
          setNotes(e.currentTarget.value);
          grow();
        }}
        onBlur={save}
        onKeyDown={(e) => {
          if (e.key === "Escape") close();
        }}
      />
      <Show when={detail()}>
        {(d) => (
          <>
            <Checklist task={props.uid} items={d().checklist} adding={addingItem()} onDone={() => setAddingItem(false)} reload={load} />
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
                  <span class="badge" classList={{ due: tk().deadline! <= today }} onClick={(e) => openPicker("deadline", [props.uid], e.currentTarget)}>
                    <FlagIcon size={12} />
                    {t("deadlineOn", deadlineText(tk().deadline!))}
                  </span>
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
            <button title={t("checklist")} onClick={() => setAddingItem(true)}>
              <ChecklistIcon size={15} />
            </button>
          </Show>
          <Show when={!task()?.deadline}>
            <button title={t("deadline")} onClick={(e) => openPicker("deadline", [props.uid], e.currentTarget)}>
              <FlagIcon size={15} />
            </button>
          </Show>
        </div>
      </div>
    </div>
  );
}
