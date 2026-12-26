import { flush } from "solid-js";
import { listen } from "@tauri-apps/api/event";
import { CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu } from "@tauri-apps/api/menu";
import { api, Destination, Item, TaskRow, View } from "./api";
import { complete, duplicateSelected, moveSelectedTo, newTodo, pickRepeat, pickWhen, schedule, selectedTasks, trashSelected } from "./actions";
import { t } from "./i18n";
import { newArea, newProject } from "./Sidebar";
import { openPicker } from "./WhenPicker";
import { openRepeat } from "./RepeatPicker";
import { setFinder } from "./Finder";
import { toggleSidebar } from "./frame";
import { followUndo } from "./undo";
import { editing, selection, setEditing, setSelection, setTagFilter, setView, sidebar, tagFilter, view, localness, keepLabel } from "./state";

const go: Record<string, View> = {
  "go-inbox": { kind: "inbox" },
  "go-today": { kind: "today" },
  "go-upcoming": { kind: "upcoming" },
  "go-anytime": { kind: "anytime" },
  "go-someday": { kind: "someday" },
  "go-logbook": { kind: "logbook" },
};

async function newHeading() {
  const v = view();
  if (v.kind !== "project") return;
  await api.addHeading(v.uid, "", null);
  requestAnimationFrame(() => {
    const inputs = document.querySelectorAll<HTMLInputElement>(".heading-title input");
    inputs[inputs.length - 1]?.focus();
  });
}

function here(): Destination {
  const v = view();
  if (v.kind === "project") return { kind: "project", uid: v.uid };
  if (v.kind === "area") return { kind: "area", uid: v.uid };
  return { kind: "inbox" };
}

const actions: Record<string, () => unknown> = {
  "new-todo": newTodo,
  "new-heading": newHeading,
  "new-project": () => newProject(view().kind === "area" ? (view() as { uid: string }).uid : null),
  "new-area": newArea,
  duplicate: duplicateSelected,
  delete: trashSelected,
  complete: () => complete("COMPLETED"),
  cancel: () => complete("CANCELED"),
  today: () => schedule({ kind: "today" }),
  evening: () => schedule({ kind: "evening" }),
  anytime: () => schedule(null),
  someday: () => schedule({ kind: "someday" }),
  when: () => pickWhen("when"),
  deadline: () => pickWhen("deadline"),
  repeat: pickRepeat,
  move: moveSelectedTo,
  find: () => setFinder({ mode: "find", text: "" }),
  "toggle-sidebar": toggleSidebar,
  "add-issue": () => setFinder({ mode: "issues", destination: here() }),
  print: api.printList,
};

listen<string>("menu", (e) => {
  if (go[e.payload]) return setView(go[e.payload]);
  actions[e.payload]?.();
});
followUndo(true);

const item = (text: string, action: () => unknown, enabled = true) => MenuItem.new({ text, action, enabled });
const sep = () => PredefinedMenuItem.new({ item: "Separator" });

async function moveMenu(uids: string[]) {
  const side = sidebar();
  const entries = [await item(t("inbox"), () => api.moveTasks(uids, { kind: "inbox" }))];
  for (const p of side?.projects ?? []) entries.push(await item(p.title || t("newProject"), () => api.moveTasks(uids, { kind: "project", uid: p.uid })));
  for (const a of side?.areas ?? []) {
    entries.push(await item(a.title || t("newArea"), () => api.moveTasks(uids, { kind: "area", uid: a.uid })));
    for (const p of a.projects) entries.push(await item(`   ${p.title || t("newProject")}`, () => api.moveTasks(uids, { kind: "project", uid: p.uid })));
  }
  return Submenu.new({ text: t("moveTo"), items: entries });
}

async function toProject(made: Promise<string | null>) {
  const uid = await made;
  if (uid) setView({ kind: "project", uid });
}

