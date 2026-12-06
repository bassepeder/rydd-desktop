use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Start {
    Inbox,
    Anytime,
    Someday,
}

impl Start {
    pub fn as_str(self) -> &'static str {
        match self {
            Start::Inbox => "INBOX",
            Start::Anytime => "ANYTIME",
            Start::Someday => "SOMEDAY",
        }
    }

    pub fn parse(s: &str) -> Start {
        match s {
            "ANYTIME" => Start::Anytime,
            "SOMEDAY" => Start::Someday,
            _ => Start::Inbox,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Status {
    Open,
    Completed,
    Canceled,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Open => "OPEN",
            Status::Completed => "COMPLETED",
            Status::Canceled => "CANCELED",
        }
    }

    pub fn parse(s: &str) -> Status {
        match s {
            "COMPLETED" => Status::Completed,
            "CANCELED" => Status::Canceled,
            _ => Status::Open,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum When {
    Today,
    Evening,
    Someday,
    On { date: NaiveDate },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub uid: String,
    pub title: String,
    pub notes: String,
    pub start: Start,
    pub start_date: Option<NaiveDate>,
    pub evening: bool,
    pub deadline: Option<NaiveDate>,
    pub project: Option<String>,
    pub heading: Option<String>,
    pub area: Option<String>,
    pub status: Status,
    pub completed_at: Option<i64>,
    pub trashed_at: Option<i64>,
    pub sort_order: f64,
    pub today_order: f64,
    pub created_at: i64,
    pub reminder: Option<String>,
    pub repeat: Option<String>,
    pub repeated_from: Option<String>,
}

impl Task {
    pub fn is_open(&self) -> bool {
        self.status == Status::Open
    }

    pub fn when(&self, today: NaiveDate) -> Option<When> {
        if self.start == Start::Someday {
            return Some(When::Someday);
        }
        let date = self.start_date?;
        Some(if date <= today {
            if self.evening { When::Evening } else { When::Today }
        } else {
            When::On { date }
        })
    }

    pub fn schedule(&mut self, choice: Option<&When>, today: NaiveDate) {
        match choice {
            Some(When::Today) => {
                self.start = Start::Anytime;
                self.start_date = Some(today);
                self.evening = false;
            }
            Some(When::Evening) => {
                self.start = Start::Anytime;
                self.start_date = Some(today);
                self.evening = true;
            }
            Some(When::Someday) => {
                self.start = Start::Someday;
                self.start_date = None;
                self.evening = false;
                self.reminder = None;
            }
            Some(When::On { date }) if *date <= today => self.schedule(Some(&When::Today), today),
            Some(When::On { date }) => {
                self.start = Start::Anytime;
                self.start_date = Some(*date);
                self.evening = false;
            }
            None => {
                self.start = Start::Anytime;
                self.start_date = None;
                self.evening = false;
                self.reminder = None;
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub uid: String,
    pub title: String,
    pub notes: String,
    pub area: Option<String>,
    pub start: Start,
    pub start_date: Option<NaiveDate>,
    pub deadline: Option<NaiveDate>,
    pub status: Status,
    pub completed_at: Option<i64>,
    pub trashed_at: Option<i64>,
    pub sort_order: f64,
    pub created_at: i64,
    #[serde(default)]
    pub local: bool,
}

impl Project {
    pub fn is_active(&self, today: NaiveDate) -> bool {
        self.status == Status::Open && self.start != Start::Someday && self.start_date.is_none_or(|d| d <= today)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Area {
    pub uid: String,
    pub title: String,
    pub sort_order: f64,
    pub collapsed: bool,
    #[serde(default)]
    pub local: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Heading {
    pub uid: String,
    pub project: String,
    pub title: String,
    pub sort_order: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChecklistItem {
    pub uid: String,
    pub task: String,
    pub title: String,
    pub done: bool,
    pub sort_order: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tag {
    pub uid: String,
    pub title: String,
    pub sort_order: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "uid", rename_all = "camelCase")]
pub enum Destination {
    Inbox,
    Nowhere,
    Area(String),
    Project(String),
    Heading(String),
}

pub fn new_uid() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}
