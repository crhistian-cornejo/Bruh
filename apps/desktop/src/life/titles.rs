//! Who names the conversations: the account that already has it and no other, with its small model and without tools. The
//! ones of Devin and Cursor keep the start of their first message (`Titles.swift`).
use super::{model, planners};
use crate::room::Room;
use bruh_core::{model::Client, titles};
use gpui::*;
use serde_json::json;

fn ask(client: Client, model: &str, brief: &str) -> Option<String> {
    // The script that looks at the window never asks a model.
    if std::env::var_os("BRUH_SCRIPT").is_some() { return titles::clean(&std::env::var("BRUH_TITLE").ok()?); }
    let schema = json!({"type": "object", "properties": {"titulo": {"type": "string"}}, "required": ["titulo"], "additionalProperties": false});
    let said = match client {
        Client::Claude => model::claude(&["-p", "--model", "haiku", "--tools", "", "--strict-mcp-config", "--setting-sources", "", "--disable-slash-commands", "--no-session-persistence", "--system-prompt", titles::RULES, "--", brief], b"", 30),
        Client::Codex => planners::codex(&client.find()?, titles::RULES, &schema, brief, 30).and_then(|r| r["titulo"].as_str().map(str::to_owned)),
        Client::Grok => planners::grok(&client.find()?, titles::RULES, &schema.to_string(), brief, 40).and_then(|r| r["titulo"].as_str().map(str::to_owned)),
        Client::Opencode => planners::opencode(&client.find()?, model, &alone(&schema.to_string(), brief), 40).and_then(|r| r["titulo"].as_str().map(str::to_owned)),
        Client::Antigravity => planners::antigravity(&client.find()?, &alone(&schema.to_string(), brief), 40).and_then(|r| r["titulo"].as_str().map(str::to_owned)),
        Client::Devin | Client::Cursor | Client::Perplexity => None,
    };
    titles::clean(&said?)
}
/// The rules and the question in one, for who takes no rules apart.
fn alone(schema: &str, brief: &str) -> String { format!("{}\nResponde solo con un objeto JSON que cumpla este esquema, sin usar herramientas ni texto alrededor:\n{schema}\n\nPetición: {brief}", titles::RULES) }
/// It may have been erased or named meanwhile. `seen` is for the one that is before the user: its old name turns into the new one.
fn give(desk: &bruh_core::desk::Desk, id: &str, name: String, seen: bool) {
    desk.edit(id, |c| if !c.named {
        if seen && !c.title.is_empty() && c.title != name { crate::decode::from(id, &c.title); }
        (c.title, c.named) = (name, true);
    });
}
/// The open conversation and the ones at work, as soon as they say something, if they have no name of their own yet. They are
/// asked again with the answer.
pub fn changed(room: &mut Room, cx: &mut Context<Room>) {
    let mut all: Vec<String> = room.desk.read(|s| s.live.keys().cloned().collect());
    if let Some(open) = &room.chat && !all.contains(open) { all.push(open.clone()); }
    for id in all { name(room, id, cx); }
}
fn name(room: &mut Room, id: String, cx: &mut Context<Room>) {
    let tried = room.parts.life.named.get(&id).copied();
    let due = room.desk.read(|s| {
        let c = s.chat(&id).filter(|c| !c.named && c.automation.is_none() && c.aside.is_none())?;
        let client = titles::client(c);
        let step = titles::step(&c.items, tried).filter(|_| !matches!(client, Client::Devin | Client::Cursor | Client::Perplexity))?;
        let model = if c.engine.client == client { c.engine.model.clone() } else { String::new() };
        Some((step, client, model, titles::brief(&c.items, tried.is_some())?))
    });
    let Some((step, client, model, brief)) = due else { return };
    room.parts.life.named.insert(id.clone(), step);
    let desk = room.desk.clone();
    cx.background_executor().spawn(async move { if let Some(name) = ask(client, &model, &brief) { give(&desk, &id, name, true); } }).detach();
}
/// The ones from before there were titles, once ever and one after another.
pub fn old(room: &mut Room, cx: &mut Context<Room>) {
    if std::env::var_os("BRUH_SCRIPT").is_some() { return; }
    let prefs = room.body.prefs.clone();
    if prefs.on("titles.short", false) { return; }
    prefs.set("titles.short", true);
    let due = room.desk.read(|s| titles::old(&s.chats));
    let desk = room.desk.clone();
    cx.background_executor().spawn(async move { for (id, client, model, brief) in due { if let Some(name) = ask(client, &model, &brief) { give(&desk, &id, name, false); } } }).detach();
}
