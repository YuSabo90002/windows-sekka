// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! The client side of the server's named pipe

use crate::{decode_response, encode_request, CallError, Endpoint, Request, Response, Transport};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{
    ERROR_IO_PENDING, ERROR_MORE_DATA, ERROR_PIPE_BUSY, GENERIC_READ, GENERIC_WRITE, HANDLE,
    WAIT_OBJECT_0,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, WriteFile, FILE_FLAG_OVERLAPPED, FILE_SHARE_NONE, OPEN_EXISTING,
    SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT,
};
use windows::Win32::System::Pipes::{
    SetNamedPipeHandleState, WaitNamedPipeW, PIPE_READMODE_MESSAGE,
};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

/// The size of one read from the pipe; longer messages take several reads
const READ_CHUNK: usize = 4096;

/// A connection to the server over its named pipe (message mode)
///
/// Every call has its own time limit. When a call times out, its I/O is
/// cancelled and the connection is closed, so a late response can never be
/// read as the answer to a later key; from then on every call returns
/// [`CallError::Disconnected`]. Any other failure closes the connection too.
pub struct PipeClient {
    pipe: Option<Pipe>,
}

/// The open pipe and the event its overlapped I/O signals
struct Pipe {
    handle: OwnedHandle,
    event: OwnedHandle,
}

/// How one overlapped transfer ended without completing
enum Unfinished {
    /// A message read stopped at the end of the buffer; the count is what was read
    MoreData(usize),
    /// The call fails with this error
    Failed(CallError),
}

impl PipeClient {
    /// Connects to the server of `endpoint`, waiting at most `timeout` while
    /// every pipe instance is busy
    ///
    /// Returns [`CallError::Disconnected`] at once when there is no such pipe
    /// (no server is running), without waiting.
    pub fn connect(endpoint: &Endpoint, timeout: Duration) -> Result<PipeClient, CallError> {
        let name = wide(&endpoint.pipe_name);
        let deadline = Instant::now() + timeout;
        loop {
            // SAFETY: `name` is a NUL-terminated wide string that outlives the call.
            let opened = unsafe {
                CreateFileW(
                    PCWSTR(name.as_ptr()),
                    (GENERIC_READ | GENERIC_WRITE).0,
                    FILE_SHARE_NONE,
                    None,
                    OPEN_EXISTING,
                    FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                    None,
                )
            };
            match opened {
                Ok(raw) => {
                    // SAFETY: CreateFileW succeeded, so `raw` is an open handle we own.
                    let handle = unsafe { OwnedHandle::from_raw_handle(raw.0) };
                    let pipe = Pipe::new(handle)?;
                    return Ok(PipeClient { pipe: Some(pipe) });
                }
                Err(e) if e.code() == ERROR_PIPE_BUSY.to_hresult() => {
                    let remaining = deadline.saturating_duration_since(Instant::now());
                    if remaining.is_zero() {
                        return Err(CallError::Timeout);
                    }
                    // SAFETY: `name` is a NUL-terminated wide string. The result
                    // does not matter: the next CreateFileW decides.
                    let _ = unsafe { WaitNamedPipeW(PCWSTR(name.as_ptr()), millis(remaining)) };
                }
                Err(_) => return Err(CallError::Disconnected),
            }
        }
    }
}

impl Transport for PipeClient {
    fn call(&mut self, request: &Request, timeout: Duration) -> Result<Response, CallError> {
        let pipe = self.pipe.as_ref().ok_or(CallError::Disconnected)?;
        let deadline = Instant::now() + timeout;
        let result = pipe
            .write(&encode_request(request), deadline)
            .and_then(|()| pipe.read(deadline))
            .and_then(|bytes| decode_response(&bytes).map_err(CallError::Protocol));
        if result.is_err() {
            // Whatever went wrong, the next message on this pipe could be the
            // answer to this request: close it rather than risk reading that.
            self.pipe = None;
        }
        result
    }
}

impl Pipe {
    fn new(handle: OwnedHandle) -> Result<Pipe, CallError> {
        let mode = PIPE_READMODE_MESSAGE;
        // SAFETY: the handle is an open pipe client handle opened with write
        // access, and `mode` outlives the call.
        unsafe { SetNamedPipeHandleState(HANDLE(handle.as_raw_handle()), Some(&mode), None, None) }
            .map_err(|_| CallError::Disconnected)?;
        // SAFETY: creates an unnamed manual-reset event with default security.
        let raw = unsafe { CreateEventW(None, true, false, PCWSTR::null()) }
            .map_err(|_| CallError::Disconnected)?;
        // SAFETY: CreateEventW succeeded, so `raw` is an open handle we own.
        let event = unsafe { OwnedHandle::from_raw_handle(raw.0) };
        Ok(Pipe { handle, event })
    }