export async function rowMenu(row: Item) {
  if (!selection().includes(row.uid)) setSelection([row.uid]);
  if (editing() && editing() !== row.uid) setEditing(null);
  flush();
  if (row.type === "project") return projectMenu(row.uid);
  const rows = selectedTasks();
  const uids = rows.map((r) => r.uid);
  if (view().kind === "trash") {
    const menu = await Menu.new({ items: [await item(t("putBack"), () => api.restore(uids))] });
    return menu.popup();
  }
  const done = rows.every((r: TaskRow) => r.status !== "OPEN");
  const anchor = document.querySelector(`[data-uid="${row.uid}"]`);
  const menu = await Menu.new({
    items: [
      await item(t("today"), () => schedule({ kind: "today" })),
      await item(t("thisEvening"), () => schedule({ kind: "evening" })),
      await item(t("someday"), () => schedule({ kind: "someday" })),
      await item(`${t("when")}…`, () => openPicker("when", uids, anchor)),
      await item(`${t("deadline")}…`, () => openPicker("deadline", uids, anchor)),
      await item(`${t("repeat")}…`, () => openRepeat(uids, anchor), !done),
      await sep(),
      await item(done ? t("markOpen") : t("complete"), () => complete("COMPLETED")),
      await item(t("cancelTask"), () => complete("CANCELED"), !done),
      await sep(),
      await moveMenu(uids),
      await item(t("duplicate"), duplicateSelected),
      await item(t("convertToProject"), () => toProject(api.taskToProject(row.uid)), rows.length === 1 && !done),
      await sep(),
      await item(t("delete"), trashSelected),
    ],
  });
  menu.popup();
}

export async function projectMenu(uid: string) {
  const anchor = document.querySelector(`[data-drop="project:${uid}"]`) ?? document.querySelector(".list-title");
  const areas = sidebar()?.areas ?? [];
  const menu = await Menu.new({
    items: [
      await item(t("completeProject"), async () => {
        await api.completeProject(uid, "COMPLETED");
        if (view().kind === "project") setView({ kind: "logbook" });
      }),
      await item(`${t("when")}…`, () => openPicker("when", [], anchor, uid)),
      await item(`${t("deadline")}…`, () => openPicker("deadline", [], anchor, uid)),
      await Submenu.new({
        text: t("moveTo"),
        items: [
          await item(t("noArea"), () => api.moveProject(uid, null)),
          ...(await Promise.all(areas.map((a) => item(a.title || t("newArea"), () => api.moveProject(uid, a.uid))))),
        ],
      }),
      await sep(),
      await CheckMenuItem.new({
        text: keepLabel(),
        checked: localness("project", uid) !== null,
        enabled: localness("project", uid) !== "area",
        action: () => api.setProjectLocal(uid, localness("project", uid) === null),
      }),
      await sep(),
      await item(t("deleteProject"), async () => {
        await api.trashProject(uid);
        if (view().kind === "project") setView({ kind: "anytime" });
      }),
    ],
  });
  menu.popup();
}

export async function areaMenu(uid: string) {
  const menu = await Menu.new({
    items: [
      await item(t("newProject"), () => newProject(uid)),
      await sep(),
      await CheckMenuItem.new({
        text: keepLabel(),
        checked: localness("area", uid) !== null,
        action: () => api.setAreaLocal(uid, localness("area", uid) === null),
      }),
      await sep(),
      await item(t("deleteArea"), async () => {
        await api.deleteArea(uid);
        if (view().kind === "area") setView({ kind: "anytime" });
      }),
    ],
  });
  menu.popup();
}

export async function headingMenu(uid: string) {
  const menu = await Menu.new({
    items: [
      await item(t("convertToProject"), () => toProject(api.headingToProject(uid))),
      await item(t("deleteHeading"), () => api.deleteHeading(uid)),
    ],
  });
  menu.popup();
}

export async function tagMenu(tag: string, rename: () => void) {
  const menu = await Menu.new({
    items: [
      await item(t("renameTag"), rename),
      await item(t("deleteTag"), async () => {
        if (tagFilter() === tag) setTagFilter(null);
        await api.deleteTag(tag);
      }),
    ],
  });
  menu.popup();
}

export async function newListMenu() {
  const menu = await Menu.new({
    items: [await item(t("newProject"), () => newProject()), await item(t("newArea"), newArea)],
  });
  menu.popup();
}
