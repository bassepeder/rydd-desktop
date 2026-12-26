import { createEffect, createMemo, createSignal, flush, For, Match, onSettled, Show, Switch } from "solid-js";
import type { JSX } from "@solidjs/web";
import { api, CalendarEvent, Destination, Header, NewTask, Project, ProjectRow, Section, TaskRow } from "./api";
import { addDays, capital, formatMonth, formatMonthYear, formatWeekday, parseDay, todayString } from "./format";
import { t, Key } from "./i18n";
import {
  AnytimeIcon,
  AreaIcon,
  ArrowIcon,
  CalendarIcon,
  HeadingIcon,
  InboxIcon,
  LaptopIcon,
  LogbookIcon,
  MoonIcon,
  MoreIcon,
  PlusIcon,
  ProjectIcon,
  SearchIcon,
  SomedayIcon,
  TodayIcon,
  TrashIcon,
  UpcomingIcon,
} from "./icons";
import {
  editing,
  events,
  items,
  keep,
  localness,
  onlyHereLabel,
  reload,
  sections,
  selection,
  setEditing,
  setSelection,
  setShowLater,
  setShowLogged,
  setTagFilter,
  setView,
  sidebar,
  tagFilter,
  taskRows,
  view,
} from "./state";
import TaskRowView from "./TaskRow";
import TaskEditor from "./TaskEditor";
import Notes from "./Notes";
import { startDrag } from "./drag";
import { headingMenu, projectMenu, areaMenu, rowMenu, tagMenu } from "./menu";
import { moveSelectedTo, pickWhen, selectedTasks } from "./actions";
import { setFinder } from "./Finder";

const builtIn: Record<string, { key: Key; icon: (p: { size?: number }) => JSX.Element; empty: Key }> = {
  inbox: { key: "inbox", icon: InboxIcon, empty: "emptyInbox" },
  today: { key: "today", icon: TodayIcon, empty: "emptyToday" },
  upcoming: { key: "upcoming", icon: UpcomingIcon, empty: "emptyUpcoming" },
  anytime: { key: "anytime", icon: AnytimeIcon, empty: "emptyAnytime" },
  someday: { key: "someday", icon: SomedayIcon, empty: "emptySomeday" },
  logbook: { key: "logbook", icon: LogbookIcon, empty: "emptyLogbook" },
  trash: { key: "trash", icon: TrashIcon, empty: "emptyTrash" },
};

export function toggleTask(row: TaskRow) {
  const next = row.status === "OPEN" ? "COMPLETED" : "OPEN";
  if (next !== "OPEN") keep([row.uid]);
  api.setStatus([row.uid], next);
}

export function sectionOf(uid: string): Section | undefined {
  return sections().find((s) => s.items.some((i) => i.uid === uid));
}

export function newTaskHere(after?: string | null): NewTask {
  const v = view();
  const task: NewTask = { title: "" };
  const dest = (d: Destination) => (task.destination = d);
  switch (v.kind) {
    case "inbox":
      dest({ kind: "inbox" });
      break;
    case "today":
      task.when = { kind: "today" };
      break;
    case "upcoming":
      task.when = { kind: "on", date: addDays(todayString(), 1) };
      break;
    case "anytime":
      dest({ kind: "nowhere" });
      break;
    case "someday":
      task.when = { kind: "someday" };
      break;
    case "project":
      dest({ kind: "project", uid: v.uid });
      break;
    case "area":
      dest({ kind: "area", uid: v.uid });
      break;
    default:
      dest({ kind: "inbox" });
  }
  task.inToday = v.kind === "today";
  const anchor = after ? sectionOf(after) : undefined;
  if (after && anchor) {
    const list = anchor.items;
    const i = list.findIndex((x) => x.uid === after);
    const row = list[i];
    const next = list[i + 1];
    if (row.type === "task") {
      task.order = next && next.type === "task" ? (row.order + next.order) / 2 : row.order + 1;
      if (v.kind === "project" && row.heading) dest({ kind: "heading", uid: row.heading });
      if (v.kind === "today" && row.evening) task.when = { kind: "evening" };
    }
  } else {
    const first = items().find((i): i is TaskRow => i.type === "task");
    if (first) task.order = first.order - 1;
  }
  return task;
}

