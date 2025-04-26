import { onMount, Show } from "solid-js";
import { getCurrentWindow } from "@tauri-apps/api/window";
import Sidebar from "./Sidebar";
import ListView from "./ListView";
import WhenPicker, { picker } from "./WhenPicker";
import { onKeyDown } from "./keyboard";
import "./menu";
import { reload, setWindowFocused, windowFocused } from "./state";
import "./styles/base.scss";
import "./styles/sidebar.scss";
import "./styles/list.scss";
import "./styles/editor.scss";
import "./styles/popover.scss";

export default function App() {
  onMount(async () => {
    window.addEventListener("focus", () => setWindowFocused(true));
    window.addEventListener("blur", () => setWindowFocused(false));
    window.addEventListener("keydown", onKeyDown);
    await reload().catch(() => {});
    // not in rAF, which doesn't run while the window is hidden
    getCurrentWindow().show();
  });

  return (
    <div class="app" classList={{ inactive: !windowFocused() }}>
      <div class="drag" data-tauri-drag-region />
      <Sidebar />
      <main>
        <ListView />
      </main>
      <Show when={picker()}>
        <WhenPicker />
      </Show>
    </div>
  );
}