    fn handle(&self) -> HANDLE {
        HANDLE(self.handle.as_raw_handle())
    }

    fn overlapped(&self) -> OVERLAPPED {
        OVERLAPPED {
            hEvent: HANDLE(self.event.as_raw_handle()),
            ..Default::default()
        }
    }

    /// Writes one message
    fn write(&self, bytes: &[u8], deadline: Instant) -> Result<(), CallError> {
        let mut overlapped = self.overlapped();
        // SAFETY: the handle is open; `bytes` and `overlapped` stay alive until
        // `finish` has seen the I/O complete or be cancelled.
        let started = unsafe { WriteFile(self.handle(), Some(bytes), None, Some(&mut overlapped)) };
        match self.finish(&mut overlapped, started, deadline) {
            Ok(written) if written == bytes.len() => Ok(()),
            Ok(_) | Err(Unfinished::MoreData(_)) => Err(CallError::Disconnected),
            Err(Unfinished::Failed(e)) => Err(e),
        }
    }

    /// Reads one whole message
    fn read(&self, deadline: Instant) -> Result<Vec<u8>, CallError> {
        let mut message = Vec::new();
        let mut buffer = vec![0u8; READ_CHUNK];
        loop {
            let mut overlapped = self.overlapped();
            // SAFETY: the handle is open; `buffer` and `overlapped` stay alive
            // until `finish` has seen the I/O complete or be cancelled.
            let started = unsafe {
                ReadFile(
                    self.handle(),
                    Some(&mut buffer),
                    None,
                    Some(&mut overlapped),
                )
            };
            match self.finish(&mut overlapped, started, deadline) {
                Ok(read) => {
                    message.extend_from_slice(&buffer[..read]);
                    return Ok(message);
                }
                Err(Unfinished::MoreData(read)) => message.extend_from_slice(&buffer[..read]),
                Err(Unfinished::Failed(e)) => return Err(e),
            }
        }
    }

    /// Waits for an overlapped transfer until `deadline`, cancelling it when
    /// the time runs out, and returns the number of bytes moved
    fn finish(
        &self,
        overlapped: &mut OVERLAPPED,
        started: windows::core::Result<()>,
        deadline: Instant,
    ) -> Result<usize, Unfinished> {
        if let Err(e) = started {
            let code = e.code();
            if code != ERROR_IO_PENDING.to_hresult() && code != ERROR_MORE_DATA.to_hresult() {
                return Err(Unfinished::Failed(CallError::Disconnected));
            }
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        // SAFETY: the event handle is open for the life of `self`.
        let waited = unsafe { WaitForSingleObject(self.event_handle(), millis(remaining)) };
        let mut moved = 0u32;
        if waited != WAIT_OBJECT_0 {
            // SAFETY: cancels only this transfer, then waits for the cancellation
            // to land so the buffer and `overlapped` are no longer in use.
            unsafe {
                let _ = CancelIoEx(self.handle(), Some(overlapped));
                let _ = GetOverlappedResult(self.handle(), overlapped, &mut moved, true);
            }
            return Err(Unfinished::Failed(CallError::Timeout));
        }
        // SAFETY: the transfer has completed (its event is signalled).
        match unsafe { GetOverlappedResult(self.handle(), overlapped, &mut moved, false) } {
            Ok(()) => Ok(moved as usize),
            Err(e) if e.code() == ERROR_MORE_DATA.to_hresult() => {
                Err(Unfinished::MoreData(moved as usize))
            }
            Err(_) => Err(Unfinished::Failed(CallError::Disconnected)),
        }
    }

    fn event_handle(&self) -> HANDLE {
        HANDLE(self.event.as_raw_handle())
    }
}

/// A NUL-terminated UTF-16 copy of `text`
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// `duration` in whole milliseconds for a Win32 wait, rounded up and kept
/// below `INFINITE`
fn millis(duration: Duration) -> u32 {
    let ms = duration.as_millis() + u128::from(duration.subsec_nanos() % 1_000_000 != 0);
    ms.min(u128::from(u32::MAX - 1)) as u32
}