export async function addTaskHere(after?: string | null) {
  const v = view().kind;
  if (v === "logbook" || v === "trash") setView({ kind: "inbox" });
  const uid = await api.addTask(newTaskHere(after ?? selection().slice(-1)[0]));
  setSelection([uid]);
  setEditing(uid);
}

function select(uid: string, e: MouseEvent) {
  if (editing() && editing() !== uid) setEditing(null);
  const current = selection();
  if (e.metaKey) {
    setSelection(current.includes(uid) ? current.filter((u) => u !== uid) : [...current, uid]);
  } else if (e.shiftKey && current.length) {
    const all = items().map((i) => i.uid);
    const from = all.indexOf(current[0]);
    const to = all.indexOf(uid);
    setSelection(all.slice(Math.min(from, to), Math.max(from, to) + 1));
  } else {
    setSelection([uid]);
  }
}

function SectionHeader(props: { header: Header }) {
  const as = <K extends Header["kind"]>(kind: K) =>
    props.header.kind === kind ? (props.header as Extract<Header, { kind: K }>) : false;
  return (
    <Switch>
      <Match when={as("evening")}>
        <div class="section-title evening">
          <MoonIcon size={14} />
          {t("thisEvening")}
        </div>
      </Match>
      <Match when={as("day")}>
        {(d) => {
          const tomorrow = d().date === addDays(todayString(), 1);
          return (
            <div class="day-title">
              <span class="day-number">{parseDay(d().date).getDate()}</span>
              <span>{tomorrow ? t("tomorrow") : capital(formatWeekday(d().date))}</span>
            </div>
          );
        }}
      </Match>
      <Match when={as("restOfMonth")}>
        {(d) => <div class="day-title">{t("restOf", formatMonth(d().date))}</div>}
      </Match>
      <Match when={as("month")}>{(d) => <div class="day-title">{formatMonth(d().date)}</div>}</Match>
      <Match when={as("year")}>{(d) => <div class="day-title">{d().year}</div>}</Match>
      <Match when={as("loggedDay")}>
        {(d) => <div class="section-title">{d().date === todayString() ? t("today") : t("yesterday")}</div>}
      </Match>
      <Match when={as("loggedMonth")}>
        {(d) => <div class="section-title">{formatMonthYear(d().date)}</div>}
      </Match>
      <Match when={as("project")}>
        {(p) => (
          <div class="section-title link" onClick={() => setView({ kind: "project", uid: p().uid })}>
            <ProjectIcon progress={p().progress} size={14} />
            {p().title || t("newProject")}
          </div>
        )}
      </Match>
      <Match when={as("area")}>
        {(a) => (
          <div class="section-title link" onClick={() => setView({ kind: "area", uid: a().uid })}>
            <AreaIcon size={15} />
            {a().title || t("newArea")}
          </div>
        )}
      </Match>
      <Match when={as("heading")}>{(hd) => <HeadingTitle uid={hd().uid} title={hd().title} />}</Match>
      <Match when={as("later")}>
        {(l) => (
          <button class="show-more" onClick={() => {
              setShowLater(!l().open);
              flush();
              reload();
            }}>
            {l().open ? t("hideLater") : t(l().count == 1 ? "showLaterOne" : "showLater", l().count)}
          </button>
        )}
      </Match>
      <Match when={as("logged")}>
        {(l) => (
          <button class="show-more" onClick={() => {
              setShowLogged(!l().open);
              flush();
              reload();
            }}>
            {l().open ? t("hideLogged") : t(l().count == 1 ? "showLoggedOne" : "showLogged", l().count)}
          </button>
        )}
      </Match>
    </Switch>
  );
}

