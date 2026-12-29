use security_framework::{item::{ItemClass, ItemSearchOptions, Limit}, passwords::{PasswordOptions, delete_generic_password, generic_password, set_generic_password_options}};

use crate::Done;

/// `errSecItemNotFound`.
const MISSING: i32 = -25300;

pub fn has(service: &str, name: &str) -> bool {
    ItemSearchOptions::new().class(ItemClass::generic_password()).service(service).account(name).load_attributes(true).limit(Limit::Max(1)).search().is_ok_and(|found| !found.is_empty())
}
pub fn read(service: &str, name: &str) -> Option<String> {
    let value = String::from_utf8(generic_password(PasswordOptions::new_generic_password(service, name)).ok()?).ok()?;
    // Saved again by this version, it opens without asking from now on.
    let _ = save(service, name, Some(&value));
    Some(value)
}
pub fn save(service: &str, name: &str, value: Option<&str>) -> Done<()> {
    let gone = delete_generic_password(service, name);
    let Some(value) = value else { return match gone { Err(e) if e.code() != MISSING => Err(t!("El llavero no quitó la clave.").into()), _ => Ok(()) } };
    let mut item = PasswordOptions::new_generic_password(service, name);
    item.set_label(&format!("Bruh · {name}"));
    set_generic_password_options(value.as_bytes(), item).map_err(|_| t!("El llavero no guardó la clave.").into())
}
