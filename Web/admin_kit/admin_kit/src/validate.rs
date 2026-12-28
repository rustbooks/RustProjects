//! Input validators, no dependencies. Browser checks help users; validate again on the server.
#[derive(Clone, Copy, PartialEq)]
#[allow(dead_code)]
pub enum Rule { Required, Email, Password, Username, Phone, HttpsUrl, MinLen(usize), MaxLen(usize), Range(f64, f64) }

/// Message for the first failing rule, or "" when valid. Empty optional values pass.
pub fn check(value: &str, rules: &[Rule]) -> String {
    let v = value.trim();
    if v.is_empty() {
        return if rules.contains(&Rule::Required) { "This field is required.".into() } else { String::new() };
    }
    let n = value.chars().count();
    rules.iter().find_map(|rule| {
        let (ok, message) = match *rule {
            Rule::Required => (true, String::new()),
            Rule::Email => (email(v), "Enter an email like name@example.com.".into()),
            Rule::Password => (n >= 12 && value.chars().any(char::is_alphabetic) && value.chars().any(|c| c.is_ascii_digit()), "Use 12 or more characters with letters and numbers.".into()),
            Rule::Username => ((3..=32).contains(&v.len()) && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'), "Use 3 to 32 letters, numbers or _.".into()),
            Rule::Phone => {
                let d: String = v.strip_prefix('+').unwrap_or(v).chars().filter(|c| !" -".contains(*c)).collect();
                ((7..=15).contains(&d.len()) && d.chars().all(|c| c.is_ascii_digit()), "Enter a valid phone number.".into())
            }
            Rule::HttpsUrl => (v.strip_prefix("https://").is_some_and(|r| !r.is_empty() && !r.starts_with('/')) && !v.contains(char::is_whitespace), "Enter an address starting with https://".into()),
            Rule::MinLen(m) => (n >= m, format!("Use at least {m} characters.")),
            Rule::MaxLen(m) => (n <= m, format!("Use at most {m} characters.")),
            Rule::Range(a, b) => (v.parse::<f64>().is_ok_and(|x| x >= a && x <= b), format!("Enter a number from {a} to {b}.")),
        };
        (!ok).then_some(message)
    }).unwrap_or_default()
}

fn email(v: &str) -> bool {
    let Some((local, domain)) = v.split_once('@') else { return false };
    v.len() <= 254 && !local.is_empty() && local.len() <= 64 && !v.contains(char::is_whitespace) && domain.contains('.')
        && domain.split('.').all(|l| !l.is_empty() && !l.starts_with('-') && !l.ends_with('-') && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
}

#[cfg(test)]
mod tests {
    use super::{Rule::*, check};
    #[test]
    fn rules() {
        for (value, rule) in [("a@b.com", Email), ("abcdefgh1234", Password), ("user_1", Username), ("+91 98765-43210", Phone), ("https://a.in", HttpsUrl), ("5", Range(1.0, 9.0))] {
            assert!(check(value, &[rule]).is_empty(), "{value}");
        }
        for (value, rule) in [("", Required), ("a@@b.com", Email), ("a@b..com", Email), ("short1", Password), ("a b", Username), ("12ab", Phone), ("javascript:alert(1)", HttpsUrl), ("NaN", Range(1.0, 9.0))] {
            assert!(!check(value, &[rule]).is_empty(), "{value}");
        }
    }
}
