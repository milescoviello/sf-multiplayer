use crate::pattern::is_match;
use crate::{NativeDeviceDriverType, NativeDeviceInfo, NativeDeviceTransportType};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NativeInputDeviceMatcher {
    pub vendor_id: Option<u16>,
    pub product_id: Option<u16>,
    pub version_number: Option<u32>,
    pub driver_type: Option<NativeDeviceDriverType>,
    pub transport_type: Option<NativeDeviceTransportType>,
    pub name_literals: &'static [&'static str],
    pub name_patterns: &'static [&'static str],
}

pub(crate) const fn usb(vendor_id: u16, product_id: u16) -> NativeInputDeviceMatcher {
    let (vendor_id, product_id) = (Some(vendor_id), Some(product_id));
    NativeInputDeviceMatcher { vendor_id, product_id, ..NativeInputDeviceMatcher::ANY }
}

impl NativeInputDeviceMatcher {
    pub const ANY: Self = Self {
        vendor_id: None,
        product_id: None,
        version_number: None,
        driver_type: None,
        transport_type: None,
        name_literals: &[],
        name_patterns: &[],
    };

    pub fn matches(&self, device_info: &NativeDeviceInfo) -> bool {
        let numbers = [
            self.vendor_id.map(|id| id == device_info.vendor_id),
            self.product_id.map(|id| id == device_info.product_id),
            self.version_number.map(|number| number == device_info.version_number),
            self.driver_type.map(|driver| driver == device_info.driver_type),
            self.transport_type.map(|transport| transport == device_info.transport_type),
        ];
        if numbers.contains(&Some(false)) {
            return false;
        }
        if !self.name_literals.is_empty() {
            return self.name_literals.iter().any(|name| name.eq_ignore_ascii_case(&device_info.name));
        }
        if !self.name_patterns.is_empty() {
            return self.name_patterns.iter().any(|pattern| is_match(&device_info.name, pattern));
        }
        numbers.contains(&Some(true))
    }
}
