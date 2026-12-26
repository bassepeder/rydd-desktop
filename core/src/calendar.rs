use chrono::{Days, NaiveDate, NaiveDateTime, NaiveTime};
use serde::Serialize;

#[derive(Clone, Debug)]
pub struct Event {
    pub title: String,
    pub start: NaiveDateTime,
    pub end: NaiveDateTime,
    pub all_day: bool,
    pub color: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Shown {
    pub title: String,
    // none when it lasts the whole day, or began the day before
    pub time: Option<String>,
    pub color: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Day {
    pub date: NaiveDate,
    pub events: Vec<Shown>,
}

pub fn by_day(events: &[Event], from: NaiveDate, days: u32) -> Vec<Day> {
    let mut out = vec![];
    for offset in 0..days as u64 {
        let date = from + Days::new(offset);
        let start = date.and_time(NaiveTime::MIN);
        let end = start + Days::new(1);
        let timed = |e: &Event| !e.all_day && e.start >= start;
        let mut on: Vec<&Event> = events.iter().filter(|e| e.start < end && (e.end > start || e.start >= start)).collect();
        on.sort_by(|a, b| (timed(a), a.start.max(start), &a.title).cmp(&(timed(b), b.start.max(start), &b.title)));
        if on.is_empty() {
            continue;
        }
        let events = on
            .into_iter()
            .map(|e| Shown {
                title: e.title.clone(),
                time: timed(e).then(|| e.start.format("%H:%M").to_string()),
                color: e.color.clone(),
            })
            .collect();
        out.push(Day { date, events });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap()
    }

    fn event(title: &str, start: &str, end: &str, all_day: bool) -> Event {
        Event { title: title.into(), start: at(start), end: at(end), all_day, color: None }
    }

    fn day(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    fn titles(d: &Day) -> Vec<(&str, Option<&str>)> {
        d.events.iter().map(|e| (e.title.as_str(), e.time.as_deref())).collect()
    }

    #[test]
    fn an_event_shows_on_its_day_with_its_time() {
        let days = by_day(&[event("Dentist", "2026-12-24 09:30", "2026-12-24 10:00", false)], day("2026-12-23"), 3);
        assert_eq!(days.len(), 1);
        assert_eq!(days[0].date, day("2026-12-24"));
        assert_eq!(titles(&days[0]), [("Dentist", Some("09:30"))]);
    }

    #[test]
    fn an_all_day_event_shows_on_every_day_it_covers() {
        let trip = event("Trip", "2026-12-25 00:00", "2026-12-27 23:59", true);
        let days = by_day(&[trip], day("2026-12-24"), 5);
        let dates: Vec<NaiveDate> = days.iter().map(|d| d.date).collect();
        assert_eq!(dates, [day("2026-12-25"), day("2026-12-26"), day("2026-12-27")]);
        assert!(days.iter().all(|d| d.events[0].time.is_none()));
    }

    #[test]
    fn an_event_over_midnight_has_no_time_the_next_day() {
        let party = event("Party", "2026-12-26 21:00", "2026-12-27 02:00", false);
        let days = by_day(&[party], day("2026-12-26"), 2);
        assert_eq!(titles(&days[0]), [("Party", Some("21:00"))]);
        assert_eq!(titles(&days[1]), [("Party", None)]);
    }

    #[test]
    fn an_event_ending_at_midnight_stays_on_its_day() {
        let late = event("Late shift", "2026-12-26 18:00", "2026-12-27 00:00", false);
        let days = by_day(&[late], day("2026-12-26"), 2);
        assert_eq!(days.len(), 1);
    }

    #[test]
    fn whole_day_events_come_first_then_by_time() {
        let events = [
            event("Lunch", "2026-12-26 12:00", "2026-12-26 13:00", false),
            event("Standup", "2026-12-26 09:00", "2026-12-26 09:15", false),
            event("Birthday", "2026-12-26 00:00", "2026-12-26 23:59", true),
        ];
        let days = by_day(&events, day("2026-12-26"), 1);
        assert_eq!(titles(&days[0]), [("Birthday", None), ("Standup", Some("09:00")), ("Lunch", Some("12:00"))]);
    }
}
