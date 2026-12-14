// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! Registration (`regsvr32`): the only place the TIP touches the registry
//!
//! Registering adds exactly three things: the COM class key of
//! [`CLSID_TEXT_SERVICE`], the Japanese language profile [`GUID_PROFILE`]
//! (through `ITfInputProcessorProfileMgr::RegisterProfile`, with the Sekka
//! icon of the DLL itself and without a mode icon) and the text service's
//! categories. Unregistering removes exactly those. Nothing here activates the
//! profile, makes it the default input method, or touches another input
//! method's profile.

use crate::{CLSID_TEXT_SERVICE, DISPLAY_NAME, GUID_PROFILE, LANGID_JAPANESE};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::core::{GUID, HSTRING, PCWSTR};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, WIN32_ERROR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegSetValueExW, HKEY, HKEY_LOCAL_MACHINE,
    KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows::Win32::UI::Input::KeyboardAndMouse::HKL;
use windows::Win32::UI::TextServices::{
    CLSID_TF_CategoryMgr, CLSID_TF_InputProcessorProfiles, ITfCategoryMgr,
    ITfInputProcessorProfileMgr, GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER,
    GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT, GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT,
    GUID_TFCAT_TIPCAP_UIELEMENTENABLED, GUID_TFCAT_TIP_KEYBOARD,
};

/// The categories the text service belongs to: a keyboard TIP that also
/// works in immersive (packaged) applications, shows in the system tray,
/// reports its candidate window and guide as UI elements (so a UI-less
/// application can draw them itself), and provides the display attributes of
/// its preedit
const CATEGORIES: [GUID; 5] = [
    GUID_TFCAT_TIP_KEYBOARD,
    GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT,
    GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT,
    GUID_TFCAT_TIPCAP_UIELEMENTENABLED,
    GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER,
];

/// The index of the profile icon among the icons of the DLL: `tip.rc` holds
/// exactly one icon
const PROFILE_ICON_INDEX: u32 = 0;

/// Registers the text service whose DLL is at `dll`
pub(crate) fn register(dll: &Path) -> windows::core::Result<()> {
    register_com_class(dll)?;
    let _com = ComApartment::enter();
    // SAFETY: COM is initialized on this thread by `_com` (or already was).
    let profiles: ITfInputProcessorProfileMgr =
        unsafe { CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER) }?;
    let name: Vec<u16> = DISPLAY_NAME.encode_utf16().collect();
    let icon_file: Vec<u16> = dll.as_os_str().encode_wide().collect();
    // SAFETY: the GUIDs are constants and the name and the icon file outlive
    // the call. The icon is the first (and only) icon of this DLL (`tip.rc`);
    // there is no mode icon, no substitute layout, enabled by default, no flags.
    unsafe {
        profiles.RegisterProfile(
            &CLSID_TEXT_SERVICE,
            LANGID_JAPANESE,
            &GUID_PROFILE,
            &name,
            &icon_file,
            PROFILE_ICON_INDEX,
            HKL::default(),
            0,
            true,
            0,
        )
    }?;
    // SAFETY: as above.
    let categories: ITfCategoryMgr =
        unsafe { CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER) }?;
    for category in &CATEGORIES {
        // SAFETY: all three GUID pointers point to constants.
        unsafe { categories.RegisterCategory(&CLSID_TEXT_SERVICE, category, &CLSID_TEXT_SERVICE) }?;
    }
    Ok(())
}

