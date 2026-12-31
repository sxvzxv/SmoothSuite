use super::*;
const PEACH: u32 = 0x8496ff;
const GOLD: u32 = 0x70d4ff;
#[derive(Clone)]
pub(super) struct Round {
    body: Vec<(i32, i32)>,
    dir: (i32, i32),
    turn: (i32, i32),
    food: (i32, i32),
    drops: Vec<(i32, i32, bool)>,
    paddle: i32,
    lives: u8,
    score: u32,
    best: u32,
    active: bool,
    ended: bool,
    next: Instant,
    ticks: u32,
}
impl Round {
    pub(super) fn new() -> Self {
        Self {
            body: vec![(6, 6), (5, 6), (4, 6), (3, 6)],
            dir: (1, 0),
            turn: (1, 0),
            food: (10, 6),
            drops: vec![(36, 20, false), (150, 48, true), (91, 86, false)],
            paddle: 116,
            lives: 3,
            score: 0,
            best: 0,
            active: false,
            ended: false,
            next: Instant::now(),
            ticks: 0,
        }
    }
    pub(super) fn pause(&mut self) {
        self.active = false
    }
    pub(super) fn running(&self) -> bool {
        self.active
    }
    pub(super) fn reset(&mut self) {
        let best = self.best;
        *self = Self::new();
        self.best = best;
    }
    pub(super) fn click(&mut self, k: usize, x: i32, y: i32) {
        if !(16..252).contains(&x) || !(42..288).contains(&y) {
            return;
        }
        if self.ended {
            self.reset();
        }
        if !self.active {
            self.active = true;
            self.next = Instant::now() + Duration::from_millis(220);
            return;
        }
        if y >= 238 || k == 10 {
            self.pause();
            return;
        }
        let (hx, hy) = self.body[0];
        let (dx, dy) = (x - 29 - hx * 15, y - 50 - hy * 15);
        let d = if dx.abs() > dy.abs() { (dx.signum(), 0) } else { (0, dy.signum()) };
        if d != (0, 0) && d != (-self.dir.0, -self.dir.1) {
            self.turn = d;
        }
    }
    fn award(&mut self) {
        self.score += 1;
        self.best = self.best.max(self.score);
    }
    fn advance(&mut self) {
        self.dir = self.turn;
        let (x, y) = self.body[0];
        let head = (x + self.dir.0, y + self.dir.1);
        let eat = head == self.food;
        if !(0..15).contains(&head.0) || !(0..13).contains(&head.1) || self.body[..self.body.len() - usize::from(!eat)].contains(&head) {
            self.ended = true;
            self.pause();
            return;
        }
        if !eat {
            self.body.pop();
        }
        self.body.insert(0, head);
        if eat {
            self.award();
            let free = 195 - self.body.len();
            if free == 0 {
                self.ended = true;
                self.pause();
                return;
            }
            let n = getrandom::u32().unwrap_or(0) as usize % free;
            self.food = (0..195).map(|i| (i % 15, i / 15)).filter(|p| !self.body.contains(p)).nth(n).unwrap();
        }
    }
    fn fall(&mut self) {
        if self.ticks % 22 == 0 {
            let r = getrandom::u32().unwrap_or(self.ticks);
            self.drops.push((9 + (r % 215) as i32, 0, r % 4 == 0));
        }
        let mut caught = 0;
        for (x, y, bad) in &mut self.drops {
            *y += 3 + (self.score / 9).min(4) as i32;
            if *y >= 166 {
                let hit = (*x - self.paddle).abs() <= 29;
                if hit && !*bad {
                    caught += 1;
                } else if hit == *bad {
                    self.lives = self.lives.saturating_sub(1);
                }
            }
        }
        self.drops.retain(|d| d.1 < 166);
        for _ in 0..caught {
            self.award();
        }
        if self.lives == 0 {
            self.ended = true;
            self.pause();
        }
    }
    pub(super) fn tick(&mut self, k: usize, now: Instant, x: i32, y: i32) -> bool {
        if !self.active {
            return false;
        }
        if k == 10 {
            if !(0..W).contains(&x) || !(0..294).contains(&y) {
                self.pause();
                return true;
            }
            self.paddle = (x - 18).clamp(24, 208);
        }
        if now < self.next {
            return false;
        }
        self.ticks += 1;
        let ms = if k == 9 {
            self.advance();
            220 - (self.score as u64 * 6).min(120)
        } else {
            self.fall();
            32
        };
        self.next = now + Duration::from_millis(ms);
        true
    }
    pub(super) unsafe fn draw(&self, dc: HDC, k: usize) {
        text(dc, 108, 11, 84, 24, &format!("Best  {}", self.best), 12, DIM, true, true);
        tile(dc, 16, 40, 236, 199, 14, 0x211d1b);
        if k == 9 {
            for y in 0..13 {
                for x in 0..15 {
                    tile(dc, 28 + x * 15, 49 + y * 15, 2, 2, 1, 0x443b37)
                }
            }
            for (i, &(x, y)) in self.body.iter().enumerate() {
                tile(dc, 22 + x * 15, 43 + y * 15, 14, 14, 5, if i == 0 { INK } else { MINT });
                if i == 0 {
                    for s in [-3, 3] {
                        tile(dc, 28 + x * 15 + self.dir.0 * 3 + self.dir.1 * s, 49 + y * 15 + self.dir.1 * 3 + self.dir.0 * s, 3, 3, 1, SUB);
                    }
                }
            }
            tile(dc, 23 + self.food.0 * 15, 44 + self.food.1 * 15, 12, 12, 6, PEACH);
        } else {
            for &(x, y, bad) in &self.drops {
                if bad {
                    tile(dc, 11 + x, 44 + y, 14, 14, 4, PEACH);
                    text(dc, 11 + x, 43 + y, 14, 15, "×", 13, SUB, true, true);
                } else {
                    tile(dc, 11 + x, 44 + y, 14, 14, 7, GOLD);
                    tile(dc, 14 + x, 47 + y, 4, 4, 2, INK);
                }
            }
            tile(dc, 18 + self.paddle - 24, 221, 48, 7, 4, MINT);
        }
        let hint = if self.ended {
            if self.body.len() == 195 {
                "Perfect! Click to replay"
            } else {
                "Game over · Click to retry"
            }
        } else if !self.active {
            if self.ticks > 0 {
                "Paused · Click to resume"
            } else if k == 9 {
                "Click to start · Click to steer"
            } else {
                "Click to start · Catch gold"
            }
        } else if k == 9 {
            "Click here to pause"
        } else {
            "Avoid red · Click to pause"
        };
        text(dc, 14, 242, 240, 23, hint, 14, INK, true, true);
        let stat = if k == 9 { format!("Score  {}", self.score) } else { format!("Score  {}     ·     Lives  {}", self.score, self.lives) };
        text(dc, 12, 264, 244, 20, &stat, 12, MINT, true, true);
    }
}
#[test]
fn snake_rules() {
    let mut r = Round::new();
    r.click(9, 100, 100);
    r.click(9, 20, 140);
    r.advance();
    assert_eq!(r.body[0], (7, 6));
    for _ in 0..3 {
        r.advance();
    }
    assert_eq!((r.score, r.body.len()), (1, 5));
    assert!(!r.body.contains(&r.food));
    for _ in 0..5 {
        r.advance()
    }
    assert!(r.ended && !r.active);
    r.reset();
    assert_eq!(r.best, 1);
}
#[test]
fn catch_rules() {
    let mut r = Round::new();
    r.drops = vec![(116, 165, false), (116, 165, true), (5, 165, true), (5, 165, false)];
    r.fall();
    assert_eq!((r.score, r.lives), (1, 1));
    r.active = true;
    r.tick(10, Instant::now(), -1, 100);
    assert!(!r.active);
}
