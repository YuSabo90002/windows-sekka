// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! A minimal ACP text store: plain text, one selection, no layout
//!
//! Locks are granted synchronously when nothing holds one; an asynchronous
//! request made while a lock is held is queued and granted right after it.
//! The document lives in a shared [`Document`] so the host can read it back
//! after each key. No borrow of it is held across a call into TSF, because
//! TSF calls back into the store from inside `OnLockGranted`.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Instant;
use windows::core::{implement, IUnknown, Interface, Ref, BOOL, GUID, HRESULT, PCWSTR, PWSTR};
use windows::Win32::Foundation::{E_INVALIDARG, E_NOTIMPL, E_POINTER, HWND, POINT, RECT, S_OK};
use windows::Win32::System::Com::{IDataObject, FORMATETC};
use windows::Win32::System::Ole::CONNECT_E_ADVISELIMIT;
use windows::Win32::UI::TextServices::{
    ITextStoreACP, ITextStoreACPSink, ITextStoreACP_Impl, TEXT_STORE_LOCK_FLAGS, TS_AE_END,
    TS_ATTRVAL, TS_DEFAULT_SELECTION, TS_E_INVALIDPOS, TS_E_NOLOCK, TS_E_SYNCHRONOUS,
    TS_IAS_NOQUERY, TS_IAS_QUERYONLY, TS_LF_READ, TS_LF_READWRITE, TS_LF_SYNC, TS_RT_PLAIN,
    TS_RUNINFO, TS_SELECTIONSTYLE, TS_SELECTION_ACP, TS_SS_NOHIDDENTEXT, TS_STATUS, TS_S_ASYNC,
    TS_TEXTCHANGE,
};

/// The only view of the store
const VIEW: u32 = 1;

/// The document behind one text store
#[derive(Default)]
pub(super) struct Document {
    /// The text in UTF-16 code units
    text: Vec<u16>,
    /// The selection as (start, end) offsets into `text`
    selection: (i32, i32),
    /// TSF's sink for this store
    pub(super) sink: Option<ITextStoreACPSink>,
    /// The flags of the lock being granted, 0 when none is
    lock: u32,
    /// Asynchronous lock requests waiting for the current lock to end
    queued: VecDeque<u32>,
    /// When the text first changed since [`Document::clear_changed`]
    changed_at: Option<Instant>,
    /// The first pointer of an empty text that is neither null nor readable
    dangling_text: Option<usize>,
}

/// Windows never maps the first 64 KiB of a process, so no text is there
const LOWEST_READABLE: usize = 0x1_0000;

impl Document {
    /// The text as a string
    pub(super) fn text(&self) -> String {
        String::from_utf16_lossy(&self.text)
    }

    /// When the text first changed since the last [`Document::clear_changed`]
    /// (the composition update the `--perf` mode times)
    pub(super) fn changed_at(&self) -> Option<Instant> {
        self.changed_at
    }

    /// The first empty text TSF passed with a pointer that is neither null
    /// nor readable: an application that looks at it crashes
    pub(super) fn dangling_text(&self) -> Option<usize> {
        self.dangling_text
    }

    /// Records `text` when it is empty and its pointer is dangling
    fn note_text(&mut self, text: &PCWSTR, cch: u32) {
        let address = text.0 as usize;
        if cch == 0 && address != 0 && address < LOWEST_READABLE {
            self.dangling_text.get_or_insert(address);
        }
    }

    /// Forgets the last text change, so the next one is recorded
    pub(super) fn clear_changed(&mut self) {
        self.changed_at = None;
    }

    fn len(&self) -> i32 {
        i32::try_from(self.text.len()).unwrap_or(i32::MAX)
    }

    /// Replaces `start..end` with `new` and puts the caret after it
    fn replace(
        &mut self,
        start: i32,
        end: i32,
        new: &[u16],
    ) -> windows::core::Result<TS_TEXTCHANGE> {
        if start < 0 || start > end || end > self.len() {
            return Err(TS_E_INVALIDPOS.into());
        }
        self.text
            .splice(start as usize..end as usize, new.iter().copied());
        let new_end = start + i32::try_from(new.len()).map_err(|_| E_INVALIDARG)?;
        self.selection = (new_end, new_end);
        self.changed_at.get_or_insert_with(Instant::now);
        Ok(TS_TEXTCHANGE {
            acpStart: start,
            acpOldEnd: end,
            acpNewEnd: new_end,
        })
    }
}

