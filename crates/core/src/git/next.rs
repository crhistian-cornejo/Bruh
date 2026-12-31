//! What is left to do with a branch, from how it stands: the one thing a button offers, and why the others cannot be done.

/// How a folder stands with git, as far as it is known here.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stand {
    /// Nothing in a folder that is at a commit of no branch.
    pub branch: String, pub trunk: String,
    pub files: usize,
    /// Commits the server does not have, and commits it has that are not here.
    pub up: usize, pub down: usize,
    /// Its branch is in the server; there is a server; and it is GitHub.
    pub upstream: bool, pub remote: bool, pub github: bool,
    /// Commits it has over the main branch, and commits the main branch has over it.
    pub ahead: usize, pub over: usize,
    /// What git was left doing half way.
    pub paused: Option<&'static str>,
    /// Its pull request is open.
    pub pull: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Act { Commit, CommitPush, CommitPull, Push, Pull, Sync, Update, Open, Abort }
impl Act {
    /// It writes a commit, so it takes some words.
    pub fn commits(self) -> bool { matches!(self, Act::Commit | Act::CommitPush | Act::CommitPull) }
    /// Something leaves the computer.
    pub fn sends(self) -> bool { matches!(self, Act::CommitPush | Act::CommitPull | Act::Push | Act::Open) }
}
impl Stand {
    fn main(&self) -> bool { self.branch == self.trunk }
    /// What comes next. Nothing when all is where it should be.
    pub fn next(&self) -> Option<Act> {
        if self.paused.is_some() { return Some(Act::Abort); }
        if self.branch.is_empty() { return None; }
        if self.files > 0 {
            // Behind its server it could not go up: first it is kept here.
            return Some(if self.down > 0 || !self.remote { Act::Commit } else if self.pull || self.main() || !self.github { Act::CommitPush } else { Act::CommitPull });
        }
        if self.up > 0 && self.down > 0 && self.upstream { return Some(Act::Sync); }
        if self.down > 0 { return Some(Act::Pull); }
        if self.remote && self.up > 0 { return Some(if self.pull || self.main() || !self.github { Act::Push } else { Act::Open }); }
        if self.github && !self.main() && !self.pull && self.ahead > 0 { return Some(Act::Open); }
        (!self.main() && self.over > 0 && self.ahead > 0).then_some(Act::Update)
    }
    /// Why one of them cannot be done now, or nothing.
    pub fn refuses(&self, act: Act) -> Option<&'static str> {
        if act == Act::Abort { return self.paused.is_none().then(|| t!("No hay nada a medias.")); }
        if self.paused.is_some() { return Some(t!("Termina o cancela antes lo que está a medias.")); }
        if self.branch.is_empty() { return Some(t!("No estás en ninguna rama.")); }
        if act.commits() && self.files == 0 { return Some(t!("No hay cambios que confirmar.")); }
        if act != Act::Commit && act != Act::Update && !self.remote { return Some(t!("El proyecto no tiene un repositorio remoto.")); }
        if act.sends() && self.down > 0 { return Some(t!("El servidor tiene commits que aquí no están: bájalos antes.")); }
        match act {
            Act::Push if self.up == 0 => Some(t!("No hay commits por subir.")),
            Act::Pull if self.down == 0 => Some(t!("Ya tienes lo último.")),
            Act::Pull if self.up > 0 => Some(t!("Hay commits aquí y en el servidor: usa «Sincronizar».")),
            Act::Sync if !(self.up > 0 && self.down > 0) => Some(t!("Tu rama y la del servidor no se han separado.")),
            Act::Sync | Act::Update if self.files > 0 => Some(t!("Confirma antes tus cambios.")),
            Act::Update if self.main() || self.over == 0 => Some(t!("Ya tiene lo último de la rama principal.")),
            Act::Open | Act::CommitPull if self.pull => Some(t!("Su pull request ya está abierta.")),
            Act::Open | Act::CommitPull if !self.github => Some(t!("Solo se abren en GitHub.")),
            Act::Open if self.main() || self.ahead == 0 => Some(t!("No hay commits que llevar a una pull request.")),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn of(change: impl FnOnce(&mut Stand)) -> Stand {
        let mut s = Stand { branch: "bruh/mia".into(), trunk: "main".into(), upstream: true, remote: true, github: true, ..Stand::default() };
        change(&mut s);
        s
    }
    #[test]
    fn one_thing_at_a_time() {
        let next = |change: fn(&mut Stand)| of(change).next();
        assert_eq!(next(|_| ()), None);
        assert_eq!(next(|s| s.files = 2), Some(Act::CommitPull));
        assert_eq!(next(|s| (s.files, s.pull) = (2, true)), Some(Act::CommitPush));
        assert_eq!(next(|s| (s.files, s.branch) = (2, "main".into())), Some(Act::CommitPush));
        assert_eq!(next(|s| (s.files, s.down) = (2, 1)), Some(Act::Commit));
        assert_eq!(next(|s| (s.files, s.remote, s.github) = (2, false, false)), Some(Act::Commit));
        assert_eq!(next(|s| s.down = 1), Some(Act::Pull));
        assert_eq!(next(|s| (s.up, s.down) = (1, 1)), Some(Act::Sync));
        assert_eq!(next(|s| (s.up, s.ahead) = (1, 1)), Some(Act::Open));
        assert_eq!(next(|s| (s.up, s.pull) = (1, true)), Some(Act::Push));
        assert_eq!(next(|s| (s.ahead, s.pull, s.over) = (1, true, 3)), Some(Act::Update));
        assert_eq!(next(|s| s.over = 3), None);
        assert_eq!(next(|s| (s.paused, s.files) = (Some("rebase"), 3)), Some(Act::Abort));
        assert_eq!(next(|s| (s.branch, s.files) = (String::new(), 3)), None);
    }
    #[test]
    fn what_is_offered_can_always_be_done() {
        // Every way a folder may stand.
        for n in 0..(1 << 10) {
            let bit = |b: usize| (n >> b) & 1 == 1;
            let s = of(|s| {
                (s.files, s.up, s.down, s.ahead, s.over) = (usize::from(bit(0)), usize::from(bit(1)), usize::from(bit(2)), usize::from(bit(3)), usize::from(bit(4)));
                (s.upstream, s.remote, s.github, s.pull) = (bit(5), bit(5) || bit(6), (bit(5) || bit(6)) && bit(7), bit(8));
                if bit(9) { s.branch = "main".into(); }
            });
            // Without its place in the server nothing can be missing from it, and what is to go up is over the main one.
            if !s.upstream && s.down > 0 || s.up > 0 && s.ahead == 0 && s.branch != "main" { continue; }
            if let Some(act) = s.next() { assert_eq!(s.refuses(act), None, "{act:?} de {s:?}"); }
        }
    }
}
