//! One terminal: the cells, the shell behind them and how the commands it was given ended (the class `Terminal` of
//! `TerminalView.swift`). It outlives the panel, so a server started in it keeps running with the panel closed.
use bruh_core::term::{self, Grid};
use bruh_system::shell::{Heard, Shell};
use std::{path::{Path, PathBuf}, time::{Duration, Instant}};

/// A line, counting those that went off the top, and a column.
pub type Place = (usize, usize);
const CLOSED: &str = mark!("La terminal se cerró. Pulsa Intro para abrir otra.");

#[derive(PartialEq, Debug)]
pub enum Step { Wait, Sent, Gone }

pub struct Session {
    pub id: u64,
    pub grid: Grid,
    shell: Option<Shell>,
    /// The shell is being made, off the thread of the window.
    starting: bool,
    /// News of a shell before this one is not heard.
    pub generation: u64,
    pub folder: Option<PathBuf>,
    /// A command is running, as it was last looked.
    pub working: bool,
    pub looking: bool,
    /// One of several: it stays in the folder where it was opened.
    pub stays: bool,
    closed: bool,
    spoke: Option<Instant>,
    /// The shell says how each command ended, and when. The first that fails is the one that counts.
    talks: bool,
    result: Option<i32>,
    heard_code: Instant,
    /// The command that waits for the shell to be quiet, and the mark of the one that runs.
    waiting: Option<String>,
    pub running: Option<String>,
    /// How the commands of the chat ended: the window takes them from here.
    pub ended: Vec<(String, i32)>,
    /// Lines scrolled back from the end, what is selected and what the wheel has not moved yet.
    pub back: usize,
    seen: usize,
    pub pick: Option<(Place, Place)>,
    pub rest: f32,
}
impl Session {
    pub fn new(id: u64) -> Session {
        Session {
            id, grid: Grid::new(80, 24), shell: None, starting: false, generation: 0, folder: None, working: false, looking: false, stays: false, closed: false, spoke: None, talks: false,
            result: None, heard_code: Instant::now(), waiting: None, running: None, ended: vec![], back: 0, seen: 0, pick: None, rest: 0.0,
        }
    }
    pub fn alive(&self) -> bool { self.starting || self.shell.as_ref().is_some_and(Shell::alive) }
    /// Asks the system whether something is in front of the shell.
    pub fn at_work(&self) -> bool { self.shell.as_ref().is_some_and(Shell::working) }
    /// What is running would take a command as something typed for it.
    pub fn busy(&self) -> bool { self.at_work() || self.waiting.is_some() || self.running.is_some() }
    /// Whether opening it on `place` has to start a shell: it follows the folder of the chat unless something is running.
    pub fn wants(&self, place: &Path) -> bool {
        let same = self.folder.as_deref() == Some(place);
        !(self.folder.is_some() && self.stays || self.alive() && (same || self.at_work()) || self.closed && same)
    }
    /// Clears the way for a new shell in `place`. Answers what its news have to say to be heard.
    pub fn begin(&mut self, place: &Path) -> u64 {
        self.finish(-1);
        self.shell = None;
        (self.folder, self.closed, self.spoke, self.talks, self.starting, self.working) = (Some(place.to_owned()), false, None, false, true, false);
        self.grid.feed(b"\x1bc");
        (self.back, self.pick) = (0, None);
        self.generation += 1;
        self.generation
    }
    pub fn started(&mut self, shell: Option<Shell>) {
        self.starting = false;
        match shell {
            Some(shell) => { shell.resize(self.grid.columns as u16, self.grid.rows as u16); self.shell = Some(shell); }
            None => { self.grid.feed(t!("No se pudo abrir la terminal.").as_bytes()); self.closed = true; self.finish(-1); }
        }
    }
    pub fn hear(&mut self, news: Heard) {
        match news {
            Heard::Bytes(bytes) => {
                let fed = self.grid.feed(&bytes);
                if let Some(shell) = &self.shell { shell.send(fed.reply.as_bytes()); }
                for code in fed.told {
                    (self.talks, self.heard_code) = (true, Instant::now());
                    if self.result.unwrap_or(0) == 0 { self.result = Some(code); }
                }
                self.spoke = Some(Instant::now());
            }
            Heard::Ended => {
                self.grid.feed(format!("\r\n\x1b[2m{}\x1b[0m\r\n", bruh_lang::tr(CLOSED)).as_bytes());
                (self.closed, self.working, self.shell) = (true, false, None);
                self.finish(-1);
            }
        }
        // Reading something above keeps it still while more text arrives.
        let past = self.grid.past();
        if self.back > 0 { self.back = past.min(self.back + past.saturating_sub(self.seen)); }
        self.seen = past;
    }
    fn finish(&mut self, code: i32) {
        self.waiting = None;
        if let Some(mark) = self.running.take() { self.ended.push((mark, code)); }
    }
    /// What is typed. `true` when the shell had left and Return asks for another.
    pub fn type_in(&mut self, text: &str) -> bool {
        (self.back, self.pick) = (0, None);
        if self.closed { return text == "\r"; }
        if let Some(shell) = &self.shell { shell.send(text.as_bytes()); }
        false
    }
    pub fn resize(&mut self, columns: usize, rows: usize) {
        if (columns, rows) == (self.grid.columns, self.grid.rows) { return; }
        self.grid.resize(columns, rows);
        if let Some(shell) = &self.shell { shell.resize(self.grid.columns as u16, self.grid.rows as u16); }
        // Taller, it takes lines back from above: what was scrolled may no longer be there.
        self.back = self.back.min(self.grid.past());
        self.seen = self.grid.past();
    }
    /// The wheel, in lines. A full-screen program has nothing above: it moves inside it.
    pub fn roll(&mut self, lines: f32) {
        self.rest += lines;
        let steps = self.rest.trunc();
        if steps == 0.0 { return; }
        self.rest -= steps;
        if self.grid.alternate() {
            let arrow = match (self.grid.app_keys, steps > 0.0) { (true, true) => "\x1bOA", (true, false) => "\x1bOB", (false, true) => "\x1b[A", (false, false) => "\x1b[B" };
            self.type_in(&arrow.repeat((steps.abs() as usize).min(20)));
        } else {
            self.back = (self.back as i64 + steps as i64).clamp(0, self.grid.past() as i64) as usize;
            self.seen = self.grid.past();
        }
    }
    /// The selection from its first place to its last, when there is one.
    pub fn picked(&self) -> Option<(Place, Place)> { self.pick.filter(|(a, b)| a != b).map(|(a, b)| if a < b { (a, b) } else { (b, a) }) }
    pub fn copied(&self) -> Option<String> { self.picked().map(|(a, b)| self.grid.text(a, b)) }
    pub fn pick_all(&mut self) { self.pick = Some(((0, 0), (self.grid.count() - 1, self.grid.columns))); }
    /// Two clicks take a word, three the line.
    pub fn click(&mut self, at: Place, times: usize) {
        self.pick = Some(match times {
            0 | 1 => (at, at),
            2 => {
                let cells = self.grid.line(at.0);
                let still = |i: usize| cells.get(i).is_some_and(|c| !c.blank() || c.tail);
                let mut a = at.1.min(cells.len().saturating_sub(1));
                let mut b = a;
                while a > 0 && still(a - 1) { a -= 1; }
                while still(b) { b += 1; }
                ((at.0, a), (at.0, b))
            }
            _ => ((at.0, 0), (at.0, self.grid.columns)),
        });
    }
    pub fn drag(&mut self, to: Place) { if let Some((from, _)) = self.pick { self.pick = Some((from, to)); } }
    pub fn close(&mut self) {
        (self.shell, self.starting) = (None, false);
        self.generation += 1;
        self.finish(-1);
    }
    /// The name of its folder.
    pub fn place(&self) -> String {
        let Some(folder) = &self.folder else { return "Terminal".into() };
        if *folder == bruh_core::process::home() { return t!("Inicio").into(); }
        folder.file_name().map_or_else(|| folder.display().to_string(), |n| n.to_string_lossy().into_owned())
    }

