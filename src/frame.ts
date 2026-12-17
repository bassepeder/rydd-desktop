import { createSignal, flush } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { api } from "./api";

// no room for both the sidebar and a list
const narrow = window.matchMedia("(max-width: 639px)");

export const [sidebarHidden, setSidebarHidden] = createSignal(false);
const [width, setWidth] = createSignal(240);
let glass = false;
let hiddenWhenWide = false;

async function placeGlass() {
  const look = await invoke<string | null>("sidebar_glass", { width: sidebarHidden() ? 0 : width() }).catch(() => null);
  glass = !!look;
  document.documentElement.classList.toggle("floating", look == "floating");
}

function layout() {
  document.documentElement.style.setProperty("--sidebar-width", sidebarHidden() ? "0px" : `${width()}px`);
}

function hide(hidden: boolean) {
  setSidebarHidden(hidden);
  flush();
  layout();
  invoke("sidebar_hidden", { hidden });
  return placeGlass();
}

export function toggleSidebar() {
  const hidden = !sidebarHidden();
  // shown in a narrow window, it's only until the window changes
  if (!narrow.matches) {
    hiddenWhenWide = hidden;
    api.setSetting("sidebarHidden", hidden ? "yes" : "");
  }
  hide(hidden);
}

export async function openFrame() {
  const [saved, hidden] = await Promise.all(["sidebarWidth", "sidebarHidden"].map((key) => api.setting(key).catch(() => null)));
  setWidth(Number(saved) || 240);
  hiddenWhenWide = hidden === "yes";
  narrow.addEventListener("change", () => hide(narrow.matches || hiddenWhenWide));
  await hide(narrow.matches || hiddenWhenWide);
}

export function resizeSidebar(e: PointerEvent) {
  const el = e.currentTarget as HTMLElement;
  el.setPointerCapture(e.pointerId);
  const startX = e.clientX;
  const start = width();
  const move = (ev: PointerEvent) => {
    setWidth(Math.round(Math.min(360, Math.max(180, start + ev.clientX - startX))));
    flush();
    layout();
    if (glass) placeGlass();
  };
  const up = () => {
    el.removeEventListener("pointermove", move);
    el.removeEventListener("pointerup", up);
    api.setSetting("sidebarWidth", String(width()));
  };
  el.addEventListener("pointermove", move);
  el.addEventListener("pointerup", up);
}
