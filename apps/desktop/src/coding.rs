//! How code is read: how large, in which colours what changed is told, and what of a pull request comes folded.
use crate::{look::Look, room::Room};
use bruh_lang::mark;
use gpui::{Hsla, hsla};
use std::{path::Path, sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}};

pub const SIZE: &str = "codeSize";
pub const COLOURS: &str = "diffColours";
pub const FOLDED: &str = "pullsFolded";
/// In points. The usual is the one everything was drawn for.
pub const SIZES: [u32; 6] = [10, 11, 12, 13, 14, 16];
const USUAL: u32 = 12;
/// The name of the colours that are told apart without telling red from green.
pub const BLUE: &str = "blue";

static POINTS: AtomicU32 = AtomicU32::new(USUAL);
static APART: AtomicBool = AtomicBool::new(false);

/// The nearest to what was kept: a file written by hand never leaves one that is not in the menu.
pub fn choose_size(kept: f64) { POINTS.store(SIZES.into_iter().min_by(|a, b| (*a as f64 - kept).abs().total_cmp(&(*b as f64 - kept).abs())).unwrap_or(USUAL), Relaxed) }
pub fn choose_colours(kept: &str) { APART.store(kept == BLUE, Relaxed) }
pub fn points() -> u32 { POINTS.load(Relaxed) }
pub fn apart() -> bool { APART.load(Relaxed) }
/// What was drawn that large beside code of the usual size, now. In whole or half points, so the lines stay sharp.
pub fn sized(usual: f32) -> f32 { scaled(usual, points()) }
fn scaled(usual: f32, points: u32) -> f32 { (usual * points as f32 / USUAL as f32 * 2.0).round() / 2.0 }

/// What was added and what was taken out.
pub fn inks(l: &Look) -> (Hsla, Hsla) {
    if !apart() { return (l.good, l.bad); }
    if l.paper.l < 0.5 { (hsla(0.58, 0.85, 0.66, 1.0), hsla(0.08, 0.90, 0.62, 1.0)) } else { (hsla(0.60, 0.80, 0.42, 1.0), hsla(0.07, 0.90, 0.38, 1.0)) }
}

/// The files of a pull request that are seldom read line by line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sort { Tests, Database, Made }
impl Sort {
    pub const ALL: [Sort; 3] = [Sort::Tests, Sort::Database, Sort::Made];
    pub fn title(self) -> &'static str { match self { Sort::Tests => mark!("Pruebas"), Sort::Database => mark!("Base de datos"), Sort::Made => mark!("Generados") } }
    /// Its name in the file of settings.
    fn key(self) -> &'static str { match self { Sort::Tests => "tests", Sort::Database => "database", Sort::Made => "generated" } }
}
fn sort(path: &str) -> Option<Sort> {
    let low = path.to_lowercase();
    let name = Path::new(&low).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let within = |all: &[&str]| low.split('/').rev().skip(1).any(|part| all.contains(&part));
    let stem = name.split('.').next().unwrap_or_default();
    if name.ends_with(".lock") || matches!(name.as_str(), "package-lock.json" | "pnpm-lock.yaml" | "npm-shrinkwrap.json" | "go.sum") || name.contains(".generated.") || name.contains(".min.") || name.ends_with(".snap") || name.ends_with(".pb.go")
        || within(&["dist", "generated", "__generated__", "node_modules", "vendor"]) { return Some(Sort::Made); }
    if name.ends_with(".sql") || name.ends_with(".prisma") || within(&["migrations", "migrate"]) { return Some(Sort::Database); }
    (name.contains(".test.") || name.contains(".spec.") || stem.starts_with("test_") || stem.ends_with("_test") || stem.ends_with("_tests") || matches!(stem, "test" | "tests") || within(&["test", "tests", "__tests__", "spec", "e2e"])).then_some(Sort::Tests)
}
pub fn folded(room: &Room) -> Vec<Sort> { let kept: Vec<String> = room.body.prefs.get(FOLDED).unwrap_or_default(); Sort::ALL.into_iter().filter(|s| kept.iter().any(|k| k == s.key())).collect() }
pub fn turn(room: &Room, sort: Sort) {
    let mut all = folded(room);
    if all.contains(&sort) { all.retain(|s| *s != sort) } else { all.push(sort) }
    room.body.prefs.set(FOLDED, all.into_iter().map(Sort::key).collect::<Vec<_>>());
}
/// Whether it comes folded.
pub fn folds(all: &[Sort], path: &str) -> bool { !all.is_empty() && sort(path).is_some_and(|s| all.contains(&s)) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn files_are_told_apart_by_their_names() {
        for path in ["src/room/tests.rs", "web/a.test.ts", "tests/board.rs", "pkg/run_test.go", "app/test_user.py"] { assert_eq!(sort(path), Some(Sort::Tests), "{path}"); }
        for path in ["db/migrations/0001.rb", "schema.sql", "prisma/schema.prisma"] { assert_eq!(sort(path), Some(Sort::Database), "{path}"); }
        for path in ["Cargo.lock", "web/pnpm-lock.yaml", "web/dist/app.js", "api/user.generated.ts"] { assert_eq!(sort(path), Some(Sort::Made), "{path}"); }
        for path in ["src/main.rs", "src/latest.rs", "docs/testing.md", "src/contest/mod.rs"] { assert_eq!(sort(path), None, "{path}"); }
        assert!(!folds(&[], "Cargo.lock") && folds(&[Sort::Made], "Cargo.lock") && !folds(&[Sort::Tests], "Cargo.lock"));
    }
    #[test]
    fn the_usual_size_changes_nothing() {
        for usual in [11.5, 12.0, 16.0, 17.0] { assert_eq!(scaled(usual, 12), usual); }
        assert_eq!((scaled(16.0, 14), scaled(12.0, 14)), (18.5, 14.0));
    }
}
