// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! The DLL's exports (`DllGetClassObject`, `DllCanUnloadNow`,
//! `DllRegisterServer`, `DllUnregisterServer`), its class factory, and the
//! guard every COM method runs in

use crate::register;
use crate::tsf::{replay_window, TextService};
use crate::CLSID_TEXT_SERVICE;
use std::ffi::c_void;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use windows::core::{implement, IUnknown, Interface, Ref, BOOL, GUID, HRESULT, PCWSTR};
use windows::Win32::Foundation::{
    CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_FAIL, E_POINTER, E_UNEXPECTED, HMODULE,
    S_FALSE, S_OK,
};
use windows::Win32::System::Com::{IClassFactory, IClassFactory_Impl};
use windows::Win32::System::LibraryLoader::{
    GetModuleFileNameW, GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
    GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
};

/// Live COM objects of this DLL plus `LockServer` locks
static IN_USE: AtomicUsize = AtomicUsize::new(0);

/// Counts one live COM object of this DLL while it exists
pub(crate) struct InUse;

impl InUse {
    pub(crate) fn new() -> InUse {
        IN_USE.fetch_add(1, Ordering::SeqCst);
        InUse
    }
}

impl Drop for InUse {
    fn drop(&mut self) {
        IN_USE.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Runs the body of a COM method, turning a panic into `E_FAIL` so the host
/// application never goes down with the TIP
pub(crate) fn guard<T>(
    body: impl FnOnce() -> windows::core::Result<T>,
) -> windows::core::Result<T> {
    catch_unwind(AssertUnwindSafe(body)).unwrap_or_else(|_| Err(E_FAIL.into()))
}

/// Like [`guard`] for an export that returns a bare `HRESULT`
fn guard_hresult(body: impl FnOnce() -> windows::core::Result<()>) -> HRESULT {
    match guard(body) {
        Ok(()) => S_OK,
        Err(e) => e.code(),
    }
}

/// The module handle of this DLL
pub(crate) fn module_handle() -> Option<HMODULE> {
    let mut module = HMODULE::default();
    let address = module_handle as *const ();
    // SAFETY: with FROM_ADDRESS the name argument is an address inside this
    // DLL (this function), and UNCHANGED_REFCOUNT means nothing must be freed.
    unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            PCWSTR(address.cast()),
            &mut module,
        )
    }
    .ok()?;
    Some(module)
}

/// The full path of this DLL
pub(crate) fn module_path() -> Option<PathBuf> {
    let module = module_handle()?;
    let mut buffer = vec![0u16; 32_768];
    // SAFETY: `module` is this DLL, loaded for as long as this code runs, and
    // the buffer is writable for its whole length.
    let length = unsafe { GetModuleFileNameW(Some(module), &mut buffer) } as usize;
    if length == 0 || length >= buffer.len() {
        return None;
    }
    Some(PathBuf::from(OsString::from_wide(&buffer[..length])))
}

/// The class factory of [`TextService`]
#[implement(IClassFactory)]
struct ClassFactory {
    _in_use: InUse,
}

impl IClassFactory_Impl for ClassFactory_Impl {
    fn CreateInstance(
        &self,
        punkouter: Ref<IUnknown>,
        riid: *const GUID,
        ppvobject: *mut *mut c_void,
    ) -> windows::core::Result<()> {
        guard(|| {
            if ppvobject.is_null() || riid.is_null() {
                return Err(E_POINTER.into());
            }
            // SAFETY: `ppvobject` is a non-null out pointer from the caller.
            unsafe { *ppvobject = std::ptr::null_mut() };
            if !punkouter.is_null() {
                return Err(CLASS_E_NOAGGREGATION.into());
            }
            let service: IUnknown = TextService::new().into();
            // SAFETY: `riid` and `ppvobject` are valid pointers from the caller.
            unsafe { service.query(riid, ppvobject) }.ok()
        })
    }

    fn LockServer(&self, flock: BOOL) -> windows::core::Result<()> {
        if flock.as_bool() {
            IN_USE.fetch_add(1, Ordering::SeqCst);
        } else {
            IN_USE.fetch_sub(1, Ordering::SeqCst);
        }
        Ok(())
    }
}

/// Hands out the class factory of the text service
///
/// # Safety
///
/// COM calls it with valid pointers: `rclsid` and `riid` point to GUIDs and
/// `ppv` to a writable interface pointer.
#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(
    rclsid: *const GUID,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    guard_hresult(|| {
        if rclsid.is_null() || riid.is_null() || ppv.is_null() {
            return Err(E_POINTER.into());
        }
        // SAFETY: `ppv` is a non-null out pointer from COM.
        unsafe { *ppv = std::ptr::null_mut() };
        // SAFETY: `rclsid` is a non-null GUID pointer from COM.
        if unsafe { *rclsid } != CLSID_TEXT_SERVICE {
            return Err(CLASS_E_CLASSNOTAVAILABLE.into());
        }
        let factory: IClassFactory = ClassFactory {
            _in_use: InUse::new(),
        }
        .into();
        // SAFETY: `riid` and `ppv` are valid pointers from COM.
        unsafe { factory.query(riid, ppv) }.ok()
    })
}

/// Whether the DLL may be unloaded: no object and no lock is alive
///
/// Before saying yes, the window class of the message-only window that gives
/// keys back is unregistered, so no class points into an unloaded DLL.
#[no_mangle]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    if IN_USE.load(Ordering::SeqCst) == 0 {
        replay_window::unregister_class();
        S_OK
    } else {
        S_FALSE
    }
}

/// `regsvr32 sekka_tip.dll`: registers the COM class, the Japanese profile
/// and the categories, and nothing else
#[no_mangle]
pub extern "system" fn DllRegisterServer() -> HRESULT {
    guard_hresult(|| {
        let path = module_path().ok_or(windows::core::Error::from(E_UNEXPECTED))?;
        register::register(&path)
    })
}

/// `regsvr32 /u sekka_tip.dll`: removes what [`DllRegisterServer`] added
#[no_mangle]
pub extern "system" fn DllUnregisterServer() -> HRESULT {
    guard_hresult(register::unregister)
}
