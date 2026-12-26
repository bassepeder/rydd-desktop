import { For, Show } from "solid-js";
import { TaskRow as Row, View } from "./api";
import { deadlineText, shortDay, todayString } from "./format";
import { t } from "./i18n";
import { ChecklistIcon, FlagIcon, IssueIcon, MoonIcon, NotesIcon, RepeatIcon, TodayIcon } from "./icons";

export function Checkbox(props: { status: Row["status"]; onToggle: () => void; dim?: boolean }) {
  return (
    <span
      class={["checkbox", { done: props.status === "COMPLETED", canceled: props.status === "CANCELED", dim: props.dim }]}
      onMouseDown={(e) => e.stopPropagation()}
      onClick={(e) => {
        e.stopPropagation();
        props.onToggle();
      }}
    >
      <svg viewBox="0 0 14 14" width="10" height="10">
        {props.status === "CANCELED" ? (
          <path d="M3.5 3.5l7 7M10.5 3.5l-7 7" stroke="currentColor" stroke-width="2" stroke-linecap="round" />
        ) : (
          <path d="M2.8 7.4l2.7 2.7 5.7-6.2" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" />
        )}
      </svg>
    </span>
  );
}

function WhenBadge(props: { row: Row; view: View }) {
  const today = todayString();
  const isToday = () => props.row.start !== "SOMEDAY" && !!props.row.startDate && props.row.startDate <= today;
  return (
    <>
      <Show when={isToday() && props.view.kind !== "today"}>
        <span class="row-when">{props.row.evening ? <MoonIcon size={13} /> : <TodayIcon size={13} />}</span>
      </Show>
      <Show when={props.row.showDate && props.row.startDate && props.row.startDate > today}>
        <span class="date-badge">{shortDay(props.row.startDate!)}</span>
      </Show>
    </>
  );
}

export default function TaskRowView(props: {
  row: Row;
  view: View;
  selected: boolean;
  onToggle: () => void;
}) {
  const due = () => !!props.row.deadline && props.row.deadline <= todayString();
  return (
    <div class={["row-content", { finished: props.row.status !== "OPEN" }]}>
      <Checkbox status={props.row.status} onToggle={props.onToggle} />
      <div class="row-main">
        <div class="row-line">
          <WhenBadge row={props.row} view={props.view} />
          <span class={["row-title", { untitled: !props.row.title }]}>
            {props.row.title || t("newTodo")}
          </span>
          <Show when={props.row.issue}>
            <span class="row-icon issue" title={t(props.row.issue === "open" ? "issueOpen" : props.row.issue === "merged" ? "issueMerged" : "issueClosed")}>
              <IssueIcon state={props.row.issue!} merge={props.row.merge} size={13} />
            </span>
          </Show>
          <Show when={props.row.hasNotes && !props.row.issue}>
            <span class="row-icon">
              <NotesIcon size={12} />
            </span>
          </Show>
          <Show when={props.row.checklist}>
            <span class="row-icon">
              <ChecklistIcon size={12} />
            </span>
          </Show>
          <Show when={props.row.repeats}>
            <span class="row-icon">
              <RepeatIcon size={12} />
            </span>
          </Show>
          <For each={props.row.tags}>{(tag) => <span class="tag-pill">{tag}</span>}</For>
          <span class="spacer" />
          <Show when={props.row.deadline}>
            <span class={["row-deadline", { due: due() }]}>
              <FlagIcon size={12} />
              {deadlineText(props.row.deadline!)}
            </span>
          </Show>
        </div>
        <Show when={props.row.parent}>
          <div class="row-parent">{props.row.parent}</div>
        </Show>
      </div>
    </div>
  );
}
