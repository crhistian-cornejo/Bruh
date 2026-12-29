use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

/// What is left of the prepaid balance. The service does not publish it, so Bruh starts from
/// the figure the user copies and takes away every minute of conversation at full price.
/// It is written like the Swift one, so what that app saved can be read here.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Credit {
    start: f64,
    /// Seconds since 2001, as Apple writes dates.
    since: f64,
    seconds: f64,
}

impl Credit {
    pub const PER_MINUTE: f64 = 0.07;
    /// Bruh stops here, so that a difference in the count never spends more than there is.
    pub const RESERVE: f64 = 2.0;

    pub fn new(start: f64) -> Self {
        let since = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |t| t.as_secs_f64()) - 978_307_200.0;
        Self { start: start.max(0.0), since, seconds: 0.0 }
    }
    pub fn left(&self) -> f64 {
        (self.start - self.seconds / 60.0 * Self::PER_MINUTE).max(0.0)
    }
    /// Minutes before Bruh changes to the other service.
    pub fn minutes(&self) -> f64 {
        (self.left() - Self::RESERVE).max(0.0) / Self::PER_MINUTE
    }
    pub fn usable(&self) -> bool {
        self.left() > Self::RESERVE
    }
    pub fn spend(&mut self, seconds: f64) {
        self.seconds += seconds.max(0.0);
    }
    /// «≈ $ 53.20, unas 12 h de charla»
    pub fn summary(&self) -> String {
        let cents = (self.left() * 100.0).round() as u64;
        let (mut whole, mut money) = (cents / 100, String::new());
        while whole >= 1000 {
            money = format!(",{:03}{money}", whole % 1000);
            whole /= 1000;
        }
        let money = format!("$\u{a0}{whole}{money}.{:02}", cents % 100);
        if !self.usable() {
            return tf!("≈ {money}. Se guarda como margen.", money = money);
        }
        let minutes = self.minutes();
        let time = if minutes >= 90.0 { tf!("unas {n} h", n = (minutes / 60.0) as u64) } else { tf!("unos {n} min", n = minutes as u64) };
        tf!("≈ {money}, {time} de charla", money = money, time = time)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_counts_at_full_price_and_keeps_a_margin() {
        let mut credit = Credit::new(55.0);
        assert!(credit.minutes().round() == 757.0 && credit.usable());
        credit.spend(60.0 * 100.0);
        assert!((credit.left() - 48.0).abs() < 0.001);
        credit.spend(60.0 * 658.0);
        assert!(!credit.usable() && credit.left() > 1.9 && credit.minutes() == 0.0);
    }
    #[test]
    fn it_says_how_much_is_left() {
        assert_eq!(Credit::new(53.2).summary(), "≈ $\u{a0}53.20, unas 12 h de charla");
        assert_eq!(Credit::new(1234.5).summary(), "≈ $\u{a0}1,234.50, unas 293 h de charla");
        assert_eq!(Credit::new(5.0).summary(), "≈ $\u{a0}5.00, unos 42 min de charla");
        assert_eq!(Credit::new(1.9).summary(), "≈ $\u{a0}1.90. Se guarda como margen.");
    }
    #[test]
    fn it_reads_what_the_swift_app_saved() {
        let credit: Credit = serde_json::from_str(r#"{"start":55,"since":787000000.5,"seconds":6000}"#).unwrap();
        assert!((credit.left() - 48.0).abs() < 0.001);
    }
}
