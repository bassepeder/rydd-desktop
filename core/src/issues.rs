use crate::model::{Destination, Status};
use crate::store::{NewTask, Result, Store, now_millis};
use chrono::NaiveDate;
use regex::Regex;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Forge {
    Github,
    Gitlab,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueLink {
    pub url: String,
    pub forge: Forge,
    pub host: String,
    pub repo: String,
    pub merge: bool,
    pub number: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    pub link: IssueLink,
    pub title: String,
    pub state: String,
}

static GITHUB: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"https://github\.com/([\w.-]+/[\w.-]+)/(issues|pull)/(\d+)").unwrap());
// the /-/ is how GitLab marks the end of a project path, so any host works
static GITLAB: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"https://([\w.-]+(?::\d+)?)/((?:[\w.-]+/)+[\w.-]+)/-/(issues|merge_requests)/(\d+)").unwrap());

pub fn find_link(text: &str) -> Option<IssueLink> {
    let github = GITHUB.captures(text).and_then(|c| {
        let merge = &c[2] == "pull";
        let url = format!("https://github.com/{}/{}/{}", &c[1], &c[2], &c[3]);
        let number = c[3].parse().ok()?;
        Some((c.get(0)?.start(), IssueLink { url, forge: Forge::Github, host: "github.com".into(), repo: c[1].into(), merge, number }))
    });
    let gitlab = GITLAB.captures(text).and_then(|c| {
        let merge = &c[3] == "merge_requests";
        let url = format!("https://{}/{}/-/{}/{}", &c[1], &c[2], &c[3], &c[4]);
        let number = c[4].parse().ok()?;
        Some((c.get(0)?.start(), IssueLink { url, forge: Forge::Gitlab, host: c[1].into(), repo: c[2].into(), merge, number }))
    });
    let found: Vec<(usize, IssueLink)> = [github, gitlab].into_iter().flatten().collect();
    found.into_iter().min_by_key(|(at, _)| *at).map(|(_, link)| link)
}

impl Store {
    pub fn issue_states(&self) -> Result<HashMap<String, String>> {
        let mut stmt = self.conn.prepare("SELECT url, state FROM issues")?;
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect()
    }

