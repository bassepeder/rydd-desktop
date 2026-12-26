mod args;
mod json;
mod text;

use args::{Add, Command};
use chrono::NaiveDate;
use rydd_core::Store;
use rydd_core::dates::{DateParser, Suggestion};
use rydd_core::db::OpenError;
use rydd_core::lists::{Header, Item, TaskRow, View};
use rydd_core::model::{Destination, Start, Status, Task, When};
use rydd_core::store::{NewTask, Snapshot};
use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::path::PathBuf;
use text::clean;

// other flags are macOS talking to the window
pub fn wanted(args: &[String]) -> bool {
    args.first().is_some_and(|a| {
        !a.starts_with('-') || ["-h", "--help", "-V", "--version"].contains(&a.as_str()) || a == "--db" || a.starts_with("--db=")
    })
}

pub fn run(args: &[String], locale: &str, version: &str) -> i32 {
    let answer = args::parse(args).and_then(|a| match a.command {
        Command::Help => Ok(text::HELP.to_string()),
        Command::Version => Ok(format!("rydd {version}\n")),
        command => {
            let mut store = open(a.db)?;
            let today = chrono::Local::now().date_naive();
            let mut cli = Cli { store: &mut store, dates: DateParser::new(&english(locale)), today, json: a.json };
            cli.answer(command, &mut std::io::stdin().lock())
        }
    });
    // not println, it panics when the reader is gone, like with head
    match answer {
        Ok(text) => {
            let _ = std::io::stdout().write_all(text.as_bytes());
            0
        }
        Err(text) => {
            let _ = writeln!(std::io::stderr(), "{}", text.trim_end());
            1
        }
    }
}

// English words for dates, with the order and first weekday from where the computer is
fn english(locale: &str) -> String {
    locale.split_once(['-', '_']).map_or("en".into(), |(_, region)| format!("en-{region}"))
}

fn open(db: Option<PathBuf>) -> Result<Store, String> {
    let chosen = db.or_else(|| std::env::var_os("RYDD_DB").filter(|v| !v.is_empty()).map(PathBuf::from));
    let path = match chosen {
        Some(path) if path.is_file() => path,
        Some(path) => return Err(format!("No database at {}", path.display())),
        None => {
            let dir = dirs::data_dir().ok_or("No data folder")?.join("app.rydd");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            dir.join("rydd.db")
        }
    };
    Store::open(&path).map_err(|e| match e {
        OpenError::Newer => "Your to-dos were last used in a newer version of Rydd. Install the latest version to use them here.".into(),
        e => e.to_string(),
    })
}

struct Cli<'a> {
    store: &'a mut Store,
    dates: DateParser,
    today: NaiveDate,
    json: bool,
}

struct Line {
    mark: &'static str,
    id: String,
    title: String,
    details: Vec<String>,
}

fn err(e: impl ToString) -> String {
    e.to_string()
}

fn mark(status: Status) -> &'static str {
    match status {
        Status::Open => "[ ]",
        Status::Completed => "[x]",
        Status::Canceled => "[-]",
    }
}

