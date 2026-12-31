use super::*;
use crate::ui::g;
pub(crate) unsafe fn icon(dc: HDC, c: char, x: i32, y: i32, size: i32, color: u32) {
    let old = SelectObject(dc, suite::weighted_font(size, true, 400).into());
    SetBkMode(dc, TRANSPARENT);
    SetTextColor(dc, COLORREF(color));
    let mut rect = RECT { left: x - 19, right: x + 19, top: y - 19, bottom: y + 19 };
    DrawTextW(dc, &mut [c as u16], &mut rect, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    SelectObject(dc, old);
}
pub(super) unsafe fn rail(dc: HDC, hover: i32) {
    fill(dc, 0, 0, width(12), height(12), 0x181514);
    for (i, c) in [g::LOCK, g::RESTART, g::POWER].into_iter().enumerate() {
        let y = 24 + i as i32 * 40;
        let hot = hover == i as i32;
        let tint = [0xffdbac, MINT, 0x999aff][i];
        if hot {
            tile(dc, 6, y - 17, 34, 34, 17, tint);
            tile(dc, 7, y - 16, 32, 32, 16, [0x594331, 0x433c24, 0x322b54][i]);
        }
        if i < 2 {
            tile(dc, 16, y + 20, 14, 1, 0, 0x544f4b);
        }
        icon(dc, c, 23, y, if hot { 19 } else { 17 }, if hot || i == 2 { tint } else { INK });
    }
}
fn days(year: u16, month: u16) -> i32 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
pub(super) unsafe fn calendar(dc: HDC, t: SYSTEMTIME) {
    let month = ["", "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"][t.wMonth as usize];
    text(dc, 19, 12, 176, 32, month, 20, INK, true, false);
    text(dc, 193, 13, 57, 32, &t.wYear.to_string(), 14, DIM, true, true);
    for (i, s) in ["M", "T", "W", "T", "F", "S", "S"].iter().enumerate() {
        text(dc, 15 + i as i32 * 34, 52, 34, 20, s, 11, if i > 4 { MINT } else { DIM }, true, true);
    }
    let start = (t.wDayOfWeek as i32 - t.wDay as i32).rem_euclid(7);
    for day in 1..=days(t.wYear, t.wMonth) {
        let n = start + day - 1;
        let (x, y) = (15 + n % 7 * 34, 78 + n / 7 * 30);
        let today = day == t.wDay as i32;
        if today {
            tile(dc, x + 3, y, 28, 28, 14, MINT);
        }
        text(
            dc,
            x,
            y,
            34,
            28,
            &day.to_string(),
            14,
            if today {
                0x201611
            } else if n % 7 > 4 {
                DIM
            } else {
                INK
            },
            today,
            true,
        );
    }
}
#[derive(Clone, Default)]
pub(super) struct Watch {
    pub start: Option<Instant>,
    elapsed: Duration,
}
impl Watch {
    pub fn tap(&mut self, x: i32, y: i32) {
        if !(94..128).contains(&y) {
            return;
        }
        if (18..130).contains(&x) {
            if let Some(t) = self.start.take() {
                self.elapsed += t.elapsed()
            } else {
                self.start = Some(Instant::now())
            }
        } else if (138..250).contains(&x) {
            *self = Self::default();
        }
    }
    pub unsafe fn draw(&self, dc: HDC, hover: i32) {
        text(dc, 20, 12, 220, 20, "STOPWATCH", 11, DIM, true, false);
        let s = (self.elapsed + self.start.map_or(Duration::ZERO, |t| t.elapsed())).as_secs();
        text(dc, 12, 32, 244, 54, &format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60), 36, INK, true, true);
        for (x, name, color) in [
            (
                18,
                if self.start.is_some() {
                    "Pause"
                } else if self.elapsed.is_zero() {
                    "Start"
                } else {
                    "Resume"
                },
                MINT,
            ),
            (138, "Reset", DIM),
        ] {
            tile(dc, x, 94, 112, 34, 14, if hover == (x - 18) / 120 { HOVER } else { SUB });
            text(dc, x, 94, 112, 34, name, 14, color, true, true);
        }
    }
}
#[test]
fn dates() {
    assert_eq!(days(2000, 2), 29);
    assert_eq!(days(2100, 2), 28);
    assert_eq!(days(2028, 2), 29);
}
#[test]
fn watch() {
    let mut w = Watch::default();
    w.tap(30, 110);
    assert!(w.start.is_some());
    w.tap(40, 110);
    assert!(w.start.is_none());
    w.tap(180, 110);
    assert!(w.elapsed.is_zero());
}
