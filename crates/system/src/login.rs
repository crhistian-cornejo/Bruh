//! Bruh among the apps that open with the computer.
use crate::Done;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Login { On, Off, /** The user has to allow it in the settings of the system. */ Waiting }

pub fn state() -> Login { crate::os::login::state() }
/// When the system asks the user, its settings open.
pub fn set(on: bool) -> Done<Login> { crate::os::login::set(on)?; Ok(state()) }

#[cfg(test)]
mod tests {
    /// It only looks: what is on this computer stays as it is.
    #[test]
    fn a_test_is_not_there() { assert_ne!(super::state(), super::Login::On) }
}
