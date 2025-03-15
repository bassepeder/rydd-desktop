use crate::model::When;
use chrono::{Datelike, Days, Months, NaiveDate, NaiveTime, Weekday};
use regex::Regex;
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub choice: When,
    pub time: Option<NaiveTime>,
}

struct Words {
    today: &'static [&'static str],
    evening: &'static [&'static str],
    tomorrow: &'static [&'static str],
    someday: &'static [&'static str],
    next: &'static [&'static str],
    in_prefix: &'static [&'static str],
    at: &'static [&'static str],
    days: &'static [&'static str],
    weeks: &'static [&'static str],
    months: &'static [&'static str],
    years: &'static [&'static str],
    week: &'static [&'static str],
    month: &'static [&'static str],
    pm: &'static [&'static str],
    am: &'static [&'static str],
    weekdays: [&'static str; 7],
    month_names: [&'static str; 12],
    short_months: [&'static str; 12],
}

const ENGLISH: Words = Words {
    today: &["today", "tod"],
    evening: &["this evening", "evening", "tonight", "eve"],
    tomorrow: &["tomorrow", "tmrw", "tmr", "tom"],
    someday: &["someday"],
    next: &["next"],
    in_prefix: &["in"],
    at: &["at", "@"],
    days: &["days", "day", "d"],
    weeks: &["weeks", "week", "wk", "w"],
    months: &["months", "month", "mo"],
    years: &["years", "year", "yr", "y"],
    week: &["week"],
    month: &["month"],
    pm: &["pm", "p"],
    am: &["am", "a"],
    weekdays: ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"],
    month_names: [
        "january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december",
    ],
    short_months: ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sept", "oct", "nov", "dec"],
};

const NORWEGIAN: Words = Words {
    today: &["i dag", "idag"],
    evening: &["i kveld", "ikveld", "kveld"],
    tomorrow: &["i morgen", "imorgen"],
    someday: &["en gang", "engang"],
    next: &["neste"],
    in_prefix: &["om"],
    at: &["klokka", "klokken", "kl.", "kl", "@"],
    days: &["dager", "dag", "d"],
    weeks: &["uker", "uke", "u"],
    months: &["måneder", "måned", "mnd"],
    years: &["år"],
    week: &["uke"],
    month: &["måned"],
    pm: &[],
    am: &[],
    weekdays: ["mandag", "tirsdag", "onsdag", "torsdag", "fredag", "lørdag", "søndag"],
    month_names: [
        "januar", "februar", "mars", "april", "mai", "juni", "juli", "august", "september", "oktober", "november", "desember",
    ],
    short_months: ["jan", "feb", "mar", "apr", "mai", "jun", "jul", "aug", "sep", "okt", "nov", "des"],
};

const WEEKDAYS: [Weekday; 7] = [Weekday::Mon, Weekday::Tue, Weekday::Wed, Weekday::Thu, Weekday::Fri, Weekday::Sat, Weekday::Sun];

pub struct DateParser {
    words: &'static Words,
    first_day: Weekday,
    month_first: bool,
    time: Regex,
    relative: Regex,
    day_number: Regex,
    numeric: Regex,
}

impl DateParser {
    pub fn new(locale: &str) -> DateParser {
        let mut parts = locale.split(['-', '_']);
        let language = parts.next().unwrap_or("en").to_lowercase();
        let region = parts.find(|p| p.len() == 2).unwrap_or("").to_uppercase();
        let words = match language.as_str() {
            "nb" | "nn" | "no" => &NORWEGIAN,
            _ => &ENGLISH,
        };
        let sunday_first = ["US", "CA", "MX", "BR", "JP", "KR", "TW", "IL", "PH"].contains(&region.as_str());
        let at = words.at.iter().map(|w| regex::escape(w)).collect::<Vec<_>>().join("|");
        let mut suffixes: Vec<&str> = words.pm.iter().chain(words.am).copied().collect();
        suffixes.sort_by_key(|s| std::cmp::Reverse(s.len()));
        let suffixes = suffixes.iter().map(|s| regex::escape(s)).collect::<Vec<_>>().join("|");
        DateParser {
            words,
            first_day: if sunday_first { Weekday::Sun } else { Weekday::Mon },
            month_first: region == "US" || region == "PH",
            time: Regex::new(&format!(r"(?:^|\s)(?:(?:{at})\s?)?(\d{{1,2}})(?::(\d{{2}}))?\s?({suffixes})?$")).unwrap(),
            relative: Regex::new(r"^(\d{1,3}|a|an)\s?([a-z]*)$").unwrap(),
            day_number: Regex::new(r"^(\d{1,2})(st|nd|rd|th)?$").unwrap(),
            numeric: Regex::new(r"^(\d{1,2})[./-](\d{1,2})(?:[./-](\d{2,4}))?$").unwrap(),
        }
    }

    pub fn suggest(&self, input: &str, today: NaiveDate) -> Vec<Suggestion> {
        let text = input.trim().to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() {
            return vec![];
        }
        let (date_part, time) = self.split_time(&text);
        let mut out: Vec<Suggestion> = vec![];
        let mut push = |s: Suggestion| {
            if !out.contains(&s) {
                out.push(s)
            }
        };
        if date_part.is_empty() && time.is_some() {
            push(Suggestion { choice: When::Today, time });
            push(Suggestion { choice: When::On { date: today + Days::new(1) }, time });
        } else {
            for choice in self.dates(&date_part, today) {
                push(Suggestion { choice, time });
            }
        }
        out.truncate(6);
        out
    }

    fn dates(&self, text: &str, today: NaiveDate) -> Vec<When> {
        let mut out = vec![];
        let w = self.words;
        let mut phrase = |options: &[&str], choice: When| {
            if options.iter().any(|o| o.starts_with(text)) {
                out.push(choice)
            }
        };
        phrase(w.today, When::Today);
        phrase(w.evening, When::Evening);
        phrase(w.tomorrow, When::On { date: today + Days::new(1) });
        phrase(w.someday, When::Someday);
        out.extend(self.weekday(text, today));
        out.extend(self.relative(text, today));
        out.extend(self.next_period(text, today));
        out.extend(self.month_day(text, today));
        out.extend(self.numeric(text, today));
        let mut distinct = vec![];
        for c in out {
            let c = match c {
                When::On { date } if date == today => When::Today,
                other => other,
            };
            if !distinct.contains(&c) {
                distinct.push(c);
            }
        }
        distinct
    }

    fn strip_next<'a>(&self, text: &'a str) -> (bool, &'a str) {
        for n in self.words.next {
            if let Some(rest) = text.strip_prefix(&format!("{n} ")) {
                return (true, rest.trim());
            }
        }
        (false, text)
    }

    fn weekdays_starting(&self, name: &str) -> Vec<Weekday> {
        WEEKDAYS.iter().zip(self.words.weekdays).filter(|(_, n)| n.starts_with(name)).map(|(d, _)| *d).collect()
    }

    fn weekday(&self, text: &str, today: NaiveDate) -> Vec<When> {
        let (next, name) = self.strip_next(text);
        if name.chars().count() < 2 {
            return vec![];
        }
        let mut dates: Vec<NaiveDate> = self
            .weekdays_starting(name)
            .into_iter()
            .map(|day| if next { next_or_same(self.next_week(today), day) } else { next_after(today, day) })
            .collect();
        dates.sort();
        dates.into_iter().map(|date| When::On { date }).collect()
    }

    fn is_day(&self, text: &str) -> bool {
        if text.chars().count() < 2 {
            return false;
        }
        let w = self.words;
        if w.today.iter().chain(w.evening).chain(w.tomorrow).any(|o| o.starts_with(text)) {
            return true;
        }
        let (_, name) = self.strip_next(text);
        name.chars().count() >= 2 && !self.weekdays_starting(name).is_empty()
    }

    fn next_week(&self, today: NaiveDate) -> NaiveDate {
        next_after(today, self.first_day)
    }

    fn relative(&self, text: &str, today: NaiveDate) -> Option<When> {
        let mut prefixed = false;
        let mut rest = text;
        for p in self.words.in_prefix {
            if let Some(r) = text.strip_prefix(&format!("{p} ")) {
                prefixed = true;
                rest = r.trim();
                break;
            }
        }
        let caps = self.relative.captures(rest)?;
        let number = caps[1].parse::<u32>().ok();
        let amount = number.unwrap_or(1);
        let unit = &caps[2];
        if !prefixed && number.is_none() {
            return None;
        }
        if unit.is_empty() {
            return if prefixed { Some(When::On { date: today + Days::new(amount as u64) }) } else { None };
        }
        let matches = |options: &[&str]| options.iter().any(|o| *o == unit || (unit.len() >= 2 && o.starts_with(unit)));
        let w = self.words;
        let date = if matches(w.months) {
            today.checked_add_months(Months::new(amount))?
        } else if matches(w.days) {
            today + Days::new(amount as u64)
        } else if matches(w.weeks) {
            today + Days::new(amount as u64 * 7)
        } else if matches(w.years) {
            today.checked_add_months(Months::new(amount * 12))?
        } else {
            return None;
        };
        Some(When::On { date })
    }

    fn next_period(&self, text: &str, today: NaiveDate) -> Option<When> {
        let (next, rest) = self.strip_next(text);
        if !next || rest.is_empty() {
            return None;
        }
        if self.words.week.iter().any(|w| w.starts_with(rest)) {
            Some(When::On { date: self.next_week(today) })
        } else if self.words.month.iter().any(|m| m.starts_with(rest)) {
            Some(When::On { date: first_of_month(today.checked_add_months(Months::new(1))?) })
        } else {
            None
        }
    }

    fn month_day(&self, text: &str, today: NaiveDate) -> Vec<When> {
        let replaced = text.replace('.', " ");
        let parts: Vec<&str> = replaced.split(' ').filter(|p| !p.is_empty()).collect();
        if parts.is_empty() || parts.len() > 3 {
            return vec![];
        }
        let trimmed = |p: &str| p.trim_end_matches(['s', 't', 'n', 'd', 'r', 'h']).parse::<i32>().ok();
        let day_token = parts.iter().copied().find(|p| trimmed(p).is_some());
        let Some(month_token) = parts.iter().copied().find(|p| Some(*p) != day_token && p.parse::<i32>().is_err()) else {
            return vec![];
        };
        if month_token.chars().count() < 2 {
            return vec![];
        }
        let day = day_token.and_then(trimmed).unwrap_or(1);
        let year = parts.iter().find(|p| p.len() == 4 && p.parse::<i32>().is_ok()).map(|p| p.parse::<i32>().unwrap());
        let w = self.words;
        (0..12)
            .filter(|&i| w.month_names[i].starts_with(month_token) || w.short_months[i] == month_token)
            .filter_map(|i| {
                let candidate = NaiveDate::from_ymd_opt(year.unwrap_or(today.year()), i as u32 + 1, u32::try_from(day).ok()?)?;
                let date = if year.is_none() && candidate < today { candidate.checked_add_months(Months::new(12))? } else { candidate };
                Some(When::On { date })
            })
            .collect()
    }

    fn numeric(&self, text: &str, today: NaiveDate) -> Option<When> {
        if let Some(c) = self.day_number.captures(text) {
            let day: u32 = c[1].parse().ok()?;
            if !(1..=31).contains(&day) {
                return None;
            }
            let mut month = first_of_month(today);
            if day <= today.day() {
                month = month.checked_add_months(Months::new(1))?;
            }
            for _ in 0..12 {
                if let Some(date) = month.with_day(day) {
                    return Some(When::On { date });
                }
                month = month.checked_add_months(Months::new(1))?;
            }
            return None;
        }
        let c = self.numeric.captures(text)?;
        let a: u32 = c[1].parse().ok()?;
        let b: u32 = c[2].parse().ok()?;
        let (month, day) = if self.month_first { (a, b) } else { (b, a) };
        let year = c.get(3).and_then(|y| y.as_str().parse::<i32>().ok()).map(|y| if y < 100 { 2000 + y } else { y });
        let date = NaiveDate::from_ymd_opt(year.unwrap_or(today.year()), month, day)?;
        Some(When::On { date: if year.is_none() && date < today { date.checked_add_months(Months::new(12))? } else { date } })
    }

    fn split_time(&self, text: &str) -> (String, Option<NaiveTime>) {
        let Some(c) = self.time.captures(text) else { return (text.to_string(), None) };
        let whole = c.get(0).unwrap();
        let suffix = c.get(3).map_or("", |m| m.as_str());
        let has_minutes = c.get(2).is_some();
        let value = whole.as_str().trim();
        let has_at = self.words.at.iter().any(|a| value.starts_with(a));
        let before = text[..whole.start()].trim();
        // a bare number is only an hour after a day
        if suffix.is_empty() && !has_minutes && !has_at && !self.is_day(before) {
            return (text.to_string(), None);
        }
        let mut hour: u32 = c[1].parse().unwrap_or(99);
        let minute: u32 = c.get(2).map_or(0, |m| m.as_str().parse().unwrap_or(99));
        if self.words.pm.contains(&suffix) && hour < 12 {
            hour += 12;
        }
        if self.words.am.contains(&suffix) && hour == 12 {
            hour = 0;
        }
        match NaiveTime::from_hms_opt(hour, minute, 0) {
            Some(time) => (before.to_string(), Some(time)),
            None => (text.to_string(), None),
        }
    }
}

fn first_of_month(d: NaiveDate) -> NaiveDate {
    d.with_day(1).unwrap()
}

fn next_after(from: NaiveDate, day: Weekday) -> NaiveDate {
    let ahead = (day.num_days_from_monday() + 7 - from.weekday().num_days_from_monday()) % 7;
    from + Days::new(if ahead == 0 { 7 } else { ahead as u64 })
}

fn next_or_same(from: NaiveDate, day: Weekday) -> NaiveDate {
    let ahead = (day.num_days_from_monday() + 7 - from.weekday().num_days_from_monday()) % 7;
    from + Days::new(ahead as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    // a Wednesday
    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2025, 1, 29).unwrap()
    }

    fn on(y: i32, m: u32, d: u32) -> When {
        When::On { date: NaiveDate::from_ymd_opt(y, m, d).unwrap() }
    }

    fn at(h: u32, m: u32) -> Option<NaiveTime> {
        NaiveTime::from_hms_opt(h, m, 0)
    }

    fn first(p: &DateParser, input: &str) -> Suggestion {
        p.suggest(input, today()).into_iter().next().unwrap_or_else(|| panic!("nothing for {input}"))
    }

    #[test]
    fn short_words() {
        let p = DateParser::new("en-GB");
        assert_eq!(first(&p, "tod").choice, When::Today);
        assert_eq!(first(&p, "tom").choice, on(2025, 1, 30));
        assert_eq!(first(&p, "evening").choice, When::Evening);
        assert_eq!(first(&p, "tonight").choice, When::Evening);
        assert_eq!(first(&p, "some").choice, When::Someday);
    }

    #[test]
    fn a_single_letter_offers_everything_it_could_start() {
        let p = DateParser::new("en-GB");
        let choices: Vec<When> = p.suggest("t", today()).into_iter().map(|s| s.choice).collect();
        assert!(choices.contains(&When::Today));
        assert!(choices.contains(&on(2025, 1, 30)));
    }

    #[test]
    fn weekdays() {
        let p = DateParser::new("en-GB");
        assert_eq!(first(&p, "fri").choice, on(2025, 1, 31));
        assert_eq!(first(&p, "friday").choice, on(2025, 1, 31));
        assert_eq!(first(&p, "wed").choice, on(2025, 2, 5));
        assert_eq!(first(&p, "next fri").choice, on(2025, 2, 7));
    }

    #[test]
    fn relative_amounts() {
        let p = DateParser::new("en-GB");
        assert_eq!(first(&p, "in 3 days").choice, on(2025, 2, 1));
        assert_eq!(first(&p, "17d").choice, on(2025, 2, 15));
        assert_eq!(first(&p, "2w").choice, on(2025, 2, 12));
        assert_eq!(first(&p, "in 2 months").choice, on(2025, 3, 29));
        assert_eq!(first(&p, "in a week").choice, on(2025, 2, 5));
        assert_eq!(first(&p, "next week").choice, on(2025, 2, 3));
        assert_eq!(first(&p, "next month").choice, on(2025, 2, 1));
    }

    #[test]
    fn month_names() {
        let p = DateParser::new("en-GB");
        assert_eq!(first(&p, "dec 24").choice, on(2025, 12, 24));
        assert_eq!(first(&p, "24 december").choice, on(2025, 12, 24));
        assert_eq!(first(&p, "jan 3").choice, on(2026, 1, 3));
        assert_eq!(first(&p, "mar").choice, on(2025, 3, 1));
    }

    #[test]
    fn day_numbers() {
        let p = DateParser::new("en-GB");
        assert_eq!(first(&p, "5th").choice, on(2025, 2, 5));
        assert_eq!(first(&p, "30").choice, on(2025, 1, 30));
        assert_eq!(first(&p, "24/12").choice, on(2025, 12, 24));
        assert_eq!(first(&p, "24.12").choice, on(2025, 12, 24));
    }

    #[test]
    fn month_first_in_the_us() {
        assert_eq!(first(&DateParser::new("en-US"), "12/24").choice, on(2025, 12, 24));
    }

    #[test]
    fn times() {
        let p = DateParser::new("en-GB");
        assert_eq!(first(&p, "fri 8pm"), Suggestion { choice: on(2025, 1, 31), time: at(20, 0) });
        assert_eq!(first(&p, "2p"), Suggestion { choice: When::Today, time: at(14, 0) });
        assert_eq!(first(&p, "tomorrow at 9:30"), Suggestion { choice: on(2025, 1, 30), time: at(9, 30) });
    }

    #[test]
    fn nothing_for_nonsense() {
        let p = DateParser::new("en-GB");
        assert!(p.suggest("", today()).is_empty());
        assert!(p.suggest("banana", today()).is_empty());
    }

    #[test]
    fn a_bare_hour_after_a_day_is_a_time() {
        let p = DateParser::new("en-GB");
        assert_eq!(first(&p, "tomorrow 9"), Suggestion { choice: on(2025, 1, 30), time: at(9, 0) });
        assert_eq!(first(&p, "fri 13"), Suggestion { choice: on(2025, 1, 31), time: at(13, 0) });
        assert_eq!(first(&p, "dec 9"), Suggestion { choice: on(2025, 12, 9), time: None });
    }

    #[test]
    fn norwegian() {
        let p = DateParser::new("nb-NO");
        assert_eq!(first(&p, "i dag").choice, When::Today);
        assert_eq!(first(&p, "i morgen").choice, on(2025, 1, 30));
        assert_eq!(first(&p, "i kveld").choice, When::Evening);
        assert_eq!(first(&p, "en gang").choice, When::Someday);
        assert_eq!(first(&p, "fre").choice, on(2025, 1, 31));
        assert_eq!(first(&p, "neste fredag").choice, on(2025, 2, 7));
        assert_eq!(first(&p, "om 3 dager").choice, on(2025, 2, 1));
        assert_eq!(first(&p, "2u").choice, on(2025, 2, 12));
        assert_eq!(first(&p, "neste uke").choice, on(2025, 2, 3));
        assert_eq!(first(&p, "24. des").choice, on(2025, 12, 24));
        assert_eq!(first(&p, "17.5").choice, on(2025, 5, 17));
        assert_eq!(first(&p, "fre kl 20"), Suggestion { choice: on(2025, 1, 31), time: at(20, 0) });
        assert_eq!(first(&p, "i morgen kl. 8:30"), Suggestion { choice: on(2025, 1, 30), time: at(8, 30) });
        assert_eq!(first(&p, "i morgen 9"), Suggestion { choice: on(2025, 1, 30), time: at(9, 0) });
    }
}
