import { createSignal, flush, onSettled, Show } from "solid-js";
import { render } from "@solidjs/web";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";
import { locale, t } from "./i18n";
import { followUndo } from "./undo";
import "./styles/base.scss";
import "./styles/settings.scss";

type Status = { folder: string | null; last: number | null; error: string | null };

if (navigator.userAgent.includes("Mac")) document.documentElement.classList.add("mac");
if ((window as any).__RYDD_GLASS__) document.documentElement.classList.add("glass");
document.addEventListener("contextmenu", (e) => e.preventDefault());
followUndo(false);
invoke<string | null>("accent_color").then((rgb) => rgb && document.documentElement.style.setProperty("--accent-rgb", rgb));

function ago(ms: number) {
  const minutes = Math.round((Date.now() - ms) / 60000);
  if (minutes < 1) return t("justNow");
  return new Intl.RelativeTimeFormat(locale, { numeric: "auto" }).format(
    minutes < 60 ? -minutes : -Math.round(minutes / 60),
    minutes < 60 ? "minute" : "hour",
  );
}

function Settings() {
  const [status, setStatus] = createSignal<Status>({ folder: null, last: null, error: null });
  const [busy, setBusy] = createSignal(false);
  let pane!: HTMLDivElement;
  const fit = async () => {
    const win = getCurrentWindow();
    const [size, scale] = await Promise.all([win.innerSize(), win.scaleFactor()]);
    // the size Tauri gives and takes includes the title bar here
    const titleBar = size.height / scale - window.innerHeight;
    await win.setSize(new LogicalSize(480, Math.ceil(pane.getBoundingClientRect().height + titleBar)));
  };
  const refresh = () =>
    invoke<Status>("sync_status").then((s) => {
      setStatus(s);
      flush();
      return fit();
    });

  onSettled(() => {
    refresh().then(() => getCurrentWindow().show());
    const off = listen("sync-status", refresh);
    const timer = setInterval(refresh, 30000);
    return () => {
      clearInterval(timer);
      off.then((f) => f());
    };
  });

  const choose = async () => {
    setBusy(true);
    await invoke("choose_sync_folder", { title: t("joinTitle"), prompt: t("joinPrompt"), add: t("joinAdd"), replace: t("joinReplace"), cancel: t("cancelTask") }).catch(() => {});
    setBusy(false);
    refresh();
  };

  const folderName = () => status().folder?.split(/[\\/]/).filter(Boolean).pop() ?? "";

  return (
    <div class="settings-pane" ref={pane}>
      <h2>{t("sync")}</h2>
      <Show
        when={status().folder}
        fallback={
          <>
            <p class="hint">{t("syncHint")}</p>
            <div class="buttons">
              <button class="push" disabled={busy()} onClick={choose}>
                {t("chooseFolder")}
              </button>
            </div>
          </>
        }
      >
        <p>{t("syncingThrough", folderName())}</p>
        <p class="hint" title={status().folder ?? ""}>
          {status().error ? t("syncFolderError") : status().last ? t("lastSynced", ago(status().last!)) : t("notSynced")}
        </p>
        <div class="buttons">
          <button class="push" disabled={busy()} onClick={() => invoke("sync_now").catch(() => {}).then(refresh)}>
            {t("syncNow")}
          </button>
          <button class="push" disabled={busy()} onClick={choose}>
            {t("chooseFolder")}
          </button>
          <span class="spacer" />
          <button class="push" onClick={() => invoke("stop_sync").then(refresh)}>
            {t("stopSync")}
          </button>
        </div>
      </Show>
    </div>
  );
}

render(() => <Settings />, document.getElementById("root")!);
