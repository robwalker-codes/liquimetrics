use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

/// Calendar configuration controlling business day logic.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BusinessDayCalendar {
    pub weekends_are_business_days: bool,
    #[serde(default)]
    pub holidays: Vec<NaiveDate>,
}

impl BusinessDayCalendar {
    pub fn is_business_day(&self, date: NaiveDate) -> bool {
        if !self.weekends_are_business_days {
            let weekday = date.weekday();
            if weekday == chrono::Weekday::Sat || weekday == chrono::Weekday::Sun {
                return false;
            }
        }
        !self.holidays.contains(&date)
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct DayInfo {
    pub index: usize,
    pub date: NaiveDate,
    pub is_business_day: bool,
}

/// Pre-computed time grid used by simulations to iterate deterministically over days.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeGrid {
    start: NaiveDate,
    horizon: usize,
    calendar: BusinessDayCalendar,
}

impl TimeGrid {
    pub fn new(start: NaiveDate, horizon: usize, calendar: BusinessDayCalendar) -> Self {
        Self {
            start,
            horizon,
            calendar,
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = DayInfo> + '_ {
        (0..self.horizon).map(move |offset| {
            let date = self.start + chrono::Duration::days(offset as i64);
            let is_business_day = self.calendar.is_business_day(date);
            DayInfo {
                index: offset,
                date,
                is_business_day,
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_respects_weekends() {
        let calendar = BusinessDayCalendar::default();
        let grid = TimeGrid::new(NaiveDate::from_ymd_opt(2024, 1, 5).unwrap(), 3, calendar);
        let days: Vec<_> = grid.iter().collect();
        assert!(days[0].is_business_day);
        assert!(!days[1].is_business_day); // Saturday
    }
}
