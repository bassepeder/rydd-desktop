import { render } from "solid-js/web";
import App from "./App";

if (navigator.userAgent.includes("Mac")) document.documentElement.classList.add("mac");
document.addEventListener("contextmenu", (e) => e.preventDefault());

render(() => <App />, document.getElementById("root")!);