impl Cli<'_> {
    fn answer(&mut self, command: Command, input: &mut dyn BufRead) -> Result<String, String> {
        match command {
            Command::Add(add) => self.add(add, input),
            Command::List(view) => self.list(&view),
            Command::Show(id) => self.show(&id),
            Command::Done(ids) => self.done(&ids),
            Command::Search(text) => {
                let found = self.store.search(&text).map_err(err)?;
                if found.is_empty() && !self.json {
                    return Err(format!("Nothing found for “{text}”."));
                }
                self.print(&found)
            }
            Command::Help | Command::Version => Ok(String::new()),
        }
    }

    fn add(&mut self, add: Add, input: &mut dyn BufRead) -> Result<String, String> {
        let titles: Vec<String> = if add.title == "-" {
            let lines = input.lines().collect::<Result<Vec<_>, _>>().map_err(err)?;
            lines.iter().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()
        } else {
            vec![add.title]
        };
        let when = add.when.as_deref().map(|w| self.date(w)).transpose()?;
        let deadline = match add.deadline.as_deref().map(|d| self.date(d).map(|s| (d, s.choice))).transpose()? {
            None => None,
            Some((_, When::Today)) => Some(self.today),
            Some((_, When::On { date })) => Some(date),
            Some((text, _)) => return Err(self.unreadable(text)),
        };
        let destination = add.list.as_deref().map(|l| self.find_list(l)).transpose()?.unwrap_or(Destination::Inbox);
        let mut added = vec![];
        // new ones go to the top, so the last line goes in first
        for title in titles.into_iter().rev() {
            let new = NewTask {
                title,
                notes: add.notes.clone(),
                when: when.as_ref().map(|w| w.choice.clone()),
                reminder: when.as_ref().and_then(|w| w.time).map(|t| t.format("%H:%M").to_string()),
                deadline,
                destination: Some(destination.clone()),
                tags: add.tags.clone(),
                ..Default::default()
            };
            let uid = self.store.add_task(new, self.today).map_err(err)?;
            added.extend(self.store.task(&uid).map_err(err)?);
        }
        added.reverse();
        self.print(&added)
    }

    fn date(&self, text: &str) -> Result<Suggestion, String> {
        self.dates.suggest(text, self.today).into_iter().next().ok_or_else(|| self.unreadable(text))
    }

    fn unreadable(&self, text: &str) -> String {
        format!("Can’t read “{text}” as a date.")
    }

    fn find_list(&self, name: &str) -> Result<Destination, String> {
        let wanted = name.trim().to_lowercase();
        if wanted == "inbox" {
            return Ok(Destination::Inbox);
        }
        let s = self.store.snapshot(&[]).map_err(err)?;
        let same = |title: &str| title.trim().to_lowercase() == wanted;
        let projects = s.projects.iter().filter(|p| same(&p.title)).map(|p| Destination::Project(p.uid.clone()));
        let areas = s.areas.iter().filter(|a| same(&a.title)).map(|a| Destination::Area(a.uid.clone()));
        let mut found: Vec<Destination> = projects.chain(areas).collect();
        match found.len() {
            1 => Ok(found.remove(0)),
            0 => Err(format!("No project or area called “{name}”.")),
            _ => Err(format!("More than one list is called “{name}”.")),
        }
    }

    fn done(&mut self, ids: &[String]) -> Result<String, String> {
        // all of them first, so a typo doesn't leave half of them ticked off
        let tasks = ids.iter().map(|id| self.find(id)).collect::<Result<Vec<_>, _>>()?;
        let open: Vec<String> = tasks.iter().filter(|t| t.is_open()).map(|t| t.uid.clone()).collect();
        self.store.set_status(&open, Status::Completed, self.today).map_err(err)?;
        let after = tasks.iter().filter_map(|t| self.store.task(&t.uid).transpose()).collect::<Result<Vec<_>, _>>().map_err(err)?;
        self.print(&after)
    }

    fn find(&self, id: &str) -> Result<Task, String> {
        let start = id.to_lowercase();
        let mut found = vec![];
        for uid in self.store.uids().map_err(err)?.iter().filter(|u| u.to_lowercase().starts_with(&start)) {
            found.extend(self.store.task(uid).map_err(err)?);
        }
        match found.len() {
            1 => Ok(found.remove(0)),
            0 => Err(format!("No to-do has an id that starts with “{id}”.")),
            _ => {
                found.truncate(10);
                let which = format!("More than one to-do starts with “{id}”:");
                Err(format!("{which}\n{}", self.tasks(&found)?))
            }
        }
    }

    // the shortest start of each id that no other to-do has
    fn short_ids(&self) -> Result<HashMap<String, String>, String> {
        let mut all = self.store.uids().map_err(err)?;
        all.sort();
        let shared = |a: &str, b: &str| a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
        let length = |i: usize| {
            let before = i.checked_sub(1).map_or(0, |j| shared(&all[i], &all[j]));
            let after = all.get(i + 1).map_or(0, |next| shared(&all[i], next));
            (before.max(after) + 1).max(4)
        };
        Ok(all.iter().enumerate().map(|(i, uid)| (uid.clone(), uid.chars().take(length(i)).collect())).collect())
    }

    fn line(&self, row: &TaskRow, ids: &HashMap<String, String>, date: bool, reminder: Option<&str>) -> Line {
        let mut details = vec![];
        let day = row.start_date.filter(|_| date).map(|d| match d <= self.today && row.evening {
            true => "This Evening".to_string(),
            false => text::day(d, self.today),
        });
        details.extend([day, reminder.map(String::from)].into_iter().flatten().reduce(|a, b| format!("{a} {b}")));
        details.extend(row.parent.as_deref().map(clean));
        details.extend(row.tags.iter().map(|t| format!("#{}", clean(t))));
        details.extend(row.deadline.map(|d| format!("due {}", text::day(d, self.today))));
        let title = if row.title.trim().is_empty() { "New To-Do".into() } else { clean(&row.title) };
        Line { mark: mark(row.status), id: ids.get(&row.uid).unwrap_or(&row.uid).clone(), title, details }
    }

    fn print(&self, tasks: &[Task]) -> Result<String, String> {
        if self.json { json::list(self.store, tasks).map_err(err) } else { self.tasks(tasks) }
    }

    fn tasks(&self, tasks: &[Task]) -> Result<String, String> {
        let s = self.store.snapshot(&[]).map_err(err)?;
        let ids = self.short_ids()?;
        Ok(lines(&tasks.iter().map(|t| self.task_line(&s, t, &ids)).collect::<Vec<_>>(), ""))
    }

    fn task_line(&self, s: &Snapshot, t: &Task, ids: &HashMap<String, String>) -> Line {
        let Item::Task(row) = s.row(t, true, false, true) else { unreachable!() };
        self.line(&row, ids, t.is_open(), t.reminder.as_deref().filter(|_| t.is_open()))
    }

    fn list(&self, view: &View) -> Result<String, String> {
        let sections = self.store.list(view, &[], false, false, self.today).map_err(err)?;
        if self.json {
            let mut tasks = vec![];
            for item in sections.iter().flat_map(|s| &s.items) {
                if let Item::Task(row) = item {
                    tasks.extend(self.store.task(&row.uid).map_err(err)?);
                }
            }
            return self.print(&tasks);
        }
        let reminders: HashMap<String, String> =
            self.store.snapshot(&[]).map_err(err)?.tasks.into_iter().filter_map(|t| Some((t.uid, t.reminder?))).collect();
        let ids = self.short_ids()?;
        let mut out = vec![];
        for section in sections.iter().filter(|s| !s.items.is_empty()) {
            let date = matches!(section.header, Some(Header::RestOfMonth { .. } | Header::Month { .. } | Header::Year { .. }));
            let rows: Vec<Line> = section
                .items
                .iter()
                .map(|item| match item {
                    Item::Task(row) => self.line(row, &ids, date || row.show_date, reminders.get(&row.uid).map(String::as_str)),
                    Item::Project(p) => Line { mark: "   ", id: String::new(), title: clean(&p.title), details: vec!["project".into()] },
                })
                .collect();
            match &section.header {
                Some(h) => out.push(format!("{}\n{}", text::header(h, self.today), lines(&rows, "  "))),
                None => out.push(lines(&rows, "")),
            }
        }
        if out.is_empty() {
            return Ok("Nothing here.\n".into());
        }
        Ok(out.join("\n"))
    }

    fn show(&self, id: &str) -> Result<String, String> {
        let t = self.find(id)?;
        if self.json {
            return json::one(self.store, &t).map_err(err);
        }
        let s = self.store.snapshot(&[]).map_err(err)?;
        let line = self.task_line(&s, &t, &self.short_ids()?);
        let mut out = format!("{} {}\n", line.mark, line.title);
        let Item::Task(row) = s.row(&t, true, false, true) else { unreachable!() };
        let when = match (t.start, t.start_date) {
            (Start::Someday, _) => Some("Someday".to_string()),
            (_, Some(d)) if t.evening && d <= self.today => Some("This Evening".to_string()),
            (_, Some(d)) => Some(text::day(d, self.today)),
            _ => None,
        };
        let when = when.map(|w| t.reminder.as_ref().map_or(w.clone(), |r| format!("{w} {r}")));
        let list = row.parent.as_deref().map(clean).or_else(|| (t.start == Start::Inbox).then(|| "Inbox".into()));
        let tags = row.tags.iter().map(|x| clean(x)).collect::<Vec<_>>().join(", ");
        for (name, value) in [
            ("id", Some(line.id)),
            ("list", list),
            ("when", when),
            ("deadline", t.deadline.map(|d| text::day(d, self.today))),
            ("tags", Some(tags).filter(|x| !x.is_empty())),
        ] {
            if let Some(value) = value {
                out += &format!("    {name:<10}{value}\n");
            }
        }
        if !t.notes.trim().is_empty() {
            let notes = t.notes.trim().lines().map(|l| format!("    {}", clean(l)).trim_end().to_string()).collect::<Vec<_>>();
            out += &format!("\n{}\n", notes.join("\n"));
        }
        let items = self.store.checklist(&t.uid).map_err(err)?;
        if !items.is_empty() {
            out.push('\n');
        }
        for item in items {
            out += &format!("    {} {}\n", if item.done { "[x]" } else { "[ ]" }, clean(&item.title));
        }
        Ok(out)
    }
}

