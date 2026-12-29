//! «Bruh Ciencia»: how the user wants the papers and their references, kept so that nobody asks it again, and when it is worth
//! offering. It decides without calling a model.
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Science {
    pub on: bool,
    /// «Ahora no»: it is not offered again. It stays in the list of «@».
    pub later: bool,
    /// The name of a style, as the tools of the papers take it.
    pub style: String,
    pub only_free: bool,
    /// The databases of the life sciences: only for whom wants them.
    pub bases: bool,
}
impl Default for Science { fn default() -> Science { Science { on: false, later: false, style: "APA 7".into(), only_free: true, bases: false } } }
impl Science {
    /// Whether what is asked is of what it does.
    pub fn fits(&self, asked: &str) -> bool { self.on && (asks(asked) || self.bases && lives(asked)) }
    /// What the model is told, so that it does not ask what is already chosen.
    pub fn hint(&self) -> String {
        let mut said = format!("El usuario tiene activado Bruh Ciencia: referencias en {} y {}. Usa esos valores en find_papers, find_similar y cite_papers sin preguntárselos, salvo que en su mensaje pida otros. Si pide trabajos parecidos a un documento, usa find_similar con su ruta. Las gráficas con datos de un archivo se hacen con make_figure. Cada dato que saques de un documento lleva su cita con el enlace de doc_search o doc_read: Bruh comprueba que la frase y la cifra estén en esa página.",
            self.style, if self.only_free { "solo papers gratuitos (only_free true)" } else { "también los de pago (only_free false)" });
        if self.bases { said += " Tiene activadas las bases de ciencias de la vida: lo que afirmes de una proteína, un gen, un fármaco, una molécula, una estructura o un ensayo clínico sale de search_science y se cita con el enlace de su ficha, no de memoria."; }
        said
    }
}

/// Words nobody uses but for academic work. Written without accents, as `fold` leaves them. «Paper» alone, in English, is a sheet.
static ACADEMIC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(papers|(un|el|este|ese|otro|algun|mi|del|al|research|scientific|academic|journal|this) paper|tesis|tesina|thesis|dissertation|articulos? (cientificos?|academicos?|de investigacion)|scientific articles?|journal articles?|estado del arte|revision (bibliografica|sistematica|de (la )?literatura)|(literature|systematic) review|bibliografia|bibliography|referencias bibliograficas|arxiv|pubmed|google scholar|(citas?|citar|referencias|normas?|formato|cite|references) (en |in )?(formato )?(apa|mla|ieee|vancouver|harvard|chicago))\b|论文|文献").expect("written here"));
pub fn asks(text: &str) -> bool { ACADEMIC.is_match(&crate::intent::fold(text)) }
/// What the databases of the life sciences know of. «Gen» and «proteína» are also of a kitchen: the hint does no harm there.
static LIFE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(proteinas?|proteins?|gen|genes?|genoma|genome|genomic[ao]s?|farmacos?|drugs?|moleculas?|molecules?|compuestos? quimicos?|enzimas?|enzymes?|ensayos? clinicos?|clinical trials?|uniprot|pubchem|chembl|ensembl|opentargets|open targets|mutacion(es)?|mutations?)\b|蛋白|基因|药物|临床试验").expect("written here"));
pub fn lives(text: &str) -> bool { LIFE.is_match(&crate::intent::fold(text)) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn academic_work_is_told_from_the_rest() {
        for yes in ["BUSCAME MAS PAPERS SIMILARES", "Ayúdame con mi tesis", "resume este paper", "artículos científicos sobre el sueño", "Necesito el estado del arte", "ponlo en formato APA", "Find research papers on sleep", "write a literature review", "帮我找论文"] { assert!(asks(yes), "{yes}"); }
        for no in ["Hazme un póster", "print it on paper", "wallpapers bonitos", "síntesis de la reunión", "state of the art phone", "un viaje a Chicago", "referencias de diseño", ""] { assert!(!asks(no), "{no}"); }
    }
    #[test]
    fn what_is_of_the_life_sciences_is_told() {
        for yes in ["¿Qué hace el gen BRCA1?", "ensayos clínicos de metformina", "What is this protein?", "临床试验"] { assert!(lives(yes), "{yes}"); }
        for no in ["un plan general", "genera un informe", "hazme un genérico"] { assert!(!lives(no), "{no}"); }
        assert!(!Science::default().hint().contains("search_science") && Science { bases: true, ..Science::default() }.hint().contains("search_science"));
    }
    #[test]
    fn what_was_kept_before_is_still_read() {
        assert_eq!(serde_json::from_str::<Science>("{}").unwrap(), Science::default());
        assert!(!serde_json::from_str::<crate::desk::Prefs>("{}").unwrap().science.on);
        assert!(Science { only_free: false, style: "IEEE".into(), ..Science::default() }.hint().contains("IEEE y también los de pago"));
    }
}
