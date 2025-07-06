import { createEffect, createSignal, For, on, Show } from "solid-js";
import { api } from "./api";
import { t } from "./i18n";

export default function Tags(props: { uid: string; tags: string[]; editing: boolean; onDone: () => void; reload: () => Promise<unknown> }) {
  const [text, setText] = createSignal("");
  const [all, setAll] = createSignal<string[]>([]);
  const [open, setOpen] = createSignal(false);
  let input: HTMLInputElement | undefined;

  createEffect(
    on(
      () => props.editing,
      (editing) => {
        if (!editing) return;
        setOpen(true);
        api.allTags().then(setAll);
        requestAnimationFrame(() => input?.focus());
      },
    ),
  );

  const matches = () => {
    const q = text().trim().toLowerCase();
    return all().filter((tag) => !props.tags.includes(tag) && (!q || tag.toLowerCase().includes(q))).slice(0, 6);
  };

  const set = async (tags: string[]) => {
    await api.setTags(props.uid, tags);
    await props.reload();
  };

  const add = async (tag: string) => {
    if (!tag.trim()) return;
    setText("");
    await set([...props.tags, tag.trim()]);
    api.allTags().then(setAll);
  };

  const finish = () => {
    setOpen(false);
    setText("");
    props.onDone();
  };

  return (
    <div class="tags">
      <For each={props.tags}>
        {(tag) => (
          <span class="tag-pill big" onClick={() => (setOpen(true), api.allTags().then(setAll), requestAnimationFrame(() => input?.focus()))}>
            {tag}
          </span>
        )}
      </For>
      <Show when={open()}>
        <div class="tag-field">
          <input
            ref={input}
            value={text()}
            autocorrect="off"
            spellcheck={false}
            placeholder={t("addTag")}
            onInput={(e) => setText(e.currentTarget.value)}
            onBlur={() => setTimeout(finish, 120)}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                const exact = all().find((x) => x.toLowerCase() === text().trim().toLowerCase());
                add(exact ?? (text().trim() || matches()[0] || ""));
              } else if (e.key === "Escape") {
                e.preventDefault();
                finish();
              } else if (e.key === "Backspace" && text() === "" && props.tags.length) {
                set(props.tags.slice(0, -1));
              }
            }}
          />
          <Show when={matches().length}>
            <div class="tag-suggestions">
              <For each={matches()}>
                {(tag) => (
                  <div class="tag-suggestion" onMouseDown={(e) => (e.preventDefault(), add(tag))}>
                    {tag}
                  </div>
                )}
              </For>
            </div>
          </Show>
        </div>
      </Show>
    </div>
  );
}
