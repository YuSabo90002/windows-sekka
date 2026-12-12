// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! The display attributes of the preedit: one for text being typed, one for a
//! conversion result
//!
//! The text service is the display attribute provider of its own two
//! attributes (`ITfDisplayAttributeProvider`, registered under
//! `GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER`). The edit session puts one of them
//! on the whole preedit through `GUID_PROP_ATTRIBUTE`, chosen by libsekka's
//! preedit state as the server sent it; the TIP does not guess the state.
//!
//! Both leave the colours to the application (`TF_CT_NONE`) and differ in the
//! underline: a dotted line while typing (`TF_ATTR_INPUT`), a solid bold line
//! under a conversion result (`TF_ATTR_TARGET_CONVERTED`).

use super::TextService_Impl;
use crate::dll::guard;
use sekka_protocol::PreeditState;
use std::cell::Cell;
use windows::core::{implement, BOOL, BSTR, GUID};
use windows::Win32::Foundation::{E_INVALIDARG, E_NOTIMPL, E_POINTER, S_FALSE};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::TextServices::{
    CLSID_TF_CategoryMgr, IEnumTfDisplayAttributeInfo, IEnumTfDisplayAttributeInfo_Impl,
    ITfCategoryMgr, ITfDisplayAttributeInfo, ITfDisplayAttributeInfo_Impl,
    ITfDisplayAttributeProvider_Impl, TF_ATTR_INPUT, TF_ATTR_TARGET_CONVERTED, TF_CT_NONE,
    TF_DA_ATTR_INFO, TF_DA_COLOR, TF_DA_LINESTYLE, TF_DISPLAYATTRIBUTE, TF_LS_DOT, TF_LS_SOLID,
};

/// The attribute of text being typed
const GUID_ATTR_INPUT: GUID = GUID::from_u128(0x4f6b0a3e_93d2_4c55_9a0e_5b1c7d2e8f41);

/// The attribute of a conversion result (the first candidate shown, or
/// reselection)
const GUID_ATTR_CONVERTED: GUID = GUID::from_u128(0x0c8e7d19_2a64_4b3f_b7d5_e9a1f3c6b852);

/// One display attribute of the text service
#[derive(Clone, Copy)]
struct Attribute {
    guid: GUID,
    description: &'static str,
    line: TF_DA_LINESTYLE,
    bold: bool,
    kind: TF_DA_ATTR_INFO,
}

/// Every display attribute the text service provides, in enumeration order
const ATTRIBUTES: [Attribute; 2] = [
    Attribute {
        guid: GUID_ATTR_INPUT,
        description: "Sekka input",
        line: TF_LS_DOT,
        bold: false,
        kind: TF_ATTR_INPUT,
    },
    Attribute {
        guid: GUID_ATTR_CONVERTED,
        description: "Sekka converted",
        line: TF_LS_SOLID,
        bold: true,
        kind: TF_ATTR_TARGET_CONVERTED,
    },
];

impl Attribute {
    fn info(self) -> TF_DISPLAYATTRIBUTE {
        let none = TF_DA_COLOR {
            r#type: TF_CT_NONE,
            ..Default::default()
        };
        TF_DISPLAYATTRIBUTE {
            crText: none,
            crBk: none,
            lsStyle: self.line,
            fBoldLine: BOOL::from(self.bold),
            crLine: none,
            bAttr: self.kind,
        }
    }
}

/// The TSF atoms of the two attributes on this thread (`TfGuidAtom`)
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Atoms {
    pub(crate) input: u32,
    pub(crate) converted: u32,
}

impl Atoms {
    /// Registers both attribute GUIDs with the category manager and returns
    /// their atoms
    pub(crate) fn register() -> windows::core::Result<Atoms> {
        // SAFETY: COM is initialized on the thread TSF activates the service
        // on; the class is the system's category manager.
        let categories: ITfCategoryMgr =
            unsafe { CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER) }?;
        // SAFETY: both GUID pointers point to constants.
        let input = unsafe { categories.RegisterGUID(&GUID_ATTR_INPUT) }?;
        // SAFETY: as above.
        let converted = unsafe { categories.RegisterGUID(&GUID_ATTR_CONVERTED) }?;
        Ok(Atoms { input, converted })
    }

    /// The atom for a preedit in `state`, `None` for no attribute
    pub(crate) fn for_state(self, state: PreeditState) -> Option<u32> {
        match state {
            PreeditState::Empty => None,
            PreeditState::Input => Some(self.input),
            PreeditState::Converted => Some(self.converted),
        }
    }
}

