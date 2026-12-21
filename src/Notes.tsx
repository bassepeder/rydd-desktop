import { createEffect, createSignal, flush, For, Show } from "solid-js";
import { api } from "./api";

type Part = { text: string; url?: string };

function trim(url: string) {
  while (/[.,;:!?'")\]]$/.test(url)) {
    // keep the bracket when the link has its own, like on wikipedia
    if (url.endsWith(")") && (url.match(/\(/g) ?? []).length >= (url.match(/\)/g) ?? []).length) break;
    url = url.slice(0, -1);
  }
  return url;
}

export function parts(text: string): Part[] {
  const out: Part[] = [];
  let at = 0;
  for (const m of text.matchAll(/\bhttps?:\/\/[^\s<>"]+/g)) {
    const url = trim(m[0]);
    if (m.index > at) out.push({ text: text.slice(at, m.index) });
    out.push({ text: url, url });
    at = m.index + url.length;
  }
  if (at < text.length) out.push({ text: text.slice(at) });
  return out;
}

function offsetAt(el: HTMLElement, x: number, y: number) {
  let node: Node | null = null;
  let offset = 0;
  if (typeof document.caretPositionFromPoint === "function") {
    const pos = document.caretPositionFromPoint(x, y);
    node = pos?.offsetNode ?? null;
    offset = pos?.offset ?? 0;
  } else if (typeof document.caretRangeFromPoint === "function") {
    const range = document.caretRangeFromPoint(x, y);
    node = range?.startContainer ?? null;
    offset = range?.startOffset ?? 0;
  }
  if (!node || !el.contains(node)) return null;
  const range = document.createRange();
  range.setStart(el, 0);
  range.setEnd(node, offset);
  return range.toString().length;
}

export default function Notes(props: {
  class: string;
  value: string;
  placeholder: string;
  onInput: (value: string) => void;
  onBlur: () => void;
  onKeyDown?: (e: KeyboardEvent) => void;
}) {
  const [editing, setEditing] = createSignal(false);
  let area: HTMLTextAreaElement | undefined;
  const links = () => parts(props.value).some((p) => p.url);

  const grow = () => {
    if (!area) return;
    area.style.height = "auto";
    area.style.height = area.scrollHeight + "px";
  };
  createEffect(
    () => props.value,
    () => {
      requestAnimationFrame(grow);
    },
  );

  const edit = (at: number | null) => {
    setEditing(true);
    flush();
    grow();
    area?.focus();
    if (at !== null) area?.setSelectionRange(at, at);
  };

  return (
    <Show
      when={editing() || !links()}
      fallback={
        <div
          class={[props.class, "shown"]}
          tabindex={0}
          onFocus={() => edit(null)}
          onMouseDown={(e) => {
            e.preventDefault();
            if ((e.target as HTMLElement).closest("a")) return;
            edit(offsetAt(e.currentTarget, e.clientX, e.clientY));
          }}
        >
          <For each={parts(props.value)}>
            {(p) => (
              <Show when={p.url} fallback={p.text}>
                <a href={p.url} onClick={(e) => (e.preventDefault(), api.openLink(p.url!))}>
                  {p.text}
                </a>
              </Show>
            )}
          </For>
        </div>
      }
    >
      <textarea
        ref={(el) => (area = el)}
        class={props.class}
        rows={1}
        value={props.value}
        placeholder={props.placeholder}
        onInput={(e) => {
          props.onInput(e.currentTarget.value);
          grow();
        }}
        onBlur={() => {
          setEditing(false);
          props.onBlur();
        }}
        onKeyDown={(e) => props.onKeyDown?.(e)}
      />
    </Show>
  );
}
