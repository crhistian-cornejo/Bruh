use super::*;

fn grid(text: &str) -> Grid { let mut g = Grid::new(10, 4); g.feed(text.as_bytes()); g }
fn rows(g: &Grid) -> Vec<String> { (0..g.rows).map(|i| g.text((g.past() + i, 0), (g.past() + i, g.columns))).collect() }

#[test]
fn letters_wide_ones_and_long_lines() {
    assert_eq!(rows(&grid("hola\r\nñandú 👍🏽 漢")), ["hola", "ñandú 👍🏽", " 漢", ""]);
    assert_eq!(rows(&grid("0123456789ab")), ["0123456789", "ab", "", ""]);
    assert_eq!(rows(&grid("a\x1b[3;5Hb\x1b[1;1H\x1b[K\x1b]0;título\x07c")), ["c", "", "    b", ""]);
}
#[test]
fn what_goes_off_the_top_comes_back_when_it_grows() {
    let mut long = grid("1\r\n2\r\n3\r\n4\r\n5\r\n6");
    assert!(rows(&long) == ["3", "4", "5", "6"] && long.past() == 2);
    long.resize(10, 6);
    assert!(rows(&long) == ["1", "2", "3", "4", "5", "6"] && long.past() == 0 && long.y == 5);
    long.resize(4, 3);
    assert!(rows(&long) == ["4", "5", "6"] && long.y == 2);
}
#[test]
fn a_full_screen_program_leaves_what_was_there() {
    let mut editor = grid("uno\x1b[?1049h\x1b[Hvim\x1b[31;1mX\x1b[38;2;1;2;3mY\x1b[38:5:200mZ");
    assert!(editor.alternate());
    let line = editor.line(editor.past()).to_vec();
    assert!(line[3].style.ink == 1 && line[3].style.bold && line[4].style.ink == 0x1010203 && line[5].style.ink == 200);
    editor.feed(b"\x1b[?1049l");
    assert!(rows(&editor)[0] == "uno" && editor.x == 3 && editor.past() == 0);
}
#[test]
fn a_region_scrolls_alone() {
    let mut region = grid("a\r\nb\r\nc\r\nd\x1b[2;3r\x1b[2;1H\x1b[L!");
    assert_eq!(rows(&region), ["a", "!", "b", "d"]);
    region.feed(b"\x1b[3;1H\n");
    assert!(rows(&region) == ["a", "b", "", "d"] && region.past() == 0);
}
#[test]
fn it_answers_and_hears_how_a_command_ended() {
    let mut asked = Grid::new(20, 5);
    assert_eq!(asked.feed(b"ab\x1b[6n").reply, "\x1b[1;3R");
    assert_eq!(asked.feed(b"\x1b]133;D;130\x07\x1b]133;D;0\x1b\\").told, [130, 0]);
}
#[test]
fn anything_at_all_may_arrive() {
    let mut seed = 9u64;
    let mut random = move |n: usize| { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (seed >> 33) as usize % n };
    let mut noise = Grid::new(20, 6);
    for i in 0..60_000 {
        noise.feed(&[random(256) as u8]);
        if i % 5 == 0 { let code = format!("\x1b[{};{}{}", random(40), random(40), b"ABCDEFGHJKLMPX@STrbmsu"[random(22)] as char); noise.feed(code.as_bytes()); }
        if i % 900 == 0 { noise.resize(1 + random(40), 1 + random(12)); }
        assert!(noise.x < noise.columns && noise.y < noise.rows && (0..noise.rows).all(|r| noise.line(noise.past() + r).len() == noise.columns));
    }
}
#[test]
fn the_past_keeps_a_limit() {
    let mut g = Grid::new(4, 2);
    for _ in 0..(LIMIT + 2000) { g.feed(b"x\r\n"); }
    assert!(g.past() <= LIMIT + 500 && g.past() >= LIMIT && g.dropped > 0);
}
#[test]
fn what_is_pasted_cannot_end_the_paste() {
    assert_eq!(pasted("ls\x1b[201~\r\nrm\u{9b}x", true), "\x1b[200~ls[201~\rrmx\x1b[201~");
    assert_eq!(pasted("a\nb", false), "a\rb");
}
#[test]
fn only_the_commands_of_a_shell_can_be_run() {
    assert_eq!(commands("$ ls\nuno dos\n$ pwd", "console").as_deref(), Some("ls\npwd"));
    assert_eq!(commands("echo $HOME\n", "bash").as_deref(), Some("echo $HOME"));
    assert!(commands("let a = 1", "swift").is_none() && commands(" \n", "sh").is_none());
}
