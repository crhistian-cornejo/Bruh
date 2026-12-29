//! What each control code does to the cells.
use super::{Cell, Fed, Grid, MANY, Other, State, Style, is_wide, joins};

impl Grid {
    fn blank(&self) -> Cell { Cell { style: Style { back: self.style.back, ..Style::default() }, ..Cell::default() } }
    fn empty_line(&self) -> Vec<Cell> { vec![self.blank(); self.columns] }

    pub(super) fn take(&mut self, c: char, fed: &mut Fed) {
        match self.state {
            State::Ground => if c < ' ' || c == '\u{7f}' { self.order(c as u32) } else { self.put(c) },
            State::Escape => {
                self.state = State::Ground;
                match c {
                    '[' => { self.codes.clear(); self.state = State::Control; }
                    ']' | 'P' | '_' | '^' | 'X' => { self.codes = if c == ']' { String::new() } else { "-".into() }; self.state = State::Words; }
                    '(' | ')' | '*' | '+' | '#' | '%' | ' ' => self.state = State::Charset,
                    '7' => self.saved = (self.x, self.y, self.style),
                    '8' => self.restore(),
                    'D' => self.down(),
                    'E' => { self.x = 0; self.down(); }
                    'M' => { self.full = false; if self.y == self.top { self.shift(-1, None) } else { self.y = self.y.saturating_sub(1) } }
                    'c' => self.reset(),
                    _ => {}
                }
            }
            State::Charset => self.state = State::Ground,
            State::Control => {
                if c < ' ' { if c == '\x1b' { self.state = State::Escape } else { self.order(c as u32) } }
                else if ('\u{40}'..'\u{7f}').contains(&c) { self.state = State::Ground; self.control(c, fed) }
                else if self.codes.len() < 256 { self.codes.push(c) }
            }
            // Titles, links and other words that are not for the screen.
            State::Words => {
                if c == '\x07' || c == '\u{9c}' { self.state = State::Ground; self.said(fed) }
                else if c == '\x1b' { self.state = State::WordsEscape }
                else if self.codes.len() < 64 { self.codes.push(c) }
            }
            State::WordsEscape => {
                self.state = State::Ground;
                if c == '\\' { self.said(fed) } else { self.state = State::Escape; self.take(c, fed) }
            }
        }
    }
    fn said(&mut self, fed: &mut Fed) {
        let parts: Vec<&str> = self.codes.split(';').filter(|p| !p.is_empty()).collect();
        if parts.len() > 2 && parts[0] == "133" && parts[1] == "D" { if let Ok(code) = parts[2].parse() { fed.told.push(code); } }
    }
    fn order(&mut self, n: u32) {
        match n {
            8 => { self.x = self.x.saturating_sub(1); self.full = false; }
            9 => { self.x = (self.columns - 1).min((self.x / 8 + 1) * 8); self.full = false; }
            10..=12 => self.down(),
            13 => { self.x = 0; self.full = false; }
            27 => self.state = State::Escape,
            _ => {}
        }
    }
    fn restore(&mut self) { self.x = self.saved.0.min(self.columns - 1); self.y = self.saved.1.min(self.rows - 1); self.style = self.saved.2; self.full = false; }
    fn reset(&mut self) {
        self.other = None;
        self.style = Style::default();
        self.lines = (0..self.rows).map(|_| self.empty_line()).collect();
        (self.x, self.y, self.top, self.bottom) = (0, 0, 0, self.rows - 1);
        (self.wraps, self.full, self.shows_cursor, self.app_keys, self.bracketed) = (true, false, true, false, false);
    }
    fn down(&mut self) {
        self.full = false;
        if self.y == self.bottom { self.shift(1, None) } else { self.y = (self.rows - 1).min(self.y + 1) }
    }
    /// Moves the lines of the region up, or down with a negative number.
    fn shift(&mut self, n: isize, from: Option<usize>) {
        let start = from.unwrap_or(self.top);
        let most = self.bottom as isize - start as isize + 1;
        let n = n.clamp(-most, most);
        for _ in 0..n.abs() {
            let empty = self.empty_line();
            if n > 0 {
                let gone = self.lines.remove(start);
                self.lines.insert(self.bottom, empty);
                if from.is_none() && self.top == 0 && self.other.is_none() {
                    self.past.push_back(gone);
                    if self.past.len() > super::LIMIT + 500 { self.past.drain(..500); self.dropped += 500; }
                }
            } else {
                self.lines.remove(self.bottom);
                self.lines.insert(start, empty);
            }
        }
    }
    fn cluster(&mut self, text: String) -> u32 {
        if let Some(&code) = self.known.get(&text) { return code; }
        // Nobody types so many different ones: past it, the joined piece is left out.
        if self.many.len() >= 100_000 { return '\u{FFFD}' as u32; }
        let code = MANY + self.many.len() as u32;
        self.many.push(text.clone());
        self.known.insert(text, code);
        code
    }
    fn put(&mut self, c: char) {
        if joins(c) || c == '\u{200D}' || self.joins {
            self.joins = c == '\u{200D}';
            let at = if self.full { Some(self.x) } else { self.x.checked_sub(1) };
            if let Some(at) = at {
                let spot = if self.lines[self.y][at].tail { at.checked_sub(1) } else { Some(at) };
                if let Some(spot) = spot {
                    let mut text = String::new();
                    let cell = self.lines[self.y][spot];
                    self.write(&cell, &mut text);
                    // A pile of accents on one cell is not text any more.
                    if text.len() < 64 { text.push(c); self.lines[self.y][spot].code = self.cluster(text); }
                }
                return;
            }
        }
        self.place(c as u32, is_wide(c));
    }
    fn place(&mut self, code: u32, wide: bool) {
        if self.full && self.wraps { self.x = 0; self.down(); }
        if wide && self.x == self.columns - 1 { if self.wraps { self.x = 0; self.down(); } else { return; } }
        self.full = false;
        let (x, y, blank) = (self.x, self.y, self.blank());
        // Half of a wide character alone would be drawn over its neighbour.
        if self.lines[y][x].tail && x > 0 { self.lines[y][x - 1] = blank; }
        let end = x + usize::from(wide);
        if end + 1 < self.lines[y].len() && self.lines[y][end + 1].tail { self.lines[y][end + 1] = blank; }
        self.lines[y][x] = Cell { code, style: self.style, tail: false };
        if wide { self.lines[y][x + 1] = Cell { code: ' ' as u32, style: self.style, tail: true }; }
        self.last = code;
        if end + 1 >= self.columns { self.x = self.columns - 1; self.full = true; } else { self.x = end + 1; }
    }
    fn erase(&mut self, row: usize, from: usize, to: usize) {
        let blank = self.blank();
        let line = &mut self.lines[row];
        let to = to.min(line.len());
        if from < to { line[from..to].fill(blank); }
    }

