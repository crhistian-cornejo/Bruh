//! What is celebrated, by the calendar of the computer: each celebration puts its own land in the empty chat two days before its
//! day, and takes it away when the day is over. What the user had chosen is not touched, so it comes back by itself.
use super::theme::Landscape;
use chrono::{Datelike, NaiveDate};

/// How many days before its day one begins.
const BEFORE: i64 = 2;
/// The month and the day of each.
const DAYS: [(Landscape, u32, u32); 3] = [(Landscape::Halloween, 10, 31), (Landscape::Christmas, 12, 25), (Landscape::NewYear, 1, 1)];

/// One celebration of one year: the one of its day, so that the New Year that begins in December is of the year that comes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Feast { pub land: Landscape, pub year: i32 }
impl Feast {
    /// The one that is on `day`.
    pub fn on(day: NaiveDate) -> Option<Feast> {
        DAYS.into_iter().flat_map(|(land, month, date)| [day.year(), day.year() + 1].map(|year| (Feast { land, year }, NaiveDate::from_ymd_opt(year, month, date))))
            .find(|(_, at)| at.is_some_and(|at| (0..=BEFORE).contains(&(at - day).num_days()))).map(|f| f.0)
    }
    /// As it is kept: `newyear-2027`.
    pub fn key(self) -> String { format!("{}-{}", self.land.key(), self.year) }
    /// Nothing for what is not one.
    pub fn from_key(key: &str) -> Option<Feast> {
        let (land, year) = key.rsplit_once('-')?;
        Some(Feast { land: DAYS.into_iter().map(|d| d.0).find(|l| l.key() == land)?, year: year.parse().ok()? })
    }
}

/// The day of a script, as days from the first one; none is `i32::MIN`.
#[cfg(feature = "puppet")]
static SET: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(i32::MIN);
/// `2026-12-30`; anything else goes back to the calendar.
#[cfg(feature = "puppet")]
pub fn pretend(day: &str) { SET.store(day.parse::<NaiveDate>().map_or(i32::MIN, |d| d.num_days_from_ce()), std::sync::atomic::Ordering::Relaxed); }
/// Today where the computer is.
pub fn today() -> NaiveDate {
    #[cfg(feature = "puppet")]
    if let Some(day) = NaiveDate::from_num_days_from_ce_opt(SET.load(std::sync::atomic::Ordering::Relaxed)) { return day; }
    chrono::Local::now().date_naive()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn on(day: &str) -> Option<String> { Feast::on(day.parse().unwrap()).map(Feast::key) }
    #[test]
    fn each_begins_two_days_before_and_ends_with_its_day() {
        for (day, what) in [
            ("2026-10-28", None), ("2026-10-29", Some("halloween-2026")), ("2026-10-31", Some("halloween-2026")), ("2026-11-01", None),
            ("2026-12-22", None), ("2026-12-23", Some("christmas-2026")), ("2026-12-25", Some("christmas-2026")), ("2026-12-26", None), ("2026-12-29", None),
            ("2026-12-30", Some("newyear-2027")), ("2026-12-31", Some("newyear-2027")), ("2027-01-01", Some("newyear-2027")), ("2027-01-02", None), ("2028-02-29", None),
        ] { assert_eq!(on(day).as_deref(), what, "{day}"); }
    }
    #[test]
    fn it_comes_back_from_its_key() {
        let f = Feast { land: Landscape::NewYear, year: 2027 };
        assert_eq!(Feast::from_key(&f.key()), Some(f));
        for key in ["", "newyear", "summer-2026", "christmas-x"] { assert_eq!(Feast::from_key(key), None, "{key}"); }
    }
}