function HeadingTitle(props: { uid: string; title: string }) {
  let input: HTMLInputElement | undefined;
  const [value, setValue] = createSignal(() => props.title);
  const save = () => {
    if (value() !== props.title) api.renameHeading(props.uid, value());
  };
  return (
    <div class="heading-title">
      <input
        ref={(el) => (input = el)}
        value={value()}
        placeholder={t("newHeading")}
        onInput={(e) => setValue(e.currentTarget.value)}
        onBlur={save}
        onKeyDown={(e) => {
          if (e.key === "Enter" || e.key === "Escape") input?.blur();
        }}
      />
      <button class="more" onClick={() => headingMenu(props.uid)}>
        <MoreIcon size={16} />
      </button>
    </div>
  );
}

function ProjectRowView(props: { item: ProjectRow }) {
  return (
    <div class="row-content project-row" onDblClick={() => setView({ kind: "project", uid: props.item.uid })}>
      <ProjectIcon progress={props.item.progress} size={16} color={props.item.status === "OPEN" ? undefined : "var(--text-3)"} />
      <span class={["row-title", { untitled: !props.item.title }]}>
        {props.item.title || t("newProject")}
      </span>
    </div>
  );
}

function ListTitle(props: { project: Project | null; areaTitle: string | null }) {
  const v = () => view();
  const info = () => builtIn[v().kind];
  const [title, setTitle] = createSignal(() => props.project?.title ?? props.areaTitle ?? "");
  const [notes, setNotes] = createSignal(() => props.project?.notes ?? "");
  const saveTitle = () => {
    const cur = v();
    if (cur.kind === "project" && title() !== props.project?.title) api.projectTitle(cur.uid, title());
    if (cur.kind === "area" && title() !== props.areaTitle) api.renameArea(cur.uid, title());
  };
  const progress = () => {
    const p = props.project;
    if (!p) return 0;
    const side = sidebar();
    const all = [...(side?.projects ?? []), ...(side?.areas.flatMap((a) => a.projects) ?? [])];
    return all.find((x) => x.uid === p.uid)?.progress ?? 0;
  };
  return (
    <header class="list-header">
      <Show
        when={v().kind === "project" || v().kind === "area"}
        fallback={
          <h1 class={`list-title ${v().kind}`}>
            {info()?.icon({ size: 26 })}
            <span>{info() ? t(info()!.key) : ""}</span>
          </h1>
        }
      >
        <h1 class="list-title">
          <Show when={v().kind === "project"} fallback={<AreaIcon size={26} />}>
            <ProjectIcon progress={progress()} size={24} color="var(--accent)" />
          </Show>
          <input
            class="title-input"
            value={title()}
            placeholder={v().kind === "project" ? t("newProject") : t("newArea")}
            onInput={(e) => setTitle(e.currentTarget.value)}
            onBlur={saveTitle}
            onKeyDown={(e) => {
              if (e.key === "Enter" || e.key === "Escape") e.currentTarget.blur();
            }}
          />
          <Show when={v().kind !== "project" && v().kind !== "area" ? false : localness(v().kind as "project" | "area", (v() as { uid: string }).uid)}>
            <span class="local-icon" title={onlyHereLabel()}>
              <LaptopIcon size={17} />
            </span>
          </Show>
          <button
            class="more"
            onClick={() => {
              const cur = v();
              if (cur.kind === "project") projectMenu(cur.uid);
              if (cur.kind === "area") areaMenu(cur.uid);
            }}
          >
            <MoreIcon size={18} />
          </button>
        </h1>
        <Show when={v().kind === "project"}>
          <Notes
            class="list-notes"
            value={notes()}
            placeholder={t("notes")}
            onInput={setNotes}
            onBlur={() => {
              const cur = v();
              if (cur.kind === "project" && notes() !== props.project?.notes) api.projectNotes(cur.uid, notes());
            }}
          />
        </Show>
      </Show>
    </header>
  );
}

