//! Display capitals in a 48-unit em. Scan-convert vector outlines at the
//! final window size so scaling a card never stretches a bitmap.
type Pt = (f32, f32);
const DAYS: [&str; 7] = ["SUNDAY", "MONDAY", "TUESDAY", "WEDNESDAY", "THURSDAY", "FRIDAY", "SATURDAY"];
const ROWS: usize = 16;
#[derive(Default)]
struct Shape {
    edges: Vec<(Pt, Pt)>,
    last: Pt,
}
impl Shape {
    fn start(&mut self, x: f32, y: f32) {
        self.last = (x, y)
    }
    fn to(&mut self, x: f32, y: f32) {
        let p = (x, y);
        if y != self.last.1 {
            self.edges.push((self.last, p));
        }
        self.last = p;
    }
    fn bez(&mut self, a: Pt, b: Pt, c: Pt) {
        let p = self.last;
        for i in 1..=24 {
            let t = i as f32 / 24.;
            let s = 1. - t;
            let eval = |p: f32, a: f32, b: f32, c: f32| s * s * s * p + 3. * s * t * (s * a + t * b) + t * t * t * c;
            self.to(eval(p.0, a.0, b.0, c.0), eval(p.1, a.1, b.1, c.1))
        }
    }
    fn poly(&mut self, points: &[(i32, i32)]) {
        let (x, y) = points[0];
        self.start(x as f32, y as f32);
        for &(x, y) in &points[1..] {
            self.to(x as f32, y as f32);
        }
        self.to(x as f32, y as f32);
    }
    fn rect(&mut self, x: i32, y: i32, r: i32, b: i32) {
        self.poly(&[(x, y), (r, y), (r, b), (x, b)])
    }
    fn oval(&mut self, cx: f32, cy: f32, r: f32) {
        let k = r * 0.5522848;
        self.start(cx, cy - r);
        for (a, b, c) in [((k, -r), (r, -k), (r, 0.)), ((r, k), (k, r), (0., r)), ((-k, r), (-r, k), (-r, 0.)), ((-r, -k), (-k, -r), (0., -r))] {
            self.bez((cx + a.0, cy + a.1), (cx + b.0, cy + b.1), (cx + c.0, cy + c.1));
        }
    }
}
fn glyph(ch: u8, cut: bool) -> (Shape, i32) {
    let mut s = Shape::default();
    let width = match ch {
        b'A' => {
            if cut {
                s.poly(&[(0, 48), (22, 0), (26, 0), (48, 48), (42, 48), (24, 8), (6, 48)]);
            } else {
                s.poly(&[(0, 48), (22, 0), (26, 0), (48, 48), (42, 48), (36, 35), (12, 35), (6, 48)]);
                s.poly(&[(14, 30), (34, 30), (24, 8)]);
            }
            48
        }
        b'D' => {
            s.start(0., 0.);
            s.to(18., 0.);
            s.bez((53., 0.), (53., 48.), (18., 48.));
            s.to(0., 48.);
            s.to(0., 43.);
            s.to(18., 43.);
            s.bez((45.5, 43.), (45.5, 5.), (18., 5.));
            s.to(0., 5.);
            s.to(0., 0.);
            s.rect(0, if cut { 12 } else { 5 }, 5, if cut { 36 } else { 43 });
            44
        }
        b'E' | b'F' => {
            s.rect(0, 0, 35, 5);
            s.rect(if cut { 0 } else { 5 }, 21, 30, 26);
            if ch == b'E' {
                s.rect(0, 43, 35, 48);
            }
            if !cut {
                s.rect(0, 5, 5, if ch == b'E' { 43 } else { 48 });
            } else if ch == b'F' {
                s.rect(0, 26, 5, 48);
            }
            35
        }
        b'H' => {
            s.rect(0, 0, 5, 48);
            s.rect(35, 0, 40, 48);
            s.rect(if cut { 12 } else { 5 }, 21, 35, 26);
            40
        }
        b'I' => {
            s.rect(0, 0, 5, 48);
            5
        }
        b'M' => {
            s.poly(&[(0, 48), (0, 0), (5, 0), (24, 28), (43, 0), (48, 0), (48, 48), (43, 48), (43, 10), (24, 37), (5, 10), (5, 48)]);
            48
        }
        b'N' => {
            s.poly(&[(0, 48), (0, 0), (5, 0), (36, 39), (36, 0), (41, 0), (41, 48), (36, 48), (5, 9), (5, 48)]);
            41
        }
        b'O' => {
            s.oval(24., 24., 24.5);
            s.oval(24., 24., 19.25);
            48
        }
        b'R' => {
            s.start(0., 0.);
            s.to(21., 0.);
            s.bez((43., 0.), (45., 26.), (26., 29.));
            s.to(41., 48.);
            s.to(34., 48.);
            s.to(20., 30.);
            s.to(if cut { 11. } else { 5. }, 30.);
            s.to(if cut { 11. } else { 5. }, 25.);
            s.to(21., 25.);
            s.bez((37., 25.), (37., 5.), (21., 5.));
            s.to(0., 5.);
            s.to(0., 0.);
            s.rect(0, if cut { 12 } else { 5 }, 5, 48);
            41
        }
        b'S' => {
            s.start(36., 6.);
            s.bez((24., -5.), (1., -2.), (1., 13.));
            s.bez((1., 30.), (32., 23.), (32., 35.));
            s.bez((32., 45.), (14., 47.), (3., 36.));
            s.to(0., 40.);
            s.bez((13., 54.), (37.5, 51.), (37.5, 35.));
            s.bez((37.5, 17.), (6.5, 24.), (6.5, 13.));
            s.bez((6.5, 3.), (23., 2.), (33., 10.));
            s.to(36., 6.);
            38
        }
        b'T' => {
            s.rect(0, 0, 39, 5);
            s.rect(17, if cut { 11 } else { 5 }, 22, 48);
            39
        }
        b'U' => {
            s.start(0., 0.);
            s.to(0., 28.);
            s.bez((0., 56.), (41., 56.), (41., 28.));
            s.to(41., 0.);
            s.to(36., 0.);
            s.to(36., 28.);
            s.bez((36., 49.), (5., 49.), (5., 28.));
            s.to(5., 0.);
            s.to(0., 0.);
            41
        }
        b'W' => {
            s.poly(&[(0, 0), (6, 0), (18, 39), (30, 0), (34, 0), (46, 39), (58, 0), (64, 0), (49, 48), (44, 48), (32, 11), (20, 48), (15, 48)]);
            64
        }
        b'Y' => {
            s.poly(&[(0, 0), (6, 0), (22, 24), (38, 0), (44, 0), (25, 29), (25, 48), (19, 48), (19, 29)]);
            44
        }
        _ => unreachable!(),
    };
    (s, width)
}
fn kern(a: u8, b: u8) -> i32 {
    match (a, b) {
        (b'A', b'Y') => -9,
        (b'A', b'T') => -7,
        (b'D', b'A') | (b'S', b'A') => -4,
        (b'I', _) | (_, b'I') => 2,
        _ => 0,
    }
}
// Integrate exact horizontal coverage on each subscanline. Even/odd
// crossings preserve counters and let an outline contain multiple strokes.
fn raster(shape: &Shape, origin: Pt, scale: f32, mask: &mut [f32], w: usize, h: usize) {
    let mut xs = Vec::with_capacity(12);
    let top = (origin.1 - 2. * scale).max(0.) as usize;
    let bottom = ((origin.1 + 51. * scale).ceil() as usize).min(h);
    for y in top..bottom {
        for sample in 0..ROWS {
            let v = (y as f32 + (sample as f32 + 0.5) / ROWS as f32 - origin.1) / scale;
            xs.clear();
            for &((ax, ay), (bx, by)) in &shape.edges {
                if (ay > v) != (by > v) {
                    xs.push(origin.0 + scale * (ax + (v - ay) * (bx - ax) / (by - ay)));
                }
            }
            xs.sort_unstable_by(f32::total_cmp);
            for pair in xs.chunks_exact(2) {
                let l = pair[0].max(0.);
                let r = pair[1].min(w as f32);
                for x in l as usize..r.ceil() as usize {
                    mask[y * w + x] += (r.min(x as f32 + 1.) - l.max(x as f32)) / ROWS as f32;
                }
            }
        }
    }
}
pub(super) fn render(data: &mut [[u8; 4]], stride: usize, w: usize, h: usize, day: usize, style: u8, tracking: u8, glass: Option<(u8, u8)>) {
    let name = DAYS[day % 7];
    let gap = [13, 19, 26][tracking.min(2) as usize];
    let mut total = 0;
    let mut prev = 0;
    let mut paths = Vec::with_capacity(name.len());
    for ch in name.bytes() {
        if prev != 0 {
            total += gap + kern(prev, ch);
        }
        let (s, advance) = glyph(ch, style == 0);
        paths.push((total, s));
        total += advance;
        prev = ch;
    }
    let scale = (h as f32 / 100.).min(w as f32 * 0.932 / total as f32);
    let left = (w as f32 - total as f32 * scale) * 0.5;
    let top = (h as f32 - 48. * scale) * 0.5;
    let mut ink = vec![0.; w * h];
    for (start, s) in paths {
        raster(&s, (left + start as f32 * scale, top), scale, &mut ink, w, h);
    }
    let (finish, opacity) = glass.unwrap_or((0, 100));
    let tint = match finish {
        1 => [0., 11., 25.],
        2 => [0., 32., 12.],
        _ => [0., 0., 0.],
    };
    for (y, row) in data.chunks_exact_mut(stride).take(h).enumerate() {
        let fade = ((y as f32 - top) / (48. * scale)).clamp(0., 1.);
        let alpha = 255. - fade * 0.45 * (100 - opacity.min(100)) as f32;
        for (x, p) in row[..w].iter_mut().enumerate() {
            let coverage = ink[y * w + x].clamp(0., 1.);
            let a = coverage * alpha;
            let overlay = p[1];
            for channel in 0..3 {
                p[channel] = overlay.max((a * (1. - fade * tint[channel] / 255.)).round() as u8);
            }
            p[3] = overlay.max(a.round() as u8);
        }
    }
}
#[test]
fn crossbar_and_curves_have_no_seams() {
    let mut mask = vec![0.; 64 * 64];
    let (a, _) = glyph(b'A', false);
    raster(&a, (8., 8.), 1., &mut mask, 64, 64);
    for x in 18..46 {
        assert!(mask[40 * 64 + x] > 0.99);
    }
    let (s, _) = glyph(b'S', true);
    mask.fill(0.);
    raster(&s, (8., 8.), 1., &mut mask, 64, 64);
    for y in 9..55 {
        assert!(mask[y * 64..(y + 1) * 64].iter().sum::<f32>() > 3.);
    }
    assert!(mask.iter().all(|v| *v >= 0. && *v <= 1.001));
}
#[test]
fn seven_days() {
    use windows::Win32::System::Com::*;
    let init = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    for (w, h, style, tracking) in [(450, 72, 0, 0), (600, 96, 0, 1), (708, 113, 1, 2), (930, 149, 0, 2)] {
        let mut atlas = vec![];
        for day in 0..7 {
            let mut buf = vec![[0; 4]; w * h];
            render(&mut buf, w, w, h, day, style, tracking, None);
            let mut left = w;
            let mut right = 0;
            for (i, p) in buf.iter().enumerate() {
                if p[3] > 0 {
                    left = left.min(i % w);
                    right = right.max(i % w);
                }
                assert!(p[..3].iter().all(|v| *v <= p[3]));
            }
            assert!(left > 8 && w - right > 8 && left.abs_diff(w - right - 1) < 5, "{} {} {}", DAYS[day], left, right);
            assert!(buf.iter().any(|p| p[3] > 10 && p[3] < 240));
            atlas.extend(buf.into_iter().flatten());
        }
        if let Some(dir) = std::env::var_os("SMOOTH_TEST_IMAGES") {
            let pic = smooth_platform::image::Pixels { w: w as _, h: (7 * h) as _, bgra: atlas };
            smooth_platform::image::save_png(&std::path::PathBuf::from(dir).join(format!("days-{w}.png")), &pic).unwrap();
        }
    }
    if init.is_ok() {
        unsafe {
            CoUninitialize();
        }
    }
}
