import { invoke } from "@tauri-apps/api/core";

export type Start = "INBOX" | "ANYTIME" | "SOMEDAY";
export type Status = "OPEN" | "COMPLETED" | "CANCELED";
export type When = { kind: "today" } | { kind: "evening" } | { kind: "someday" } | { kind: "on"; date: string };

export type View =
  | { kind: "inbox" }
  | { kind: "today" }
  | { kind: "upcoming" }
  | { kind: "anytime" }
  | { kind: "someday" }
  | { kind: "logbook" }
  | { kind: "trash" }
  | { kind: "project"; uid: string }
  | { kind: "area"; uid: string };

export type Destination =
  | { kind: "inbox" }
  | { kind: "nowhere" }
  | { kind: "area"; uid: string }
  | { kind: "project"; uid: string }
  | { kind: "heading"; uid: string };

export type TaskRow = {
  type: "task";
  uid: string;
  title: string;
  status: Status;
  start: Start;
  startDate: string | null;
  evening: boolean;
  deadline: string | null;
  hasNotes: boolean;
  repeats: boolean;
  checklist: [number, number] | null;
  tags: string[];
  parent: string | null;
  project: string | null;
  heading: string | null;
  area: string | null;
  order: number;
  showDate: boolean;
  issue: IssueState | null;
  merge: boolean;
};

export type IssueState = "open" | "closed" | "merged";
export type Forge = "github" | "gitlab";
export type IssueLink = { url: string; forge: Forge; host: string; repo: string; merge: boolean; number: number };
export type Issue = { link: IssueLink; title: string; state: IssueState };
export type IssueSettings = {
  github: string | null;
  gitlab: string | null;
  gitlabHost: string | null;
  import: boolean;
  target: string | null;
  tickOff: boolean;
  error: string | null;
  places: { id: string; title: string }[];
};

export type ProjectRow = {
  type: "project";
  uid: string;
  title: string;
  progress: number;
  deadline: string | null;
  startDate: string | null;
  status: Status;
  area: string | null;
};

export type Item = TaskRow | ProjectRow;

export type Header =
  | { kind: "evening" }
  | { kind: "day"; date: string }
  | { kind: "restOfMonth"; date: string }
  | { kind: "month"; date: string }
  | { kind: "year"; year: number }
  | { kind: "project"; uid: string; title: string; progress: number }
  | { kind: "area"; uid: string; title: string }
  | { kind: "heading"; uid: string; title: string }
  | { kind: "later"; count: number; open: boolean }
  | { kind: "logged"; count: number; open: boolean }
  | { kind: "loggedDay"; date: string }
  | { kind: "loggedMonth"; date: string };

export type Section = { key: string; header: Header | null; items: Item[] };

export type SidebarProject = { uid: string; title: string; progress: number; someday: boolean; local: boolean };
export type SidebarArea = { uid: string; title: string; collapsed: boolean; local: boolean; projects: SidebarProject[] };
export type SidebarData = {
  inbox: number;
  today: number;
  due: number;
  projects: SidebarProject[];
  areas: SidebarArea[];
  tags: string[];
};

export type Task = {
  uid: string;
  title: string;
  notes: string;
  start: Start;
  startDate: string | null;
  evening: boolean;
  deadline: string | null;
  project: string | null;
  heading: string | null;
  area: string | null;
  status: Status;
  completedAt: number | null;
  trashedAt: number | null;
  sortOrder: number;
  todayOrder: number;
  createdAt: number;
  reminder: string | null;
  repeat: string | null;
};

export type CalendarEvent = { title: string; time: string | null; color: string | null };
export type EventDay = { date: string; events: CalendarEvent[] };
export type CalendarChoice = { id: string; title: string; account: string; color: string | null; shown: boolean };
export type CalendarSettings = { on: boolean; access: "granted" | "unknown" | "denied"; calendars: CalendarChoice[] };

export type ChecklistItem = { uid: string; task: string; title: string; done: boolean; sortOrder: number };
export type TaskDetail = { task: Task; checklist: ChecklistItem[]; tags: string[] };

export type Project = {
  uid: string;
  title: string;
  notes: string;
  area: string | null;
  start: Start;
  startDate: string | null;
  deadline: string | null;
  status: Status;
  local: boolean;
};

export type Area = { uid: string; title: string; local: boolean };

export type NewTask = {
  title?: string;
  notes?: string;
  when?: When | null;
  deadline?: string | null;
  destination?: Destination | null;
  tags?: string[];
  checklist?: string[];
  order?: number | null;
  inToday?: boolean;
  reminder?: string | null;
};

