//! Rules with no I/O.
pub fn human_size(n: u64) -> String {
    const U: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let i = ((63 - (n | 1).leading_zeros()) / 10).min(4) as usize;
    if i == 0 { format!("{n} B") } else { format!("{:.1} {}", n as f64 / (1u64 << (10 * i)) as f64, U[i]) }
}

/// Unix mode bits as "rwxr-x---".
pub fn permissions(mode: u32) -> String {
    (0..9).map(|i| if mode & (0o400 >> i) != 0 { ['r', 'w', 'x'][i % 3] } else { '-' }).collect()
}

/// A single, safe path component.
pub fn valid_name(n: &str) -> bool {
    !matches!(n, "" | "." | "..") && !n.contains(['/', '\0']) && n.len() <= 255
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn formats() {
        assert_eq!(human_size(0), "0 B");
        assert_eq!(human_size(1536), "1.5 KB");
        assert_eq!(permissions(0o754), "rwxr-xr--");
        assert!(valid_name("a.txt") && !valid_name("../a") && !valid_name(".."));
    }
}