function TagName(props: { tag: string; done: (to: string | null) => void }) {
  let input: HTMLInputElement | undefined;
  let finished = false;
  const finish = (to: string | null) => {
    if (finished) return;
    finished = true;
    props.done(to && to.trim() && to.trim() !== props.tag ? to.trim() : null);
  };
  onSettled(() => {
    requestAnimationFrame(() => {
      input?.focus();
      input?.select();
    });
  });
  return (
    <input
      ref={(el) => (input = el)}
      class="tag-name"
      value={props.tag}
      size={Math.max(props.tag.length, 3)}
      autocorrect="off"
      spellcheck={false}
      onInput={(e) => (e.currentTarget.size = Math.max(e.currentTarget.value.length, 3))}
      onBlur={(e) => finish(e.currentTarget.value)}
      onKeyDown={(e) => {
        if (e.key === "Enter") finish(e.currentTarget.value);
        if (e.key === "Escape") finish(null);
      }}
    />
  );
}

function Events(props: { list: CalendarEvent[] }) {
  return (
    <div class="events">
      <For each={props.list}>
        {(e) => (
          <div class="event">
            <span class="event-bar" style={{ background: e.color ? `rgb(${e.color})` : undefined }} />
            <Show when={e.time}>
              <span class="event-time">{e.time}</span>
            </Show>
            <span class="event-title">{e.title}</span>
          </div>
        )}
      </For>
    </div>
  );
}