/// Removes what [`register`] added; every step is tried, and the first error
/// is returned
pub(crate) fn unregister() -> windows::core::Result<()> {
    let mut first_error = None;
    let mut note = |result: windows::core::Result<()>| {
        if let Err(e) = result {
            first_error.get_or_insert(e);
        }
    };
    {
        let _com = ComApartment::enter();
        // SAFETY: COM is initialized on this thread by `_com` (or already was).
        let profiles: windows::core::Result<ITfInputProcessorProfileMgr> = unsafe {
            CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)
        };
        // SAFETY: the GUID pointers point to constants.
        note(profiles.and_then(|p| unsafe {
            p.UnregisterProfile(&CLSID_TEXT_SERVICE, LANGID_JAPANESE, &GUID_PROFILE, 0)
        }));
        // SAFETY: as above.
        let categories: windows::core::Result<ITfCategoryMgr> =
            unsafe { CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER) };
        match categories {
            Ok(categories) => {
                for category in &CATEGORIES {
                    // SAFETY: the GUID pointers point to constants.
                    note(unsafe {
                        categories.UnregisterCategory(
                            &CLSID_TEXT_SERVICE,
                            category,
                            &CLSID_TEXT_SERVICE,
                        )
                    });
                }
            }
            Err(e) => note(Err(e)),
        }
    }
    note(unregister_com_class());
    first_error.map_or(Ok(()), Err)
}

/// The COM class key, relative to `HKEY_LOCAL_MACHINE`
fn class_key() -> String {
    format!(r"SOFTWARE\Classes\CLSID\{{{CLSID_TEXT_SERVICE:?}}}")
}

/// `HKLM\SOFTWARE\Classes\CLSID\{CLSID}` with the name, and its
/// `InprocServer32` with the DLL's path and the apartment threading model
fn register_com_class(dll: &Path) -> windows::core::Result<()> {
    let class = RegKey::create(&class_key())?;
    class.set_string("", DISPLAY_NAME)?;
    let server = RegKey::create(&format!(r"{}\InprocServer32", class_key()))?;
    server.set_string("", &dll.to_string_lossy())?;
    server.set_string("ThreadingModel", "Apartment")
}

/// Deletes the COM class key; a key that is not there is an error, so
/// `regsvr32 /u` of an unregistered DLL says so
fn unregister_com_class() -> windows::core::Result<()> {
    let key = HSTRING::from(class_key());
    // SAFETY: the key name is a NUL-terminated wide string that outlives the call.
    let deleted: WIN32_ERROR = unsafe { RegDeleteTreeW(HKEY_LOCAL_MACHINE, &key) };
    if deleted == ERROR_FILE_NOT_FOUND {
        return Err(deleted.to_hresult().into());
    }
    deleted.ok()
}

/// An open registry key under `HKEY_LOCAL_MACHINE`, closed on drop
struct RegKey(HKEY);

impl RegKey {
    /// Creates (or opens) `path` for writing
    fn create(path: &str) -> windows::core::Result<RegKey> {
        let name = HSTRING::from(path);
        let mut key = HKEY::default();
        // SAFETY: the name outlives the call and `key` is a valid out pointer.
        unsafe {
            RegCreateKeyExW(
                HKEY_LOCAL_MACHINE,
                &name,
                None,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_WRITE,
                None,
                &mut key,
                None,
            )
        }
        .ok()?;
        Ok(RegKey(key))
    }

    /// Sets the string value `name` (`""` for the default value)
    fn set_string(&self, name: &str, value: &str) -> windows::core::Result<()> {
        let name = HSTRING::from(name);
        let data: Vec<u8> = value
            .encode_utf16()
            .chain(std::iter::once(0))
            .flat_map(u16::to_le_bytes)
            .collect();
        // SAFETY: the key is open for writing; the name and the data (a
        // NUL-terminated UTF-16 string) outlive the call.
        unsafe { RegSetValueExW(self.0, &name, None, REG_SZ, Some(&data)) }.ok()
    }
}

impl Drop for RegKey {
    fn drop(&mut self) {
        // SAFETY: the key was opened by `create` and is closed only here.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

/// COM initialized on this thread for the life of the value, when this code
/// initialized it
struct ComApartment {
    initialized: bool,
}

impl ComApartment {
    fn enter() -> ComApartment {
        // SAFETY: initializes COM for this thread; balanced in `drop` when it
        // succeeded (S_OK or S_FALSE). A thread already in another apartment
        // returns an error and COM is used as it is.
        let result = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        ComApartment {
            initialized: result.is_ok(),
        }
    }
}

impl Drop for ComApartment {
    fn drop(&mut self) {
        if self.initialized {
            // SAFETY: balances the successful CoInitializeEx of `enter`.
            unsafe { CoUninitialize() };
        }
    }
}