/// The COM text store over a shared [`Document`]
#[implement(ITextStoreACP, Agile = false)]
pub(super) struct TextStore {
    doc: Rc<RefCell<Document>>,
    window: HWND,
}

impl TextStore {
    pub(super) fn new(doc: Rc<RefCell<Document>>, window: HWND) -> TextStore {
        TextStore { doc, window }
    }

    /// Fails with TS_E_NOLOCK unless a read lock (or, with `write`, a
    /// read-write lock) is being granted
    fn require_lock(&self, write: bool) -> windows::core::Result<()> {
        let lock = self.doc.borrow().lock;
        let needed = if write {
            TS_LF_READWRITE.0
        } else {
            TS_LF_READ.0
        };
        if lock & needed == needed {
            Ok(())
        } else {
            Err(TS_E_NOLOCK.into())
        }
    }

    /// Grants one lock through `sink` and returns what the sink returned
    fn grant(&self, sink: &ITextStoreACPSink, flags: u32) -> HRESULT {
        self.doc.borrow_mut().lock = flags;
        // SAFETY: `sink` is the live sink TSF advised; it may call back into
        // this store, which holds no borrow across the call.
        let result = unsafe { sink.OnLockGranted(TEXT_STORE_LOCK_FLAGS(flags)) };
        self.doc.borrow_mut().lock = 0;
        result.map_or_else(|e| e.code(), |()| S_OK)
    }
}

/// The `cch` UTF-16 units at `text`
fn units(text: &PCWSTR, cch: u32) -> &[u16] {
    if text.is_null() || cch == 0 {
        return &[];
    }
    // SAFETY: TSF passes `cch` readable units at `text`, alive for the call.
    unsafe { std::slice::from_raw_parts(text.0, cch as usize) }
}

/// Writes `value` through `ptr` when it is not null
fn put<T>(ptr: *mut T, value: T) {
    // SAFETY: TSF passes either null or a writable out pointer of this type.
    if let Some(slot) = unsafe { ptr.as_mut() } {
        *slot = value;
    }
}

impl ITextStoreACP_Impl for TextStore_Impl {
    fn AdviseSink(
        &self,
        riid: *const GUID,
        punk: Ref<IUnknown>,
        _dwmask: u32,
    ) -> windows::core::Result<()> {
        // SAFETY: TSF passes a valid IID pointer for the call.
        let iid = unsafe { riid.as_ref() }.ok_or(E_POINTER)?;
        if *iid != ITextStoreACPSink::IID {
            return Err(E_INVALIDARG.into());
        }
        let sink: ITextStoreACPSink = punk.ok()?.cast()?;
        let mut doc = self.doc.borrow_mut();
        match &doc.sink {
            Some(current) if current.cast::<IUnknown>()? != sink.cast::<IUnknown>()? => {
                Err(CONNECT_E_ADVISELIMIT.into())
            }
            _ => {
                doc.sink = Some(sink);
                Ok(())
            }
        }
    }

    fn UnadviseSink(&self, _punk: Ref<IUnknown>) -> windows::core::Result<()> {
        self.doc.borrow_mut().sink = None;
        Ok(())
    }

    fn RequestLock(&self, dwlockflags: u32) -> windows::core::Result<HRESULT> {
        let sink = self.doc.borrow().sink.clone().ok_or(E_POINTER)?;
        let flags = dwlockflags & !TS_LF_SYNC;
        if self.doc.borrow().lock != 0 {
            if dwlockflags & TS_LF_SYNC != 0 {
                return Ok(TS_E_SYNCHRONOUS);
            }
            self.doc.borrow_mut().queued.push_back(flags);
            return Ok(TS_S_ASYNC);
        }
        let result = self.grant(&sink, flags);
        loop {
            let next = self.doc.borrow_mut().queued.pop_front();
            match next {
                Some(queued) => {
                    let _ = self.grant(&sink, queued);
                }
                None => break,
            }
        }
        Ok(result)
    }

    fn GetStatus(&self) -> windows::core::Result<TS_STATUS> {
        Ok(TS_STATUS {
            dwDynamicFlags: 0,
            dwStaticFlags: TS_SS_NOHIDDENTEXT,
        })
    }

