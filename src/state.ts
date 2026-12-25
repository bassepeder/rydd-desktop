import { t } from "./i18n";
import { createSignal, flush } from "solid-js";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api, Item, Section, SidebarData, TaskRow, View } from "./api";

export const [view, setViewSignal] = createSignal<View>({ kind: "today" });
export const [sidebar, setSidebar] = createSignal<SidebarData | null>(null);
export const [sections, setSections] = createSignal<Section[]>([]);
export const [selection, setSelection] = createSignal<string[]>([]);
export const [editing, setEditing] = createSignal<string | null>(null);
export const [showLater, setShowLater] = createSignal(false);
export const [showLogged, setShowLogged] = createSignal(false);
export const [windowFocused, setWindowFocused] = createSignal(document.hasFocus());
export const [tagFilter, setTagFilter] = createSignal<string | null>(null);

// "own" when the list itself is set to stay here, "area" when it's in an area that is
export function localness(kind: "project" | "area", uid: string): "own" | "area" | null {
  const side = sidebar();
  if (!side) return null;
  if (kind === "area") return side.areas.find((a) => a.uid === uid)?.local ? "own" : null;
  if (side.projects.find((p) => p.uid === uid)?.local) return "own";
  const area = side.areas.find((a) => a.projects.some((p) => p.uid === uid));
  if (area?.projects.find((p) => p.uid === uid)?.local) return "own";
  return area?.local ? "area" : null;
}

export const keepLabel = () => t(document.documentElement.classList.contains("mac") ? "keepOnMac" : "keepOnComputer");
export const onlyHereLabel = () => t(document.documentElement.classList.contains("mac") ? "onlyOnMac" : "onlyOnComputer");

// ticked off here, they stay until the list is left
let kept: string[] = [];

export function keep(uids: string[]) {
  kept = [...new Set([...kept, ...uids])];
}

export function sameView(a: View, b: View) {
  return a.kind === b.kind && ("uid" in a ? a.uid : null) === ("uid" in b ? b.uid : null);
}

let loading = 0;

export async function reload() {
  const ticket = ++loading;
  const v = view();
  const [side, list] = await Promise.all([api.sidebar(), api.list(v, kept, showLater(), showLogged())]);
  if (ticket !== loading) return;
  setSidebar(side);
  // Windows has no badge for it
  getCurrentWindow().setBadgeCount(side.due || undefined).catch(() => {});
  setSections(list);
  const present = new Set(list.flatMap((s) => s.items).map((i) => i.uid));
  setSelection((s) => s.filter((uid) => present.has(uid)));
}

export function setView(v: View): Promise<void> {
  if (sameView(v, view())) return Promise.resolve();
  kept = [];
  setShowLater(false);
  setShowLogged(false);
  setTagFilter(null);
  setEditing(null);
  setSelection([]);
  setViewSignal(v);
  flush();
  return reload();
}

export function items(): Item[] {
  return sections().flatMap((s) => s.items);
}

export function taskRows(): TaskRow[] {
  return items().filter((i): i is TaskRow => i.type === "task");
}

listen("changed", () => reload());

// so Today and the Dock count move on at midnight, also with the window closed
function atMidnight() {
  const now = new Date();
  const next = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1);
  setTimeout(() => {
    reload();
    atMidnight();
  }, next.getTime() - now.getTime() + 1000);
}
atMidnight();
