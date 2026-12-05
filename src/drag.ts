import { flush } from "solid-js";
import { api, Section, TaskRow, When } from "./api";
import { selectedTasks } from "./actions";
import { sections, setSelection, view } from "./state";

type Target = { kind: "list"; section: Section; index: number } | { kind: "sidebar"; drop: string };

const crossSections = new Set(["today", "project", "upcoming"]);

export function startDrag(e: PointerEvent, row: TaskRow) {
  if (e.button !== 0 || e.metaKey || e.shiftKey) return;
  const source = e.currentTarget as HTMLElement;
  const scroller = source.closest(".list-scroll") as HTMLElement;
  const startX = e.clientX;
  const startY = e.clientY;
  let ghost: HTMLElement | null = null;
  let line: HTMLElement | null = null;
  let target: Target | null = null;
  let lit: Element | null = null;
  let scrollTimer = 0;
  let lastY = startY;
  const from = sections().find((s) => s.items.some((i) => i.uid === row.uid));
  let moving: string[] = [];

  const begin = () => {
    const r = source.getBoundingClientRect();
    ghost = source.cloneNode(true) as HTMLElement;
    ghost.classList.add("drag-ghost");
    ghost.style.width = `${r.width}px`;
    ghost.style.left = `${r.left}px`;
    ghost.style.top = `${r.top}px`;
    if (!selectedTasks().some((t) => t.uid === row.uid)) setSelection([row.uid]);
    flush();
    moving = selectedTasks().map((t) => t.uid);
    if (moving.length > 1) {
      const count = document.createElement("span");
      count.className = "drag-count";
      count.textContent = String(moving.length);
      ghost.appendChild(count);
      ghost.classList.add("many");
    }
    document.body.appendChild(ghost);
    for (const el of scroller.querySelectorAll<HTMLElement>(".row[data-uid]")) {
      if (moving.includes(el.dataset.uid!)) el.classList.add("dragging");
    }
    line = document.createElement("div");
    line.className = "drop-line";
    scroller.appendChild(line);
  };

  const findTarget = (x: number, y: number): Target | null => {
    const hit = document.elementFromPoint(x, y)?.closest("[data-drop]");
    if (hit) return { kind: "sidebar", drop: hit.getAttribute("data-drop")! };
    const list = scroller.getBoundingClientRect();
    if (x < list.left || x > list.right) return null;
    let best = null as { section: Section; index: number; y: number } | null;
    for (const el of scroller.querySelectorAll<HTMLElement>("section[data-key]")) {
      const section = sections().find((s) => s.key === el.dataset.key);
      if (!section) continue;
      if (!crossSections.has(view().kind) && section !== from) continue;
      if (section.header && (section.header.kind === "later" || section.header.kind === "logged")) continue;
      const rows = [...el.querySelectorAll<HTMLElement>(":scope > .row")];
      const top = (el.querySelector(":scope > .row, :scope > .section-title, :scope > .day-title, :scope > .heading-title") ?? el).getBoundingClientRect();
      const consider = (index: number, at: number) => {
        if (!best || Math.abs(at - y) < Math.abs(best.y - y)) best = { section, index, y: at };
      };
      if (!rows.length) consider(0, top.bottom);
      rows.forEach((r, i) => {
        const b = r.getBoundingClientRect();
        consider(i, b.top);
        consider(i + 1, b.bottom);
      });
    }
    const found = best as { section: Section; index: number; y: number } | null;
    return found ? { kind: "list", section: found.section, index: found.index } : null;
  };

  const show = () => {
    lit?.classList.remove("drop-target");
    lit = null;
    line!.style.display = "none";
    if (!target) return;
    if (target.kind === "sidebar") {
      lit = document.querySelector(`[data-drop="${target.drop}"]`);
      lit?.classList.add("drop-target");
      return;
    }
    const el = scroller.querySelector<HTMLElement>(`section[data-key="${CSS.escape(target.section.key)}"]`)!;
    const rows = [...el.querySelectorAll<HTMLElement>(":scope > .row")];
    const s = scroller.getBoundingClientRect();
    const anchor = rows[target.index] ?? rows[rows.length - 1];
    const y = anchor
      ? (rows[target.index] ? anchor.getBoundingClientRect().top : anchor.getBoundingClientRect().bottom)
      : (el.lastElementChild ?? el).getBoundingClientRect().bottom;
    line!.style.display = "block";
    line!.style.top = `${y - s.top + scroller.scrollTop - 1}px`;
  };

  const autoScroll = () => {
    const r = scroller.getBoundingClientRect();
    const speed = lastY < r.top + 40 ? -8 : lastY > r.bottom - 40 ? 8 : 0;
    if (speed) scroller.scrollTop += speed;
    scrollTimer = requestAnimationFrame(autoScroll);
  };

  const move = (ev: PointerEvent) => {
    if (!ghost) {
      if (Math.hypot(ev.clientX - startX, ev.clientY - startY) < 5) return;
      begin();
      scrollTimer = requestAnimationFrame(autoScroll);
    }
    lastY = ev.clientY;
    ghost!.style.transform = `translate(${ev.clientX - startX}px, ${ev.clientY - startY}px)`;
    target = findTarget(ev.clientX, ev.clientY);
    show();
  };

  const end = () => {
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", end);
    cancelAnimationFrame(scrollTimer);
    if (!ghost) return;
    ghost.remove();
    line?.remove();
    lit?.classList.remove("drop-target");
    for (const el of scroller.querySelectorAll(".row.dragging")) el.classList.remove("dragging");
    if (target) drop(moving, target);
  };

  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", end);
}

async function drop(all: string[], target: Target) {
  if (target.kind === "sidebar") {
    const [kind, uid] = target.drop.split(":");
    const when: Record<string, When | null> = { today: { kind: "today" }, anytime: null, someday: { kind: "someday" } };
    if (kind in when) return api.schedule(all, when[kind]);
    if (kind === "inbox") return api.moveTasks(all, { kind: "inbox" });
    if (kind === "project" || kind === "area") return api.moveTasks(all, { kind, uid });
    if (kind === "logbook") return api.setStatus(all, "COMPLETED");
    if (kind === "trash") return api.trash(all);
    return;
  }
  const v = view().kind;
  const list = target.section.items.filter((i): i is TaskRow => i.type === "task");
  const before = list.slice(0, target.index).filter((r) => !all.includes(r.uid));
  const after = list.slice(target.index).filter((r) => !all.includes(r.uid));
  const prev = before[before.length - 1]?.order;
  const next = after[0]?.order;
  const n = all.length;
  const orders = all.map((uid, i): [string, number] => [
    uid,
    prev !== undefined && next !== undefined ? prev + ((next - prev) * (i + 1)) / (n + 1) : prev !== undefined ? prev + i + 1 : next !== undefined ? next - (n - i) : i,
  ]);
  const header = target.section.header;
  if (v === "today") return api.reorder(orders, true, header?.kind === "evening");
  if (v === "project") return api.reorder(orders, false, undefined, header?.kind === "heading" ? header.uid : null);
  const day = v === "upcoming" && header?.kind === "day" ? header.date : undefined;
  return api.reorder(orders, false, undefined, undefined, day);
}
