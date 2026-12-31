use super::*;
pub(super) type Points = [[i32; 2]; COUNT];
pub(super) type Sizes = [i32; COUNT];
pub(super) fn path(slot: u8) -> std::path::PathBuf {
    util::data_dir().join(["canvas.json", "canvas-work.json", "canvas-play.json"][slot.min(2) as usize])
}
pub(super) fn decode(data: &[u8]) -> (Points, Sizes) {
    let mut pts = [[-1, -1]; COUNT];
    let mut sizes = [0; COUNT];
    if let Ok(rows) = serde_json::from_slice::<Vec<Vec<i32>>>(data) {
        for (i, r) in rows.iter().take(COUNT).enumerate() {
            if let [x, y, rest @ ..] = r.as_slice() {
                pts[i] = [(*x).clamp(-1, 100000), (*y).clamp(-1, 100000)];
                sizes[i] = rest.first().copied().filter(|s| (75..=155).contains(s)).unwrap_or(0);
            }
        }
    }
    (pts, sizes)
}
pub(super) fn read(slot: u8) -> (Points, Sizes) {
    decode(&std::fs::read(path(slot)).unwrap_or_default())
}
pub(super) fn save(slot: u8, p: &Points, s: &Sizes) {
    let rows: Vec<_> = p.iter().zip(s).map(|(a, b)| [a[0], a[1], *b]).collect();
    if let Ok(bytes) = serde_json::to_vec(&rows) {
        let _ = smooth_core::store::write_atomic(&path(slot), &bytes);
    }
}
pub(super) fn scale(k: usize, s: &Sizes, base: f32) -> f32 {
    s.get(k).copied().filter(|v| *v != 0).map_or(base, |v| v.max(if k == 12 { 80 } else { 75 }) as f32 / 100.)
}
pub(super) fn resize(c: &mut Card, pt: POINT, start: POINT, initial: f32, area: RECT) -> i32 {
    let dx = (pt.x - start.x) as f32 / width(c.k) as f32;
    let dy = (pt.y - start.y) as f32 / height(c.k) as f32;
    let delta = if dx.abs() > dy.abs() { dx } else { dy };
    let pct = ((initial + delta) * 100.).round().clamp(if c.k == 12 { 80. } else { 75. }, 155.) as i32;
    let scale = pct as f32 / 100.;
    let (w, h) = ((width(c.k) as f32 * scale) as i32, (height(c.k) as f32 * scale) as i32);
    if (c.w, c.h) != (w, h) {
        c.w = w;
        c.h = h;
        c.x = c.x.min(area.right - w).max(area.left);
        c.y = c.y.min(area.bottom - h).max(area.top);
        c.dirty = true;
    }
    pct
}
pub(super) fn guides(card: &Card, cards: &[Card], area: RECT) -> u8 {
    let (x, y, r, b) = (card.x, card.y, card.x + card.w, card.y + card.h);
    let mut edges = [x == area.left, y == area.top, r == area.right, b == area.bottom];
    for p in cards.iter().filter(|p| p.k != card.k && p.k < COUNT) {
        if p.y <= b + 28 && p.y + p.h + 28 >= y {
            edges[0] |= x == p.x || x == p.x + p.w + 14;
            edges[2] |= r == p.x + p.w || r + 14 == p.x;
        }
        if p.x <= r + 28 && p.x + p.w + 28 >= x {
            edges[1] |= y == p.y || y == p.y + p.h + 14;
            edges[3] |= b == p.y + p.h || b + 14 == p.y;
        }
    }
    edges.iter().enumerate().fold(0, |bits, (n, v)| bits | ((*v as u8) << n))
}
pub(super) unsafe fn overlay(dc: HDC, k: usize, guides: u8) {
    let (w, h) = (width(k), height(k));
    let color = if k == 11 { 0xffffff } else { MINT };
    for (i, (x, y, l, t)) in [(4, 22, 2, h - 44), (18, 4, w - 36, 2), (w - 6, 22, 2, h - 44), (18, h - 6, w - 36, 2)].into_iter().enumerate() {
        if guides & (1 << i) != 0 {
            tile(dc, x, y, l, t, 1, color);
        }
    }
    for i in 0..3 {
        tile(dc, w - 19 + i * 4, h - 12 - i * 3, 3, 4 + i * 3, 1, color);
    }
    if k != 12 {
        let x = w / 2 - 46;
        tile(dc, x, 4, 92, 19, 9, if k == 11 { 0x252525 } else { SUB });
        text(dc, x, 4, 92, 19, "EDIT   ·   ESC", 10, color, true, true);
    }
}
pub(super) unsafe fn dashboard(dc: HDC) {
    let cfg = suite::snapshot();
    let t = GetLocalTime();
    let d = crate::pillar::DATA.lock().unwrap().clone();
    let [cpu, ram, down, up] = *suite::STATS.lock().unwrap();
    let accent = [MINT, 0xffce93, 0x9292ff, 0xffb3d7][cfg.designer_color.min(3) as usize];
    tile(dc, 18, 20, 6, 6, 3, accent);
    text(dc, 31, 13, 200, 20, "MY DASHBOARD", 11, DIM, true, false);
    for (i, metric) in cfg.designer.iter().enumerate() {
        let (label, value, meter) = match metric {
            0 => ("Local time", smooth_core::date::clock(t.wHour as i64 * 60 + t.wMinute as i64, d.h24), Some((t.wHour as f32 * 60. + t.wMinute as f32) / 1440.)),
            1 => ("Processor", format!("{cpu:.0}%"), Some(cpu / 100.)),
            2 => ("Memory", format!("{ram:.0}%"), Some(ram / 100.)),
            3 => ("Network", format!("↓ {}    ↑ {}", crate::views::bar::speed(down as f64), crate::views::bar::speed(up as f64)), None),
            4 => ("Now playing", d.track.as_ref().map_or_else(|| "Nothing playing".into(), |t| t.title.clone()), None),
            5 => ("Next task", d.todos.first().map_or_else(|| "All caught up".into(), |t| t.1.clone()), None),
            6 => ("Output", if d.muted { "Muted".into() } else { format!("{:.0}%", 100. * d.volume) }, Some(if d.muted { 0. } else { d.volume })),
            _ => ("Battery", d.battery.map_or_else(|| "No battery".into(), |p| format!("{p}%")), d.battery.map(|v| v as f32 / 100.)),
        };
        let y = 43 + i as i32 * 60;
        text(dc, 18, y, 232, 16, label, 12, DIM, false, false);
        text(dc, 18, y + 17, 232, 25, &value, if meter.is_some() { 20 } else { 15 }, INK, true, false);
        tile(dc, 18, y + 47, 232, 3, 1, SUB);
        if let Some(v) = meter {
            tile(dc, 18, y + 47, (232. * v.clamp(0., 1.)).round() as i32, 3, 1, accent);
        }
    }
}
#[test]
fn legacy_and_custom() {
    let (p, s) = decode(b"[[100,32],[3,8,120],[1,1,999]]");
    assert_eq!(p[0], [100, 32]);
    assert_eq!(s[0], 0);
    assert_eq!(s[1], 120);
    assert_eq!(s[2], 0);
    assert_eq!(p[15], [-1, -1]);
}
