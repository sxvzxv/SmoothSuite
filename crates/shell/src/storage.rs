use std::{
    collections::HashMap,
    fs,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        LazyLock, Mutex,
    },
};
use windows::{core::HSTRING, Win32::Storage::FileSystem::*};
pub static RUN: AtomicBool = AtomicBool::new(false);
pub static CANCEL: AtomicBool = AtomicBool::new(false);
pub static FAST: AtomicBool = AtomicBool::new(false);
#[derive(Default)]
pub struct Report {
    pub title: String,
    pub rows: Vec<(String, String, PathBuf)>,
}
pub static REPORT: LazyLock<Mutex<Report>> = LazyLock::new(Default::default);
fn size(n: u64) -> String {
    if n < 1048576 {
        format!("{} KB", n / 1024)
    } else if n < 1073741824 {
        format!("{:.1} MB", n as f64 / 1048576.)
    } else {
        format!("{:.2} GB", n as f64 / 1073741824.)
    }
}
pub fn drives() -> Vec<(String, String)> {
    let mut result = vec![];
    unsafe {
        let mask = GetLogicalDrives();
        for i in 0..26 {
            if mask & (1 << i) == 0 {
                continue;
            }
            let path = format!("{}:\\", (b'A' + i) as char);
            let root = HSTRING::from(&path);
            if GetDriveTypeW(&root) != 3 {
                continue;
            }
            let (mut free, mut total) = (0, 0);
            if GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut total), None).is_ok() {
                let pct = 100 * total.saturating_sub(free) / total.max(1);
                result.push((path, format!("{}{}  {pct}% used · {} free of {}", "━".repeat(pct as usize / 10), "─".repeat(10 - pct as usize / 10), size(free), size(total))));
            }
        }
    }
    result
}
pub fn scan(path: String, link: crate::jobs::Link) {
    if RUN.swap(true, Relaxed) {
        CANCEL.store(true, Relaxed);
        return;
    }
    CANCEL.store(false, Relaxed);
    std::thread::spawn(move || {
        let r = walk(Path::new(&path));
        *REPORT.lock().unwrap() = r;
        RUN.store(false, Relaxed);
        link.send(crate::jobs::Msg::StorageReady);
    });
}
fn hash(p: &Path) -> Option<blake3::Hash> {
    use std::io::Read;
    let mut f = fs::File::open(p).ok()?;
    let mut buf = vec![0; 262144];
    let mut h = blake3::Hasher::new();
    loop {
        if CANCEL.load(Relaxed) {
            return None;
        }
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            return Some(h.finalize());
        }
        h.update(&buf[..n]);
        if !FAST.load(Relaxed) {
            std::thread::sleep(std::time::Duration::from_millis(4))
        }
    }
}
fn walk(root: &Path) -> Report {
    let mut q = vec![root.to_owned()];
    let mut dirs = HashMap::new();
    let mut types = HashMap::new();
    let mut big = vec![];
    let mut candidates = HashMap::<u64, Vec<PathBuf>>::new();
    let (mut total, mut count, mut skipped) = (0u64, 0, 0);
    while let Some(dir) = q.pop() {
        if CANCEL.load(Relaxed) {
            break;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            skipped += 1;
            continue;
        };
        for f in entries.flatten() {
            if CANCEL.load(Relaxed) {
                break;
            }
            let Ok(m) = f.metadata() else {
                skipped += 1;
                continue;
            };
            if m.file_attributes() & (0x400 | 0x1000 | 0x40000 | 0x400000) != 0 {
                skipped += 1;
                continue;
            }
            let p = f.path();
            if m.is_dir() {
                q.push(p);
                continue;
            }
            count += 1;
            let n = m.len();
            total += n;
            if count % 128 == 0 && !FAST.load(Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(8))
            }
            let key = p.strip_prefix(root).unwrap_or(&p).components().next().unwrap().as_os_str();
            if p.parent() != Some(root) {
                *dirs.entry(root.join(key)).or_insert(0u64) += n
            }
            *types.entry(p.extension().unwrap_or_default().to_string_lossy().to_lowercase()).or_insert(0u64) += n;
            if n >= 1048576 {
                candidates.entry(n).or_default().push(p.clone())
            }
            big.push((n, p));
            if big.len() > 100 {
                big.sort_unstable_by(|a, b| b.cmp(a));
                big.truncate(12)
            }
        }
    }
    let mut rows = vec![];
    let mut d: Vec<_> = dirs.into_iter().collect();
    d.sort_unstable_by_key(|a| std::cmp::Reverse(a.1));
    for (p, n) in d.into_iter().take(10) {
        rows.push((format!("Folder · {} · {}%", size(n), 100 * n / total.max(1)), p.display().to_string(), p))
    }
    let mut t: Vec<_> = types.into_iter().collect();
    t.sort_unstable_by_key(|a| std::cmp::Reverse(a.1));
    for (ext, n) in t.into_iter().take(8) {
        rows.push((format!("{} · {}", if ext.is_empty() { "No extension" } else { &ext }, size(n)), format!("{}% of scanned data", 100 * n / total.max(1)), root.to_owned()))
    }
    big.sort_unstable_by(|a, b| b.cmp(a));
    for (n, p) in big.into_iter().take(12) {
        rows.push((format!("File · {}", size(n)), p.display().to_string(), p.parent().unwrap().to_owned()))
    }
    let mut duplicates = 0;
    let mut groups: Vec<_> = candidates.into_iter().filter(|(_, v)| v.len() > 1).collect();
    groups.sort_unstable_by_key(|a| std::cmp::Reverse(a.0));
    for (n, paths) in groups {
        let mut seen = HashMap::new();
        for p in paths {
            if CANCEL.load(Relaxed) || duplicates >= 10 {
                break;
            }
            let Some(key) = hash(&p) else {
                skipped += 1;
                continue;
            };
            if let Some(other) = seen.insert(key, p.clone()) {
                duplicates += 1;
                for path in [other, p] {
                    rows.push((format!("Match #{duplicates} · {}", size(n)), path.display().to_string(), path.parent().unwrap().to_owned()))
                }
            }
        }
    }
    let status = if CANCEL.load(Relaxed) { "Stopped" } else { "Scanned" };
    Report { title: format!("{status} {} · {count} files · {} · {skipped} skipped", root.display(), size(total)), rows }
}
#[cfg(test)]
mod tests {
    #[test]
    fn duplicates() {
        let d = std::env::temp_dir().join(format!("smooth-scan-{}", std::process::id()));
        std::fs::create_dir(&d).unwrap();
        for (name, b) in [("one", 1), ("two", 1), ("three", 2)] {
            std::fs::write(d.join(name), vec![b; 1048576]).unwrap()
        }
        let r = super::walk(&d);
        for name in ["one", "two", "three"] {
            std::fs::remove_file(d.join(name)).unwrap()
        }
        std::fs::remove_dir(d).unwrap();
        assert_eq!(r.rows.iter().filter(|a| a.0.starts_with("Match")).count(), 2);
    }
}
