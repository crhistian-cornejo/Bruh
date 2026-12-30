//! What an office leaves on the disk, to read it and to search in it: PDF, spreadsheets, documents and slides; and the academic
//! papers there are on the internet (`scholar`) and the databases of the life sciences (`bases`), the only parts that go out. It draws nothing on a window.
#[macro_use]
extern crate bruh_lang;
pub mod bases;
pub mod figures;
pub mod fill;
pub mod fold;
pub mod library;
pub mod office;
pub mod pdf;
pub mod propose;
pub mod review;
pub mod scholar;
pub mod sheet;
pub mod text;
pub mod tools;

pub type Done<T> = Result<T, String>;

use std::path::Path;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// `Text` is what is already words on the disk, and `Words` what has to be taken out of it first.
pub enum Kind { Pdf, Sheet, Words, Slides, Text }
pub fn kind(path: &Path) -> Option<Kind> {
    Some(match path.extension()?.to_string_lossy().to_lowercase().as_str() {
        "pdf" | "pages" | "numbers" | "key" => Kind::Pdf,
        "xlsx" | "xlsm" | "xlsb" | "xls" | "ods" => Kind::Sheet,
        "docx" | "docm" | "odt" | "rtf" | "epub" => Kind::Words,
        "pptx" | "pptm" => Kind::Slides,
        "txt" | "md" | "markdown" | "html" | "htm" | "xhtml" | "csv" | "tsv" => Kind::Text,
        _ => return None,
    })
}