export default function ListView() {
  const [project, setProject] = createSignal<Project | null>(null);
  const [areaTitle, setAreaTitle] = createSignal<string | null>(null);

  createEffect(
    () => ({ v: view(), side: sidebar() }),
    ({ v }) => {
      Promise.resolve(v.kind === "project" ? api.project(v.uid) : null).then(setProject);
      Promise.resolve(v.kind === "area" ? api.area(v.uid) : null).then((a) => setAreaTitle(a ? a.title : null));
    },
  );

  // strings as keys, so rows and an open to-do stay put when the list reloads
  const sectionKeys = createMemo(() => sections().map((s) => s.key));
  const sectionByKey = createMemo(() => new Map(sections().map((s) => [s.key, s])));
  const itemByUid = createMemo(() => new Map(items().map((i) => [i.uid, i])));

  const tagsHere = createMemo(() => [...new Set(taskRows().flatMap((r) => r.tags))].sort((a, b) => a.localeCompare(b)));
  const [renaming, setRenaming] = createSignal<string | null>(null);
  const renameTag = async (from: string, to: string | null) => {
    setRenaming(null);
    if (!to) return;
    await api.renameTag(from, to);
    if (tagFilter() !== from) return;
    await reload();
    // merged into a tag that was already there, it keeps that one's capitals
    setTagFilter(tagsHere().find((x) => x === to) ?? tagsHere().find((x) => x.toLowerCase() === to.toLowerCase()) ?? null);
  };
  const shown = (uid: string) => {
    const tag = tagFilter();
    const item = itemByUid().get(uid);
    return !tag || !item || item.type !== "task" || item.tags.includes(tag);
  };

  const eventsIn = (s: Section) => {
    const date = view().kind === "today" && s.key === "today" ? todayString() : s.header?.kind === "day" ? s.header.date : null;
    return date ? events().get(date) : undefined;
  };
  const empty = () => sections().every((s) => s.items.length === 0 && (!s.header || s.header.kind === "day") && !eventsIn(s));
  const info = () => builtIn[view().kind];

  return (
    <div class="list-pane">
      <div class="list-scroll" onMouseDown={(e) => e.target === e.currentTarget && (setSelection([]), setEditing(null))}>
        <ListTitle project={project()} areaTitle={areaTitle()} />
        <Show when={tagsHere().length > 0}>
          <div class="tag-filter">
            <button class={{ selected: !tagFilter() }} onClick={() => setTagFilter(null)}>
              {t("all")}
            </button>
            <For each={tagsHere()}>
              {(tag) => (
                <Show
                  when={renaming() === tag}
                  fallback={
                    <button
                      class={{ selected: tagFilter() === tag }}
                      onClick={() => setTagFilter(tagFilter() === tag ? null : tag)}
                      onContextMenu={(e) => (e.preventDefault(), tagMenu(tag, () => setRenaming(tag)))}
                    >
                      {tag}
                    </button>
                  }
                >
                  <TagName tag={tag} done={(to) => renameTag(tag, to)} />
                </Show>
              )}
            </For>
          </div>
        </Show>
        <For each={sectionKeys()}>
          {(key) => (
            <Show when={sectionByKey().get(key)}>
              {(section) => (
                <section
                  class={["section", section().header?.kind ?? "", { "has-header": !!section().header }]}
                  data-key={key}
                >
                  <Show when={section().header}>{(h) => <SectionHeader header={h()} />}</Show>
                  <Show when={eventsIn(section())}>{(list) => <Events list={list()} />}</Show>
                  <For each={section().items.map((i) => i.uid)}>
                    {(uid) => (
                      <Show when={shown(uid) && itemByUid().get(uid)}>
                        {(item) => (
                          <Show
                            when={item().type === "task" && editing() === uid}
                            fallback={
                              <div
                                class={["row", { selected: selection().includes(uid) }]}
                                data-uid={uid}
                                onMouseDown={(e) => select(uid, e)}
                                onPointerDown={(e) => item().type === "task" && startDrag(e, item() as TaskRow)}
                                onContextMenu={() => rowMenu(item())}
                                onDblClick={() => item().type === "task" && setEditing(uid)}
                              >
                                <Show when={item().type === "task"} fallback={<ProjectRowView item={item() as ProjectRow} />}>
                                  <TaskRowView
                                    row={item() as TaskRow}
                                    view={view()}
                                    selected={selection().includes(uid)}
                                    onToggle={() => toggleTask(item() as TaskRow)}
                                  />
                                </Show>
                              </div>
                            }
                          >
                            <TaskEditor uid={uid} />
                          </Show>
                        )}
                      </Show>
                    )}
                  </For>
                </section>
              )}
            </Show>
          )}
        </For>
        <Show when={empty() && info()}>
          <div class="empty">
            {info()!.icon({ size: 72 })}
            <p>{t(info()!.empty)}</p>
          </div>
        </Show>
        <div class="list-end" onMouseDown={() => (setSelection([]), setEditing(null))} />
      </div>
      <Toolbar />
    </div>
  );
}

function Toolbar() {
  const v = () => view();
  return (
    <footer class="toolbar">
      <Show when={v().kind === "trash"}>
        <button class="text" onClick={() => api.emptyTrash()}>
          {t("emptyTrashButton")}
        </button>
      </Show>
      <button title={t("newTodo")} onClick={() => addTaskHere()}>
        <PlusIcon size={17} />
      </button>
      <Show when={v().kind === "project"}>
        <button
          title={t("newHeading")}
          onClick={async () => {
            const cur = v();
            if (cur.kind === "project") await api.addHeading(cur.uid, "", null);
            requestAnimationFrame(() => {
              const inputs = document.querySelectorAll<HTMLInputElement>(".heading-title input");
              inputs[inputs.length - 1]?.focus();
            });
          }}
        >
          <HeadingIcon size={17} />
        </button>
      </Show>
      <button title={t("when")} disabled={!selectedTasks().length} onClick={() => pickWhen("when")}>
        <CalendarIcon size={17} />
      </button>
      <button title={t("move")} disabled={!selectedTasks().length} onClick={moveSelectedTo}>
        <ArrowIcon size={17} />
      </button>
      <button title={t("quickFind")} onClick={() => setFinder({ mode: "find", text: "" })}>
        <SearchIcon size={17} />
      </button>
    </footer>
  );
}
