import { render } from "solid-js/web";
import App from "./App";

if (navigator.userAgent.includes("Mac")) document.documentElement.classList.add("mac");
if ((window as any).__RYDD_GLASS__) document.documentElement.classList.add("glass");
document.addEventListener("contextmenu", (e) => e.preventDefault());

render(() => <App />, document.getElementById("root")!);
