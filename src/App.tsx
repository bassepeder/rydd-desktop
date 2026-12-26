import { onSettled, Show } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import Sidebar from "./Sidebar";
import ListView from "./ListView";
import WhenPicker, { picker } from "./WhenPicker";
import RepeatPicker, { repeating } from "./RepeatPicker";
import Finder, { finder } from "./Finder";
import { openFrame, resizeSidebar, sidebarHidden } from "./frame";
import { onKeyDown } from "./keyboard";
import "./menu";
import { reload, reloadEvents, setWindowFocused, windowFocused } from "./state";
import "./styles/base.scss";
import "./styles/sidebar.scss";
import "./styles/list.scss";
import "./styles/editor.scss";
import "./styles/popover.scss";

async function followAccent() {
  const rgb = await invoke<string | null>("accent_color").catch(() => null);
  if (rgb) document.documentElement.style.setProperty("--accent-rgb", rgb);
}

export default function App() {
  const start = async () => {
    await openFrame();
    followAccent();
    window.addEventListener("focus", () => {
      setWindowFocused(true);
      followAccent();
      reloadEvents();
    });
    window.addEventListener("blur", () => setWindowFocused(false));
    window.addEventListener("keydown", onKeyDown);
    await reload().catch(() => {});
    // not in rAF, which doesn't run while the window is hidden
    if (!(window as any).__RYDD_HIDDEN__) getCurrentWindow().show();
  };

  onSettled(() => {
    start();
  });

  return (
    <div class={["app", { inactive: !windowFocused() }]}>
      <div class="drag" data-tauri-drag-region />
      <Show when={!sidebarHidden()}>
        <Sidebar />
        <div class="resizer" onPointerDown={resizeSidebar} />
      </Show>
      <main>
        <ListView />
      </main>
      <Show when={picker()}>
        <WhenPicker />
      </Show>
      <Show when={repeating()}>
        <RepeatPicker />
      </Show>
      <Show when={finder()}>
        <Finder />
      </Show>
    </div>
  );
}
