use objc2_service_management::{SMAppService, SMAppServiceStatus};

use crate::{Done, login::Login};

pub fn state() -> Login {
    match unsafe { SMAppService::mainAppService().status() } { SMAppServiceStatus::Enabled => Login::On, SMAppServiceStatus::RequiresApproval => Login::Waiting, _ => Login::Off }
}
pub fn set(on: bool) -> Done<()> {
    unsafe {
        let service = SMAppService::mainAppService();
        let done = if on { service.registerAndReturnError() } else { service.unregisterAndReturnError() };
        if (on && done.is_err()) || service.status() == SMAppServiceStatus::RequiresApproval { SMAppService::openSystemSettingsLoginItems() }
        done.map_err(|_| t!("El Mac no lo cambió. Hazlo en Ajustes del Sistema → General → Ítems de inicio.").into())
    }
}
