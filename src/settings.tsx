import { createSignal, flush, For, Match, onSettled, Show, Switch } from "solid-js";
import { render } from "@solidjs/web";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";
import type { CalendarSettings, Forge, IssueSettings } from "./api";
import { locale, t } from "./i18n";
import { followUndo } from "./undo";
import "./styles/base.scss";
import "./styles/settings.scss";

type Status = { folder: string | null; last: number | null; error: string | null; code: string | null };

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
  const [status, setStatus] = createSignal<Status>({ folder: null, last: null, error: null, code: null });
  const [locked, setLocked] = createSignal<string | null>(null);
  const [code, setCode] = createSignal("");
  const [wrong, setWrong] = createSignal(false);
  const [shown, setShown] = createSignal(false);
  const [busy, setBusy] = createSignal(false);
  const [atLogin, setAtLogin] = createSignal(false);
  let pane!: HTMLDivElement;
  const fit = async () => {
    const win = getCurrentWindow();
    const [size, scale] = await Promise.all([win.innerSize(), win.scaleFactor()]);
    // the size Tauri gives and takes includes the title bar here
    const titleBar = size.height / scale - window.innerHeight;
    const height = pane.getBoundingClientRect().height;
    // a hidden page measures as nothing
    if (height < 60) return;
    await win.setSize(new LogicalSize(480, Math.ceil(height + titleBar)));
  };
  const refresh = () =>
    invoke<Status>("sync_status").then((s) => {
      setStatus(s);
      flush();
      return fit();
    });

  onSettled(() => {
    invoke<boolean>("at_login").then(setAtLogin);
    refresh().then(() => getCurrentWindow().show());
    const off = listen("sync-status", refresh);
    const timer = setInterval(refresh, 30000);
    return () => {
      clearInterval(timer);
      off.then((f) => f());
    };
  });

  const question = { title: t("joinTitle"), prompt: t("joinPrompt"), add: t("joinAdd"), replace: t("joinReplace"), cancel: t("cancelTask") };
  const choose = async () => {
    const before = status().code;
    setBusy(true);
    setWrong(false);
    setLocked(await invoke<string | null>("choose_sync_folder", { question }).catch(() => null));
    setBusy(false);
    await refresh();
    // a new code, so the other devices need it next
    if (!before && status().code) show();
  };
  const enter = async (e: Event) => {
    e.preventDefault();
    setBusy(true);
    const opened = await invoke<boolean>("enter_sync_code", { folder: waiting(), code: code(), question }).catch(() => false);
    setWrong(!opened);
    if (opened) {
      setLocked(null);
      setCode("");
    }
    setBusy(false);
    refresh();
  };
  const show = () => {
    setShown(true);
    flush();
    fit();
  };

  const folderName = () => status().folder?.split(/[\\/]/).filter(Boolean).pop() ?? "";
  const otherCode = () => (status().error?.startsWith("code:") ? status().error!.slice(5) : "");
  const waiting = () => locked() ?? (otherCode() ? status().folder : null);
  const problem = () => {
    const error = status().error;
    if (!error) return "";
    if (otherCode()) return status().code ? t("syncCodeError", otherCode()) : t("notSynced");
    return error.startsWith("file:") ? t("syncFileError", error.slice(5)) : t("syncFolderError");
  };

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
          {problem() ? problem() : status().last ? t("lastSynced", ago(status().last!)) : t("notSynced")}
        </p>
        <div class="buttons">
          <button class="push" disabled={busy()} onClick={() => invoke("sync_now").catch(() => {}).then(refresh)}>
            {t("syncNow")}
          </button>
          <button class="push" disabled={busy()} onClick={choose}>
            {t("chooseFolder")}
          </button>
          <span class="spacer" />
          <button class="push" onClick={() => (setShown(false), invoke("stop_sync").then(refresh))}>
            {t("stopSync")}
          </button>
        </div>
        <Show when={status().code}>
          <p class="hint below">{t("syncEncrypted")}</p>
          <div class="code">
            <Show
              when={shown()}
              fallback={
                <button class="push" onClick={show}>
                  {t("showCode")}
                </button>
              }
            >
              <code>{status().code}</code>
              <button class="push" onClick={() => navigator.clipboard.writeText(status().code!)}>
                {t("copyCode")}
              </button>
            </Show>
          </div>
        </Show>
      </Show>
      <Show when={waiting()}>
        <form class="enter-code" onSubmit={enter}>
          <p>{t("enterCode")}</p>
          <div class="code">
            <input class="field" spellcheck={false} autocomplete="off" placeholder="XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XX" value={code()} onInput={(e) => setCode(e.currentTarget.value)} />
            <button class="push" disabled={busy() || !code().trim()}>
              {t("connect")}
            </button>
          </div>
          <p class={wrong() ? "error" : "hint"}>{t(wrong() ? "wrongCode" : "lostCode")}</p>
        </form>
      </Show>
      <Issues resized={fit} />
      <Show when={document.documentElement.classList.contains("mac")}>
        <Calendars resized={fit} />
      </Show>
      <section class="general">
        <label class="check">
          <input
            type="checkbox"
            checked={atLogin()}
            onChange={(e) => {
              const on = e.currentTarget.checked;
              invoke("set_at_login", { on }).then(() => setAtLogin(on), () => invoke<boolean>("at_login").then(setAtLogin));
            }}
          />
          {t("openAtLogin")}
        </label>
        <p class="hint">{t("remindersNeedRydd")}</p>
      </section>
    </div>
  );
}

