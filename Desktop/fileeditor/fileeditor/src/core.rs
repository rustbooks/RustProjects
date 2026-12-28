//! Business logic: no UI, no I/O.
pub const MAX_BYTES: usize = 5 * 1024 * 1024;
pub const EXTENSIONS: &str = ".rs,.java,.py,.txt,.env,.toml,.yml,.yaml,.html,.md,.css,.js,.json,.sql";

pub fn language(name: &str) -> &'static str {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "rs" => "Rust", "java" => "Java", "py" => "Python", "env" => "Env",
        "toml" => "TOML", "yml" | "yaml" => "YAML", "html" => "HTML", "md" => "Markdown",
        "css" => "CSS", "js" => "JavaScript", "json" => "JSON", "sql" => "SQL",
        _ => "Text",
    }
}

/// Newlines + 1.
pub fn line_count(s: &str) -> usize {
    1 + s.bytes().filter(|b| *b == b'\n').count()
}

/// UTF-8 characters: every byte that is not a 10xxxxxx continuation byte.
pub fn char_count(s: &str) -> usize {
    s.bytes().filter(|b| (b & 0xC0) != 0x80).count()
}

pub fn line_numbers(n: usize) -> String {
    (1..=n).map(|i| i.to_string()).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts() {
        assert_eq!(line_count(""), 1);
        assert_eq!(line_count("a\nb\n"), 3);
        assert_eq!(char_count("aé€😀"), 4);
        assert_eq!(line_numbers(3), "1\n2\n3");
    }
    #[test]
    fn languages() {
        assert_eq!(language("Main.JAVA"), "Java");
        assert_eq!(language(".env"), "Env");
        assert_eq!(language("x.yaml"), "YAML");
        assert_eq!(language("notes"), "Text");
    }
}
