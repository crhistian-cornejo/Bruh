//! Ways through an app that already worked. The same question the next time needs no model at all.
use crate::{keep, sight};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Route {
    pub app: String,
    pub question: String,
    pub steps: Vec<String>,
    /// Milliseconds since 1970.
    pub used: u64,
}
const LIMIT: usize = 150;
pub struct Routes {
    file: Option<PathBuf>,
    all: Mutex<Vec<Route>>,
}
/// Both questions have to share what matters, in either direction.
pub(crate) fn alike(one: &str, two: &str) -> bool {
    sight::score(one, two).min(sight::score(two, one)) >= 72
}

impl Routes {
    pub fn new(file: Option<PathBuf>) -> Self {
        let all = Mutex::new(file.as_deref().map(keep::read).unwrap_or_default());
        Self { file, all }
    }
    fn change(&self, work: impl FnOnce(&mut Vec<Route>)) {
        let mut all = self.all.lock().unwrap();
        work(&mut all);
        all.sort_by_key(|r| std::cmp::Reverse(r.used));
        all.truncate(LIMIT);
        if let Some(file) = &self.file {
            keep::write(file, &*all);
        }
    }
    pub fn all(&self) -> Vec<Route> {
        self.all.lock().unwrap().clone()
    }
    pub fn find(&self, question: &str, app: &str) -> Option<Route> {
        self.all().into_iter().filter(|r| r.app == app && alike(&r.question, question)).max_by_key(|r| sight::score(question, &r.question))
    }
    pub fn keep(&self, question: &str, app: &str, steps: &[String]) {
        let steps: Vec<String> = steps.iter().map(|s| sight::cut(s, 80).to_owned()).filter(|s| !s.is_empty()).collect();
        if app.is_empty() || steps.is_empty() || steps.len() > 9 {
            return;
        }
        let used = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_millis() as u64);
        self.change(|all| {
            all.retain(|r| !(r.app == app && alike(&r.question, question)));
            all.push(Route { app: app.into(), question: sight::cut(question, 200).into(), steps, used });
        });
    }
    /// The app changed and the way no longer works.
    pub fn forget(&self, question: &str, app: &str) {
        self.change(|all| all.retain(|r| !(r.app == app && alike(&r.question, question))));
    }
    pub fn clear(&self) {
        self.change(Vec::clear);
    }
}