    /// A command of the chat: it waits for the shell to be quiet. `false` and it could not be taken.
    pub fn ask(&mut self, command: &str, mark: &str) -> bool {
        if self.busy() { self.ended.push((mark.to_owned(), -1)); return false; }
        (self.waiting, self.running) = (Some(command.to_owned()), Some(mark.to_owned()));
        true
    }
    /// A shell that has just started reads the settings of the user first. The command goes in when it is quiet and waits for one.
    pub fn settle(&mut self, since: Instant) -> Step {
        let Some(command) = self.waiting.clone() else { return Step::Gone };
        if !self.alive() || since.elapsed() >= Duration::from_secs(15) { self.finish(-1); return Step::Gone; }
        if !self.spoke.is_some_and(|at| at.elapsed() > Duration::from_millis(300)) || self.at_work() { return Step::Wait; }
        self.waiting = None;
        // What was half written goes away, or the command would be joined to it.
        if let Some(shell) = &self.shell { shell.send(format!("\x15{}\r", term::pasted(&command, self.grid.bracketed)).as_bytes()); }
        self.result = None;
        Step::Sent
    }
    /// `true` once it is known how the command sent at `sent` ended, or there is nothing to follow.
    pub fn follow(&mut self, sent: Instant) -> bool {
        if self.running.is_none() { return true; }
        if !self.at_work() {
            if let Some(result) = self.result {
                if self.heard_code.elapsed() > Duration::from_millis(300) { self.finish(result); return true; }
            }
            // One that does not say it: it is over when it is quiet again.
            else if !self.talks && sent.elapsed() > Duration::from_millis(1500) && self.spoke.is_some_and(|at| at.elapsed() > Duration::from_secs(1)) { self.finish(0); return true; }
        }
        false
    }
}
