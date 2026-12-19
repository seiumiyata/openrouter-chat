//! PC-98 style 80x25 virtual text screen buffer and column-width utilities.

pub const COLS: usize = 80;
pub const ROWS: usize = 25;

/// Classic PC-98 digital RGB palette (black background default).
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color {
    Black,
    Blue,
    Red,
    Magenta,
    Green,
    Cyan,
    Yellow,
    White,
    DimWhite,
    DarkBlue,
}

impl Color {
    pub fn css_fg(self) -> &'static str {
        match self {
            Color::Black => "fg-0",
            Color::Blue => "fg-1",
            Color::Red => "fg-2",
            Color::Magenta => "fg-3",
            Color::Green => "fg-4",
            Color::Cyan => "fg-5",
            Color::Yellow => "fg-6",
            Color::White => "fg-7",
            Color::DimWhite => "fg-8",
            Color::DarkBlue => "fg-9",
        }
    }

    pub fn css_bg(self) -> &'static str {
        match self {
            Color::Black => "bg-0",
            Color::Blue => "bg-1",
            Color::Red => "bg-2",
            Color::Magenta => "bg-3",
            Color::Green => "bg-4",
            Color::Cyan => "bg-5",
            Color::Yellow => "bg-6",
            Color::White => "bg-7",
            Color::DimWhite => "bg-8",
            Color::DarkBlue => "bg-9",
        }
    }
}

/// Top-level screens registered in the terminal.
/// To add a new mini-game or tool, add a variant here and handle it in `main.rs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenId {
    Login,
    Menu,
    Chat,
    Bbs,
    Games,
    Settings,
    Help,
}

/// Single character cell inside the 80x25 text buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub ch: char,
    pub fg: Color,
    pub bg: Color,
    pub wide: bool,
    pub continuation: bool,
}

impl Cell {
    pub fn blank(bg: Color) -> Self {
        Self {
            ch: ' ',
            fg: Color::White,
            bg,
            wide: false,
            continuation: false,
        }
    }
}

/// Returns display column width of a character (1 = half-width, 2 = full-width).
pub fn char_width(ch: char) -> usize {
    let cp = ch as u32;
    if ch.is_ascii() {
        return if cp < 0x20 { 0 } else { 1 };
    }
    // Box drawing & block elements used by PC-98 UI should be treated as 1 column.
    if (0x2500..=0x259F).contains(&cp) {
        return 1;
    }
    // Halfwidth Katakana & symbols
    if (0xFF61..=0xFF9F).contains(&cp) {
        return 1;
    }
    // East Asian Wide / Fullwidth common ranges
    if (0x1100..=0x115F).contains(&cp)
        || (0x2E80..=0x303E).contains(&cp)
        || (0x3040..=0xA4CF).contains(&cp)
        || (0xAC00..=0xD7A3).contains(&cp)
        || (0xF900..=0xFAFF).contains(&cp)
        || (0xFE10..=0xFE19).contains(&cp)
        || (0xFE30..=0xFE6F).contains(&cp)
        || (0xFF00..=0xFF60).contains(&cp)
        || (0xFFE0..=0xFFE6).contains(&cp)
        || (0x20000..=0x2FFFD).contains(&cp)
        || (0x30000..=0x3FFFD).contains(&cp)
        || (0x1F300..=0x1FAFF).contains(&cp)
    {
        return 2;
    }
    1
}

/// Total display column width of a string.
pub fn str_width(s: &str) -> usize {
    s.chars().map(char_width).sum()
}

/// Truncates `s` so its total display column width is at most `max_cols`.
pub fn truncate_cols(s: &str, max_cols: usize) -> String {
    let mut out = String::new();
    let mut w = 0;
    for ch in s.chars() {
        let cw = char_width(ch);
        if w + cw > max_cols {
            break;
        }
        out.push(ch);
        w += cw;
    }
    out
}

/// Truncates `s` with ellipsis (`..`) if it exceeds `max_cols`.
#[allow(dead_code)]
pub fn ellipsis_cols(s: &str, max_cols: usize) -> String {
    if str_width(s) <= max_cols {
        return s.to_string();
    }
    if max_cols <= 2 {
        return truncate_cols(s, max_cols);
    }
    let mut out = truncate_cols(s, max_cols - 2);
    out.push_str("..");
    out
}

