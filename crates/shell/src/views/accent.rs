//! An isolated draft keeps pointer drags independent of theme changes and config saves.
use crate::{state::*, ui::*};
use smooth_compose::Bitmap;
use smooth_core::{
    color::{rgb, Color},
    edit::TextBox,
    rect, Rect,
};

#[derive(Clone, Copy, Debug)]
pub struct Picker {
    h: f32,
    s: f32,
    v: f32,
    pub opacity: f32,
    pub valid: bool,
}
impl Default for Picker {
    fn default() -> Self {
        Self { h: 0., s: 1., v: 1., opacity: 1., valid: true }
    }
}
fn hsv(h: f32, s: f32, v: f32) -> Color {
    Color::BLACK.mix(Color::WHITE.mix(Color::from_hsl(h, 1., 0.5), s), v)
}
impl Picker {
    pub fn color(self) -> Color {
        hsv(self.h, self.s, self.v)
    }
    pub fn position(&mut self, x: f32, y: f32) {
        self.s = x.hypot(y).min(1.);
        if self.s > 0.0001 {
            self.h = y.atan2(x).to_degrees().rem_euclid(360.);
        }
    }
    pub fn adjust(&mut self, slide: &Slide, value: f32) {
        let v = value.clamp(0., 1.);
        match slide {
            Slide::AccentWheel => self.h = v * 360.,
            Slide::AccentSaturation => self.s = v,
            Slide::AccentBrightness => self.v = v,
            Slide::AccentOpacity => self.opacity = v,
            _ => {}
        }
    }
    fn set_rgb(&mut self, col: Color) {
        self.v = col.r.max(col.g).max(col.b);
        let low = col.r.min(col.g).min(col.b);
        if self.v > 0. {
            self.s = 1. - low / self.v;
        }
        if self.v > low {
            self.h = col.hsl().0;
        }
    }
    pub fn read_hex(&mut self, text: &str) {
        let text = text.trim();
        let hex = text.strip_prefix('#').unwrap_or(text);
        self.valid = matches!(hex.len(), 6 | 8) && hex.bytes().all(|v| v.is_ascii_hexdigit());
        if !self.valid {
            return;
        }
        if let Some(color) = Color::parse(&hex[..6]) {
            self.set_rgb(color);
            if hex.len() == 8 {
                self.opacity = u8::from_str_radix(&hex[6..], 16).unwrap() as f32 / 255.;
            }
        }
    }
}
fn current(st: &State) -> Color {
    Color::parse(&st.cfg.look.accent).unwrap_or(st.pal.accent)
}
pub fn begin(st: &mut State) {
    let color = current(st);
    st.picker = Picker { opacity: st.cfg.look.accent_opacity, ..Default::default() };
    st.picker.set_rgb(color);
    st.drafts.insert(Field::AccentHex, TextBox::new(&color.hex().to_uppercase()));
}
fn disc(ui: &Ui, r: Rect) {
    let bitmap = ui.st.accent_disc.get_or_init(|| {
        const N: u32 = 448;
        let mut data = Vec::with_capacity((N * N * 4) as usize);
        for y in 0..N {
            for x in 0..N {
                let norm = |v: u32| (v as f32 + 0.5) * 2. / N as f32 - 1.;
                let mut p = Picker::default();
                p.position(norm(x), norm(y));
                let c = p.color();
                data.extend([c.b, c.g, c.r, 1.].map(|a| (255. * a).round() as u8));
            }
        }
        Bitmap::new(N, N, data)
    });
    ui.p.image(bitmap, r, r.w / 2., 1.);
}
pub fn entry(ui: &mut Ui, r: Rect, dry: bool) {
    if dry {
        return;
    }
    let c = ui.c;
    ui.p.fill(r, 14., c.card);
    disc(ui, rect(r.x + 16., r.cy() - 17., 34., 34.));
    ui.text("Custom accent", rect(r.x + 64., r.y, r.w - 244., r.h), 14., 500, c.text);
    let col = current(ui.st);
    let details = format!("{}    ·    {:.0}%", col.hex().to_uppercase(), ui.st.cfg.look.accent_opacity * 100.);
    ui.right(&details, rect(r.right() - 206., r.y, 132., r.h), 13., 500, c.dim);
    ui.p.circle(r.right() - 54., r.cy(), 10., col);
    ui.p.icon(g::RIGHT, rect(r.right() - 34., r.y, 22., r.h), 13., c.dim);
    ui.spot(r, "Custom accent", 14., Act::Open(What::Settings(Page::Accent)));
}
fn knob(ui: &Ui, x: f32, y: f32, col: Color) {
    ui.p.circle(x, y, 8.5, Color::BLACK.alpha(0.65));
    ui.p.circle(x, y, 7.5, Color::WHITE);
    ui.p.circle(x, y, 5.5, col);
}
fn checks(ui: &Ui, r: Rect) {
    let n = (r.w / 7.).ceil() as i32;
    let m = (r.h / 7.).ceil() as i32;
    for j in 0..m {
        for i in 0..n {
            let x = r.x + i as f32 * 7.;
            let y = r.y + j as f32 * 7.;
            ui.p.fill(rect(x, y, 7f32.min(r.right() - x), 7f32.min(r.bottom() - y)), 0., rgb(if (i + j) % 2 == 0 { 0x77777d } else { 0x38383e }));
        }
    }
}
pub fn draw(ui: &mut Ui) {
    let a = ui.p.area().inset(26., 20.);
    let p = ui.st.picker;
    let c = ui.c;
    let color = p.color();
    let close = || Act::Open(What::Settings(Page::Look));
    ui.text("Custom accent", rect(a.x, a.y, a.w - 42., 34.), 21., 600, c.text);
    ui.icon_button(rect(a.right() - 32., a.y, 32., 32.), g::CLOSE, "Cancel", close());
    let size = 218f32.min(a.w * 0.44).min(a.h - 132.).max(60.);
    let wheel = rect(a.x + 3., a.y + 57., size, size);
    disc(ui, wheel);
    let radius = size / 2.;
    let (sin, cos) = p.h.to_radians().sin_cos();
    knob(ui, wheel.cx() + cos * p.s * radius, wheel.cy() + sin * p.s * radius, hsv(p.h, p.s, 1.));
    let spot = ui.spot(wheel, "Hue and saturation", radius, Act::Slide(Slide::AccentWheel));
    spot.glow = None;
    spot.role = Role::Slider;
    spot.value = p.h / 360.;
    let x = wheel.right() + 32.;
    let w = a.right() - x;
    let start = a.y + 48.;
    ui.text("Hex color", rect(x, start, w, 18.), 13., 500, c.text);
    ui.field(rect(x, start + 22., w - 54., 36.), Field::AccentHex, "#RRGGBB", None, 14.);
    let sample = rect(a.right() - 42., start + 22., 42., 36.);
    checks(ui, sample);
    ui.p.fill(sample, 0., color.alpha(p.opacity));
    if !p.valid {
        ui.text("Enter 6 or 8 hex digits", rect(x, start + 59., w, 17.), 12., 500, c.bad);
    }
    let gap = ((a.h - 157.) / 3.).min(57.);
    for (i, (name, value, slide, lo, hi)) in [
        ("Saturation", p.s, Slide::AccentSaturation, hsv(p.h, 0., p.v), hsv(p.h, 1., p.v)),
        ("Brightness", p.v, Slide::AccentBrightness, Color::BLACK, hsv(p.h, p.s, 1.)),
        ("Opacity", p.opacity, Slide::AccentOpacity, color.alpha(0.), color),
    ]
    .into_iter()
    .enumerate()
    {
        let y = start + 79. + i as f32 * gap;
        let title = rect(x, y, w, 18.);
        ui.text(name, title, 13., 500, c.text);
        ui.right(&format!("{:.0}%", value * 100.), title, 12.5, 500, c.dim);
        let track = rect(x, y + 26., w, 12.);
        if i == 2 {
            checks(ui, track);
        }
        ui.p.fill_gradient(track, if i == 2 { 0. } else { 6. }, &[(0., lo), (1., hi)], true);
        knob(ui, x + w * value, track.cy(), color);
        let spot = ui.spot(rect(x, track.cy() - 13., w, 26.), name, 6., Act::Slide(slide));
        spot.glow = None;
        spot.role = Role::Slider;
        spot.value = value;
    }
    let bottom = a.bottom() - 37.;
    ui.p.fill(rect(a.x, bottom - 15., a.w, 1.), 0., c.line);
    ui.p.circle(a.x + 12., bottom + 18., 11., current(ui.st));
    ui.p.icon(g::RIGHT, rect(a.x + 31., bottom, 18., 36.), 12., c.dim);
    ui.p.circle(a.x + 68., bottom + 18., 11., color.alpha(p.opacity));
    ui.text(&color.hex().to_uppercase(), rect(a.x + 90., bottom, 90., 36.), 13., 600, c.text);
    ui.button(rect(a.right() - 198., bottom, 92., 37.), None, "Cancel", Kind::Normal, close());
    let apply = rect(a.right() - 96., bottom, 96., 37.);
    if p.valid {
        ui.button(apply, None, "Apply", Kind::Primary, Act::ApplyAccent);
    } else {
        ui.center("Apply", apply, 13., 500, c.faint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn color_roundtrip() {
        for hex in ["#ff0000", "#ff00aa", "#4321fe", "#aaaaaa", "#070707", "#000000", "#ffffff", "#00ff00", "#11aa45"] {
            let mut p = Picker::default();
            p.read_hex(hex);
            assert_eq!(p.color().hex(), hex);
            let (y, x) = p.h.to_radians().sin_cos();
            p.position(x * p.s, y * p.s);
            assert_eq!(p.color().hex(), hex);
        }
    }
    #[test]
    fn invalid_input_and_alpha() {
        let mut p = Picker::default();
        p.read_hex(" #00ff8080 ");
        assert!((p.opacity - 128. / 255.).abs() < 0.0001);
        for bad in ["#12", "###123456", "zzzzzz", "💜1234"] {
            p.read_hex(bad);
            assert!(!p.valid);
            assert_eq!(p.color().hex(), "#00ff80");
        }
    }
    #[test]
    fn drag_at_black_and_outside_disc() {
        let mut p = Picker::default();
        p.adjust(&Slide::AccentBrightness, 0.);
        p.position(0., -2.);
        assert_eq!(p.color().hex(), "#000000");
        p.adjust(&Slide::AccentBrightness, 1.);
        assert_eq!(p.color().hex(), "#8000ff");
    }
}