/// One display attribute as TSF reads it
#[implement(ITfDisplayAttributeInfo, Agile = false)]
struct DisplayAttributeInfo {
    attribute: Attribute,
}

impl ITfDisplayAttributeInfo_Impl for DisplayAttributeInfo_Impl {
    fn GetGUID(&self) -> windows::core::Result<GUID> {
        guard(|| Ok(self.attribute.guid))
    }

    fn GetDescription(&self) -> windows::core::Result<BSTR> {
        guard(|| Ok(BSTR::from(self.attribute.description)))
    }

    fn GetAttributeInfo(&self, pda: *mut TF_DISPLAYATTRIBUTE) -> windows::core::Result<()> {
        guard(|| {
            if pda.is_null() {
                return Err(E_INVALIDARG.into());
            }
            // SAFETY: the caller passes a writable TF_DISPLAYATTRIBUTE.
            unsafe { pda.write(self.attribute.info()) };
            Ok(())
        })
    }

    fn SetAttributeInfo(&self, _pda: *const TF_DISPLAYATTRIBUTE) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn Reset(&self) -> windows::core::Result<()> {
        Ok(())
    }
}

/// The enumerator of [`ATTRIBUTES`]
#[implement(IEnumTfDisplayAttributeInfo, Agile = false)]
struct EnumDisplayAttributeInfo {
    next: Cell<usize>,
}

impl IEnumTfDisplayAttributeInfo_Impl for EnumDisplayAttributeInfo_Impl {
    fn Clone(&self) -> windows::core::Result<IEnumTfDisplayAttributeInfo> {
        guard(|| {
            Ok(EnumDisplayAttributeInfo {
                next: Cell::new(self.next.get()),
            }
            .into())
        })
    }

    fn Next(
        &self,
        ulcount: u32,
        rginfo: *mut Option<ITfDisplayAttributeInfo>,
        pcfetched: *mut u32,
    ) -> windows::core::Result<()> {
        guard(|| {
            if rginfo.is_null() {
                return Err(E_POINTER.into());
            }
            let wanted = usize::try_from(ulcount).unwrap_or(usize::MAX);
            let mut fetched = 0;
            while fetched < wanted {
                let Some(attribute) = ATTRIBUTES.get(self.next.get()) else {
                    break;
                };
                let info: ITfDisplayAttributeInfo = DisplayAttributeInfo {
                    attribute: *attribute,
                }
                .into();
                // SAFETY: the caller passes room for `ulcount` interface
                // pointers, and `fetched < ulcount`.
                unsafe { rginfo.add(fetched).write(Some(info)) };
                fetched += 1;
                self.next.set(self.next.get() + 1);
            }
            if !pcfetched.is_null() {
                // SAFETY: the caller passes a writable count when not null.
                unsafe { pcfetched.write(u32::try_from(fetched).unwrap_or(u32::MAX)) };
            }
            if fetched < wanted {
                // S_FALSE: fewer than asked for.
                Err(S_FALSE.into())
            } else {
                Ok(())
            }
        })
    }

    fn Reset(&self) -> windows::core::Result<()> {
        self.next.set(0);
        Ok(())
    }

    fn Skip(&self, ulcount: u32) -> windows::core::Result<()> {
        guard(|| {
            let wanted = usize::try_from(ulcount).unwrap_or(usize::MAX);
            let left = ATTRIBUTES.len().saturating_sub(self.next.get());
            self.next
                .set(self.next.get().saturating_add(wanted.min(left)));
            if wanted > left {
                Err(S_FALSE.into())
            } else {
                Ok(())
            }
        })
    }
}

impl ITfDisplayAttributeProvider_Impl for TextService_Impl {
    fn EnumDisplayAttributeInfo(&self) -> windows::core::Result<IEnumTfDisplayAttributeInfo> {
        guard(|| Ok(EnumDisplayAttributeInfo { next: Cell::new(0) }.into()))
    }

    fn GetDisplayAttributeInfo(
        &self,
        guid: *const GUID,
    ) -> windows::core::Result<ITfDisplayAttributeInfo> {
        guard(|| {
            if guid.is_null() {
                return Err(E_INVALIDARG.into());
            }
            // SAFETY: the caller passes a valid GUID pointer.
            let guid = unsafe { *guid };
            ATTRIBUTES
                .iter()
                .find(|a| a.guid == guid)
                .map(|a| DisplayAttributeInfo { attribute: *a }.into())
                .ok_or_else(|| E_INVALIDARG.into())
        })
    }
}
