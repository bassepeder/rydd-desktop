import { createMemo, createSignal, For, flush, onSettled, Show } from "solid-js";
import { Portal } from "@solidjs/web";
import type { JSX } from "@solidjs/web";
import { api, Destination, Issue, Task, View } from "./api";
import { todayString } from "./format";
import { t, Key } from "./i18n";
import {
  AnytimeIcon,
  AreaIcon,
  InboxIcon,
  IssueIcon,
  LogbookIcon,
  ProjectIcon,
  SomedayIcon,
  TodayIcon,
  TrashIcon,
  UpcomingIcon,
} from "./icons";
import { scrollTo } from "./actions";
import { setSelection, setView, sidebar } from "./state";

export type FinderMode =
  | { mode: "find"; text: string }
  | { mode: "move"; uids: string[] }
  | { mode: "issues"; destination: Destination };

export const [finder, setFinder] = createSignal<FinderMode | null>(null);

type Entry = { key: string; label: string; icon: JSX.Element; sub?: string; pick: () => unknown };
type Group = { title: string; entries: Entry[] };

const lists: { kind: View["kind"]; key: Key; icon: (p: { size?: number }) => JSX.Element }[] = [
  { kind: "inbox", key: "inbox", icon: InboxIcon },
  { kind: "today", key: "today", icon: TodayIcon },
  { kind: "upcoming", key: "upcoming", icon: UpcomingIcon },
  { kind: "anytime", key: "anytime", icon: AnytimeIcon },
  { kind: "someday", key: "someday", icon: SomedayIcon },
  { kind: "logbook", key: "logbook", icon: LogbookIcon },
  { kind: "trash", key: "trash", icon: TrashIcon },
];

function home(task: Task): View {
  const today = todayString();
  if (task.project) return { kind: "project", uid: task.project };
  if (task.area) return { kind: "area", uid: task.area };
  if (task.status !== "OPEN") return { kind: "logbook" };
  if (task.start === "INBOX") return { kind: "inbox" };
  if (task.start === "SOMEDAY") return { kind: "someday" };
  if (task.startDate && task.startDate > today) return { kind: "upcoming" };
  if (task.startDate) return { kind: "today" };
  return { kind: "anytime" };
}

async function reveal(task: Task) {
  await setView(home(task));
  setSelection([task.uid]);
  flush();
  scrollTo(task.uid);
}

function projectsAndAreas() {
  const side = sidebar();
  const projects = [...(side?.projects ?? []), ...(side?.areas.flatMap((a) => a.projects) ?? [])];
  return { projects, areas: side?.areas ?? [] };
}

