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
/// Statuses that hold leave balance and block overlapping requests.
pub const ACTIVE: [&str; 4] = ["pending", "hold", "approved", "revoke requested"];
/// An approved leave stays in force until its revocation is approved.
pub const IN_FORCE: [&str; 2] = ["approved", "revoke requested"];
pub const CHAIN: [&str; 3] = ["hod", "dean", "hr"];
/// A HOD's own leave starts with the Dean; a Dean's starts with HR.
pub fn first_stage(role: &str) -> usize { match role { "hod" => 1, "dean" => 2, _ => 0 } }
pub fn in_network(ip: std::net::IpAddr, cidr: &str) -> bool {
    use std::net::IpAddr::{V4, V6};
    let Some((net, bits)) = cidr.trim().split_once('/') else { return false };
    let (Ok(net), Ok(bits)) = (net.parse::<std::net::IpAddr>(), bits.parse::<u32>()) else { return false };
    let (a, b, width) = match (ip.to_canonical(), net) { (V4(a), V4(b)) => (a.to_bits() as u128, b.to_bits() as u128, 32), (V6(a), V6(b)) => (a.to_bits(), b.to_bits(), 128), _ => return false };
    bits <= width && (bits == 0 || (a ^ b) >> (width - bits) == 0)
}
pub fn totp(key: &[u8], step: u64) -> u32 {
    use hmac::{Hmac, Mac};
    let Ok(mut mac) = Hmac::<sha1::Sha1>::new_from_slice(key) else { return 0 };
    mac.update(&step.to_be_bytes());
    let h = mac.finalize().into_bytes();
    let i = (h[19] & 15) as usize;
    (u32::from_be_bytes([h[i], h[i + 1], h[i + 2], h[i + 3]]) & 0x7fff_ffff) % 1_000_000
}
/// The time step a code belongs to, if valid and newer than the last one used.
pub fn check_totp(hex: &str, code: &str, now: i64, last: i64) -> Option<i64> {
    let key: Vec<u8> = (0..hex.len() / 2).filter_map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok()).collect();
    (now / 30 - 1..=now / 30 + 1).find(|s| *s > last && format!("{:06}", totp(&key, *s as u64)) == code.trim())
}
pub fn base32(bytes: &[u8]) -> String {
    let (mut out, mut buf, mut bits) = (String::new(), 0u32, 0);
    for b in bytes {
        buf = (buf << 8) | *b as u32; bits += 8;
        while bits >= 5 { bits -= 5; out.push(b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567"[(buf >> bits & 31) as usize] as char); }
    }
    out
}
type Days = std::collections::BTreeMap<(String, String), (String, String)>;
/// Earliest time is IN, latest is OUT, per employee and day. A header row is ignored.
pub fn merge_punches(csv: &str) -> (Days, Vec<String>) {
    let mut all: std::collections::BTreeMap<(String, String), Vec<String>> = Default::default();
    let mut bad = vec![];
    for (i, line) in csv.lines().enumerate() {
        let v: Vec<&str> = line.split(',').map(str::trim).filter(|x| !x.is_empty()).collect();
        if v.is_empty() || (i == 0 && !v[0].contains('@')) { continue; }
        let day = v.get(1).and_then(|d| from_dmy(d));
        let times: Vec<_> = v.iter().skip(2).map(|t| time(t)).collect();
        match day { Some(day) if !times.is_empty() && times.iter().all(Option::is_some) => all.entry((v[0].to_lowercase(), day)).or_default().extend(times.into_iter().flatten().map(|t| t.format("%H:%M").to_string())), _ => bad.push(format!("line {}", i + 1)) }
    }
    let days = all.into_iter().map(|(k, mut t)| { t.sort(); t.dedup(); let out = if t.len() > 1 { t[t.len() - 1].clone() } else { String::new() }; (k, (t[0].clone(), out)) }).collect();
    (days, bad)
}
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
        assert_eq!(totp(b"12345678901234567890", 1), 287082); // RFC 6238
        assert!(in_network("10.1.2.3".parse().unwrap(), "10.0.0.0/8") && !in_network("11.0.0.1".parse().unwrap(), "10.0.0.0/8"));
        let (d, bad) = merge_punches("a@x.in,05-01-2027,17:40\na@x.in,05-01-2027,09:25\nbroken");
        assert_eq!(d.values().next().unwrap(), &("09:25".to_string(), "17:40".to_string()));
        assert_eq!(bad.len(), 1);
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
