//! Business logic: pure Rust, no UI or platform code.
const EXT: [&str; 15] = ["rs","java","py","txt","env","toml","yml","yaml","html","htm","md","css","js","json","sql"];
const NAMES: [&str; 15] = ["Rust","Java","Python","Text","Env","TOML","YAML","YAML","HTML","HTML","Markdown","CSS","JavaScript","JSON","SQL"];
pub fn language(name: &str) -> &'static str {
    let e = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    EXT.iter().position(|x| *x == e).map_or("Text", |i| NAMES[i])
}
/// Returns (line count, longest line in chars). Counts UTF-8 lead bytes with a bit mask.
pub fn metrics(s: &str) -> (usize, usize) {
    let (mut lines, mut cur, mut max) = (1, 0, 0);
    for b in s.bytes() {
        if b == b'\n' { lines += 1; cur = 0; continue; }
        cur += if b == b'\t' { 8 } else { usize::from((b & 0xC0) != 0x80) };
        max = max.max(cur);
    }
    (lines, max)
}
#[derive(Default, Clone)]
pub struct Buffer { pub text: String, undo: Vec<String>, redo: Vec<String> }
impl Buffer {
    pub fn new(text: String) -> Self { Self { text, ..Default::default() } }
    pub fn edit(&mut self, new: String) {
        if new == self.text { return; }
        self.undo.push(std::mem::replace(&mut self.text, new));
        // Bounded history keeps memory predictable on large files.
        let limit = ((4 << 20) / (self.text.len() + 1)).clamp(1, 100);
        if self.undo.len() > limit { self.undo.drain(..self.undo.len() - limit); }
        self.redo.clear();
    }
    pub fn undo(&mut self) {
        if let Some(p) = self.undo.pop() { self.redo.push(std::mem::replace(&mut self.text, p)); }
    }
    pub fn redo(&mut self) {
        if let Some(n) = self.redo.pop() { self.undo.push(std::mem::replace(&mut self.text, n)); }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn detects() { assert_eq!(language("a.RS"), "Rust"); assert_eq!(language(".env"), "Env"); }
    #[test] fn measures() { assert_eq!(metrics("ab\né\n"), (3, 2)); }
    #[test] fn history() {
        let mut b = Buffer::new("a".into()); b.edit("b".into());
        b.undo(); assert_eq!(b.text, "a"); b.redo(); assert_eq!(b.text, "b");
    }
}