function Calendars(props: { resized: () => unknown }) {
  const [s, setS] = createSignal<CalendarSettings | null>(null);
  const load = () =>
    invoke<CalendarSettings>("calendar_settings").then((v) => {
      setS(v);
      flush();
      props.resized();
    });

  onSettled(() => {
    load();
    const off = listen("calendar", load);
    return () => {
      off.then((f) => f());
    };
  });

  return (
    <section class="calendars">
      <h2>{t("calendarTitle")}</h2>
      <label class="check">
        <input type="checkbox" checked={s()?.on ?? false} onChange={(e) => invoke("set_calendar", { on: e.currentTarget.checked })} />
        {t("showEvents")}
      </label>
      <Show when={s()?.on}>
        <Switch>
          <Match when={s()!.access === "denied"}>
            <p class="hint below">{t("calendarDenied")}</p>
          </Match>
          <Match when={s()!.access === "granted"}>
            <div class="calendar-list">
              <For each={s()!.calendars}>
                {(c) => (
                  <label class="check">
                    <input type="checkbox" checked={c.shown} onChange={(e) => invoke("show_calendar", { id: c.id, shown: e.currentTarget.checked })} />
                    <span class="dot" style={{ background: c.color ? `rgb(${c.color})` : undefined }} />
                    <span class="name">{c.title}</span>
                    <span class="account">{c.account}</span>
                  </label>
                )}
              </For>
            </div>
          </Match>
        </Switch>
      </Show>
    </section>
  );
}

function Issues(props: { resized: () => unknown }) {
  const [s, setS] = createSignal<IssueSettings | null>(null);
  const [githubToken, setGithubToken] = createSignal("");
  const [gitlabHost, setGitlabHost] = createSignal("");
  const [gitlabToken, setGitlabToken] = createSignal("");
  const [failed, setFailed] = createSignal<Forge | null>(null);
  const [busy, setBusy] = createSignal(false);
  const load = () =>
    invoke<IssueSettings>("issue_settings").then((v) => {
      setS(v);
      flush();
      props.resized();
    });

  onSettled(() => {
    load();
    const off = listen("issue-status", load);
    return () => {
      off.then((f) => f());
    };
  });

  const connect = async (forge: Forge) => {
    setBusy(true);
    setFailed(null);
    try {
      if (forge === "github") await invoke("connect_github", { token: githubToken() });
      else await invoke("connect_gitlab", { host: gitlabHost(), token: gitlabToken() });
      setGithubToken("");
      setGitlabToken("");
    } catch {
      setFailed(forge);
    }
    setBusy(false);
    load();
  };
  const option = (key: string, value: string) => invoke("set_issue_option", { key, value }).then(load);
  const importing = (on: boolean) => {
    const first = s()?.places[0]?.id;
    if (on && !s()?.target && first) option("issueTarget", first);
    option("issueImport", on ? "on" : "off");
  };

  return (
    <section class="issues">
      <h2>{t("issuesTitle")}</h2>
      <p class="hint">{t("issuesHint")}</p>
      <div class="forge">
        <span class="forge-name">GitHub</span>
        <Show
          when={s()?.github}
          fallback={
            <>
              <input class="field" type="password" placeholder={t("token")} value={githubToken()} onInput={(e) => setGithubToken(e.currentTarget.value)} />
              <button class="push" disabled={busy() || !githubToken().trim()} onClick={() => connect("github")}>
                {t("connect")}
              </button>
            </>
          }
        >
          <span class="who">{t("connectedAs", `@${s()!.github}`)}</span>
          <button class="push" onClick={() => invoke("disconnect", { forge: "github" }).then(load)}>
            {t("disconnect")}
          </button>
        </Show>
      </div>
      <Show when={failed() === "github"}>
        <p class="error">{t("connectFailed")}</p>
      </Show>
      <div class="forge">
        <span class="forge-name">GitLab</span>
        <Show
          when={s()?.gitlab}
          fallback={
            <>
              <input class="field host" placeholder="gitlab.com" value={gitlabHost()} onInput={(e) => setGitlabHost(e.currentTarget.value)} />
              <input class="field" type="password" placeholder={t("token")} value={gitlabToken()} onInput={(e) => setGitlabToken(e.currentTarget.value)} />
              <button class="push" disabled={busy() || !gitlabToken().trim()} onClick={() => connect("gitlab")}>
                {t("connect")}
              </button>
            </>
          }
        >
          <span class="who">{t("connectedAs", `@${s()!.gitlab} (${s()!.gitlabHost})`)}</span>
          <button class="push" onClick={() => invoke("disconnect", { forge: "gitlab" }).then(load)}>
            {t("disconnect")}
          </button>
        </Show>
      </div>
      <Show when={failed() === "gitlab"}>
        <p class="error">{t("connectFailed")}</p>
      </Show>
      <Show when={s()?.github || s()?.gitlab}>
        <Show when={s()!.places.length} fallback={<p class="hint below">{t("importNowhere")}</p>}>
          <label class="check">
            <input type="checkbox" checked={s()!.import} onChange={(e) => importing(e.currentTarget.checked)} />
            {t("importAssigned")}
            <select value={s()!.target ?? s()!.places[0].id} onChange={(e) => option("issueTarget", e.currentTarget.value)}>
              <For each={s()!.places}>{(p) => <option value={p.id}>{p.title || t("newArea")}</option>}</For>
            </select>
          </label>
        </Show>
        <label class="check">
          <input type="checkbox" checked={s()!.tickOff} onChange={(e) => option("issueTickOff", e.currentTarget.checked ? "on" : "off")} />
          {t("tickOffClosed")}
        </label>
        <Show when={s()!.error}>
          <p class="error">{s()!.error}</p>
        </Show>
      </Show>
    </section>
  );
}

render(() => <Settings />, document.getElementById("root")!);