/// Pads `s` on the right with ASCII spaces to reach `width` display columns.
pub fn pad_right_cols(s: &str, width: usize) -> String {
    let truncated = truncate_cols(s, width);
    let current = str_width(&truncated);
    let mut out = truncated;
    for _ in current..width {
        out.push(' ');
    }
    out
}

/// Wraps text across lines with a maximum column width (preserving explicit newlines).
pub fn wrap_text(text: &str, max_cols: usize) -> Vec<String> {
    if max_cols == 0 {
        return Vec::new();
    }
    let mut lines = Vec::new();
    for raw_line in text.split('\n') {
        let raw_line = raw_line.trim_end_matches('\r');
        if raw_line.is_empty() {
            lines.push(String::new());
            continue;
        }
        let mut current = String::new();
        let mut cur_w = 0;
        for ch in raw_line.chars() {
            let ch = if ch == '\t' { ' ' } else { ch };
            let cw = char_width(ch);
            if cw == 0 {
                continue;
            }
            if cur_w + cw > max_cols {
                lines.push(current);
                current = String::new();
                cur_w = 0;
            }
            current.push(ch);
            cur_w += cw;
        }
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

/// Escapes special HTML characters.
pub fn escape_html(ch: char, out: &mut String) {
    match ch {
        '&' => out.push_str("&amp;"),
        '<' => out.push_str("&lt;"),
        '>' => out.push_str("&gt;"),
        '"' => out.push_str("&quot;"),
        _ => out.push(ch),
    }
}

/// 80x25 virtual character screen buffer.
pub struct TextBuffer {
    cells: Vec<Cell>,
}

impl Default for TextBuffer {
    fn default() -> Self {
        Self::new(Color::Black)
    }
}

impl TextBuffer {
    pub fn new(bg: Color) -> Self {
        Self {
            cells: vec![Cell::blank(bg); ROWS * COLS],
        }
    }

    #[allow(dead_code)]
    pub fn clear(&mut self, bg: Color) {
        self.cells.fill(Cell::blank(bg));
    }

    pub fn set_cell(&mut self, row: usize, col: usize, ch: char, fg: Color, bg: Color) {
        if row >= ROWS || col >= COLS {
            return;
        }
        let idx = row * COLS + col;
        self.cells[idx] = Cell {
            ch,
            fg,
            bg,
            wide: false,
            continuation: false,
        };
    }

    pub fn fill_row(&mut self, row: usize, ch: char, fg: Color, bg: Color) {
        if row >= ROWS {
            return;
        }
        for col in 0..COLS {
            self.set_cell(row, col, ch, fg, bg);
        }
    }

    #[allow(dead_code)]
    pub fn fill_rect(&mut self, row: usize, col: usize, h: usize, w: usize, ch: char, fg: Color, bg: Color) {
        let r_end = (row + h).min(ROWS);
        let c_end = (col + w).min(COLS);
        for r in row..r_end {
            for c in col..c_end {
                self.set_cell(r, c, ch, fg, bg);
            }
        }
    }

    /// Writes a string starting at `(row, col)`, clipping cleanly at column `COLS`.
    pub fn put_str(&mut self, row: usize, col: usize, text: &str, fg: Color, bg: Color) -> usize {
        if row >= ROWS || col >= COLS {
            return col;
        }
        let mut c = col;
        for ch in text.chars() {
            let cw = char_width(ch);
            if cw == 0 {
                continue;
            }
            if c + cw > COLS {
                break;
            }
            let idx = row * COLS + c;
            self.cells[idx] = Cell {
                ch,
                fg,
                bg,
                wide: cw == 2,
                continuation: false,
            };
            if cw == 2 {
                self.cells[idx + 1] = Cell {
                    ch: ' ',
                    fg,
                    bg,
                    wide: false,
                    continuation: true,
                };
            }
            c += cw;
        }
        c
    }

    /// Writes a string inside a bounded column width, padding remaining columns with spaces.
    pub fn put_field(&mut self, row: usize, col: usize, width: usize, text: &str, fg: Color, bg: Color) {
        let padded = pad_right_cols(text, width);
        self.put_str(row, col, &padded, fg, bg);
    }

    /// Centers a string horizontally on `row`.
    pub fn put_center(&mut self, row: usize, text: &str, fg: Color, bg: Color) {
        let w = str_width(text);
        let col = if w >= COLS { 0 } else { (COLS - w) / 2 };
        self.put_str(row, col, text, fg, bg);
    }

    /// Draws a single-line box using Unicode box-drawing characters.
    pub fn draw_box(
        &mut self,
        row: usize,
        col: usize,
        h: usize,
        w: usize,
        title: Option<&str>,
        border_fg: Color,
        title_fg: Color,
        bg: Color,
    ) {
        if h < 2 || w < 2 || row >= ROWS || col >= COLS {
            return;
        }
        let r2 = (row + h - 1).min(ROWS - 1);
        let c2 = (col + w - 1).min(COLS - 1);

        // Corners
        self.set_cell(row, col, '┌', border_fg, bg);
        self.set_cell(row, c2, '┐', border_fg, bg);
        self.set_cell(r2, col, '└', border_fg, bg);
        self.set_cell(r2, c2, '┘', border_fg, bg);

        // Horizontal borders
        for c in (col + 1)..c2 {
            self.set_cell(row, c, '─', border_fg, bg);
            self.set_cell(r2, c, '─', border_fg, bg);
        }

        // Vertical borders
        for r in (row + 1)..r2 {
            self.set_cell(r, col, '│', border_fg, bg);
            self.set_cell(r, c2, '│', border_fg, bg);
        }

        // Optional title
        if let Some(t) = title {
            let max_t = w.saturating_sub(4);
            if max_t > 0 {
                let label = format!(" {} ", truncate_cols(t, max_t.saturating_sub(2)));
                self.put_str(row, col + 2, &label, title_fg, bg);
            }
        }
    }

    /// Renders the 80x25 buffer into compact HTML spans grouped by foreground/background color.
    /// Wide characters emit `<span class="w">..</span>` so each glyph stays locked to 2ch width.
    pub fn render_html(&self) -> String {
        let mut out = String::with_capacity(ROWS * COLS * 4);
        for r in 0..ROWS {
            out.push_str("<div class=\"trow\">");
            let row_start = r * COLS;
            let mut c = 0;
            while c < COLS {
                let cell = self.cells[row_start + c];
                if cell.continuation {
                    c += 1;
                    continue;
                }
                if cell.wide {
                    out.push_str("<span class=\"w ");
                    out.push_str(cell.fg.css_fg());
                    out.push(' ');
                    out.push_str(cell.bg.css_bg());
                    out.push_str("\">");
                    escape_html(cell.ch, &mut out);
                    out.push_str("</span>");
                    c += 2;
                    continue;
                }

                let fg = cell.fg;
                let bg = cell.bg;
                out.push_str("<span class=\"");
                out.push_str(fg.css_fg());
                out.push(' ');
                out.push_str(bg.css_bg());
                out.push_str("\">");
                while c < COLS {
                    let cur = self.cells[row_start + c];
                    if cur.continuation || cur.wide || cur.fg != fg || cur.bg != bg {
                        break;
                    }
                    escape_html(cur.ch, &mut out);
                    c += 1;
                }
                out.push_str("</span>");
            }
            out.push_str("</div>");
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_east_asian_widths() {
        assert_eq!(char_width('A'), 1);
        assert_eq!(char_width('┌'), 1);
        assert_eq!(char_width('あ'), 2);
        assert_eq!(char_width('漢'), 2);
        assert_eq!(str_width("AIチャット"), 10);
    }

    #[test]
    fn wraps_japanese_and_ascii_to_columns() {
        let wrapped = wrap_text("12345あいうえお", 8);
        assert_eq!(wrapped, vec!["12345あ", "いうえお"]);
    }

    #[test]
    fn truncates_and_pads_without_splitting_wide_chars() {
        assert_eq!(truncate_cols("あいう", 5), "あい");
        assert_eq!(str_width(&pad_right_cols("あい", 6)), 6);
    }

    #[test]
    fn buffer_places_wide_chars_and_continuation() {
        let mut buf = TextBuffer::new(Color::Black);
        let next = buf.put_str(0, 0, "AあB", Color::White, Color::Black);
        assert_eq!(next, 4);
        assert_eq!(buf.cells[0].ch, 'A');
        assert_eq!(buf.cells[1].ch, 'あ');
        assert!(buf.cells[1].wide);
        assert!(buf.cells[2].continuation);
        assert_eq!(buf.cells[3].ch, 'B');
    }
}
