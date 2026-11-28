import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

function typing() {
  const el = document.activeElement as HTMLElement | null;
  return !!el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.isContentEditable);
}

// the menu event reaches every window
export function followUndo(lists: boolean) {
  listen<string>("menu", (e) => {
    if ((e.payload !== "undo" && e.payload !== "redo") || !document.hasFocus()) return;
    if (lists && !typing()) invoke(e.payload);
    else document.execCommand(e.payload);
  });
}
