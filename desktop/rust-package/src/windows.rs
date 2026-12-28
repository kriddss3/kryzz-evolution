use crate::{
    bundle::*,
    install::{change, Action},
};
use std::path::{Path, PathBuf};

fn local_data() -> Result<PathBuf> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt, ptr::null_mut};
    use windows_sys::Win32::{
        System::Com::CoTaskMemFree,
        UI::Shell::{FOLDERID_LocalAppData, SHGetKnownFolderPath},
    };
    // SAFETY: the shell returns a task-allocated, NUL-terminated string on success.
    // Copy it before releasing the allocation, including on failure.
    unsafe {
        let mut raw = null_mut();
        let hr = SHGetKnownFolderPath(&FOLDERID_LocalAppData, 0, null_mut(), &mut raw);
        if hr < 0 || raw.is_null() {
            CoTaskMemFree(raw.cast());
            return Err("Local AppData unavailable".into());
        }
        let mut len = 0;
        while *raw.add(len) != 0 {
            len += 1;
        }
        let path = OsString::from_wide(std::slice::from_raw_parts(raw, len));
        CoTaskMemFree(raw.cast());
        Ok(PathBuf::from(path))
    }
}
pub fn user_install(source: &Path, action: Action) -> Result<()> {
    use std::io;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE,
    };
    use winreg::{
        enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_EXPAND_SZ, REG_SZ},
        RegKey, RegValue,
    };
    // Include uninstall in the same preflight. An unapproved build must never
    // open the registry for writing or move any installed release.
    let reviewed = approved(source)?;
    let parent = local_data()?;
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags("Environment", KEY_READ | KEY_WRITE)?;
    let read = || -> io::Result<RegValue> {
        match key.get_raw_value("Path") {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(RegValue {
                vtype: REG_EXPAND_SZ,
                bytes: vec![0, 0],
            }),
            r => r,
        }
    };
    let current = read()?;
    if !matches!(current.vtype, REG_SZ | REG_EXPAND_SZ) || current.bytes.len() % 2 != 0 {
        return Err("Unsupported user PATH registry type".into());
    }
    let units: Vec<u16> = current
        .bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let old = String::from_utf16(units.strip_suffix(&[0]).unwrap_or(&units))?;
    change(
        &parent,
        source,
        action,
        &old,
        |_| Ok(reviewed),
        crate::gate::probe,
        |new| {
            let latest = read()?;
            if latest.bytes != current.bytes || latest.vtype != current.vtype {
                return Err("User PATH changed during setup".into());
            }
            let bytes = new
                .encode_utf16()
                .chain([0])
                .flat_map(u16::to_le_bytes)
                .collect();
            key.set_raw_value(
                "Path",
                &RegValue {
                    vtype: current.vtype,
                    bytes,
                },
            )?;
            let value: Vec<u16> = "Environment\0".encode_utf16().collect();
            // SAFETY: a synchronous Win32 call with the NUL-terminated string alive
            // for the duration of the call. Windows copies this system message.
            unsafe {
                SendMessageTimeoutW(
                    HWND_BROADCAST,
                    WM_SETTINGCHANGE,
                    0,
                    value.as_ptr() as isize,
                    SMTO_ABORTIFHUNG,
                    1000,
                    std::ptr::null_mut(),
                );
            }
            Ok(())
        },
    )
}
