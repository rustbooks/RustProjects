//! File system access.
use std::{fs, io::{self, Read}, os::unix::fs::PermissionsExt, path::Path};

#[derive(Clone, PartialEq)]
pub struct Entry { pub name: String, pub dir: bool, pub size: u64, pub mode: u32, pub modified: u64 }

pub fn list(dir: &Path) -> io::Result<Vec<Entry>> {
    Ok(fs::read_dir(dir)?.flatten().filter_map(|e| {
        let m = e.metadata().ok()?;
        let modified = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
        Some(Entry { name: e.file_name().to_string_lossy().into_owned(), dir: m.is_dir(), size: m.len(), mode: m.permissions().mode(), modified })
    }).collect())
}

fn exists(p: &Path) -> bool { p.symlink_metadata().is_ok() }
fn refuse(m: &str) -> io::Error { io::Error::other(m) }

pub fn create(p: &Path, dir: bool) -> io::Result<()> {
    if dir { fs::create_dir(p) } else { fs::File::create_new(p).map(drop) }
}

pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
    if exists(to) { return Err(refuse("That name already exists")); }
    fs::rename(from, to)
}

/// Does not follow symlinks.
pub fn delete(p: &Path) -> io::Result<()> {
    if p.symlink_metadata()?.is_dir() { fs::remove_dir_all(p) } else { fs::remove_file(p) }
}

/// Never overwrites. Symlinks are refused.
pub fn copy(from: &Path, to: &Path) -> io::Result<()> {
    if exists(to) { return Err(refuse("That name already exists")); }
    if to.starts_with(from) { return Err(refuse("Cannot copy a folder into itself")); }
    let kind = from.symlink_metadata()?.file_type();
    if kind.is_dir() {
        fs::create_dir(to)?;
        for e in fs::read_dir(from)? { let e = e?; copy(&e.path(), &to.join(e.file_name()))?; }
    } else if kind.is_file() {
        let mut src = fs::File::open(from)?;
        io::copy(&mut src, &mut fs::File::create_new(to)?)?;
    } else {
        return Err(refuse("Links and special files cannot be copied"));
    }
    Ok(())
}

pub fn preview(p: &Path) -> io::Result<String> {
    if !p.metadata()?.is_file() { return Err(refuse("Not a regular file")); }
    let mut buf = Vec::new();
    fs::File::open(p)?.take(16 * 1024).read_to_end(&mut buf)?;
    Ok(if buf.contains(&0) { "Binary file".into() } else { String::from_utf8_lossy(&buf).into_owned() })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn operations() {
        let d = std::env::temp_dir().join(format!("exampleapp-{}", std::process::id()));
        create(&d, true).unwrap();
        let a = d.join("a");
        create(&a, false).unwrap();
        assert!(create(&a, false).is_err());
        copy(&a, &d.join("b")).unwrap();
        assert!(copy(&a, &d.join("b")).is_err());
        assert!(rename(&a, &d.join("b")).is_err());
        assert!(copy(&d, &d.join("inner")).is_err());
        assert_eq!(list(&d).unwrap().len(), 2);
        delete(&d).unwrap();
        assert!(!exists(&d));
    }
}
