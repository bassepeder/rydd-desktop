import { For, JSX } from "solid-js";
import { t, Key } from "./i18n";
import { AnytimeIcon, InboxIcon, LogbookIcon, PlusIcon, SomedayIcon, TodayIcon, TrashIcon, UpcomingIcon } from "./icons";

const lists: { key: Key; icon: (p: { size?: number }) => JSX.Element }[][] = [
  [{ key: "inbox", icon: InboxIcon }],
  [
    { key: "today", icon: TodayIcon },
    { key: "upcoming", icon: UpcomingIcon },
    { key: "anytime", icon: AnytimeIcon },
    { key: "someday", icon: SomedayIcon },
  ],
  [
    { key: "logbook", icon: LogbookIcon },
    { key: "trash", icon: TrashIcon },
  ],
];

export default function Sidebar(props: { selected: string; onSelect: (key: string) => void }) {
  return (
    <nav class="sidebar">
      <div class="sidebar-scroll">
        <For each={lists}>
          {(group) => (
            <div class="sidebar-group">
              <For each={group}>
                {(item) => (
                  <div
                    class="sidebar-item"
                    classList={{ selected: props.selected === item.key }}
                    onMouseDown={() => props.onSelect(item.key)}
                  >
                    {item.icon({})}
                    <span class="label">{t(item.key)}</span>
                  </div>
                )}
              </For>
            </div>
          )}
        </For>
      </div>
      <div class="sidebar-footer">
        <button>
          <PlusIcon size={14} />
          {t("newList")}
        </button>
      </div>
    </nav>
  );
}
