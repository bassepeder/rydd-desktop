import { createSignal, onSettled, Show } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { api } from "./api";
import { getCurrentWindow } from "@tauri-apps/api/window";
import Sidebar from "./Sidebar";
import ListView from "./ListView";
import WhenPicker, { picker } from "./WhenPicker";
import Finder, { finder } from "./Finder";
import { onKeyDown } from "./keyboard";
import "./menu";
import { reload, setWindowFocused, windowFocused } from "./state";
import "./styles/base.scss";
import "./styles/sidebar.scss";
import "./styles/list.scss";
import "./styles/editor.scss";
import "./styles/popover.scss";

async function followAccent() {
  const rgb = await invoke<string | null>("accent_color").catch(() => null);
  if (rgb) document.documentElement.style.setProperty("--accent-rgb", rgb);
}

let glass = false;

async function placeGlass(width: number) {
  return invoke<string | null>("sidebar_glass", { width }).catch(() => null);
}

export default function App() {
  const [width, setWidth] = createSignal(240);

  const resize = (e: PointerEvent) => {
    const el = e.currentTarget as HTMLElement;
    el.setPointerCapture(e.pointerId);
    const startX = e.clientX;
    const start = width();
    const move = (ev: PointerEvent) => {
      const w = Math.round(Math.min(360, Math.max(180, start + ev.clientX - startX)));
      setWidth(w);
      if (glass) placeGlass(w);
    };
    const up = () => {
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", up);
      api.setSetting("sidebarWidth", String(width()));
    };
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", up);
  };

  const start = async () => {
    const saved = Number(await api.setting("sidebarWidth").catch(() => null)) || 240;
    setWidth(saved);
    const look = await placeGlass(saved);
    glass = !!look;
    document.documentElement.classList.toggle("floating", look == "floating");
    followAccent();
    window.addEventListener("focus", () => {
      setWindowFocused(true);
      followAccent();
    });
    window.addEventListener("blur", () => setWindowFocused(false));
    window.addEventListener("keydown", onKeyDown);
    await reload().catch(() => {});
    // not in rAF, which doesn't run while the window is hidden
    getCurrentWindow().show();
  };

  onSettled(() => {
    start();
  });

  return (
    <div class={["app", { inactive: !windowFocused() }]} style={{ "--sidebar-width": `${width()}px` }}>
      <div class="drag" data-tauri-drag-region />
      <Sidebar />
      <div class="resizer" onPointerDown={resize} />
      <main>
        <ListView />
      </main>
      <Show when={picker()}>
        <WhenPicker />
      </Show>
      <Show when={finder()}>
        <Finder />
      </Show>
    </div>
  );
}
