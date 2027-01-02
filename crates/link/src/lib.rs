//! The line between the computer and the phone. QUIC with TLS 1.3 where each end proves who it is with its own key, so there is
//! no account, no password and nobody in between who can read it: on different networks a server of the user's own passes the
//! sealed packets (`relay`). The computer uses `host`; the phone, `phone` through the C door in `ffi`.
//! What they say to each other is in `words`.
#[macro_use]
extern crate bruh_lang;
pub mod ffi;
pub mod host;
pub mod identity;
pub mod invite;
pub mod peer;
pub mod phone;
pub mod relay;
#[cfg(test)]
mod tests;
mod tls;
mod wire;
pub mod words;

pub use host::{Desk, Host, Invitation, Options};
pub use identity::Identity;
pub use peer::{Peer, PeerPool};
pub use words::{Access, Ask, Capabilities, ClaimInfo, Device, DeviceKind, Health, Origin, Page, Permit, Reason, State, Update};

pub type Done<T> = Result<T, String>;
/// Where the computer listens unless told otherwise.
pub const PORT: u16 = 38426;
pub(crate) const ALPN: &[u8] = b"bruh-link/1";
/// The name both ends give to TLS. Who is who is decided by the key, never by this.
pub(crate) const NAME: &str = "bruh.local";

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs()
}
