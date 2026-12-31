use super::*;
#[derive(Clone)]
pub(super) struct Board {
    cells: [u8; 42],
    moves: u32,
    start: Option<Instant>,
    finish: Option<Duration>,
    result: u8,
}
const ORDER: [u8; 9] = [1, 2, 3, 4, 5, 6, 7, 8, 0];
fn grid(k: usize) -> (i32, i32, i32, i32) {
    match k {
        6 => (3, 3, 66, 66),
        7 => (7, 6, 33, 33),
        _ => (4, 4, 56, 50),
    }
}
pub(super) fn hit(k: usize, x: i32, y: i32) -> i32 {
    let (cols, rows, w, h) = grid(k);
    let x = x - (W - cols * w) / 2;
    let y = y - 44;
    if !(0..cols * w).contains(&x) || !(0..rows * h).contains(&y) {
        return -1;
    }
    if k == 7 {
        return x / w;
    }
    if x % w >= 3 && x % w < w - 3 && y % h >= 3 && y % h < h - 3 {
        y / h * cols + x / w
    } else {
        -1
    }
}
fn adjacent(a: usize, b: usize) -> bool {
    (a / 3).abs_diff(b / 3) + (a % 3).abs_diff(b % 3) == 1
}
impl Board {
    pub(super) fn new(k: usize) -> Self {
        let mut b = Self { cells: [0; 42], moves: 0, start: None, finish: None, result: 0 };
        if k == 6 || k == 8 {
            let mut seed = [0; 96];
            let _ = getrandom::fill(&mut seed);
            if k == 6 {
                b.cells[..9].copy_from_slice(&ORDER);
                let (mut blank, mut last) = (8, 9);
                for s in seed {
                    let options = || (0..9).filter(|&i| i != last && adjacent(i, blank));
                    let i = options().nth(s as usize % options().count()).unwrap();
                    b.cells.swap(blank, i);
                    last = blank;
                    blank = i;
                }
                if b.cells[..9] == ORDER {
                    b.cells.swap(7, 8);
                }
            } else {
                for i in 0..16 {
                    b.cells[i] = i as u8 + 1;
                    b.cells.swap(i, seed[i] as usize % (i + 1));
                }
            }
        }
        b
    }
    pub(super) fn running(&self) -> bool {
        self.start.is_some() && self.finish.is_none()
    }
    fn landing(&self, col: usize) -> Option<usize> {
        (0..6).rev().map(|r| r * 7 + col).find(|&i| self.cells[i] == 0)
    }
    fn wins(&self, i: usize, p: u8) -> bool {
        [(1, 0), (0, 1), (1, 1), (1, -1)].into_iter().any(|(dx, dy)| {
            [-1, 1]
                .into_iter()
                .map(|sign| {
                    (1..4)
                        .take_while(|&n| {
                            let x = (i % 7) as i32 + dx * n * sign;
                            let y = (i / 7) as i32 + dy * n * sign;
                            (0..7).contains(&x) && (0..6).contains(&y) && self.cells[(y * 7 + x) as usize] == p
                        })
                        .count()
                })
                .sum::<usize>()
                >= 3
        })
    }
    fn drop_piece(&mut self, i: usize, p: u8) {
        self.cells[i] = p;
        if self.wins(i, p) {
            self.result = p
        } else if !self.cells.contains(&0) {
            self.result = 3
        }
    }
    fn play(&mut self, k: usize, i: usize) {
        if self.result != 0 {
            return;
        }
        match k {
            6 => {
                let blank = self.cells[..9].iter().position(|&v| v == 0).unwrap();
                if adjacent(i, blank) {
                    self.cells.swap(i, blank);
                    self.moves += 1;
                    if self.cells[..9] == ORDER {
                        self.result = 1
                    }
                }
            }
            7 => {
                if let Some(slot) = self.landing(i % 7) {
                    self.drop_piece(slot, 1);
                    if self.result == 0 {
                        let reply = (0..7).filter_map(|c| self.landing(c)).max_by_key(|&j| (self.wins(j, 2), self.wins(j, 1), 3 - (j % 7).abs_diff(3)));
                        if let Some(j) = reply {
                            self.drop_piece(j, 2)
                        }
                    }
                }
            }
            _ => {
                if self.cells[i] as u32 == self.moves + 1 {
                    let start = self.start.get_or_insert_with(Instant::now);
                    self.moves += 1;
                    if self.moves == 16 {
                        self.finish = Some(start.elapsed());
                        self.result = 1
                    }
                }
            }
        }
    }
    pub(super) fn tap(&mut self, k: usize, x: i32, y: i32) {
        let i = hit(k, x, y);
        if i >= 0 {
            self.play(k, i as usize);
        }
    }
    pub(super) unsafe fn draw(&self, dc: HDC, k: usize, hover: i32) {
        let (cols, rows, w, h) = grid(k);
        for i in 0..cols * rows {
            let v = self.cells[i as usize];
            let (x, y) = ((W - cols * w) / 2 + i % cols * w + 3, 47 + i / cols * h);
            if k == 7 {
                tile(
                    dc,
                    x,
                    y,
                    27,
                    27,
                    14,
                    match v {
                        1 => MINT,
                        2 => 0x8892ff,
                        _ if hover == i % cols => HOVER,
                        _ => SUB,
                    },
                );
            } else if v != 0 {
                let lit = if k == 6 { v as i32 == i + 1 } else { v as u32 <= self.moves };
                tile(
                    dc,
                    x,
                    y,
                    w - 6,
                    h - 6,
                    10,
                    if hover == i {
                        HOVER
                    } else if lit {
                        0x41392a
                    } else {
                        SUB
                    },
                );
                text(dc, x, y, w - 6, h - 6, &v.to_string(), if k == 6 { 24 } else { 19 }, if lit { MINT } else { INK }, true, true);
            }
        }
        let label = match (k, self.result) {
            (6, 0) => format!("Order 1–8    ·    {} moves", self.moves),
            (6, _) => format!("Solved in {} moves", self.moves),
            (7, 0) => "You're mint    ·    Pick a column".into(),
            (7, 1) => "Four in a row! You win".into(),
            (7, 2) => "Coral wins".into(),
            (7, _) => "Draw".into(),
            (_, 1) => format!("Finished in {:.2} s", self.finish.unwrap().as_secs_f32()),
            _ => self.start.map_or_else(|| "Tap 1 to start    ·    Race to 16".into(), |t| format!("Next   {}     ·     {} s", self.moves + 1, t.elapsed().as_secs())),
        };
        text(dc, 10, 250, W - 20, 28, &label, 14, if self.result == 0 { DIM } else { INK }, true, true);
    }
}
#[test]
fn arcade_rounds() {
    let mut b = Board::new(6);
    b.cells[..9].copy_from_slice(&ORDER);
    b.cells.swap(7, 8);
    b.play(6, 8);
    assert_eq!(b.result, 1);
    let mut b = Board::new(7);
    b.cells[35..38].fill(1);
    b.play(7, 6);
    assert_eq!(b.cells[38], 2);
    let mut b = Board::new(8);
    for n in 1..=16 {
        let i = b.cells.iter().position(|&v| v == n).unwrap();
        b.play(8, i);
    }
    assert!(b.finish.is_some() && !b.running());
}
