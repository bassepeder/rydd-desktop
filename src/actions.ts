import { api, TaskRow, When } from "./api";
import { addTaskHere, sectionOf, toggleTask } from "./ListView";
import { openPicker } from "./WhenPicker";
import { openRepeat } from "./RepeatPicker";
import { setFinder } from "./Finder";
import { editing, items, keep, selection, setEditing, setSelection, taskRows, view } from "./state";

export function selectedTasks(): TaskRow[] {
  const uids = editing() ? [editing()!] : selection();
  return taskRows().filter((r) => uids.includes(r.uid));
}

const uids = () => selectedTasks().map((r) => r.uid);

function rowElement(uid: string) {
  return document.querySelector(`[data-uid="${uid}"]`);
}

export function scrollTo(uid: string) {
  rowElement(uid)?.scrollIntoView({ block: "nearest" });
}

export function moveSelection(step: number, extend: boolean) {
  const all = items().map((i) => i.uid);
  if (!all.length) return;
  const current = selection();
  const last = current[current.length - 1];
  let index = last ? all.indexOf(last) + step : step > 0 ? 0 : all.length - 1;
  index = Math.max(0, Math.min(all.length - 1, index));
  const next = all[index];
  if (extend && current.length) {
    const from = all.indexOf(current[0]);
    const range = all.slice(Math.min(from, index), Math.max(from, index) + 1);
    setSelection(index >= from ? range : range.reverse());
  } else {
    setSelection([next]);
  }
  setEditing(null);
  scrollTo(next);
}

export function openSelected() {
  const rows = selectedTasks();
  if (rows.length === 1) setEditing(rows[0].uid);
}

export function complete(status: "COMPLETED" | "CANCELED" = "COMPLETED") {
  const rows = selectedTasks();
  if (!rows.length) return;
  const allDone = rows.every((r) => r.status === status);
  if (rows.length === 1 && !allDone) return toggleTask(rows[0]);
  keep(rows.map((r) => r.uid));
  api.setStatus(rows.map((r) => r.uid), allDone ? "OPEN" : status);
}

export function schedule(when: When | null) {
  if (uids().length) api.schedule(uids(), when);
}

export function pickWhen(mode: "when" | "deadline") {
  if (!uids().length) return;
  openPicker(mode, uids(), rowElement(uids()[0]));
}

export function pickRepeat() {
  if (uids().length) openRepeat(uids(), rowElement(uids()[0]));
}

export function moveSelectedTo() {
  if (uids().length) setFinder({ mode: "move", uids: uids() });
}

export function trashSelected() {
  if (view().kind === "trash") return;
  const ids = uids();
  if (!ids.length) return;
  const all = items().map((i) => i.uid);
  const after = all.filter((u) => !ids.includes(u) && all.indexOf(u) > all.indexOf(ids[ids.length - 1]))[0];
  setEditing(null);
  api.trash(ids).then(() => setSelection(after ? [after] : []));
}

export async function duplicateSelected() {
  if (!uids().length) return;
  const copies = await api.duplicate(uids());
  setSelection(copies);
}

export function newTodo() {
  addTaskHere();
}

export function moveSelected(step: number) {
  const rows = selectedTasks();
  if (rows.length !== 1) return;
  const row = rows[0];
  const section = sectionOf(row.uid);
  if (!section) return;
  const list = section.items.filter((i): i is TaskRow => i.type === "task");
  const i = list.findIndex((x) => x.uid === row.uid);
  const target = list[i + step];
  if (!target) return;
  const beyond = list[i + step * 2];
  const order = beyond ? (target.order + beyond.order) / 2 : target.order + step;
  api.reorder([[row.uid, order]], view().kind === "today");
}
