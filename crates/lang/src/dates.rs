//! The names of days and months, and how a date is written in each language.
use super::{Lang, now};

const DAYS: [[&str; 7]; 3] = [["lunes", "martes", "miércoles", "jueves", "viernes", "sábado", "domingo"],
    ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"], ["星期一", "星期二", "星期三", "星期四", "星期五", "星期六", "星期日"]];
const SHORT_DAYS: [[&str; 7]; 3] = [["lun", "mar", "mié", "jue", "vie", "sáb", "dom"],
    ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"], ["周一", "周二", "周三", "周四", "周五", "周六", "周日"]];
const MONTHS: [[&str; 12]; 2] = [["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"],
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]];
const SHORT_MONTHS: [[&str; 12]; 2] = [["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sept", "oct", "nov", "dic"],
    ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]];

/// Days are counted from Monday as 0; months, from January as 1.
pub fn weekday(day: usize) -> &'static str { DAYS[now() as usize][day % 7] }
pub fn weekday_short(day: usize) -> &'static str { SHORT_DAYS[now() as usize][day % 7] }
pub fn month(month: u32) -> String { let i = (month as usize + 11) % 12; if now() == Lang::Zh { format!("{month}月") } else { MONTHS[now() as usize][i].into() } }
pub fn month_short(month: u32) -> String { let i = (month as usize + 11) % 12; if now() == Lang::Zh { format!("{month}月") } else { SHORT_MONTHS[now() as usize][i].into() } }
/// «3 ene», «Jan 3», «1月3日».
pub fn day_month(day: u32, month: u32) -> String {
    match now() { Lang::Es => format!("{day} {}", month_short(month)), Lang::En => format!("{} {day}", month_short(month)), Lang::Zh => format!("{month}月{day}日") }
}
/// «3 de enero», «January 3», «1月3日».
pub fn day_month_long(day: u32, of: u32) -> String {
    match now() { Lang::Es => format!("{day} de {}", month(of)), Lang::En => format!("{} {day}", month(of)), Lang::Zh => format!("{of}月{day}日") }
}
