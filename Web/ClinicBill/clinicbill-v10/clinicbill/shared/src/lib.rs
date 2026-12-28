//! Domain rules shared by server and UI. Field names are a fixed whitelist.
pub struct Resource { pub name: &'static str, pub title: &'static str, pub fields: &'static [&'static str] }

pub const RESOURCES: &[Resource] = &[
    Resource { name: "patients", title: "Patients", fields: &["regi_no", "name", "gender", "mobile", "age", "address"] },
    Resource { name: "services", title: "Services", fields: &["name", "price_paise"] },
    Resource { name: "appointments", title: "Appointments", fields: &["patient_id", "date", "session", "opd", "message"] },
    Resource { name: "bills", title: "Bills", fields: &["bill_no", "patient_id", "items", "discount_type", "discount_value", "date", "bill_type", "pay_mode", "opd_type", "opd_no", "ipd_no", "doctor"] },
    Resource { name: "doctors", title: "Doctors", fields: &["name", "specialization", "mobile", "emergency_mobile", "address"] },
];

pub fn validate(field: &str, v: &str) -> Result<(), String> {
    let n = v.chars().count();
    let num = |min: u64, max: u64| v.parse::<u64>().is_ok_and(|x| x >= min && x <= max);
    let ok = match field {
        "message" => n <= 200,
        // Optional; 7 digits allows a landline.
        "emergency_mobile" => v.is_empty() || ((7..=12).contains(&n) && v.chars().all(|c| c.is_ascii_digit())),
        "opd_type" | "opd_no" | "ipd_no" | "doctor" => n <= 100,
        "mobile" => (10..=12).contains(&n) && v.chars().all(|c| c.is_ascii_digit()),
        "age" => num(0, 130),
        "items" => (1..=2000).contains(&n),
        "discount_type" => v == "percent" || v == "amount",
        "price_paise" | "discount_value" => num(0, 1_000_000_000),
        "date" => n == 10 && v.chars().enumerate().all(|(i, c)| if i == 4 || i == 7 { c == '-' } else { c.is_ascii_digit() }),
        _ => (1..=200).contains(&n),
    };
    if ok { Ok(()) } else { Err(format!("Invalid {field}")) }
}

/// (subtotal, total) in paise from (price, quantity) lines. Percent is a whole number.
pub fn bill_total(lines: &[(i64, i64)], kind: &str, value: i64) -> Option<(i64, i64)> {
    let sub = lines.iter().try_fold(0i64, |s, &(p, q)| if (1..=1000).contains(&q) { s.checked_add(p.checked_mul(q)?) } else { None })?;
    let off = match kind {
        "percent" if (0..=100).contains(&value) => sub.checked_mul(value)? / 100,
        "amount" if (0..=sub).contains(&value) => value,
        _ => return None,
    };
    Some((sub, sub - off))
}

/// Whole rupees in words, Indian numbering.
pub fn words(n: u64) -> String {
    const ONES: [&str; 20] = ["", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten", "Eleven", "Twelve", "Thirteen", "Fourteen", "Fifteen", "Sixteen", "Seventeen", "Eighteen", "Nineteen"];
    const TENS: [&str; 10] = ["", "", "Twenty", "Thirty", "Forty", "Fifty", "Sixty", "Seventy", "Eighty", "Ninety"];
    if n == 0 { return "Zero".into(); }
    for (size, name) in [(10_000_000, "Crore"), (100_000, "Lakh"), (1000, "Thousand"), (100, "Hundred")] {
        if n >= size {
            let rest = if n % size == 0 { String::new() } else { format!(" {}", words(n % size)) };
            return format!("{} {name}{rest}", words(n / size));
        }
    }
    if n < 20 { ONES[n as usize].into() } else { format!("{} {}", TENS[(n / 10) as usize], ONES[(n % 10) as usize]).trim().into() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rules() {
        assert_eq!(words(125050), "One Lakh Twenty Five Thousand Fifty");
        assert_eq!(bill_total(&[(500, 2), (100, 1)], "percent", 10), Some((1100, 990)));
        assert_eq!(bill_total(&[(500, 1)], "amount", 600), None);
        assert_eq!(bill_total(&[(500, 0)], "amount", 0), None);
        assert!(validate("mobile", "12ab").is_err());
    }
}
