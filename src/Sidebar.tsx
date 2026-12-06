import { For, Show } from "solid-js";
import type { JSX } from "@solidjs/web";
import { api, SidebarProject, View } from "./api";
import { t, Key } from "./i18n";
import {
  AnytimeIcon,
  AreaIcon,
  InboxIcon,
  LaptopIcon,
  LogbookIcon,
  PlusIcon,
  ProjectIcon,
  SlidersIcon,
  SomedayIcon,
  TodayIcon,
  TrashIcon,
  UpcomingIcon,
} from "./icons";
import { onlyHereLabel, sameView, setView, sidebar, view } from "./state";
import { areaMenu, newListMenu, projectMenu } from "./menu";

type Builtin = { kind: View["kind"]; key: Key; icon: (p: { size?: number }) => JSX.Element };

const lists: Builtin[][] = [
  [{ kind: "inbox", key: "inbox", icon: InboxIcon }],
  [
    { kind: "today", key: "today", icon: TodayIcon },
    { kind: "upcoming", key: "upcoming", icon: UpcomingIcon },
    { kind: "anytime", key: "anytime", icon: AnytimeIcon },
    { kind: "someday", key: "someday", icon: SomedayIcon },
  ],
  [
    { kind: "logbook", key: "logbook", icon: LogbookIcon },
    { kind: "trash", key: "trash", icon: TrashIcon },
  ],
];

export async function newProject(area: string | null = null) {
  const uid = await api.addProject(area, "");
  setView({ kind: "project", uid });
  requestAnimationFrame(() => document.querySelector<HTMLInputElement>(".list-header .title-input")?.focus());
}

export async function newArea() {
  const uid = await api.addArea("");
  setView({ kind: "area", uid });
  requestAnimationFrame(() => document.querySelector<HTMLInputElement>(".list-header .title-input")?.focus());
}

function ProjectItem(props: { project: SidebarProject }) {
  const v: View = { kind: "project", uid: props.project.uid };
  return (
    <div
      class={["sidebar-item project", { selected: sameView(view(), v), later: props.project.someday }]}
      data-drop={`project:${props.project.uid}`}
      onMouseDown={() => setView(v)}
      onContextMenu={() => projectMenu(props.project.uid)}
    >
      <ProjectIcon progress={props.project.progress} size={16} />
      <span class="label">{props.project.title || t("newProject")}</span>
      <Show when={props.project.local}>
        <span class="local-icon" title={onlyHereLabel()}>
          <LaptopIcon size={13} />
        </span>
      </Show>
    </div>
  );
}

export default function Sidebar() {
  const count = (kind: View["kind"]) => {
    const s = sidebar();
    if (!s) return 0;
    return kind === "inbox" ? s.inbox : kind === "today" ? s.today : 0;
  };
  return (
    <nav class="sidebar">
      <div class="sidebar-scroll">
        <For each={lists}>
          {(group) => (
            <div class="sidebar-group">
              <For each={group}>
                {(item) => (
                  <div
                    class={["sidebar-item", { selected: view().kind === item.kind }]}
                    data-drop={item.kind}
                    onMouseDown={() => setView({ kind: item.kind } as View)}
                  >
                    {item.icon({})}
                    <span class="label">{t(item.key)}</span>
                    <Show when={item.kind === "today" && (sidebar()?.due ?? 0) > 0}>
                      <span class="badge">{sidebar()!.due}</span>
                    </Show>
                    <Show when={count(item.kind) > 0}>
                      <span class="count">{count(item.kind)}</span>
                    </Show>
                  </div>
                )}
              </For>
            </div>
          )}
        </For>
        <Show when={sidebar()?.projects.length}>
          <div class="sidebar-group">
            <For each={sidebar()!.projects}>{(p) => <ProjectItem project={p} />}</For>
          </div>
        </Show>
        <For each={sidebar()?.areas ?? []}>
          {(area) => (
            <div class="sidebar-group">
              <div
                class={["sidebar-item area", { selected: sameView(view(), { kind: "area", uid: area.uid }) }]}
                data-drop={`area:${area.uid}`}
                onMouseDown={() => setView({ kind: "area", uid: area.uid })}
                onContextMenu={() => areaMenu(area.uid)}
              >
                <AreaIcon size={17} />
                <span class="label">{area.title || t("newArea")}</span>
                <Show when={area.local}>
                  <span class="local-icon" title={onlyHereLabel()}>
                    <LaptopIcon size={13} />
                  </span>
                </Show>
              </div>
              <For each={area.projects}>{(p) => <ProjectItem project={p} />}</For>
            </div>
          )}
        </For>
      </div>
      <div class="sidebar-footer">
        <button onClick={() => newListMenu()}>
          <PlusIcon size={14} />
          {t("newList")}
        </button>
        <button title={t("settings")} onClick={() => api.openSettings()}>
          <SlidersIcon size={15} />
        </button>
      </div>
    </nav>
  );
}