    fn QueryInsert(
        &self,
        acpteststart: i32,
        acptestend: i32,
        _cch: u32,
        pacpresultstart: *mut i32,
        pacpresultend: *mut i32,
    ) -> windows::core::Result<()> {
        let len = self.doc.borrow().len();
        if acpteststart < 0 || acpteststart > acptestend || acptestend > len {
            return Err(E_INVALIDARG.into());
        }
        put(pacpresultstart, acpteststart);
        put(pacpresultend, acptestend);
        Ok(())
    }

    fn GetSelection(
        &self,
        ulindex: u32,
        ulcount: u32,
        pselection: *mut TS_SELECTION_ACP,
        pcfetched: *mut u32,
    ) -> windows::core::Result<()> {
        self.require_lock(false)?;
        if ulindex != 0 && ulindex != TS_DEFAULT_SELECTION {
            return Err(E_INVALIDARG.into());
        }
        if ulcount == 0 {
            put(pcfetched, 0);
            return Ok(());
        }
        let (start, end) = self.doc.borrow().selection;
        put(
            pselection,
            TS_SELECTION_ACP {
                acpStart: start,
                acpEnd: end,
                style: TS_SELECTIONSTYLE {
                    ase: TS_AE_END,
                    fInterimChar: false.into(),
                },
            },
        );
        put(pcfetched, 1);
        Ok(())
    }

    fn SetSelection(
        &self,
        ulcount: u32,
        pselection: *const TS_SELECTION_ACP,
    ) -> windows::core::Result<()> {
        self.require_lock(true)?;
        if ulcount == 0 {
            return Ok(());
        }
        // SAFETY: TSF passes `ulcount` (at least one) selections at `pselection`.
        let selection = unsafe { pselection.as_ref() }.ok_or(E_POINTER)?;
        let mut doc = self.doc.borrow_mut();
        let (start, end) = (selection.acpStart, selection.acpEnd);
        if start < 0 || start > end || end > doc.len() {
            return Err(TS_E_INVALIDPOS.into());
        }
        doc.selection = (start, end);
        Ok(())
    }

    fn GetText(
        &self,
        acpstart: i32,
        acpend: i32,
        pchplain: PWSTR,
        cchplainreq: u32,
        pcchplainret: *mut u32,
        prgruninfo: *mut TS_RUNINFO,
        cruninforeq: u32,
        pcruninforet: *mut u32,
        pacpnext: *mut i32,
    ) -> windows::core::Result<()> {
        self.require_lock(false)?;
        let doc = self.doc.borrow();
        let end = if acpend == -1 { doc.len() } else { acpend };
        if acpstart < 0 || acpstart > end || end > doc.len() {
            return Err(TS_E_INVALIDPOS.into());
        }
        let range = &doc.text[acpstart as usize..end as usize];
        let count = if pchplain.is_null() {
            0
        } else {
            range.len().min(cchplainreq as usize)
        };
        if count > 0 {
            // SAFETY: TSF passes a buffer of `cchplainreq` writable units at
            // `pchplain`, and `count` is at most that.
            unsafe { std::ptr::copy_nonoverlapping(range.as_ptr(), pchplain.0, count) };
        }
        put(pcchplainret, count as u32);
        let run_len = if pchplain.is_null() {
            range.len()
        } else {
            count
        };
        if cruninforeq > 0 && run_len > 0 && !prgruninfo.is_null() {
            put(
                prgruninfo,
                TS_RUNINFO {
                    uCount: run_len as u32,
                    r#type: TS_RT_PLAIN,
                },
            );
            put(pcruninforet, 1);
        } else {
            put(pcruninforet, 0);
        }
        put(pacpnext, acpstart + run_len as i32);
        Ok(())
    }

    fn SetText(
        &self,
        _dwflags: u32,
        acpstart: i32,
        acpend: i32,
        pchtext: &PCWSTR,
        cch: u32,
    ) -> windows::core::Result<TS_TEXTCHANGE> {
        self.require_lock(true)?;
        self.doc.borrow_mut().note_text(pchtext, cch);
        self.doc
            .borrow_mut()
            .replace(acpstart, acpend, units(pchtext, cch))
    }

    fn GetFormattedText(&self, _acpstart: i32, _acpend: i32) -> windows::core::Result<IDataObject> {
        Err(E_NOTIMPL.into())
    }

    fn GetEmbedded(
        &self,
        _acppos: i32,
        _rguidservice: *const GUID,
        _riid: *const GUID,
    ) -> windows::core::Result<IUnknown> {
        Err(E_NOTIMPL.into())
    }

    fn QueryInsertEmbedded(
        &self,
        _pguidservice: *const GUID,
        _pformatetc: *const FORMATETC,
    ) -> windows::core::Result<BOOL> {
        Ok(false.into())
    }