    fn control(&mut self, c: char, fed: &mut Fed) {
        let codes = std::mem::take(&mut self.codes);
        let mark = codes.chars().next().filter(|m| "?><=".contains(*m));
        let body = if mark.is_some() { &codes[1..] } else { &codes[..] };
        if body.contains([' ', '!', '"', '\'', '$']) { return; }
        let list: Vec<Vec<i64>> = body.split(';').map(|p| p.split(':').map(|v| v.parse().unwrap_or(-1)).collect()).collect();
        let n = |i: usize, or: usize| list.get(i).filter(|p| p[0] > 0).map_or(or, |p| p[0].min(9999) as usize);
        if mark == Some('?') { if c == 'h' || c == 'l' { for i in &list { self.mode(i[0], c == 'h'); } } return; }
        if mark.is_some() { if mark == Some('>') && c == 'c' { fed.reply.push_str("\x1b[>0;1;0c"); } return; }
        let inside = self.y >= self.top && self.y <= self.bottom;
        if c != 'm' { self.full = false; }
        let (rows, columns) = (self.rows, self.columns);
        let (floor, ceiling) = (if inside { self.bottom } else { rows - 1 }, if inside { self.top } else { 0 });
        match c {
            'A' => self.y = ceiling.max(self.y.saturating_sub(n(0, 1))),
            'B' | 'e' => self.y = floor.min(self.y + n(0, 1)),
            'C' | 'a' => self.x = (columns - 1).min(self.x + n(0, 1)),
            'D' => self.x = self.x.saturating_sub(n(0, 1)),
            'E' => { self.x = 0; self.y = floor.min(self.y + n(0, 1)); }
            'F' => { self.x = 0; self.y = ceiling.max(self.y.saturating_sub(n(0, 1))); }
            'G' | '`' => self.x = columns.min(n(0, 1)) - 1,
            'd' => self.y = rows.min(n(0, 1)) - 1,
            'H' | 'f' => { self.y = rows.min(n(0, 1)) - 1; self.x = columns.min(n(1, 1)) - 1; }
            'J' => match n(0, 0) {
                0 => { self.erase(self.y, self.x, usize::MAX); for i in self.y + 1..rows { self.lines[i] = self.empty_line(); } }
                1 => { for i in 0..self.y { self.lines[i] = self.empty_line(); } self.erase(self.y, 0, self.x + 1); }
                2 => for i in 0..rows { self.lines[i] = self.empty_line(); },
                3 => { self.dropped += self.past.len(); self.past.clear(); }
                _ => {}
            },
            'K' => match n(0, 0) { 0 => self.erase(self.y, self.x, usize::MAX), 1 => self.erase(self.y, 0, self.x + 1), _ => self.erase(self.y, 0, usize::MAX) },
            'X' => self.erase(self.y, self.x, self.x + n(0, 1)),
            '@' => { let blank = self.blank(); for _ in 0..n(0, 1).min(columns - self.x) { self.lines[self.y].insert(self.x, blank); self.lines[self.y].remove(columns); } }
            'P' => { let blank = self.blank(); for _ in 0..n(0, 1).min(columns - self.x) { self.lines[self.y].remove(self.x); self.lines[self.y].insert(columns - 1, blank); } }
            'L' => if inside { self.shift(-(n(0, 1) as isize), Some(self.y)); self.x = 0; },
            'M' => if inside { self.shift(n(0, 1) as isize, Some(self.y)); self.x = 0; },
            'S' => self.shift(n(0, 1) as isize, None),
            'T' => self.shift(-(n(0, 1) as isize), None),
            'b' => { let wide = false; for _ in 0..n(0, 1).min(columns * rows) { self.place(self.last, wide); } }
            'r' => { let (first, end) = (n(0, 1) - 1, rows.min(n(1, rows)).saturating_sub(1)); if first < end { (self.top, self.bottom, self.x, self.y) = (first, end, 0, 0); } }
            's' => self.saved = (self.x, self.y, self.style),
            'u' => self.restore(),
            'n' => match n(0, 0) { 6 => fed.reply.push_str(&format!("\x1b[{};{}R", self.y + 1, self.x + 1)), 5 => fed.reply.push_str("\x1b[0n"), _ => {} },
            'c' => fed.reply.push_str("\x1b[?62;22c"),
            'm' => self.paint(&list),
            _ => {}
        }
    }
    fn mode(&mut self, n: i64, on: bool) {
        match n {
            1 => self.app_keys = on,
            7 => self.wraps = on,
            25 => self.shows_cursor = on,
            2004 => self.bracketed = on,
            47 | 1047 | 1049 => {
                if on && self.other.is_none() {
                    let empty = (0..self.rows).map(|_| self.empty_line()).collect();
                    let lines = std::mem::replace(&mut self.lines, empty);
                    self.other = Some(Box::new(Other { lines, x: self.x, y: self.y, style: self.style }));
                    (self.top, self.bottom, self.full) = (0, self.rows - 1, false);
                } else if !on && let Some(before) = self.other.take() {
                    self.lines = before.lines;
                    (self.x, self.y, self.style) = (before.x.min(self.columns - 1), before.y.min(self.rows - 1), before.style);
                    (self.top, self.bottom, self.full) = (0, self.rows - 1, false);
                }
            }
            _ => {}
        }
    }
    fn paint(&mut self, list: &[Vec<i64>]) {
        let mut i = 0;
        // `5;n` is one of the palette and `2;r;g;b` a colour of its own, written with ; or with :
        let colour = |i: &mut usize| -> Option<i32> {
            let mut part: Vec<i64> = list[*i][1..].to_vec();
            if part.is_empty() {
                let kind = list.get(*i + 1).map_or(0, |p| p[0]);
                let count = match kind { 5 => 2, 2 => 4, _ => 0 };
                if count == 0 || *i + count >= list.len() { *i = list.len(); return None; }
                part = list[*i + 1..=*i + count].iter().map(|p| p[0]).collect();
                *i += count;
            } else if part.len() == 5 { part.remove(1); }
            if part.first() == Some(&5) && part.len() > 1 && (0..=255).contains(&part[1]) { return Some(part[1] as i32); }
            if part.first() == Some(&2) && part.len() > 3 { return Some((1 << 24) | ((part[1].max(0) as i32 & 255) << 16) | ((part[2].max(0) as i32 & 255) << 8) | (part[3].max(0) as i32 & 255)); }
            None
        };
        while i < list.len() {
            let n = list[i][0].max(0);
            match n {
                0 => self.style = Style::default(),
                1 => self.style.bold = true,
                2 => self.style.dim = true,
                3 => self.style.italic = true,
                4 => self.style.underline = list[i].len() < 2 || list[i][1] != 0,
                7 => self.style.inverse = true,
                22 => (self.style.bold, self.style.dim) = (false, false),
                23 => self.style.italic = false,
                24 => self.style.underline = false,
                27 => self.style.inverse = false,
                30..=37 => self.style.ink = n as i32 - 30,
                38 => if let Some(c) = colour(&mut i) { self.style.ink = c },
                39 => self.style.ink = -1,
                40..=47 => self.style.back = n as i32 - 40,
                48 => if let Some(c) = colour(&mut i) { self.style.back = c },
                49 => self.style.back = -1,
                58 => { colour(&mut i); }
                90..=97 => self.style.ink = n as i32 - 82,
                100..=107 => self.style.back = n as i32 - 92,
                _ => {}
            }
            i += 1;
        }
    }
}
