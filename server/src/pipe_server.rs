// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! The named pipe the TIPs connect to
//!
//! The pipe sits directly under `\\.\pipe\` with the user's SID in its name,
//! and its security descriptor is [`sekka_protocol::pipe_sddl`]. Each
//! connection gets its own I/O thread, which turns pipe messages into calls to
//! the owner thread through an [`InProcessConnection`].

use crate::{InProcessConnection, Server, ServerConfig, StopSignal};
use sekka_protocol::{
    decode_request, encode_response, pipe_sddl, Endpoint, PipeClient, Response, Transport,
};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::thread;
use std::time::Duration;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{
    GetLastError, LocalFree, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_MORE_DATA,
    ERROR_PIPE_CONNECTED, HANDLE, HLOCAL,
};
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::Storage::FileSystem::{
    FlushFileBuffers, ReadFile, WriteFile, FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_MESSAGE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_MESSAGE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};
use windows::Win32::System::Threading::CreateMutexW;

/// The pipe's buffer sizes; a message is a few hundred bytes at most
const PIPE_BUFFER: u32 = 4096;

/// How long an I/O thread waits for the owner thread to answer
const OWNER_TIMEOUT: Duration = Duration::from_secs(60);

/// How long the waker keeps trying to connect to this server's own pipe after
/// a stop, so the listening loop wakes up and returns
const WAKE_TIMEOUT: Duration = Duration::from_secs(5);

/// Why [`run`] returned
#[derive(Debug)]
pub enum Stopped {
    /// Another server already serves this endpoint
    AlreadyRunning,
    /// The pipe could not be set up
    Failed(windows::core::Error),
    /// A client sent `Stop`: the requests queued before it were answered and
    /// the user dictionary was saved
    Requested,
}

/// Serves `endpoint` for the user `user_sid` until a client sends `Stop`
///
/// Returns [`Stopped::AlreadyRunning`] at once when another server holds the
/// endpoint, so a second start (two TIPs racing) just exits. Returns
/// [`Stopped::Requested`] only after the owner thread has saved the user
/// dictionary and ended.
pub fn run(endpoint: &Endpoint, user_sid: &str, config: ServerConfig) -> Stopped {
    let instance = wide(&endpoint.instance_name);
    // SAFETY: `instance` is a NUL-terminated wide string that outlives the call.
    let mutex = match unsafe { CreateMutexW(None, false, PCWSTR(instance.as_ptr())) } {
        Ok(raw) => raw,
        Err(e) => return Stopped::Failed(e),
    };
    // SAFETY: reads this thread's last error, set by CreateMutexW just above.
    let existed = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    // SAFETY: CreateMutexW succeeded, so `mutex` is an open handle we own. It
    // stays open (and the name taken) while this function runs.
    let _mutex = unsafe { OwnedHandle::from_raw_handle(mutex.0) };
    if existed {
        return Stopped::AlreadyRunning;
    }

    let descriptor = match SecurityDescriptor::from_sddl(&pipe_sddl(user_sid)) {
        Ok(descriptor) => descriptor,
        Err(e) => return Stopped::Failed(e),
    };
    let server = Server::start(config);
    let stop = server.stop_signal();
    wake_on_stop(stop.clone(), endpoint.clone());
    let name = wide(&endpoint.pipe_name);
    let mut first = true;
    loop {
        if stop.is_set() {
            return Stopped::Requested;
        }
        let pipe = match create_instance(&name, &descriptor, first) {
            Ok(pipe) => pipe,
            Err(e) if first && e.code() == ERROR_ACCESS_DENIED.to_hresult() => {
                // FILE_FLAG_FIRST_PIPE_INSTANCE: someone else made the pipe first.
                return Stopped::AlreadyRunning;
            }
            Err(e) => return Stopped::Failed(e),
        };
        first = false;
        // SAFETY: `pipe` is an open pipe instance; the call blocks until a
        // client connects.
        let connected = unsafe { ConnectNamedPipe(HANDLE(pipe.as_raw_handle()), None) };
        match connected {
            Ok(()) => {}
            Err(e) if e.code() == ERROR_PIPE_CONNECTED.to_hresult() => {}
            Err(_) => continue,
        }
        if stop.is_set() {
            // The waker (or a client too late) connected: the pipe instance
            // is closed on return, and the client sees the server gone.
            return Stopped::Requested;
        }
        let conn = server.connect_in_process();
        let spawned = thread::Builder::new()
            .name("sekka-pipe".to_string())
            .spawn(move || serve_connection(pipe, conn));
        if spawned.is_err() {
            // The pipe and the connection were moved into the closure that
            // failed to start, and are closed with it.
            continue;
        }
    }
}

