use std::collections::BTreeMap;

pub type RegistryKey = BTreeMap<String, String>;

pub trait LocalMachine {
    fn open_sub_key(&self, path: &str) -> Result<Option<RegistryKey>, KeyUnreadable>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyUnreadable;

const CURRENT_VERSION: &str = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion";

pub fn hklm_get_string(local_machine: &impl LocalMachine, path: &str, key: &str) -> Option<String> {
    match local_machine.open_sub_key(path) {
        Ok(Some(values)) => values.get(key).cloned(),
        Ok(None) => Some(String::new()),
        Err(KeyUnreadable) => None,
    }
}

pub fn get_windows_version(
    local_machine: &impl LocalMachine,
    is_32_bit: bool,
    system_build_number: i32,
    operating_system: &str,
) -> String {
    let Some(product) = hklm_get_string(local_machine, CURRENT_VERSION, "ProductName") else {
        return operating_system.to_owned();
    };
    let service_pack = hklm_get_string(local_machine, CURRENT_VERSION, "CSDVersion");
    let service_pack = service_pack.map_or_else(String::new, |name| format!(" {name}"));
    let size = if is_32_bit { "32Bit" } else { "64Bit" };
    format!("{product}{service_pack} {size} Build {system_build_number}")
}
