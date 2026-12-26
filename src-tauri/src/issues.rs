use crate::commands::Db;
use rydd_core::issues::{Forge, Issue, IssueLink, find_link};
use rydd_core::model::Destination;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

const SERVICE: &str = "app.rydd";
// a few per round, so a long list of links doesn't eat the rate limit
const CHECKS: usize = 40;

static WAKE: OnceLock<Mutex<Sender<()>>> = OnceLock::new();

fn today() -> chrono::NaiveDate {
    chrono::Local::now().date_naive()
}

fn setting(app: &AppHandle, key: &str) -> Option<String> {
    app.state::<Db>().0.lock().unwrap().setting(key).ok().flatten().filter(|v| !v.is_empty())
}

fn set(app: &AppHandle, key: &str, value: &str) {
    let _ = app.state::<Db>().0.lock().unwrap().set_setting(key, value);
}

// read once per launch, since every read can bring up a Keychain prompt
static TOKENS: Mutex<Option<HashMap<String, Option<String>>>> = Mutex::new(None);

fn token(account: &str) -> Option<String> {
    let mut cache = TOKENS.lock().unwrap();
    let cache = cache.get_or_insert_with(HashMap::new);
    cache.entry(account.to_string()).or_insert_with(|| keyring::Entry::new(SERVICE, account).ok()?.get_password().ok()).clone()
}

fn save_token(account: &str, token: &str) -> Result<(), String> {
    keyring::Entry::new(SERVICE, account).and_then(|e| e.set_password(token)).map_err(|e| e.to_string())?;
    TOKENS.lock().unwrap().get_or_insert_with(HashMap::new).insert(account.into(), Some(token.into()));
    Ok(())
}

fn forget_token(account: &str) {
    if let Ok(e) = keyring::Entry::new(SERVICE, account) {
        let _ = e.delete_credential();
    }
    TOKENS.lock().unwrap().get_or_insert_with(HashMap::new).insert(account.into(), None);
}

fn gitlab(app: &AppHandle) -> Option<(String, String)> {
    let host = setting(app, "gitlabHost")?;
    let token = token(&format!("gitlab:{host}"))?;
    Some((host, token))
}

fn client() -> reqwest::blocking::Client {
    reqwest::blocking::Client::builder().user_agent("Rydd").timeout(Duration::from_secs(20)).build().unwrap()
}

fn github_get<T: DeserializeOwned>(c: &reqwest::blocking::Client, token: &str, path: &str) -> Result<T, String> {
    c.get(format!("https://api.github.com{path}"))
        .bearer_auth(token)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .send()
        .and_then(|r| r.error_for_status())
        .and_then(|r| r.json())
        .map_err(|e| e.to_string())
}

fn gitlab_get<T: DeserializeOwned>(c: &reqwest::blocking::Client, host: &str, token: &str, path: &str) -> Result<T, String> {
    c.get(format!("https://{host}/api/v4{path}"))
        .header("PRIVATE-TOKEN", token)
        .send()
        .and_then(|r| r.error_for_status())
        .and_then(|r| r.json())
        .map_err(|e| e.to_string())
}

#[derive(Deserialize)]
struct GithubItem {
    html_url: String,
    title: String,
    state: String,
    #[serde(default)]
    merged: bool,
}

#[derive(Deserialize)]
struct GitlabItem {
    web_url: String,
    title: String,
    state: String,
}

#[derive(Deserialize)]
struct User {
    #[serde(alias = "username")]
    login: String,
}

fn gitlab_state(state: &str) -> String {
    match state {
        "opened" => "open",
        "merged" => "merged",
        _ => "closed",
    }
    .into()
}

