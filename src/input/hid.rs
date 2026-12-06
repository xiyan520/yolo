//! Shared HID enumeration for the GVInput and ExternalHid backends.
//!
//! Mirrors the reference `Describe()` walk: SetupAPI enumerates the HID class,
//! every interface is opened once to read `HIDD_ATTRIBUTES` and `HIDP_CAPS`,
//! then the caller filters by VID/PID/usage.


use windows::core::PCWSTR;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
    SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT,
    SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
};
use windows::Win32::Devices::HumanInterfaceDevice::{
    HidD_FreePreparsedData, HidD_GetAttributes, HidD_GetHidGuid, HidD_GetPreparsedData,
    HidP_GetCaps, HIDD_ATTRIBUTES, HIDP_CAPS, HIDP_STATUS_SUCCESS,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};

pub(super) struct HidDevice {
    pub path: String,
    pub vid: u16,
    pub pid: u16,
    pub usage_page: u16,
    pub usage: u16,
    pub out_len: u16,
    pub feature_len: u16,
}

pub(super) fn open(path: &str, access: u32) -> Option<HANDLE> {
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            access,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
    }
    .ok()
}

pub(super) fn enumerate() -> Vec<HidDevice> {
    let mut out = Vec::new();
    let guid = unsafe { HidD_GetHidGuid() };
    let set = unsafe {
        SetupDiGetClassDevsW(
            Some(&guid),
            PCWSTR::null(),
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )
    };
    let Ok(set) = set else {
        return out;
    };
    let mut index = 0u32;
    loop {
        let mut data: SP_DEVICE_INTERFACE_DATA = unsafe { std::mem::zeroed() };
        data.cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
        if unsafe { SetupDiEnumDeviceInterfaces(set, None, &guid, index, &mut data) }.is_err() {
            break;
        }
        index += 1;
        if let Some(path) = interface_path(set, &data) {
            if let Some(device) = describe(&path) {
                out.push(device);
            }
        }
    }
    let _ = unsafe { SetupDiDestroyDeviceInfoList(set) };
    out
}

fn interface_path(
    set: windows::Win32::Devices::DeviceAndDriverInstallation::HDEVINFO,
    data: &SP_DEVICE_INTERFACE_DATA,
) -> Option<String> {
    let mut required = 0u32;
    let _ = unsafe {
        SetupDiGetDeviceInterfaceDetailW(set, data, None, 0, Some(&mut required), None)
    };
    if required == 0 {
        return None;
    }
    let mut buffer = vec![0u8; required as usize];
    let pointer = buffer.as_mut_ptr();
    // cbSize is 6 on x86 and 8 on x64 (offset of DevicePath is 4).
    let detail_cb_size = if cfg!(target_pointer_width = "64") { 8 } else { 6 };
    unsafe { (pointer as *mut u32).write(detail_cb_size) };
    let detail = pointer as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
    if unsafe {
        SetupDiGetDeviceInterfaceDetailW(set, data, Some(detail), required, None, None)
    }
    .is_err()
    {
        return None;
    }
    let chars = unsafe {
        std::slice::from_raw_parts(
            buffer.as_ptr().add(4) as *const u16,
            (buffer.len().saturating_sub(4)) / 2,
        )
    };
    let len = chars.iter().position(|c| *c == 0).unwrap_or(chars.len());
    Some(String::from_utf16_lossy(&chars[..len]))
}

fn describe(path: &str) -> Option<HidDevice> {
    let handle = open(path, 0)?;
    let mut attrs = HIDD_ATTRIBUTES {
        Size: std::mem::size_of::<HIDD_ATTRIBUTES>() as u32,
        ..Default::default()
    };
    let ok = unsafe { HidD_GetAttributes(handle, &mut attrs) };
    let caps = if ok { read_caps(handle) } else { None };
    let _ = unsafe { CloseHandle(handle) };
    if !ok {
        return None;
    }
    let (usage_page, usage, out_len, feature_len) = caps.unwrap_or((0, 0, 0, 0));
    Some(HidDevice {
        path: path.to_string(),
        vid: attrs.VendorID,
        pid: attrs.ProductID,
        usage_page,
        usage,
        out_len,
        feature_len,
    })
}

fn read_caps(handle: HANDLE) -> Option<(u16, u16, u16, u16)> {
    let mut preparsed = Default::default();
    if !unsafe { HidD_GetPreparsedData(handle, &mut preparsed) } {
        return None;
    }
    let mut caps = HIDP_CAPS::default();
    let status = unsafe { HidP_GetCaps(preparsed, &mut caps) };
    let _ = unsafe { HidD_FreePreparsedData(preparsed) };
    (status == HIDP_STATUS_SUCCESS).then_some((
        caps.UsagePage,
        caps.Usage,
        caps.OutputReportByteLength,
        caps.FeatureReportByteLength,
    ))
}