fn lines(rows: &[Line], indent: &str) -> String {
    let width = rows.iter().map(|r| r.id.len()).max().unwrap_or(0);
    rows.iter()
        .map(|r| {
            let details = r.details.iter().map(|d| format!("  {d}")).collect::<String>();
            format!("{indent}{} {:<width$}  {}{details}\n", r.mark, r.id, r.title)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn today() -> NaiveDate {
        "2026-12-16".parse().unwrap()
    }

    fn rydd_with(store: &mut Store, words: &[&str], input: &str) -> Result<String, String> {
        let words: Vec<String> = words.iter().map(|w| w.to_string()).collect();
        let args = args::parse(&words)?;
        Cli { store, dates: DateParser::new("en-GB"), today: today(), json: args.json }.answer(args.command, &mut input.as_bytes())
    }

    fn rydd(store: &mut Store, words: &[&str]) -> Result<String, String> {
        rydd_with(store, words, "")
    }

    fn id(line: &str) -> String {
        line.split(']').nth(1).unwrap().split_whitespace().next().unwrap().to_string()
    }

    #[test]
    fn adds_a_to_do_with_everything_set() {
        let mut s = Store::in_memory().unwrap();
        s.add_project(None, "Kitchen renovation").unwrap();
        let out = rydd(
            &mut s,
            &[
                "add",
                "Order",
                "tiles",
                "--when",
                "fri 8pm",
                "--list=kitchen RENOVATION",
                "--tags",
                "Errand, Home",
                "--deadline",
                "in 5 days",
            ],
        )
        .unwrap();
        let id = id(&out);
        assert_eq!(out, format!("[ ] {id}  Order tiles  Fri 18 Dec 20:00  Kitchen renovation  #Errand  #Home  due Mon 21 Dec\n"));
        let task = &s.search("tiles").unwrap()[0];
        assert!(task.uid.starts_with(&id));
        assert_eq!(task.reminder.as_deref(), Some("20:00"));
    }

    #[test]
    fn adds_one_to_do_per_line_in_the_same_order() {
        let mut s = Store::in_memory().unwrap();
        rydd_with(&mut s, &["add", "-"], "Milk\n\n  Bread \nEggs\n").unwrap();
        let out = rydd(&mut s, &["inbox"]).unwrap();
        let titles: Vec<&str> = out.lines().map(|l| l.rsplit("  ").next().unwrap()).collect();
        assert_eq!(titles, ["Milk", "Bread", "Eggs"]);
    }

    #[test]
    fn a_bad_date_or_list_adds_nothing() {
        let mut s = Store::in_memory().unwrap();
        assert_eq!(rydd(&mut s, &["add", "Read", "--when", "whenever"]).unwrap_err(), "Can’t read “whenever” as a date.");
        assert_eq!(rydd(&mut s, &["add", "Read", "--deadline", "someday"]).unwrap_err(), "Can’t read “someday” as a date.");
        assert_eq!(rydd(&mut s, &["add", "Read", "--list", "Hme"]).unwrap_err(), "No project or area called “Hme”.");
        s.add_area("Home").unwrap();
        s.add_project(None, "home").unwrap();
        assert_eq!(rydd(&mut s, &["add", "Read", "--list", "Home"]).unwrap_err(), "More than one list is called “Home”.");
        assert!(s.uids().unwrap().is_empty());
    }

    #[test]
    fn lists_match_the_window() {
        let mut s = Store::in_memory().unwrap();
        assert_eq!(rydd(&mut s, &["today"]).unwrap(), "Nothing here.\n");
        let plants = id(&rydd(&mut s, &["add", "Water the plants", "--when", "tonight"]).unwrap());
        let milk = id(&rydd(&mut s, &["add", "Buy milk", "--when", "today"]).unwrap());
        let call = id(&rydd(&mut s, &["add", "Call", "--when", "fri"]).unwrap());
        assert_eq!(rydd(&mut s, &["today"]).unwrap(), format!("[ ] {milk}  Buy milk\n\nThis Evening\n  [ ] {plants}  Water the plants\n"));
        assert_eq!(rydd(&mut s, &["upcoming"]).unwrap(), format!("Friday 18 December\n  [ ] {call}  Call\n"));
    }

    #[test]
    fn ticks_off_by_the_start_of_an_id() {
        let mut s = Store::in_memory().unwrap();
        let a = id(&rydd(&mut s, &["add", "A"]).unwrap());
        let b = id(&rydd(&mut s, &["add", "B"]).unwrap());
        assert!(rydd(&mut s, &["done", &a, "zzzz"]).is_err());
        assert!(s.search("A").unwrap()[0].is_open());
        assert_eq!(rydd(&mut s, &["done", &a.to_uppercase(), &b]).unwrap(), format!("[x] {a}  A\n[x] {b}  B\n"));
        let at = s.search("A").unwrap()[0].completed_at;
        rydd(&mut s, &["done", &a]).unwrap();
        assert_eq!(s.search("A").unwrap()[0].completed_at, at);
    }

    #[test]
    fn ids_get_longer_when_they_start_the_same() {
        let mut s = Store::in_memory().unwrap();
        let uids: Vec<String> =
            (0..2000).map(|i| s.add_task(NewTask { title: i.to_string(), ..Default::default() }, today()).unwrap()).collect();
        let cli = Cli { store: &mut s, dates: DateParser::new("en"), today: today(), json: false };
        let ids = cli.short_ids().unwrap();
        for uid in &uids {
            let short = &ids[uid];
            assert!(short.len() >= 4);
            assert_eq!(uids.iter().filter(|u| u.starts_with(short.as_str())).count(), 1);
        }
        let clash = uids.iter().find_map(|u| uids.iter().find(|v| *v != u && v[..2] == u[..2]).map(|_| u[..2].to_string())).unwrap();
        let Err(text) = cli.find(&clash) else { panic!() };
        assert!(text.starts_with(&format!("More than one to-do starts with “{clash}”:\n[ ] ")));
    }

    #[test]
    fn shows_one_to_do() {
        let mut s = Store::in_memory().unwrap();
        let new = NewTask {
            title: "Pack".into(),
            notes: "For the cabin\nand the ferry".into(),
            checklist: vec!["Boots".into()],
            tags: vec!["Travel".into()],
            ..Default::default()
        };
        let uid = s.add_task(new, today()).unwrap();
        assert_eq!(
            rydd(&mut s, &["show", &uid]).unwrap(),
            format!(
                "[ ] Pack\n    id        {}\n    list      Inbox\n    tags      Travel\n\n    For the cabin\n    and the ferry\n\n    [ ] Boots\n",
                &uid[..4]
            )
        );
    }

    #[test]
    fn control_characters_stay_out_of_the_terminal() {
        let mut s = Store::in_memory().unwrap();
        s.add_task(NewTask { title: "Fix \u{1b}[31mthe\u{7} bug".into(), notes: "a\u{1b}]0;x".into(), ..Default::default() }, today())
            .unwrap();
        let out = rydd(&mut s, &["inbox"]).unwrap();
        assert!(out.ends_with("Fix [31mthe bug\n"));
        assert!(!rydd(&mut s, &["show", &id(&out)]).unwrap().contains('\u{1b}'));
    }

    #[test]
    fn dates_are_english_on_a_norwegian_computer() {
        let monday = |locale: &str| DateParser::new(&english(locale)).suggest("mon", today())[0].choice.clone();
        assert_eq!(monday("nb-NO"), When::On { date: "2026-12-21".parse().unwrap() });
        assert_eq!(english("en_US"), "en-US");
        assert_eq!(english("nb"), "en");
    }

    #[test]
    fn json_has_the_same_fields_every_time() {
        let mut s = Store::in_memory().unwrap();
        s.add_project(None, "Cabin").unwrap();
        let words = [
            "add",
            "Pack",
            "--when",
            "fri 8pm",
            "--list",
            "Cabin",
            "--tags",
            "Travel",
            "--deadline",
            "fri",
            "--notes",
            "Warm\nclothes",
            "--json",
        ];
        let out = rydd(&mut s, &words).unwrap();
        let uid = &s.search("pack").unwrap()[0].uid;
        assert_eq!(
            out,
            format!(
                r#"[
  {{
    "id": "{uid}",
    "title": "Pack",
    "notes": "Warm\nclothes",
    "status": "open",
    "inbox": false,
    "project": "Cabin",
    "area": null,
    "date": "2026-12-18",
    "evening": false,
    "someday": false,
    "reminder": "20:00",
    "deadline": "2026-12-18",
    "tags": [
      "Travel"
    ],
    "checklist": [],
    "completedAt": null
  }}
]
"#
            )
        );
        assert_eq!(rydd(&mut s, &["upcoming", "--json"]).unwrap(), out);
        let one: serde_json::Value = serde_json::from_str(&rydd(&mut s, &["show", uid, "--json"]).unwrap()).unwrap();
        assert_eq!(one, serde_json::from_str::<serde_json::Value>(&out).unwrap()[0]);
    }

    #[test]
    fn json_is_empty_when_nothing_is_there() {
        let mut s = Store::in_memory().unwrap();
        s.add_project(None, "Cabin").unwrap();
        assert_eq!(rydd(&mut s, &["anytime", "--json"]).unwrap(), "[]\n");
        assert_eq!(rydd(&mut s, &["search", "boots", "--json"]).unwrap(), "[]\n");
        assert!(rydd(&mut s, &["show", "abcd", "--json"]).is_err());
    }

    #[test]
    fn options_are_checked() {
        let mut s = Store::in_memory().unwrap();
        assert_eq!(
            rydd(&mut s, &["add", "Read", "--wen", "fri"]).unwrap_err(),
            "Unknown option --wen. Put -- before a title that starts with a dash."
        );
        assert_eq!(rydd(&mut s, &["add", "Read", "--when"]).unwrap_err(), "--when needs a value.");
        assert_eq!(rydd(&mut s, &["today", "--tags", "Home"]).unwrap_err(), "--tags only works with add.");
        assert!(rydd(&mut s, &["add", "--", "--wen", "is", "a", "typo"]).unwrap().ends_with("--wen is a typo\n"));
    }

    #[test]
    fn only_commands_keep_the_window_closed() {
        let wanted = |a: &[&str]| wanted(&a.iter().map(|x| x.to_string()).collect::<Vec<_>>());
        assert!(!wanted(&[]));
        assert!(!wanted(&["-NSRequiresAquaSystemAppearance", "YES"]));
        assert!(wanted(&["today"]) && wanted(&["--help"]) && wanted(&["--db=x", "today"]));
    }
}
