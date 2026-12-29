use crate::{NativeDeviceDriverType, NativeDeviceTransportType};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NativeDeviceInfo {
    pub name: String,
    pub location: String,
    pub serial_number: String,
    pub vendor_id: u16,
    pub product_id: u16,
    pub version_number: u32,
    pub driver_type: NativeDeviceDriverType,
    pub transport_type: NativeDeviceTransportType,
    pub num_buttons: u32,
    pub num_analogs: u32,
}

impl NativeDeviceInfo {
    pub fn has_same_vendor_id(&self, device_info: &Self) -> bool {
        self.vendor_id == device_info.vendor_id
    }

    pub fn has_same_product_id(&self, device_info: &Self) -> bool {
        self.product_id == device_info.product_id
    }

    pub fn has_same_version_number(&self, device_info: &Self) -> bool {
        self.version_number == device_info.version_number
    }

    pub fn has_same_location(&self, device_info: &Self) -> bool {
        !self.location.is_empty() && self.location == device_info.location
    }

    pub fn has_same_serial_number(&self, device_info: &Self) -> bool {
        !self.serial_number.is_empty() && self.serial_number == device_info.serial_number
    }
}
