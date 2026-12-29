use windows::{Win32::Security::Credentials::*, core::{HSTRING, PWSTR}};

use crate::Done;

/// ERROR_NOT_FOUND.
const MISSING: windows::core::HRESULT = windows::core::HRESULT(0x8007_0490_u32 as i32);
/// The most Windows keeps in one.
const MOST: usize = CRED_MAX_CREDENTIAL_BLOB_SIZE as usize;

fn target(service: &str, name: &str) -> HSTRING { HSTRING::from(format!("{service}/{name}")) }

pub fn has(service: &str, name: &str) -> bool { read(service, name).is_some() }
pub fn read(service: &str, name: &str) -> Option<String> {
    unsafe {
        let mut found = std::ptr::null_mut();
        CredReadW(&target(service, name), CRED_TYPE_GENERIC, None, &mut found).ok()?;
        let (data, size) = ((*found).CredentialBlob, (*found).CredentialBlobSize as usize);
        let value = if data.is_null() { Some(String::new()) } else { String::from_utf8(std::slice::from_raw_parts(data, size).to_vec()).ok() };
        CredFree(found.cast());
        value
    }
}
pub fn save(service: &str, name: &str, value: Option<&str>) -> Done<()> {
    let (place, user, note) = (target(service, name), HSTRING::from(name), HSTRING::from(format!("Bruh · {name}")));
    let Some(value) = value else {
        return match unsafe { CredDeleteW(&place, CRED_TYPE_GENERIC, None) } { Err(e) if e.code() != MISSING => Err(t!("Windows no quitó la clave.").into()), _ => Ok(()) };
    };
    if value.len() > MOST { return Err(t!("La clave es más larga de lo que Windows guarda.").into()) }
    let mut data = value.as_bytes().to_vec();
    // It stays in this computer: it does not travel with the profile of the user.
    let row = CREDENTIALW {
        Type: CRED_TYPE_GENERIC, TargetName: PWSTR(place.as_ptr().cast_mut()), Comment: PWSTR(note.as_ptr().cast_mut()), UserName: PWSTR(user.as_ptr().cast_mut()),
        CredentialBlobSize: data.len() as u32, CredentialBlob: data.as_mut_ptr(), Persist: CRED_PERSIST_LOCAL_MACHINE, ..Default::default()
    };
    unsafe { CredWriteW(&row, 0) }.map_err(|_| t!("Windows no guardó la clave.").into())
}
