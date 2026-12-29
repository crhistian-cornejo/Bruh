//! Tries a real relay: a computer in its room, and a phone that can only reach it that way.
//! `relay <server> <key file>` needs a server that lets in the room that `relay room <key file>` prints.
use bruh_link::{Ask, Desk, Host, Identity, Options, phone::{self, Line}, relay};
use serde_json::{Value, json};
use std::{sync::Arc, time::{Duration, Instant}};

struct Table;
impl Desk for Table {
    fn answer(&self, ask: Value) -> Result<Value, String> { Ok(if ask["op"] == "state" { json!({}) } else { json!({"size": ask["text"].as_str().map_or(0, str::len)}) }) }
}
#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let key = |at: &str| -> Identity {
        if !std::path::Path::new(at).exists() { std::fs::write(at, serde_json::to_vec(&Identity::new().unwrap()).unwrap()).unwrap(); }
        serde_json::from_slice(&std::fs::read(at).unwrap()).unwrap()
    };
    let [first, at] = args.as_slice() else { return eprintln!("relay <server> <key file> | relay room <key file>") };
    let me = key(at);
    if first == "room" { return println!("{}", relay::room(&me).unwrap()); }
    let port = std::net::UdpSocket::bind("[::]:0").unwrap().local_addr().unwrap().port();
    let host = Host::start(me, vec![], Options { name: "Prueba".into(), port, address: None, relay: Some(first.clone()) }, Arc::new(Table)).unwrap();
    let start = Instant::now();
    while host.afar() != Some(true) { assert!(start.elapsed() < Duration::from_secs(15), "the server did not let the computer in"); tokio::time::sleep(Duration::from_millis(20)).await; }
    println!("computer in its room: {} ms", start.elapsed().as_millis());
    // The addresses of this network are taken out of what the phone knows once it has paired.
    let (identity, mut computer) = phone::pair(&host.invite().unwrap().code, "Teléfono").await.unwrap();
    computer.addresses.retain(|a| a.starts_with("r-"));
    let start = Instant::now();
    let line = Line::new(identity, computer);
    line.ask("0", Ask::State).await.unwrap();
    println!("first answer from afar: {} ms", start.elapsed().as_millis());
    let start = Instant::now();
    for n in 1..=20 { line.ask(&n.to_string(), Ask::State).await.unwrap(); }
    println!("each one after: {} ms · {:?}", start.elapsed().as_millis() / 20, line.health().await.unwrap());
}
