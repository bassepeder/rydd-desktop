import { createEffect, For, on } from "solid-js";
import { api, ChecklistItem } from "./api";
import { t } from "./i18n";

export default function Checklist(props: {
  task: string;
  items: ChecklistItem[];
  adding: boolean;
  onDone: () => void;
  reload: () => Promise<unknown>;
}) {
  let box!: HTMLDivElement;
  const focus = (uid: string, atEnd = true) =>
    requestAnimationFrame(() => {
      const input = box.querySelector<HTMLInputElement>(`input[data-uid="${uid}"]`);
      input?.focus();
      if (input && atEnd) input.setSelectionRange(input.value.length, input.value.length);
    });

  const add = async (after: string | null) => {
    const uid = await api.addItem(props.task, after, "");
    await props.reload();
    focus(uid);
  };

  createEffect(
    on(
      () => props.adding,
      (adding) => {
        if (!adding) return;
        props.onDone();
        if (props.items.length) focus(props.items[props.items.length - 1].uid);
        else add(null);
      },
    ),
  );

  return (
    <div class="checklist" ref={box}>
      <For each={props.items}>
        {(item, i) => (
          <div class="checklist-item" classList={{ done: item.done }}>
            <span
              class="check-circle"
              onClick={() => api.itemDone(item.uid, !item.done).then(props.reload)}
            />
            <input
              data-uid={item.uid}
              value={item.title}
              placeholder={t("checklistItem")}
              onBlur={(e) => e.currentTarget.value !== item.title && api.itemTitle(item.uid, e.currentTarget.value)}
              onKeyDown={async (e) => {
                const input = e.currentTarget;
                if (e.key === "Enter") {
                  e.preventDefault();
                  if (input.value !== item.title) await api.itemTitle(item.uid, input.value);
                  if (input.value.trim() === "") return input.blur();
                  add(item.uid);
                } else if (e.key === "Backspace" && input.value === "") {
                  e.preventDefault();
                  const prev = props.items[i() - 1];
                  await api.deleteItem(item.uid);
                  await props.reload();
                  if (prev) focus(prev.uid);
                } else if (e.key === "ArrowUp" && props.items[i() - 1]) {
                  e.preventDefault();
                  focus(props.items[i() - 1].uid);
                } else if (e.key === "ArrowDown" && props.items[i() + 1]) {
                  e.preventDefault();
                  focus(props.items[i() + 1].uid);
                }
              }}
              onPaste={async (e) => {
                const text = e.clipboardData?.getData("text") ?? "";
                const lines = text.split(/\r?\n/).map((l) => l.trim().replace(/^([-*•–]|\[[ xX]?\]|\d+[.)])\s+/, "")).filter(Boolean);
                if (lines.length < 2) return;
                e.preventDefault();
                let after = item.uid;
                await api.itemTitle(item.uid, e.currentTarget.value + lines[0]);
                for (const line of lines.slice(1)) after = await api.addItem(props.task, after, line);
                await props.reload();
                focus(after);
              }}
            />
          </div>
        )}
      </For>
    </div>
  );
}
