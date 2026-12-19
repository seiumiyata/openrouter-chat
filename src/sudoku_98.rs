//! SUDOKU-98 — Classic 9x9 Sudoku puzzle for the PC-98 80x25 terminal UI.
//! Features randomized solvable puzzle generation, 3 difficulties, conflict detection,
//! matching-number highlights, pencil-memo mode, hints, and solved count persistence.

use crate::rogue_classic::Rng;
use crate::screen::{Color, TextBuffer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Difficulty {
    Easy,
    Normal,
    Hard,
}

impl Difficulty {
    pub fn label(self) -> &'static str {
        match self {
            Difficulty::Easy => "EASY (初級)",
            Difficulty::Normal => "NORMAL (中級)",
            Difficulty::Hard => "HARD (上級)",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Difficulty::Easy => Difficulty::Normal,
            Difficulty::Normal => Difficulty::Hard,
            Difficulty::Hard => Difficulty::Easy,
        }
    }

    /// Number of clues to leave on the 9x9 grid.
    fn clues(self) -> usize {
        match self {
            Difficulty::Easy => 42,
            Difficulty::Normal => 34,
            Difficulty::Hard => 27,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Sudoku98 {
    pub rng: Rng,
    pub difficulty: Difficulty,
    /// Fixed starting clues (0 = empty).
    pub givens: [u8; 81],
    /// Current player grid (0 = empty, 1..=9 = digit).
    pub board: [u8; 81],
    /// Full valid solution for hints & win check.
    pub solution: [u8; 81],
    /// Bitmask of pencil marks (bits 1..=9) per cell.
    pub notes: [u16; 81],
    pub cur_r: usize,
    pub cur_c: usize,
    pub memo_mode: bool,
    pub hints_used: u32,
    pub solved_count: u32,
    pub cleared: bool,
    pub status_msg: String,
}

impl Sudoku98 {
    pub fn new(seed: u32, solved_count: u32) -> Self {
        let mut s = Self {
            rng: Rng::new(seed),
            difficulty: Difficulty::Easy,
            givens: [0; 81],
            board: [0; 81],
            solution: [0; 81],
            notes: [0; 81],
            cur_r: 4,
            cur_c: 4,
            memo_mode: false,
            hints_used: 0,
            solved_count,
            cleared: false,
            status_msg: "新しいパズルを生成しました。数字 1-9 で入力、M でメモモード".to_string(),
        };
        s.generate();
        s
    }

    #[inline]
    fn idx(r: usize, c: usize) -> usize {
        r * 9 + c
    }

    pub fn is_safe(grid: &[u8; 81], r: usize, c: usize, num: u8) -> bool {
        for i in 0..9 {
            if grid[Self::idx(r, i)] == num || grid[Self::idx(i, c)] == num {
                return false;
            }
        }
        let br = (r / 3) * 3;
        let bc = (c / 3) * 3;
        for dr in 0..3 {
            for dc in 0..3 {
                if grid[Self::idx(br + dr, bc + dc)] == num {
                    return false;
                }
            }
        }
        true
    }

    fn fill_grid(grid: &mut [u8; 81], rng: &mut Rng) -> bool {
        let mut empty = None;
        for i in 0..81 {
            if grid[i] == 0 {
                empty = Some((i / 9, i % 9));
                break;
            }
        }
        let Some((r, c)) = empty else {
            return true;
        };
        let mut nums = [1u8, 2, 3, 4, 5, 6, 7, 8, 9];
        // Fisher-Yates shuffle
        for i in (1..9).rev() {
            let j = rng.range(0, i + 1);
            nums.swap(i, j);
        }
        for num in nums {
            if Self::is_safe(grid, r, c, num) {
                grid[Self::idx(r, c)] = num;
                if Self::fill_grid(grid, rng) {
                    return true;
                }
                grid[Self::idx(r, c)] = 0;
            }
        }
        false
    }

    /// Generates a fresh solvable Sudoku puzzle at the current difficulty.
    pub fn generate(&mut self) {
        let mut sol = [0u8; 81];
        Self::fill_grid(&mut sol, &mut self.rng);
        self.solution = sol;

        let mut puzzle = sol;
        let mut positions: Vec<usize> = (0..81).collect();
        for i in (1..81).rev() {
            let j = self.rng.range(0, i + 1);
            positions.swap(i, j);
        }
        let target_holes = 81 - self.difficulty.clues();
        for &pos in positions.iter().take(target_holes) {
            puzzle[pos] = 0;
        }

        self.givens = puzzle;
        self.board = puzzle;
        self.notes = [0; 81];
        self.hints_used = 0;
        self.cleared = false;
        self.status_msg = format!("{} で開始しました！", self.difficulty.label());
    }

    pub fn cycle_difficulty(&mut self) {
        self.difficulty = self.difficulty.next();
        self.generate();
    }

    pub fn move_cursor(&mut self, dr: i32, dc: i32) {
        self.cur_r = (self.cur_r as i32 + dr).rem_euclid(9) as usize;
        self.cur_c = (self.cur_c as i32 + dc).rem_euclid(9) as usize;
    }

    pub fn toggle_memo(&mut self) {
        self.memo_mode = !self.memo_mode;
        self.status_msg = if self.memo_mode {
            "メモモード: ON (数字キーで候補を切替)".to_string()
        } else {
            "メモモード: OFF (数字キーで確定入力)".to_string()
        };
    }

    pub fn input_digit(&mut self, num: u8) -> bool {
        if self.cleared || !(1..=9).contains(&num) {
            return false;
        }
        let i = Self::idx(self.cur_r, self.cur_c);
        if self.givens[i] != 0 {
            self.status_msg = "初期配置の数字は変更できません。".to_string();
            return false;
        }
        if self.memo_mode {
            let bit = 1u16 << num;
            self.notes[i] ^= bit;
            self.status_msg = format!("メモを切替: {num}");
            return false;
        }
        self.board[i] = num;
        self.notes[i] = 0;
        self.check_win()
    }

    pub fn clear_cell(&mut self) {
        if self.cleared {
            return;
        }
        let i = Self::idx(self.cur_r, self.cur_c);
        if self.givens[i] != 0 {
            return;
        }
        self.board[i] = 0;
        self.notes[i] = 0;
        self.status_msg = "マスを消去しました。".to_string();
    }

    pub fn use_hint(&mut self) -> bool {
        if self.cleared {
            return false;
        }
        // Prefer currently selected empty/wrong cell, otherwise first empty/wrong cell
        let cur = Self::idx(self.cur_r, self.cur_c);
        let target = if self.board[cur] != self.solution[cur] {
            Some(cur)
        } else {
            (0..81).find(|&i| self.board[i] != self.solution[i])
        };
        let Some(i) = target else {
            return self.check_win();
        };
        self.board[i] = self.solution[i];
        self.notes[i] = 0;
        self.cur_r = i / 9;
        self.cur_c = i % 9;
        self.hints_used += 1;
        self.status_msg = format!(
            "ヒント: ({}, {}) に {} を入れました。",
            self.cur_r + 1,
            self.cur_c + 1,
            self.solution[i]
        );
        self.check_win()
    }

    /// Returns `true` if cell `(r, c)` has a duplicate in its row, column, or 3x3 box.
    pub fn has_conflict(&self, r: usize, c: usize) -> bool {
        let v = self.board[Self::idx(r, c)];
        if v == 0 {
            return false;
        }
        for i in 0..9 {
            if i != c && self.board[Self::idx(r, i)] == v {
                return true;
            }
            if i != r && self.board[Self::idx(i, c)] == v {
                return true;
            }
        }
        let br = (r / 3) * 3;
        let bc = (c / 3) * 3;
        for dr in 0..3 {
            for dc in 0..3 {
                let rr = br + dr;
                let cc = bc + dc;
                if (rr != r || cc != c) && self.board[Self::idx(rr, cc)] == v {
                    return true;
                }
            }
        }
        false
    }

    pub fn filled_count(&self) -> usize {
        self.board.iter().filter(|&&v| v != 0).count()
    }

    pub fn check_win(&mut self) -> bool {
        if self.board.iter().any(|&v| v == 0) {
            return false;
        }
        for r in 0..9 {
            for c in 0..9 {
                if self.has_conflict(r, c) {
                    self.status_msg = "重複しているマス（赤）があります。".to_string();
                    return false;
                }
            }
        }
        if !self.cleared {
            self.cleared = true;
            self.solved_count += 1;
            self.status_msg = format!(
                "★ CLEAR! おめでとうございます！ (累計クリア: {} / ヒント: {}) [N:次へ]",
                self.solved_count, self.hints_used
            );
            return true;
        }
        false
    }

    pub fn render(&self, buf: &mut TextBuffer) {
        buf.draw_box(
            1,
            0,
            21,
            80,
            Some("SUDOKU-98 — クラシック数独 (9x9)"),
            Color::Blue,
            Color::Cyan,
            Color::Black,
        );

        let ox = 4usize;
        let oy = 2usize;
        let selected_val = self.board[Self::idx(self.cur_r, self.cur_c)];

        // Draw 9x9 grid with heavy 3x3 borders
        for r in 0..9 {
            let line_y = oy + r * 2;
            // Horizontal border
            let is_major_h = r % 3 == 0;
            let h_col = if is_major_h { Color::Cyan } else { Color::Blue };
            for c in 0..9 {
                let is_major_v = c % 3 == 0;
                let corner = if is_major_h && is_major_v {
                    '┼'
                } else if is_major_h {
                    '═'
                } else if is_major_v {
                    '│'
                } else {
                    '─'
                };
                let bar = if is_major_h { '═' } else { '─' };
                let x = ox + c * 4;
                buf.set_cell(line_y, x, corner, h_col, Color::Black);
                buf.set_cell(line_y, x + 1, bar, h_col, Color::Black);
                buf.set_cell(line_y, x + 2, bar, h_col, Color::Black);
                buf.set_cell(line_y, x + 3, bar, h_col, Color::Black);
            }
            buf.set_cell(line_y, ox + 36, '│', Color::Cyan, Color::Black);

            // Cell row
            let cell_y = line_y + 1;
            for c in 0..9 {
                let x = ox + c * 4;
                let v_col = if c % 3 == 0 { Color::Cyan } else { Color::Blue };
                buf.set_cell(cell_y, x, '│', v_col, Color::Black);

                let i = Self::idx(r, c);
                let val = self.board[i];
                let is_cur = r == self.cur_r && c == self.cur_c;
                let is_given = self.givens[i] != 0;
                let conflict = self.has_conflict(r, c);
                let same_num = selected_val != 0 && val == selected_val;

                let bg = if is_cur {
                    Color::Cyan
                } else if conflict {
                    Color::Red
                } else if same_num {
                    Color::DarkBlue
                } else {
                    Color::Black
                };

                let fg = if is_cur {
                    Color::Black
                } else if conflict {
                    Color::White
                } else if is_given {
                    Color::White
                } else {
                    Color::Yellow
                };

                let ch = if val == 0 {
                    if self.notes[i] != 0 { '.' } else { ' ' }
                } else {
                    (b'0' + val) as char
                };
                buf.set_cell(cell_y, x + 1, ' ', fg, bg);
                buf.set_cell(cell_y, x + 2, ch, fg, bg);
                buf.set_cell(cell_y, x + 3, ' ', fg, bg);
            }
            buf.set_cell(cell_y, ox + 36, '│', Color::Cyan, Color::Black);
        }
        // Bottom border
        let bot_y = oy + 18;
        for c in 0..9 {
            let x = ox + c * 4;
            let corner = if c % 3 == 0 { '└' } else { '┴' };
            buf.set_cell(bot_y, x, corner, Color::Cyan, Color::Black);
            buf.set_cell(bot_y, x + 1, '═', Color::Cyan, Color::Black);
            buf.set_cell(bot_y, x + 2, '═', Color::Cyan, Color::Black);
            buf.set_cell(bot_y, x + 3, '═', Color::Cyan, Color::Black);
        }
        buf.set_cell(bot_y, ox + 36, '┘', Color::Cyan, Color::Black);

        // Right-side info panel
        let px = 44usize;
        buf.put_str(3, px, "=== SUDOKU-98 STATUS ===", Color::Yellow, Color::Black);
        buf.put_field(5, px, 32, &format!("難易度: {}", self.difficulty.label()), Color::Cyan, Color::Black);
        buf.put_field(7, px, 32, &format!("入力済: {} / 81 マス", self.filled_count()), Color::White, Color::Black);
        buf.put_field(8, px, 32, &format!("ヒント: {} 回", self.hints_used), Color::White, Color::Black);
        buf.put_field(9, px, 32, &format!("累計クリア: {} 回", self.solved_count), Color::Green, Color::Black);

        let memo_str = if self.memo_mode { "メモモード: [ON]" } else { "メモモード: [OFF]" };
        buf.put_field(
            11,
            px,
            32,
            memo_str,
            if self.memo_mode { Color::Yellow } else { Color::DimWhite },
            Color::Black,
        );

        // Show pencil marks for currently selected cell
        let ci = Self::idx(self.cur_r, self.cur_c);
        let mut memo_line = String::from("候補メモ: ");
        if self.notes[ci] == 0 {
            memo_line.push_str("(なし)");
        } else {
            for d in 1..=9 {
                if (self.notes[ci] & (1u16 << d)) != 0 {
                    memo_line.push((b'0' + d) as char);
                    memo_line.push(' ');
                }
            }
        }
        buf.put_field(12, px, 32, &memo_line, Color::Cyan, Color::Black);

        // Controls guide
        buf.put_str(14, px, "[操作]", Color::Yellow, Color::Black);
        buf.put_str(15, px, "矢印 / hjkl : カーソル移動", Color::White, Color::Black);
        buf.put_str(16, px, "1-9 : 数字入力 (0/BS:消去)", Color::White, Color::Black);
        buf.put_str(17, px, "M : メモ切替   H : ヒント", Color::White, Color::Black);
        buf.put_str(18, px, "D : 難易度     N : 新しい問題", Color::White, Color::Black);
        buf.put_str(19, px, "ESC : ゲーム一覧へ戻る", Color::DimWhite, Color::Black);

        // Status line at row 22
        let sc = if self.cleared { Color::Green } else { Color::Yellow };
        buf.put_field(22, 1, 78, &self.status_msg, sc, Color::Black);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_valid_solvable_puzzle() {
        let s = Sudoku98::new(42, 0);
        // Solution has no zeros and no conflicts
        assert!(s.solution.iter().all(|&v| (1..=9).contains(&v)));
        let mut check = s.clone();
        check.board = s.solution;
        for r in 0..9 {
            for c in 0..9 {
                assert!(!check.has_conflict(r, c));
            }
        }
        assert_eq!(s.filled_count(), Difficulty::Easy.clues());
    }

    #[test]
    fn detects_conflicts_and_protects_givens() {
        let mut s = Sudoku98::new(7, 0);
        // Find a given and ensure it cannot be overwritten
        let gpos = (0..81).find(|&i| s.givens[i] != 0).unwrap();
        let gval = s.givens[gpos];
        s.cur_r = gpos / 9;
        s.cur_c = gpos % 9;
        assert!(!s.input_digit(if gval == 9 { 1 } else { gval + 1 }));
        assert_eq!(s.board[gpos], gval);

        // Put duplicate in same row
        let epos = (0..81).find(|&i| i / 9 == gpos / 9 && s.givens[i] == 0).unwrap();
        s.cur_r = epos / 9;
        s.cur_c = epos % 9;
        s.input_digit(gval);
        assert!(s.has_conflict(epos / 9, epos % 9));
    }

    #[test]
    fn hints_eventually_clear_puzzle() {
        let mut s = Sudoku98::new(99, 2);
        while !s.cleared {
            s.use_hint();
        }
        assert!(s.cleared);
        assert_eq!(s.solved_count, 3);
        assert_eq!(s.filled_count(), 81);
    }
}