fn assigned(app: &AppHandle, c: &reqwest::blocking::Client) -> Result<Vec<Issue>, String> {
    let mut out = vec![];
    if let Some(t) = token("github") {
        let items: Vec<GithubItem> = github_get(c, &t, "/issues?filter=assigned&state=open&per_page=100")?;
        out.extend(items.into_iter().filter_map(|i| Some(Issue { link: find_link(&i.html_url)?, title: i.title, state: "open".into() })));
    }
    if let Some((host, t)) = gitlab(app) {
        for path in
            ["/issues?scope=assigned_to_me&state=opened&per_page=100", "/merge_requests?scope=assigned_to_me&state=opened&per_page=100"]
        {
            let items: Vec<GitlabItem> = gitlab_get(c, &host, &t, path)?;
            out.extend(
                items
                    .into_iter()
                    .filter_map(|i| Some(Issue { link: find_link(&i.web_url)?, title: i.title, state: gitlab_state(&i.state) })),
            );
        }
    }
    Ok(out)
}

fn look_up(app: &AppHandle, c: &reqwest::blocking::Client, link: &IssueLink) -> Option<Issue> {
    let (kind, n) = (if link.merge { "pulls" } else { "issues" }, link.number);
    let (title, state) = match link.forge {
        Forge::Github => {
            let i: GithubItem = github_get(c, &token("github")?, &format!("/repos/{}/{kind}/{n}", link.repo)).ok()?;
            let state = if i.merged {
                "merged"
            } else if i.state == "open" {
                "open"
            } else {
                "closed"
            };
            (i.title, state.to_string())
        }
        Forge::Gitlab => {
            let (host, t) = gitlab(app).filter(|(h, _)| *h == link.host)?;
            let kind = if link.merge { "merge_requests" } else { "issues" };
            let path = format!("/projects/{}/{kind}/{n}", link.repo.replace('/', "%2F"));
            let i: GitlabItem = gitlab_get(c, &host, &t, &path).ok()?;
            (i.title, gitlab_state(&i.state))
        }
    };
    Some(Issue { link: link.clone(), title, state })
}

fn target(value: &str) -> Option<Destination> {
    match value.split_once(':')? {
        ("area", uid) => Some(Destination::Area(uid.into())),
        ("project", uid) => Some(Destination::Project(uid.into())),
        _ => None,
    }
}

fn refresh(app: &AppHandle) -> Result<bool, String> {
    if token("github").is_none() && gitlab(app).is_none() {
        return Ok(false);
    }
    let c = client();
    let found = assigned(app, &c)?;
    let dest = setting(app, "issueImport").filter(|v| v == "on").and(setting(app, "issueTarget")).and_then(|t| target(&t));
    let tick_off = setting(app, "issueTickOff").as_deref() == Some("on");
    let db = app.state::<Db>();
    let before = db.0.lock().unwrap().issue_states().map_err(|e| e.to_string())?;
    let mut imported = 0;
    {
        let mut store = db.0.lock().unwrap();
        for issue in &found {
            store.save_issue(issue).map_err(|e| e.to_string())?;
        }
        // only into a list that stays on this computer, so work issues never reach the other devices
        if let Some(dest) = dest.filter(|d| store.is_local(d).unwrap_or(false)) {
            imported = store.import_issues(&found, &dest, today()).map_err(|e| e.to_string())?;
        }
    }
    let known: HashSet<String> = found.into_iter().map(|i| i.link.url).collect();
    let links = db.0.lock().unwrap().linked_issues().map_err(|e| e.to_string())?;
    for link in links.into_iter().filter(|l| !known.contains(&l.url)).take(CHECKS) {
        if let Some(issue) = look_up(app, &c, &link) {
            db.0.lock().unwrap().save_issue(&issue).map_err(|e| e.to_string())?;
        }
    }
    let mut ticked = 0;
    if tick_off {
        ticked = db.0.lock().unwrap().tick_off_closed(today()).map_err(|e| e.to_string())?;
    }
    let after = db.0.lock().unwrap().issue_states().map_err(|e| e.to_string())?;
    Ok(imported > 0 || ticked > 0 || after != before)
}

fn run(app: &AppHandle) {
    match refresh(app) {
        Ok(changed) => {
            set(app, "issueError", "");
            if changed {
                let _ = app.emit("changed", ());
                crate::sync::soon(app);
            }
        }
        Err(e) => set(app, "issueError", &e),
    }
    let _ = app.emit("issue-status", ());
}

pub fn soon() {
    if let Some(tx) = WAKE.get() {
        let _ = tx.lock().unwrap().send(());
    }
}

