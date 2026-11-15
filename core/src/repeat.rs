use chrono::{Datelike, Days, Months, NaiveDate, Weekday};
use md5::{Digest, Md5};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Day,
    Week,
    Month,
    Year,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepeatRule {
    pub after_completion: bool,
    pub unit: Unit,
    pub interval: u32,
    pub weekdays: Vec<Weekday>,
}

impl RepeatRule {
    pub fn decode(value: &str) -> Option<RepeatRule> {
        let parts: Vec<&str> = value.split('|').collect();
        if parts.len() != 4 {
            return None;
        }
        let unit = match parts[1] {
            "DAY" => Unit::Day,
            "MONTH" => Unit::Month,
            "YEAR" => Unit::Year,
            _ => Unit::Week,
        };
        let mut weekdays: Vec<Weekday> = parts[3]
            .split(',')
            .filter_map(|d| d.parse::<u8>().ok())
            .filter_map(|d| Weekday::try_from(d.checked_sub(1)?).ok())
            .collect();
        weekdays.sort_by_key(|d| d.num_days_from_monday());
        weekdays.dedup();
        Some(RepeatRule { after_completion: parts[0] == "A", unit, interval: parts[2].parse::<u32>().unwrap_or(1).max(1), weekdays })
    }

    pub fn encode(&self) -> String {
        let unit = match self.unit {
            Unit::Day => "DAY",
            Unit::Week => "WEEK",
            Unit::Month => "MONTH",
            Unit::Year => "YEAR",
        };
        let days: Vec<String> = self.weekdays.iter().map(|d| (d.num_days_from_monday() + 1).to_string()).collect();
        format!("{}|{unit}|{}|{}", if self.after_completion { "A" } else { "S" }, self.interval, days.join(","))
    }

    fn step(&self, date: NaiveDate) -> NaiveDate {
        let n = self.interval;
        match self.unit {
            Unit::Day => date + Days::new(n as u64),
            Unit::Week => date + Days::new(7 * n as u64),
            Unit::Month => date.checked_add_months(Months::new(n)).unwrap_or(date),
            Unit::Year => date.checked_add_months(Months::new(12 * n)).unwrap_or(date),
        }
    }

    pub fn next_after(&self, from: NaiveDate, anchor: NaiveDate) -> NaiveDate {
        if self.unit == Unit::Week && !self.weekdays.is_empty() && !self.after_completion {
            return self.next_weekday(from, anchor);
        }
        let mut next = self.step(anchor);
        while next <= from {
            next = self.step(next);
        }
        next
    }

    pub fn next_after_completion(&self, done: NaiveDate) -> NaiveDate {
        self.step(done)
    }

    fn next_weekday(&self, from: NaiveDate, anchor: NaiveDate) -> NaiveDate {
        let monday = |d: NaiveDate| d - Days::new(d.weekday().num_days_from_monday() as u64);
        let anchor_week = monday(anchor);
        let mut day = from + Days::new(1);
        for _ in 0..(7 * self.interval + 7) {
            let weeks_apart = (monday(day) - anchor_week).num_days() / 7;
            if self.weekdays.contains(&day.weekday()) && weeks_apart % self.interval as i64 == 0 {
                return day;
            }
            day = day + Days::new(1);
        }
        day
    }
}

pub fn derived_uid(parts: &[&str]) -> String {
    let mut hash: [u8; 16] = Md5::digest(parts.join("/").as_bytes()).into();
    hash[6] = (hash[6] & 0x0f) | 0x30;
    hash[8] = (hash[8] & 0x3f) | 0x80;
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, m, d).unwrap()
    }

    fn rule(unit: Unit, interval: u32, weekdays: Vec<Weekday>) -> RepeatRule {
        RepeatRule { after_completion: false, unit, interval, weekdays }
    }

    #[test]
    fn every_day() {
        assert_eq!(rule(Unit::Day, 1, vec![]).next_after(date(2, 14), date(2, 14)), date(2, 15));
    }

    #[test]
    fn a_missed_fixed_repeat_skips_to_the_next_one_after_today() {
        assert_eq!(rule(Unit::Week, 2, vec![]).next_after(date(2, 20), date(2, 2)), date(3, 2));
    }

    #[test]
    fn weekly_on_chosen_days() {
        let r = rule(Unit::Week, 1, vec![Weekday::Mon, Weekday::Thu]);
        assert_eq!(r.next_after(date(2, 16), date(2, 16)), date(2, 19));
        assert_eq!(r.next_after(date(2, 19), date(2, 16)), date(2, 23));
    }

    #[test]
    fn every_other_week_on_chosen_days_skips_the_weeks_in_between() {
        assert_eq!(rule(Unit::Week, 2, vec![Weekday::Mon]).next_after(date(2, 16), date(2, 16)), date(3, 2));
    }

    #[test]
    fn monthly_keeps_the_day_and_clamps_short_months() {
        assert_eq!(rule(Unit::Month, 1, vec![]).next_after(date(1, 31), date(1, 31)), date(2, 28));
    }

    #[test]
    fn after_completion_counts_from_the_day_it_was_done() {
        let r = RepeatRule { after_completion: true, unit: Unit::Day, interval: 3, weekdays: vec![] };
        assert_eq!(r.next_after_completion(date(2, 17)), date(2, 20));
    }

    #[test]
    fn encodes_and_decodes() {
        let r = rule(Unit::Week, 2, vec![Weekday::Mon, Weekday::Thu]);
        assert_eq!(r.encode(), "S|WEEK|2|1,4");
        assert_eq!(RepeatRule::decode(&r.encode()), Some(r));
    }

    #[test]
    fn derived_uids_are_version_3() {
        assert_eq!(derived_uid(&["a", "2026-02-14"]), "c11b88f5f9ae3715b7717730faecb4e1");
    }
}
