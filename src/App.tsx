import { createSignal, onMount } from "solid-js";
import { getCurrentWindow } from "@tauri-apps/api/window";
import Sidebar from "./Sidebar";
import "./styles/base.scss";
import "./styles/sidebar.scss";

export default function App() {
  const [list, setList] = createSignal("inbox");

  onMount(() => {
    // not in rAF, which doesn't run while the window is hidden
    getCurrentWindow().show();
  });

  return (
    <div class="app">
      <div class="drag" data-tauri-drag-region />
      <Sidebar selected={list()} onSelect={setList} />
      <main />
    </div>
  );
}