pub fn start(app: &AppHandle) {
    let (tx, rx) = channel::<()>();
    let _ = WAKE.set(Mutex::new(tx));
    let app = app.clone();
    std::thread::spawn(move || {
        loop {
            run(&app);
            match rx.recv_timeout(Duration::from_secs(300)) {
                Ok(()) => while rx.recv_timeout(Duration::from_millis(500)).is_ok() {},
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    });
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Place {
    id: String,
    title: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueSettings {
    github: Option<String>,
    gitlab: Option<String>,
    gitlab_host: Option<String>,
    import: bool,
    target: Option<String>,
    tick_off: bool,
    error: Option<String>,
    places: Vec<Place>,
}

// async, so a Keychain prompt doesn't hold up the window
#[tauri::command]
pub async fn issue_settings(app: AppHandle) -> Result<IssueSettings, String> {
    let places = app.state::<Db>().0.lock().unwrap().local_lists().map_err(|e| e.to_string())?;
    Ok(IssueSettings {
        github: token("github").and(setting(&app, "githubLogin")),
        gitlab: gitlab(&app).and(setting(&app, "gitlabLogin")),
        gitlab_host: setting(&app, "gitlabHost"),
        import: setting(&app, "issueImport").as_deref() == Some("on"),
        target: setting(&app, "issueTarget"),
        tick_off: setting(&app, "issueTickOff").as_deref() == Some("on"),
        error: setting(&app, "issueError"),
        places: places.into_iter().map(|(id, title)| Place { id, title }).collect(),
    })
}

#[tauri::command]
pub async fn connect_github(app: AppHandle, token: String) -> Result<(), String> {
    let token = token.trim().to_string();
    let user: User = tauri::async_runtime::spawn_blocking({
        let token = token.clone();
        move || github_get(&client(), &token, "/user")
    })
    .await
    .map_err(|e| e.to_string())??;
    save_token("github", &token)?;
    set(&app, "githubLogin", &user.login);
    soon();
    Ok(())
}

#[tauri::command]
pub async fn connect_gitlab(app: AppHandle, host: String, token: String) -> Result<(), String> {
    let host = host.trim().trim_start_matches("https://").trim_end_matches('/').to_string();
    let host = if host.is_empty() { "gitlab.com".to_string() } else { host };
    let token = token.trim().to_string();
    let user: User = tauri::async_runtime::spawn_blocking({
        let (host, token) = (host.clone(), token.clone());
        move || gitlab_get(&client(), &host, &token, "/user")
    })
    .await
    .map_err(|e| e.to_string())??;
    save_token(&format!("gitlab:{host}"), &token)?;
    set(&app, "gitlabHost", &host);
    set(&app, "gitlabLogin", &user.login);
    soon();
    Ok(())
}

#[tauri::command]
pub async fn disconnect(app: AppHandle, forge: Forge) {
    match forge {
        Forge::Github => {
            forget_token("github");
            set(&app, "githubLogin", "");
        }
        Forge::Gitlab => {
            if let Some(host) = setting(&app, "gitlabHost") {
                forget_token(&format!("gitlab:{host}"));
            }
            set(&app, "gitlabHost", "");
            set(&app, "gitlabLogin", "");
        }
    }
    set(&app, "issueError", "");
    let _ = app.emit("issue-status", ());
}

#[tauri::command]
pub fn set_issue_option(app: AppHandle, key: String, value: String) -> Result<(), String> {
    if !["issueImport", "issueTarget", "issueTickOff"].contains(&key.as_str()) {
        return Err("unknown option".into());
    }
    set(&app, &key, &value);
    soon();
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    issue: Issue,
    added: bool,
}

#[tauri::command]
pub async fn assigned_issues(app: AppHandle) -> Result<Vec<Offer>, String> {
    let found = tauri::async_runtime::spawn_blocking({
        let app = app.clone();
        move || assigned(&app, &client())
    })
    .await
    .map_err(|e| e.to_string())??;
    let added = app.state::<Db>().0.lock().unwrap().added_issues().map_err(|e| e.to_string())?;
    Ok(found.into_iter().map(|issue| Offer { added: added.contains(&issue.link.url), issue }).collect())
}
