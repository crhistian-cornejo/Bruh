//! Who uses this computer: the name and the picture of their account, the ones the system shows at its own door. They do not leave it.

/// The name, and the picture as a square PNG if the account has one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Owner { pub name: String, pub picture: Option<Vec<u8>> }

/// How big the picture is kept: enough for the largest place it is shown, on a dense screen.
const SIDE: u32 = 128;

impl Owner {
    /// Reads the account. It takes some milliseconds: not in the thread that draws.
    pub fn read() -> Owner {
        let name = this::name().map(|n| n.trim().to_owned()).filter(|n| !n.is_empty())
            .or_else(|| std::env::var(if cfg!(windows) { "USERNAME" } else { "USER" }).ok()).unwrap_or_default();
        Owner { name, picture: this::picture().and_then(|p| square(&p)) }
    }
    /// What one calls them: the first word of the name.
    pub fn first(&self) -> &str { self.name.split_whitespace().next().unwrap_or("") }
}
/// The greeting of that hour of the day.
pub fn greeting(hour: u32) -> &'static str { match hour { 5..=11 => t!("Buenos días"), 12..=18 => t!("Buenas tardes"), _ => t!("Buenas noches") } }

/// The middle of a picture, small and as PNG.
fn square(bytes: &[u8]) -> Option<Vec<u8>> {
    let whole = image::load_from_memory(bytes).ok()?;
    let mut out = std::io::Cursor::new(Vec::new());
    whole.resize_to_fill(SIDE, SIDE, image::imageops::FilterType::Lanczos3).to_rgba8().write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

#[cfg(target_os = "macos")]
mod this {
    use objc2::{class, msg_send, rc::{Retained, autoreleasepool}, runtime::AnyObject};
    use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSImage};
    use objc2_foundation::{NSDictionary, NSFullUserName};

    #[link(name = "Collaboration", kind = "framework")]
    unsafe extern "C" {}

    pub fn name() -> Option<String> { Some(NSFullUserName().to_string()) }
    pub fn picture() -> Option<Vec<u8>> {
        autoreleasepool(|_| {
            // SAFETY: both classes are of Collaboration, linked above, and each answer is checked before it is used.
            let image: Retained<NSImage> = unsafe {
                let here: *mut AnyObject = msg_send![class!(CBIdentityAuthority), localIdentityAuthority];
                let me: Option<Retained<AnyObject>> = msg_send![class!(CBUserIdentity), userIdentityWithPosixUID: libc::getuid(), authority: here];
                let image: Option<Retained<NSImage>> = msg_send![&*me?, image];
                image?
            };
            let rep = NSBitmapImageRep::imageRepWithData(&*image.TIFFRepresentation()?)?;
            // SAFETY: no properties are given.
            unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }.map(|d| d.to_vec())
        })
    }
}

#[cfg(windows)]
mod this {
    use windows::{Win32::{
        Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree}, NetworkManagement::NetManagement::{NetApiBufferFree, NetUserGetInfo, USER_INFO_10},
        Security::{Authentication::Identity::{GetUserNameExW, NameDisplay}, Authorization::ConvertSidToStringSidW, GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser},
        System::{Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW}, Threading::{GetCurrentProcess, OpenProcessToken}},
    }, core::{HSTRING, PCWSTR, PWSTR}};

    pub fn name() -> Option<String> { shown().or_else(kept) }
    /// The one of an account of a company.
    fn shown() -> Option<String> {
        let (mut room, mut n) = ([0u16; 256], 256u32);
        // SAFETY: the room is as long as it says.
        unsafe { GetUserNameExW(NameDisplay, Some(PWSTR(room.as_mut_ptr())), &mut n) }.then(|| String::from_utf16_lossy(&room[..(n as usize).min(room.len())])).filter(|n| !n.trim().is_empty())
    }
    /// The one of an account of this computer, or of Microsoft.
    fn kept() -> Option<String> {
        let user = HSTRING::from(std::env::var("USERNAME").ok()?);
        let mut data: *mut u8 = std::ptr::null_mut();
        // SAFETY: level 10 answers with a `USER_INFO_10`, which is freed after its name is copied.
        unsafe {
            if NetUserGetInfo(PCWSTR::null(), &user, 10, &mut data) != 0 || data.is_null() { return None; }
            let name = (*data.cast::<USER_INFO_10>()).usri10_full_name;
            let name = if name.is_null() { None } else { name.to_string().ok() };
            NetApiBufferFree(Some(data.cast()));
            name.filter(|n| !n.trim().is_empty())
        }
    }
    /// Windows keeps where the pictures of each account are under its identifier.
    pub fn picture() -> Option<Vec<u8>> {
        let key = HSTRING::from(format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\AccountPicture\Users\{}", sid()?));
        ["Image240", "Image448", "Image208", "Image192", "Image96"].into_iter().find_map(|size| std::fs::read(text(&key, size)?).ok())
    }
    fn text(key: &HSTRING, value: &str) -> Option<String> {
        let (mut room, mut size) = ([0u16; 1024], 2048u32);
        // SAFETY: the size is the one of the room, in bytes.
        unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key, &HSTRING::from(value), RRF_RT_REG_SZ, None, Some(room.as_mut_ptr().cast()), Some(&mut size)) }.is_ok()
            .then(|| String::from_utf16_lossy(&room[..size as usize / 2]).trim_end_matches('\0').to_owned())
    }
    fn sid() -> Option<String> {
        // SAFETY: the room is aligned and large enough for the user of a token, and what the system gives is closed or freed.
        unsafe {
            let mut token = HANDLE::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).ok()?;
            let (mut room, mut size) = ([0u64; 32], 0u32);
            let read = GetTokenInformation(token, TokenUser, Some(room.as_mut_ptr().cast()), 256, &mut size);
            let _ = CloseHandle(token);
            read.ok()?;
            let mut words = PWSTR::null();
            ConvertSidToStringSidW((*room.as_ptr().cast::<TOKEN_USER>()).User.Sid, &mut words).ok()?;
            let sid = words.to_string().ok();
            LocalFree(Some(HLOCAL(words.0.cast())));
            sid
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_hours() { assert_eq!([4, 5, 11, 12, 18, 19, 0].map(greeting), ["Buenas noches", "Buenos días", "Buenos días", "Buenas tardes", "Buenas tardes", "Buenas noches", "Buenas noches"]); }
    #[test]
    fn how_one_calls_them() {
        let named = |n: &str| Owner { name: n.into(), picture: None };
        assert_eq!((named("Ada Lovelace").first(), named("ada").first(), named("").first()), ("Ada", "ada", ""));
    }
    #[test]
    fn any_picture_ends_square() {
        let mut wide = std::io::Cursor::new(Vec::new());
        image::RgbImage::new(300, 100).write_to(&mut wide, image::ImageFormat::Jpeg).unwrap();
        let small = image::load_from_memory(&square(wide.get_ref()).unwrap()).unwrap();
        assert_eq!((small.width(), small.height()), (SIDE, SIDE));
        assert!(square(b"no").is_none());
    }
    /// The account may have no picture (the machines that test have none), but always a name.
    #[test]
    fn the_account_has_a_name() { assert!(!Owner::read().name.is_empty()); }
}