export default function Finder() {
  const f = () => finder()!;
  const [text, setText] = createSignal(f().mode === "find" ? (f() as { text: string }).text : "");
  const [tasks, setTasks] = createSignal<Task[]>([]);
  const [offers, setOffers] = createSignal<Issue[] | null>(null);
  const [failed, setFailed] = createSignal(false);
  const [active, setActive] = createSignal(0);
  let input: HTMLInputElement | undefined;
  let box: HTMLDivElement | undefined;
  let ticket = 0;

  const close = () => setFinder(null);

  const search = async (q: string) => {
    setText(q);
    setActive(0);
    if (f().mode !== "find") return;
    const mine = ++ticket;
    const found = q.trim() ? await api.search(q) : [];
    if (mine === ticket) setTasks(found);
  };

  const groups = createMemo<Group[]>(() => {
    const q = text().trim().toLowerCase();
    const hit = (s: string) => !q || s.toLowerCase().includes(q);
    const { projects, areas } = projectsAndAreas();
    const mode = f();
    const projectEntry = (p: { uid: string; title: string; progress: number }, pick: () => unknown): Entry => ({
      key: `p${p.uid}`,
      label: p.title || t("newProject"),
      icon: <ProjectIcon progress={p.progress} size={15} />,
      pick,
    });
    const areaEntry = (a: { uid: string; title: string }, pick: () => unknown): Entry => ({
      key: `a${a.uid}`,
      label: a.title || t("newArea"),
      icon: <AreaIcon size={15} />,
      pick,
    });
    if (mode.mode === "issues") {
      const add = (issue: Issue) => () => api.addIssue(issue, mode.destination);
      const found = (offers() ?? []).filter((i) => hit(i.title) || hit(i.link.repo));
      return [
        {
          title: "",
          entries: found.map((issue) => ({
            key: issue.link.url,
            label: issue.title,
            icon: <IssueIcon state={issue.state} merge={issue.link.merge} size={15} />,
            sub: `${issue.link.repo.split("/").pop()} ${issue.link.merge && issue.link.forge === "gitlab" ? "!" : "#"}${issue.link.number}`,
            pick: add(issue),
          })),
        },
      ].filter((g) => g.entries.length);
    }
    if (mode.mode === "move") {
      const to = (d: Destination) => () => api.moveTasks(mode.uids, d);
      return [
        {
          title: "",
          entries: [
            { key: "inbox", label: t("inbox"), icon: <InboxIcon size={15} />, pick: to({ kind: "inbox" }) },
            { key: "nowhere", label: t("noProjectOrArea"), icon: <AnytimeIcon size={15} />, pick: to({ kind: "nowhere" }) },
          ].filter((e) => hit(e.label)),
        },
        { title: t("projects"), entries: projects.filter((p) => hit(p.title)).map((p) => projectEntry(p, to({ kind: "project", uid: p.uid }))) },
        { title: t("areas"), entries: areas.filter((a) => hit(a.title)).map((a) => areaEntry(a, to({ kind: "area", uid: a.uid }))) },
      ].filter((g) => g.entries.length);
    }
    if (!q) return [];
    return [
      {
        title: t("lists"),
        entries: lists
          .filter((l) => hit(t(l.key)))
          .map((l) => ({ key: l.kind, label: t(l.key), icon: l.icon({ size: 15 }), pick: () => setView({ kind: l.kind } as View) })),
      },
      { title: t("projects"), entries: projects.filter((p) => hit(p.title)).map((p) => projectEntry(p, () => setView({ kind: "project", uid: p.uid }))) },
      { title: t("areas"), entries: areas.filter((a) => hit(a.title)).map((a) => areaEntry(a, () => setView({ kind: "area", uid: a.uid }))) },
      {
        title: t("todos"),
        entries: tasks().map((task) => ({
          key: `t${task.uid}`,
          label: task.title || t("newTodo"),
          icon: <span class={["finder-box", { done: task.status !== "OPEN" }]} />,
          sub: projects.find((p) => p.uid === task.project)?.title ?? areas.find((a) => a.uid === task.area)?.title,
          pick: () => reveal(task),
        })),
      },
    ].filter((g) => g.entries.length);
  });

  const flat = () => groups().flatMap((g) => g.entries);

  const pick = (e: Entry | undefined) => {
    if (!e) return;
    close();
    e.pick();
  };

  const onDown = (e: MouseEvent) => {
    if (box && !box.contains(e.target as Node)) close();
  };

  onSettled(() => {
    if (f().mode === "issues") {
      api
        .assignedIssues()
        .then((all) => setOffers(all.filter((o) => !o.added).map((o) => o.issue)))
        .catch(() => (setFailed(true), setOffers([])));
    }
    input?.focus();
    const len = input?.value.length ?? 0;
    input?.setSelectionRange(len, len);
    if (text()) search(text());
    const timer = setTimeout(() => document.addEventListener("mousedown", onDown), 0);
    return () => {
      clearTimeout(timer);
      document.removeEventListener("mousedown", onDown);
    };
  });

  return (
    <Portal>
      <div class="popover finder" ref={(el) => (box = el)}>
        <input
          ref={(el) => (input = el)}
          class="popover-search"
          autocorrect="off"
          autocapitalize="off"
          spellcheck={false}
          placeholder={f().mode === "find" ? t("quickFind") : f().mode === "issues" ? t("assignedToYou") : t("move")}
          value={text()}
          onInput={(e) => search(e.currentTarget.value)}
          onKeyDown={(e) => {
            if (e.key === "Escape") close();
            else if (e.key === "ArrowDown") (e.preventDefault(), setActive((a) => Math.min(a + 1, flat().length - 1)));
            else if (e.key === "ArrowUp") (e.preventDefault(), setActive((a) => Math.max(a - 1, 0)));
            else if (e.key === "Enter") (e.preventDefault(), pick(flat()[active()]));
          }}
        />
        <Show when={f().mode === "issues" && !groups().length}>
          <div class="nothing">{offers() === null ? t("loading") : failed() ? t("issuesFailed") : text().trim() ? t("nothingFound", text().trim()) : t("noIssues")}</div>
        </Show>
        <Show when={f().mode !== "issues" && !groups().length && text().trim()}>
          <div class="nothing">{t("nothingFound", text().trim())}</div>
        </Show>
        <Show when={groups().length}>
          <div class="finder-results">
            <For each={groups()}>
              {(group) => (
                <>
                  <Show when={group.title}>
                    <div class="finder-group">{group.title}</div>
                  </Show>
                  <For each={group.entries}>
                    {(entry) => (
                      <button
                        class={["option", { active: flat()[active()]?.key === entry.key }]}
                        onMouseEnter={() => setActive(flat().findIndex((x) => x.key === entry.key))}
                        onClick={() => pick(entry)}
                      >
                        {entry.icon}
                        <span class="finder-label">{entry.label}</span>
                        <Show when={entry.sub}>
                          <span class="finder-sub">{entry.sub}</span>
                        </Show>
                      </button>
                    )}
                  </For>
                </>
              )}
            </For>
          </div>
        </Show>
      </div>
    </Portal>
  );
}
