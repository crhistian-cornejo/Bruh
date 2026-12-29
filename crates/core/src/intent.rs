//! What a message asks for, decided without calling a model.
use regex::Regex;
use std::sync::LazyLock;

/// Without accents nor capitals, as Spanish is compared.
pub fn fold(text: &str) -> String {
    text.to_lowercase().chars().map(|c| match c { 'á' | 'à' | 'ä' | 'â' => 'a', 'é' | 'è' | 'ë' | 'ê' => 'e', 'í' | 'ì' | 'ï' | 'î' => 'i', 'ó' | 'ò' | 'ö' | 'ô' => 'o', 'ú' | 'ù' | 'ü' | 'û' => 'u', 'ñ' => 'n', c => c }).collect::<String>().trim().to_owned()
}
macro_rules! rule {
    ($name:ident, $pattern:expr) => { static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pattern).expect("written here")); };
}
rule!(NOT_TO, r"\b(no|sin) (cambi|modifi|toc|toqu|edit|borr|escrib)\w*");
rule!(ONLY_LOOK, r"^(solo|solamente|only) (revis|lee|mir|expli|dime|analiz|read|check)\w*");
rule!(ORDER, r"\b((edit|cre|escrib|guard|actualiz|corr[ie]g|agreg|anad|modifi[cq]|implement|reemplaz|arregl|cambi|quit|borr|elimin|muev|mov|renombr|refactoriz|optimiz|orden|mejor|limpi|reescrib|integr|instal|migr|traduc|traduzc|conviert|convert|aplic|apliq|ajust|termin|complet|resuelv|resolv|repar|gener|compil|ejecut|prueb|prob)(a|e|ar|er|ir|alo|ala|alos|alas|elo|ela|elos|elas|ame|eme|arlo|arla|erlo|irlo|as|es|emos|amos)|haz(lo|la|me|los|las)?|pon(lo|la|le|me)?|corre|sube|deja(lo|la)?|fix|create|write|edit|implement|add|remove|delete|rename|refactor|update|change|move|run|build|install)\b");
rule!(ASKS, r"^[¿(\s]*(como|que|por que|porque|cual|cuales|donde|cuando|cuanto|cuantos|quien|explica\w*|dime|what|why|how|where|which)\b");
rule!(AND_DO, r"(,|;|\.|\?|\n| y| luego) *(y |luego |despues )?(corrigelo|arreglalo|cambialo|hazlo|aplicalo|corrige|arregla|aplica|cambia|implementa)\b");
rule!(GO_ON, r"^(si|ok|okay|dale|adelante|continua|sigue|procede|perfecto|listo|de acuerdo|yes|go)\b");

rule!(ALONE, r"\b(sin agentes|sin delegar|no delegues|responde tu|hazlo tu|do not delegate)\b");
rule!(HAND_OUT, r"\b(delega|delegar a|pide a un agente|usa (?:varios |dos |tres |un )?(?:sub)?agentes?|en paralelo|subagents?|delegate to)\b");
rule!(SEVERAL, r"\b(y luego|despues|ademas|por otro lado|por separado|and then)\b|\n\s*(?:[-*]|[2-9][.)]) ");

/// Whether a request is worth sharing out among several models (`Brain+Intent.needsPlan`): it says so, or it is long and
/// has more than one part.
pub fn needs_plan(request: &str) -> bool {
    let s = fold(request);
    if ALONE.is_match(&s) { return false; }
    HAND_OUT.is_match(&s) || SEVERAL.is_match(&s) && s.chars().count() > 900
}

/// Whether a message asks to change files. `before` tells if the last turn here could.
pub fn edits(request: &str, before: bool) -> bool {
    let s = fold(request);
    if NOT_TO.is_match(&s) || ONLY_LOOK.is_match(&s) { return false; }
    // «¿Cómo creo…?» asks for an explanation. «¿Puedes crear…?» asks for the work.
    if ASKS.is_match(&s) { return AND_DO.is_match(&s); }
    if ORDER.is_match(&s) || GO_ON.is_match(&s) && s.chars().count() < 80 { return true; }
    // While working on a project, a follow-up belongs to the same work.
    before && !s.ends_with('?')
}

#[cfg(test)]
mod tests {
    use super::{edits, needs_plan};
    #[test]
    fn what_is_worth_sharing_out() {
        let long = "Revisa el menú y luego la barra. ".repeat(40);
        for yes in ["Delega la revisión", "hazlo en paralelo", "usa dos subagentes", "Delégalo y delega el resto", &long] { assert!(needs_plan(yes), "{yes}"); }
        for no in ["Arregla el menú y luego la barra", "Delega esto, pero responde tú", "No delegues nada en paralelo", &"una sola cosa muy larga ".repeat(60)] { assert!(!needs_plan(no), "{no}"); }
    }
    #[test]
    fn what_asks_for_changes() {
        for yes in ["Arregla el error del menú", "¿Puedes crear un archivo?", "escribe uno.txt DOS", "sí, dale", "¿Por qué falla? y arréglalo", "ejecuta cargo test"] { assert!(edits(yes, false), "{yes}"); }
        for no in ["¿Cómo creo un archivo?", "Explícame qué hace esto", "No cambies nada, solo dime", "solo revisa el código", "¿qué hay aquí?"] { assert!(!edits(no, false), "{no}"); }
        assert!(edits("también el pie", true) && !edits("también el pie", false) && !edits("¿y el pie?", true));
    }
}
