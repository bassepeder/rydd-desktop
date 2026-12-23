use chrono::{Datelike, NaiveDate};
use rydd_core::lists::Header;

pub fn day(d: NaiveDate, today: NaiveDate) -> String {
    match (d - today).num_days() {
        0 => "Today".into(),
        1 => "Tomorrow".into(),
        _ if d.year() == today.year() => d.format("%a %-d %b").to_string(),
        _ => d.format("%a %-d %b %Y").to_string(),
    }
}

pub fn header(h: &Header, today: NaiveDate) -> String {
    match h {
        Header::Evening => "This Evening".into(),
        Header::Day { date } => date.format("%A %-d %B").to_string(),
        Header::RestOfMonth { date } => date.format("Rest of %B").to_string(),
        Header::Month { date } => date.format("%B").to_string(),
        Header::Year { year } => year.to_string(),
        Header::LoggedDay { date } if *date == today => "Today".into(),
        Header::LoggedDay { .. } => "Yesterday".into(),
        Header::LoggedMonth { date } => date.format("%B %Y").to_string(),
        Header::Project { title, .. } | Header::Area { title, .. } | Header::Heading { title, .. } => clean(title),
        Header::Later { count, .. } | Header::Logged { count, .. } => count.to_string(),
    }
}

// titles can come from GitHub or another device, and control characters can mess with the terminal
pub fn clean(text: &str) -> String {
    text.chars().map(|c| if c == '\n' || c == '\t' { ' ' } else { c }).filter(|c| !c.is_control()).collect()
}

pub const HELP: &str = "\
Usage: rydd <command>

  add <title>       Add a to-do, or one per line from stdin with: rydd add -
      --when        today, tonight, fri 8pm, in 3 days, someday
      --deadline    the same kind of dates
      --list        a project or an area
      --tags        Errand,Home
      --notes
  today             also inbox, upcoming, anytime, someday and logbook
  show <id>         Everything about one to-do
  done <id>...      Tick off to-dos
  search <text>

--json prints the to-dos as JSON, for scripts.
Without a command, Rydd opens its window.
--db or RYDD_DB uses another database than the app's.
";
