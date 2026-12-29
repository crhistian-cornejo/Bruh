//! A quick question about some lines, asked for real: `cargo run -p bruh_core --example quick -- <folder> <question>`. It spends a little of the plan.
use bruh_core::{desk::Desk, quick::{About, first}};
fn main() {
    let mut args = std::env::args().skip(1);
    let (folder, question) = (args.next().expect("folder"), args.next().expect("question"));
    let home = std::env::temp_dir().join(format!("bruh-quick-{}", std::process::id()));
    let desk = Desk::open(home.clone(), Default::default());
    let began = std::time::Instant::now();
    let prompt = first(&About { path: "src/code.rs", place: "líneas 4–5", code: "    let under = rule(ink);\n    div().flex().items_center().justify_between()" }, &question);
    let mut early = None;
    let end = desk.quick(None, folder.as_ref(), None, prompt, &Default::default(), &mut |_| { early.get_or_insert_with(|| began.elapsed()); });
    println!("{} · primeras palabras {:?} · {:.1?}\n{}", end.ok, early, began.elapsed(), end.text);
    let next = desk.quick(None, folder.as_ref(), end.session, "¿Y en una frase?".into(), &Default::default(), &mut |_| {});
    println!("{} · {}", next.ok, next.text);
    let _ = std::fs::remove_dir_all(home);
}