    fn InsertEmbedded(
        &self,
        _dwflags: u32,
        _acpstart: i32,
        _acpend: i32,
        _pdataobject: Ref<IDataObject>,
    ) -> windows::core::Result<TS_TEXTCHANGE> {
        Err(E_NOTIMPL.into())
    }

    fn InsertTextAtSelection(
        &self,
        dwflags: u32,
        pchtext: &PCWSTR,
        cch: u32,
        pacpstart: *mut i32,
        pacpend: *mut i32,
        pchange: *mut TS_TEXTCHANGE,
    ) -> windows::core::Result<()> {
        self.doc.borrow_mut().note_text(pchtext, cch);
        let (start, end) = self.doc.borrow().selection;
        if dwflags & TS_IAS_QUERYONLY != 0 {
            self.require_lock(false)?;
            put(pacpstart, start);
            put(pacpend, end);
            return Ok(());
        }
        self.require_lock(true)?;
        let change = self
            .doc
            .borrow_mut()
            .replace(start, end, units(pchtext, cch))?;
        if dwflags & TS_IAS_NOQUERY == 0 {
            put(pacpstart, change.acpStart);
            put(pacpend, change.acpNewEnd);
        }
        put(pchange, change);
        Ok(())
    }

    fn InsertEmbeddedAtSelection(
        &self,
        _dwflags: u32,
        _pdataobject: Ref<IDataObject>,
        _pacpstart: *mut i32,
        _pacpend: *mut i32,
        _pchange: *mut TS_TEXTCHANGE,
    ) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn RequestSupportedAttrs(
        &self,
        _dwflags: u32,
        _cfilterattrs: u32,
        _pafilterattrs: *const GUID,
    ) -> windows::core::Result<()> {
        Ok(())
    }

    fn RequestAttrsAtPosition(
        &self,
        _acppos: i32,
        _cfilterattrs: u32,
        _pafilterattrs: *const GUID,
        _dwflags: u32,
    ) -> windows::core::Result<()> {
        Ok(())
    }

    fn RequestAttrsTransitioningAtPosition(
        &self,
        _acppos: i32,
        _cfilterattrs: u32,
        _pafilterattrs: *const GUID,
        _dwflags: u32,
    ) -> windows::core::Result<()> {
        Ok(())
    }

    fn FindNextAttrTransition(
        &self,
        _acpstart: i32,
        acphalt: i32,
        _cfilterattrs: u32,
        _pafilterattrs: *const GUID,
        _dwflags: u32,
        pacpnext: *mut i32,
        pffound: *mut BOOL,
        plfoundoffset: *mut i32,
    ) -> windows::core::Result<()> {
        put(pacpnext, acphalt);
        put(pffound, false.into());
        put(plfoundoffset, 0);
        Ok(())
    }

    fn RetrieveRequestedAttrs(
        &self,
        _ulcount: u32,
        _paattrvals: *mut TS_ATTRVAL,
        pcfetched: *mut u32,
    ) -> windows::core::Result<()> {
        put(pcfetched, 0);
        Ok(())
    }

    fn GetEndACP(&self) -> windows::core::Result<i32> {
        self.require_lock(false)?;
        Ok(self.doc.borrow().len())
    }

    fn GetActiveView(&self) -> windows::core::Result<u32> {
        Ok(VIEW)
    }

    fn GetACPFromPoint(
        &self,
        _vcview: u32,
        _ptscreen: *const POINT,
        _dwflags: u32,
    ) -> windows::core::Result<i32> {
        Err(E_NOTIMPL.into())
    }

    fn GetTextExt(
        &self,
        _vcview: u32,
        _acpstart: i32,
        _acpend: i32,
        prc: *mut RECT,
        pfclipped: *mut BOOL,
    ) -> windows::core::Result<()> {
        put(prc, RECT::default());
        put(pfclipped, false.into());
        Ok(())
    }

    fn GetScreenExt(&self, _vcview: u32) -> windows::core::Result<RECT> {
        Ok(RECT::default())
    }

    fn GetWnd(&self, _vcview: u32) -> windows::core::Result<HWND> {
        Ok(self.window)
    }
}

/// A new COM text store over `doc`
pub(super) fn text_store(doc: &Rc<RefCell<Document>>, window: HWND) -> ITextStoreACP {
    TextStore::new(doc.clone(), window).into()
}
