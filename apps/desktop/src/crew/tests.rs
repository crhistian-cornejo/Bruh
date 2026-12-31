use super::{bits::clock, doing_word, mention, model_name, rail, summary};
use bruh_core::{crew::Profile, model::Client};

#[test]
fn the_pinned_ones_are_the_first_until_the_user_picks() {
    let all: Vec<String> = ["a", "b", "c", "d"].map(String::from).into();
    assert_eq!(rail::pinned(None, &all), ["a", "b", "c"]);
    // With the three places taken, the last one leaves its own to the new one.
    assert_eq!(rail::toggled("d", None, &all), ["a", "b", "d"]);
    let saved: Vec<String> = ["b", "gone"].map(String::from).into();
    assert_eq!(rail::pinned(Some(&saved), &all), ["b"]);
    assert_eq!(rail::toggled("b", Some(&saved), &all), Vec::<String>::new());
    assert_eq!(rail::first_line("\n**Tres** acuerdos: `salir`.\notra"), "Tres acuerdos: salir.");
}

#[test]
fn an_at_word_at_the_end_asks_for_agents() {
    assert_eq!((mention::token("@"), mention::token("dile a @re"), mention::token("a@b"), mention::token("@re ")), (Some(""), Some("re"), None, None));
    assert_eq!(mention::chosen("dile a @re", "revisor"), "dile a @revisor ");
    assert_eq!(mention::chosen("hola", "revisor"), "hola @revisor ");
    let names: Vec<String> = ["revisor", "portadas", "correo", "Previsión"].map(String::from).into();
    assert_eq!(mention::search("", &names), [0, 1, 2, 3]);
    // The ones that start with it first, then the ones that only hold it.
    assert_eq!(mention::search("re", &names), [0, 2, 3]);
    // One wrong letter still finds it, when nothing else does.
    assert_eq!(mention::search("revidor", &names), [0]);
    assert_eq!(mention::search("zzzz", &names), Vec::<usize>::new());
}

#[test]
fn what_an_agent_runs_on_is_said_in_a_line() {
    assert_eq!(model_name(Client::Claude, ""), "Claude · Automático");
    assert!(model_name(Client::Claude, "claude-opus-5-6").starts_with("Claude "));
    assert_eq!(doing_word("Ejecutando comandos"), "Ejecutando");
    assert_eq!(doing_word("Pensando"), "Pensando");
    let line = summary(&Profile { can_edit: false, effort: "high".into(), folder: Some("/a/cometa".into()), ..Profile::default() });
    assert!(line.ends_with("Alto · #cometa · Solo lectura"), "{line}");
}

#[test]
fn a_time_gone_is_said_as_a_clock() { assert_eq!(clock(67.4), "1:07"); }

#[test]
fn the_answer_is_not_a_second_step() {
    use bruh_core::model::{Kind, Step};
    let note = |s: &str| Step { kind: Kind::Note, detail: s.into(), ..Step::default() };
    let work = Step { kind: Kind::Command, detail: "swift test".into(), failed: true, ..Step::default() };
    let steps = [note("Reviso la pausa."), work.clone(), note("Hecho.")];
    assert_eq!(super::chat::activity(&steps, "Hecho.\n\n_Actualicé mi alma._"), [note("Reviso la pausa."), work.clone()]);
    assert_eq!(super::chat::activity(&steps, "Reviso la pausa.\n\nHecho."), [work]);
    assert!(super::chat::activity(&[note("Hecho.")], "Hecho.").is_empty());
}
#[test]
fn the_apps_of_an_agent_are_named_in_a_line() {
    use super::form::apps_title;
    let mut p = Profile::default();
    assert_eq!(apps_title(&p, &[]), "Según su función");
    p.apps = Some(vec![]);
    assert_eq!(apps_title(&p, &[]), "Ninguna");
    p.apps = Some(vec!["a".into()]);
    assert_eq!((apps_title(&p, &[]), apps_title(&p, &["Gmail".into()]), apps_title(&p, &["a".into(), "b".into(), "c".into()])), ("1 sin conectar".into(), "Gmail".into(), "3 apps".into()));
    p.all_apps = true;
    assert_eq!(apps_title(&p, &[]), "Todas");
}
#[test]
fn the_skills_of_an_agent_are_named_in_a_line() {
    use super::form::skills_title;
    let mut p = Profile::default();
    assert_eq!(skills_title(&p, &["earshot".into()]), "Según su función");
    p.skills = Some(vec![]);
    assert_eq!(skills_title(&p, &[]), "Ninguna");
    p.skills = Some(vec!["a".into()]);
    assert_eq!((skills_title(&p, &[]), skills_title(&p, &["a".into()]), skills_title(&p, &["a".into(), "b".into(), "c".into()])), ("1 sin instalar".into(), "a".into(), "3 skills".into()));
}

#[test]
fn a_standalone_reaction_already_on_the_question_needs_no_second_row() {
    use bruh_core::{model::Item, reply::Reaction};
    let mut item = Item { text: "👋".into(), agent: "Revisor".into(), ..Item::default() };
    let reactions = [Reaction { by: "Revisor".into(), emoji: "👋".into(), told: false }];
    assert!(super::chat::only_reaction(&item, &reactions));
    assert!(!super::chat::only_reaction(&item, &[]));
    item.files.push("hola.webp".into());
    assert!(!super::chat::only_reaction(&item, &reactions));
}
#[test]
fn an_agent_in_the_field_is_one_piece_and_leaves_the_others() {
    use gpui_component::input::{InlineToken, InputContent};
    let old = InputContent::new("@revisor mira voz.rs").with_token(14..20, InlineToken::new("file", "voz.rs")).unwrap();
    let pieces = |c: &InputContent| c.tokens().iter().map(|t| (t.token().id().to_string(), t.token().text().to_string(), t.token().label().to_string())).collect::<Vec<_>>();
    let file = ("file".to_owned(), "voz.rs".to_owned(), "voz.rs".to_owned());
    let now = mention::pieced(&old, [(0..8, "agent 3".to_owned())].into_iter());
    // What is sent keeps its «@»; what is read does not.
    assert_eq!((now.text(), pieces(&now)), (old.text(), vec![("agent 3".into(), "@revisor".into(), "revisor".into()), file.clone()]));
    assert_eq!(pieces(&mention::pieced(&now, std::iter::empty())), [file]);
}
