use rydd_core::lists::View;
use std::path::PathBuf;

#[derive(Debug, Default, PartialEq)]
pub struct Add {
    pub title: String,
    pub when: Option<String>,
    pub deadline: Option<String>,
    pub list: Option<String>,
    pub tags: Vec<String>,
    pub notes: String,
}

#[derive(Debug, PartialEq)]
pub enum Command {
    Help,
    Version,
    Add(Add),
    List(View),
    Show(String),
    Done(Vec<String>),
    Search(String),
}

#[derive(Debug, PartialEq)]
pub struct Args {
    pub db: Option<PathBuf>,
    pub json: bool,
    pub command: Command,
}

pub fn parse(args: &[String]) -> Result<Args, String> {
    let mut db = None;
    let mut json = false;
    let mut add = Add::default();
    let mut for_add = None;
    let mut words: Vec<String> = vec![];
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        if arg == "--" {
            words.extend(rest.by_ref().cloned());
            break;
        }
        if arg == "-" || !arg.starts_with('-') {
            words.push(arg.clone());
            continue;
        }
        let (name, inline) = match arg.split_once('=') {
            Some((name, value)) => (name, Some(value.to_string())),
            None => (arg.as_str(), None),
        };
        let command = match name {
            "-h" | "--help" => Command::Help,
            "-V" | "--version" => Command::Version,
            "--json" => {
                json = true;
                continue;
            }
            "--db" | "--when" | "--deadline" | "--list" | "--tags" | "--notes" => {
                let value = inline.or_else(|| rest.next().cloned()).ok_or_else(|| format!("{name} needs a value."))?;
                match name {
                    "--db" => db = Some(PathBuf::from(value)),
                    "--when" => add.when = Some(value),
                    "--deadline" => add.deadline = Some(value),
                    "--list" => add.list = Some(value),
                    "--tags" => add.tags.extend(value.split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty())),
                    _ => add.notes = value,
                }
                if name != "--db" {
                    for_add = Some(name.to_string());
                }
                continue;
            }
            _ => {
                return Err(format!("Unknown option {arg}. Put -- before a title that starts with a dash."));
            }
        };
        return Ok(Args { db, json, command });
    }
    let name = if words.is_empty() { String::new() } else { words.remove(0) };
    let text = words.join(" ").trim().to_string();
    let needs = |what: &str| if text.is_empty() { Err(what.to_string()) } else { Ok(()) };
    if let Some(option) = for_add.filter(|_| name != "add") {
        return Err(format!("{option} only works with add."));
    }
    let command = match name.as_str() {
        "" | "help" => Command::Help,
        "add" => {
            needs("What’s the to-do called? Try: rydd add \"Buy milk\"")?;
            add.title = text;
            Command::Add(add)
        }
        "inbox" => Command::List(View::Inbox),
        "today" => Command::List(View::Today),
        "upcoming" => Command::List(View::Upcoming),
        "anytime" => Command::List(View::Anytime),
        "someday" => Command::List(View::Someday),
        "logbook" => Command::List(View::Logbook),
        "show" | "done" => {
            needs("Which to-do? Use the id from a list, like 3f9a.")?;
            if name == "done" { Command::Done(words) } else { Command::Show(text) }
        }
        "search" => {
            needs("Search for what?")?;
            Command::Search(text)
        }
        other => return Err(format!("Unknown command “{other}”. See rydd help.")),
    };
    Ok(Args { db, json, command })
}
