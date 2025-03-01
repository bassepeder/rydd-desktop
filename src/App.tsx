import { onMount } from "solid-js";
import { getCurrentWindow } from "@tauri-apps/api/window";
import Sidebar from "./Sidebar";
import ListView from "./ListView";
import { reload, setWindowFocused, windowFocused } from "./state";
import "./styles/base.scss";
import "./styles/sidebar.scss";
import "./styles/list.scss";
import "./styles/editor.scss";

export default function App() {
  onMount(async () => {
    window.addEventListener("focus", () => setWindowFocused(true));
    window.addEventListener("blur", () => setWindowFocused(false));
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
    </div>
  );
}
