//! Flow, tried for real: `cargo run -p bruh_core --example flow` says how it is, and with words it makes one picture, which costs nothing.
fn main() {
    let server = bruh_core::flow::Server::own().expect("~/flow-mcp and node");
    let began = std::time::Instant::now();
    let words = std::env::args().skip(1).collect::<Vec<_>>().join(" ");
    if words.is_empty() { println!("{:?}", bruh_core::flow::check(&server)); }
    else { println!("{:?}", bruh_core::flow::make(&bruh_core::flow::Scene { prompt: words, ratio: "16:9".into(), ..Default::default() }, &server, &Default::default())); }
    println!("{:.1} s", began.elapsed().as_secs_f32());
    bruh_core::flow::chrome::close();
}