    pub fn save_issue(&self, issue: &Issue) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO issues (url, state, title, checked_at) VALUES (?1, ?2, ?3, ?4)",
            params![issue.link.url, issue.state, issue.title, now_millis()],
        )?;
        Ok(())
    }

    pub fn linked_issues(&self) -> Result<Vec<IssueLink>> {
        let checked: HashMap<String, i64> = {
            let mut stmt = self.conn.prepare("SELECT url, checked_at FROM issues")?;
            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_>>()?
        };
        let mut stmt =
            self.conn.prepare("SELECT notes FROM tasks WHERE status = 'OPEN' AND trashed_at IS NULL AND notes LIKE '%https://%'")?;
        let notes: Vec<String> = stmt.query_map([], |r| r.get(0))?.collect::<Result<_>>()?;
        let mut links: Vec<IssueLink> = notes.iter().filter_map(|n| find_link(n)).collect::<HashSet<_>>().into_iter().collect();
        links.sort_by_key(|l| checked.get(&l.url).copied().unwrap_or(0));
        Ok(links)
    }

    // issues already in a to-do, or added once and since deleted, don't come back
    pub fn added_issues(&self) -> Result<HashSet<String>> {
        let mut stmt = self.conn.prepare("SELECT url FROM issue_imports")?;
        let mut added: HashSet<String> = stmt.query_map([], |r| r.get(0))?.collect::<Result<_>>()?;
        let mut stmt = self.conn.prepare("SELECT notes FROM tasks WHERE notes LIKE '%https://%'")?;
        for notes in stmt.query_map([], |r| r.get::<_, String>(0))? {
            if let Some(link) = find_link(&notes?) {
                added.insert(link.url);
            }
        }
        Ok(added)
    }

    pub fn add_issue(&mut self, issue: &Issue, destination: Destination, today: NaiveDate) -> Result<String> {
        let task =
            NewTask { title: issue.title.clone(), notes: issue.link.url.clone(), destination: Some(destination), ..Default::default() };
        let uid = self.add_task(task, today)?;
        self.conn
            .execute("INSERT OR REPLACE INTO issue_imports (url, imported_at) VALUES (?1, ?2)", params![issue.link.url, now_millis()])?;
        self.save_issue(issue)?;
        Ok(uid)
    }

    pub fn import_issues(&mut self, issues: &[Issue], destination: &Destination, today: NaiveDate) -> Result<usize> {
        let added = self.added_issues()?;
        let new: Vec<&Issue> = issues.iter().filter(|i| !added.contains(&i.link.url)).collect();
        for issue in &new {
            self.add_issue(issue, destination.clone(), today)?;
        }
        Ok(new.len())
    }

    pub fn tick_off_closed(&mut self, today: NaiveDate) -> Result<usize> {
        let states = self.issue_states()?;
        let mut stmt =
            self.conn.prepare("SELECT uid, notes FROM tasks WHERE status = 'OPEN' AND trashed_at IS NULL AND notes LIKE '%https://%'")?;
        let open: Vec<(String, String)> = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_>>()?;
        drop(stmt);
        let done: Vec<String> = open
            .into_iter()
            .filter(|(_, notes)| find_link(notes).and_then(|l| states.get(&l.url)).is_some_and(|s| s == "closed" || s == "merged"))
            .map(|(uid, _)| uid)
            .collect();
        if !done.is_empty() {
            self.set_status(&done, Status::Completed, today)?;
        }
        Ok(done.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn today() -> NaiveDate {
        "2026-12-13".parse().unwrap()
    }

    fn issue(url: &str, state: &str) -> Issue {
        Issue { link: find_link(url).unwrap(), title: "Fix the login bug".into(), state: state.into() }
    }

    #[test]
    fn finds_github_and_gitlab_links() {
        let l = find_link("see https://github.com/bassepeder/rydd/pull/42#issuecomment-1 for more").unwrap();
        assert_eq!((l.forge, l.repo.as_str(), l.merge, l.number), (Forge::Github, "bassepeder/rydd", true, 42));
        assert_eq!(l.url, "https://github.com/bassepeder/rydd/pull/42");
        let l = find_link("https://git.example.no/team/apps/web/-/merge_requests/7?tab=diffs").unwrap();
        assert_eq!((l.forge, l.host.as_str(), l.repo.as_str(), l.merge), (Forge::Gitlab, "git.example.no", "team/apps/web", true));
        assert_eq!(l.url, "https://git.example.no/team/apps/web/-/merge_requests/7");
        assert!(find_link("https://github.com/bassepeder/rydd").is_none());
        assert!(find_link("no links here").is_none());
    }

    #[test]
    fn the_first_link_counts() {
        let text = "https://gitlab.com/a/b/-/issues/1 and https://github.com/c/d/issues/2";
        assert_eq!(find_link(text).unwrap().forge, Forge::Gitlab);
    }

    #[test]
    fn an_issue_is_only_imported_once() {
        let mut s = Store::in_memory().unwrap();
        let area = s.add_area("Work").unwrap();
        let found = vec![issue("https://gitlab.com/team/web/-/issues/3", "open")];
        assert_eq!(s.import_issues(&found, &Destination::Area(area.clone()), today()).unwrap(), 1);
        let uid = s.search("login").unwrap()[0].uid.clone();
        s.trash(&[uid]).unwrap();
        s.empty_trash().unwrap();
        assert_eq!(s.import_issues(&found, &Destination::Area(area), today()).unwrap(), 0);
    }

    #[test]
    fn a_pasted_link_isnt_imported_again() {
        let mut s = Store::in_memory().unwrap();
        let notes = "https://github.com/bassepeder/rydd/issues/9".to_string();
        s.add_task(NewTask { title: "Look at this".into(), notes, ..Default::default() }, today()).unwrap();
        let found = vec![issue("https://github.com/bassepeder/rydd/issues/9", "open")];
        assert_eq!(s.import_issues(&found, &Destination::Inbox, today()).unwrap(), 0);
    }

    #[test]
    fn closed_and_merged_ones_get_ticked_off() {
        let mut s = Store::in_memory().unwrap();
        let a = s.add_issue(&issue("https://github.com/x/y/pull/1", "open"), Destination::Inbox, today()).unwrap();
        let b = s.add_issue(&issue("https://github.com/x/y/issues/2", "open"), Destination::Inbox, today()).unwrap();
        s.save_issue(&issue("https://github.com/x/y/pull/1", "merged")).unwrap();
        assert_eq!(s.tick_off_closed(today()).unwrap(), 1);
        assert_eq!(s.task(&a).unwrap().unwrap().status, Status::Completed);
        assert_eq!(s.task(&b).unwrap().unwrap().status, Status::Open);
        assert_eq!(s.linked_issues().unwrap().len(), 1);
    }
}