/// Starts a thread that waits for the owner thread to end and then connects
/// to this server's own pipe once, so the listening loop's `ConnectNamedPipe`
/// returns and sees the stop
///
/// When no pipe instance is listening at that moment (the loop is between two
/// of them), it tries again until [`WAKE_TIMEOUT`]. A thread that cannot be
/// started leaves the loop to notice the stop at the next client.
fn wake_on_stop(stop: StopSignal, endpoint: Endpoint) {
    let _ = thread::Builder::new()
        .name("sekka-stop-waker".to_string())
        .spawn(move || {
            stop.wait();
            let deadline = std::time::Instant::now() + WAKE_TIMEOUT;
            while std::time::Instant::now() < deadline {
                if PipeClient::connect(&endpoint, Duration::from_millis(100)).is_ok() {
                    return;
                }
                thread::sleep(Duration::from_millis(20));
            }
        });
}

/// Creates one instance of the pipe
fn create_instance(
    name: &[u16],
    descriptor: &SecurityDescriptor,
    first: bool,
) -> windows::core::Result<OwnedHandle> {
    let attributes = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor.0 .0,
        bInheritHandle: false.into(),
    };
    let mut open_mode = PIPE_ACCESS_DUPLEX;
    if first {
        open_mode |= FILE_FLAG_FIRST_PIPE_INSTANCE;
    }
    // SAFETY: `name` is NUL-terminated, and `attributes` and the descriptor it
    // points to outlive the call.
    let raw = unsafe {
        CreateNamedPipeW(
            PCWSTR(name.as_ptr()),
            open_mode,
            PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_UNLIMITED_INSTANCES,
            PIPE_BUFFER,
            PIPE_BUFFER,
            0,
            Some(&attributes as *const SECURITY_ATTRIBUTES),
        )
    };
    if raw.is_invalid() {
        return Err(windows::core::Error::from_thread());
    }
    // SAFETY: CreateNamedPipeW succeeded, so `raw` is an open handle we own.
    Ok(unsafe { OwnedHandle::from_raw_handle(raw.0) })
}

/// Answers one client until it goes away
///
/// Dropping `conn` at the end frees the client's context and saves the user
/// dictionary.
fn serve_connection(pipe: OwnedHandle, mut conn: InProcessConnection) {
    let handle = HANDLE(pipe.as_raw_handle());
    while let Some(message) = read_message(handle) {
        let response = match decode_request(&message) {
            Ok(request) => match conn.call(&request, OWNER_TIMEOUT) {
                Ok(response) => response,
                Err(_) => break,
            },
            Err(e) => Response::Error(e),
        };
        if !write_message(handle, &encode_response(&response)) {
            break;
        }
    }
    // SAFETY: `handle` is the open server end of the pipe.
    unsafe {
        let _ = FlushFileBuffers(handle);
        let _ = DisconnectNamedPipe(handle);
    }
}

/// Reads one whole message; `None` when the client is gone
fn read_message(handle: HANDLE) -> Option<Vec<u8>> {
    let mut message = Vec::new();
    let mut buffer = vec![0u8; PIPE_BUFFER as usize];
    loop {
        let mut read = 0u32;
        // SAFETY: a synchronous read into `buffer`, which outlives the call.
        let result = unsafe { ReadFile(handle, Some(&mut buffer), Some(&mut read), None) };
        message.extend_from_slice(&buffer[..read as usize]);
        match result {
            Ok(()) => return Some(message),
            Err(e) if e.code() == ERROR_MORE_DATA.to_hresult() => {}
            Err(_) => return None,
        }
    }
}

/// Writes one message; false when the client is gone
fn write_message(handle: HANDLE, bytes: &[u8]) -> bool {
    let mut written = 0u32;
    // SAFETY: a synchronous write from `bytes`, which outlives the call.
    let result = unsafe { WriteFile(handle, Some(bytes), Some(&mut written), None) };
    result.is_ok() && written as usize == bytes.len()
}

/// A security descriptor made from SDDL, freed on drop
struct SecurityDescriptor(PSECURITY_DESCRIPTOR);

impl SecurityDescriptor {
    fn from_sddl(sddl: &str) -> windows::core::Result<SecurityDescriptor> {
        let text = wide(sddl);
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // SAFETY: `text` is NUL-terminated; `descriptor` receives a LocalAlloc'ed
        // descriptor that Drop frees.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                PCWSTR(text.as_ptr()),
                SDDL_REVISION_1,
                &mut descriptor,
                None,
            )
        }?;
        Ok(SecurityDescriptor(descriptor))
    }
}

impl Drop for SecurityDescriptor {
    fn drop(&mut self) {
        // SAFETY: the descriptor came from LocalAlloc in
        // ConvertStringSecurityDescriptorToSecurityDescriptorW and is freed once.
        unsafe { LocalFree(Some(HLOCAL(self.0 .0))) };
    }
}

/// A NUL-terminated UTF-16 copy of `text`
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}