export const api = {
  sidebar: () => invoke<SidebarData>("sidebar"),
  list: (view: View, keep: string[], showLater: boolean, showLogged: boolean) =>
    invoke<Section[]>("list", { view, keep, showLater, showLogged }),
  detail: (uid: string) => invoke<TaskDetail | null>("detail", { uid }),
  project: (uid: string) => invoke<Project | null>("project", { uid }),
  area: (uid: string) => invoke<Area | null>("area", { uid }),
  allTags: () => invoke<string[]>("all_tags"),
  search: (query: string) => invoke<Task[]>("search", { query }),
  openSettings: () => invoke("open_settings"),
  openLink: (url: string) => invoke("open_link", { url }),
  printList: () => invoke("print_list"),
  addTask: (task: NewTask) => invoke<string>("add_task", { task }),
  setTitle: (uid: string, title: string) => invoke("set_title", { uid, title }),
  setNotes: (uid: string, notes: string) => invoke("set_notes", { uid, notes }),
  schedule: (uids: string[], when: When | null, reminder: string | null = null) => invoke("schedule", { uids, when, reminder }),
  setDeadline: (uids: string[], deadline: string | null) => invoke("set_deadline", { uids, deadline }),
  setRepeat: (uids: string[], repeat: string | null) => invoke("set_repeat", { uids, repeat }),
  setStatus: (uids: string[], status: Status) => invoke("set_status", { uids, status }),
  moveTasks: (uids: string[], destination: Destination) => invoke("move_tasks", { uids, destination }),
  reorder: (orders: [string, number][], inToday: boolean, evening?: boolean, heading?: string | null, date?: string) =>
    invoke("reorder", { orders, inToday, evening, heading: heading ?? null, setHeading: heading !== undefined, date: date ?? null }),
  trash: (uids: string[]) => invoke("trash", { uids }),
  restore: (uids: string[]) => invoke("restore", { uids }),
  emptyTrash: () => invoke("empty_trash"),
  duplicate: (uids: string[]) => invoke<string[]>("duplicate", { uids }),
  deleteIfBlank: (uid: string) => invoke<boolean>("delete_if_blank", { uid }),
  addItem: (task: string, after: string | null, title: string) => invoke<string>("add_item", { task, after, title }),
  itemTitle: (uid: string, title: string) => invoke("item_title", { uid, title }),
  itemDone: (uid: string, done: boolean) => invoke("item_done", { uid, done }),
  moveItem: (uid: string, order: number) => invoke("move_item", { uid, order }),
  deleteItem: (uid: string) => invoke("delete_item", { uid }),
  setTags: (uid: string, tags: string[]) => invoke("set_tags", { uid, tags }),
  renameTag: (from: string, to: string) => invoke("rename_tag", { from, to }),
  deleteTag: (title: string) => invoke("delete_tag", { title }),
  addHeading: (project: string, title: string, after: string | null) => invoke<string>("add_heading", { project, title, after }),
  renameHeading: (uid: string, title: string) => invoke("rename_heading", { uid, title }),
  deleteHeading: (uid: string) => invoke("delete_heading", { uid }),
  addProject: (area: string | null, title: string) => invoke<string>("add_project", { area, title }),
  taskToProject: (uid: string) => invoke<string | null>("task_to_project", { uid }),
  headingToProject: (uid: string) => invoke<string | null>("heading_to_project", { uid }),
  projectTitle: (uid: string, title: string) => invoke("project_title", { uid, title }),
  projectNotes: (uid: string, notes: string) => invoke("project_notes", { uid, notes }),
  scheduleProject: (uid: string, when: When | null) => invoke("schedule_project", { uid, when }),
  projectDeadline: (uid: string, deadline: string | null) => invoke("project_deadline", { uid, deadline }),
  completeProject: (uid: string, status: Status) => invoke("complete_project", { uid, status }),
  trashProject: (uid: string) => invoke("trash_project", { uid }),
  restoreProject: (uid: string) => invoke("restore_project", { uid }),
  moveProject: (uid: string, area: string | null, order?: number) => invoke("move_project", { uid, area, order }),
  addArea: (title: string) => invoke<string>("add_area", { title }),
  renameArea: (uid: string, title: string) => invoke("rename_area", { uid, title }),
  deleteArea: (uid: string) => invoke("delete_area", { uid }),
  setAreaLocal: (uid: string, local: boolean) => invoke("set_area_local", { uid, local }),
  assignedIssues: () => invoke<{ issue: Issue; added: boolean }[]>("assigned_issues"),
  addIssue: (issue: Issue, destination: Destination) => invoke<string>("add_issue", { issue, destination }),
  setProjectLocal: (uid: string, local: boolean) => invoke("set_project_local", { uid, local }),
  moveArea: (uid: string, order: number) => invoke("move_area", { uid, order }),
  calendarEvents: (from: string, days: number) => invoke<EventDay[]>("calendar_events", { from, days }),
  setting: (key: string) => invoke<string | null>("setting", { key }),
  setSetting: (key: string, value: string) => invoke("set_setting", { key, value }),
};
