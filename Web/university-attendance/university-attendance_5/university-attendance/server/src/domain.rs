//! Business rules only: no HTTP, no database.
use chrono::NaiveDate;

/// Sample yearly quotas. Replace with university rules.
pub const QUOTAS: [(&str, i64); 6] = [("casual", 8), ("earned", 30), ("medical", 10), ("on-duty", 366), ("unpaid", 366), ("compoff", 0)];

pub struct Campus { pub lat: f64, pub lon: f64, pub radius_m: f64 }

impl Campus {
    pub fn verify(&self, lat: f64, lon: f64, accuracy: f64) -> Result<(), &'static str> {
        if !(accuracy > 0.0 && accuracy <= 100.0) { return Err("Location is not accurate enough. Move to an open area and retry."); }
        let (a, b) = (self.lat.to_radians(), lat.to_radians());
        let h = ((b - a) / 2.0).sin().powi(2) + a.cos() * b.cos() * ((lon - self.lon).to_radians() / 2.0).sin().powi(2);
        if 12_742_000.0 * h.sqrt().asin() <= self.radius_m { Ok(()) } else { Err("You are outside the campus.") }
    }
}

pub fn leave_days(from: &str, to: &str) -> Result<i64, &'static str> {
    let p = |s: &str| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok().filter(|_| s.len() == 10).ok_or("Enter valid dates.");
    let (a, b) = (p(from)?, p(to)?);
    if b < a { return Err("End date is before start date."); }
    if from[..4] != to[..4] { return Err("Apply separately for each year."); }
    Ok((b - a).num_days() + 1)
}

pub fn day_status(out: Option<&str>, holiday: bool, off: bool, leave: Option<&str>) -> &'static str {
    match (out, leave) {
        (Some(""), _) => "Missing check-out",
        (Some(_), _) => "Present",
        _ if holiday => "Holiday",
        _ if off => "Weekly off",
        (_, Some("on-duty")) => "On duty",
        (_, Some("unpaid")) => "Unpaid leave",
        (_, Some(_)) => "Leave",
        _ => "Absent",
    }
}
pub const CATEGORIES: [&str; 5] = ["permanent", "contractual", "guest", "non-teaching", "research"];
pub fn time(s: &str) -> Option<chrono::NaiveTime> { chrono::NaiveTime::parse_from_str(s, "%H:%M").ok() }
/// (half day, late arrival, early departure) for a completed working day.
pub fn assess(t_in: &str, t_out: &str, start: &str, end: &str, grace: i64, full_hours: i64) -> (bool, bool, bool) {
    let (Some(a), Some(b), Some(s), Some(e)) = (time(t_in), time(t_out), time(start), time(end)) else { return (false, false, false) };
    ((b - a).num_minutes() < full_hours * 60, (a - s).num_minutes() > grace, b < e)
}
/// DD-MM-YYYY to the stored ISO form, which sorts and compares correctly.
pub fn from_dmy(s: &str) -> Option<String> { NaiveDate::parse_from_str(s, "%d-%m-%Y").ok().filter(|_| s.len() == 10).map(|d| d.to_string()) }
/// Months from `from` to `to`, newest first.
pub fn months(from: NaiveDate, to: NaiveDate) -> Vec<String> {
    let mut m: Vec<String> = from.iter_days().take_while(|d| *d <= to).map(|d| d.format("%Y-%m").to_string()).collect();
    m.dedup();
    m.reverse();
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn geofence() {
        let c = Campus { lat: 17.0, lon: 75.0, radius_m: 300.0 };
        assert!(c.verify(17.001, 75.0, 20.0).is_ok());
        assert!(c.verify(17.01, 75.0, 20.0).is_err());
        assert!(c.verify(17.0, 75.0, 500.0).is_err());
        assert!(c.verify(f64::NAN, 75.0, 20.0).is_err());
    }
    #[test]
    fn days() {
        assert_eq!(from_dmy("05-01-2027").as_deref(), Some("2027-01-05"));
        assert_eq!(from_dmy("31-02-2027"), None);
        assert_eq!(assess("09:46", "17:30", "09:30", "17:30", 15, 6), (false, true, false));
        assert_eq!(assess("09:30", "13:00", "09:30", "17:30", 15, 6), (true, false, true));
        assert_eq!(day_status(None, false, false, None), "Absent");
        assert_eq!(day_status(None, true, false, Some("casual")), "Holiday");
        assert_eq!(day_status(Some(""), false, false, None), "Missing check-out");
        let d = |s: &str| s.parse::<NaiveDate>().unwrap();
        assert_eq!(months(d("2025-11-15"), d("2026-01-02")), ["2026-01", "2025-12", "2025-11"]);
        assert_eq!(leave_days("2026-01-01", "2026-01-03"), Ok(3));
        assert!(leave_days("2026-01-03", "2026-01-01").is_err());
    }
}
