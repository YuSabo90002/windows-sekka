// SPDX-FileCopyrightText: 2026 yuta <yusabo90002@gmail.com>
//
// SPDX-License-Identifier: GPL-3.0-or-later

//! The owner thread: the one thread that holds the dictionaries and every
//! input context
//!
//! libsekka's dictionaries are neither `Send` nor `Sync`, so they and the
//! contexts that share them are created, used and freed on this thread alone.
//! Connections only send it commands over a channel.

use crate::paths::{default_master_dict, default_user_dict};
use crate::session::Session;
use crate::ServerConfig;
use sekka::capi::{self, SekkaDictionaryFfi};
use sekka_config::{Loaded, Settings};
use sekka_protocol::{CallError, Request, Response, Transport};
use std::collections::HashMap;
use std::ffi::{c_int, CString};
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// What a connection asks of the owner thread
enum Command {
    /// A new connection: create its context
    Open(u64),
    /// A request of a connection, answered on `reply`
    Call {
        conn: u64,
        request: Request,
        reply: Sender<Response>,
    },
    /// The connection closed: free its context
    ///
    /// The user dictionary is not saved here: a save flushes it to disk, and
    /// every other connection's next answer would wait behind that flush.
    Close(u64),
    /// The worker opened the dictionaries a reload asked for
    Opened(Opened),
    /// Free everything, save the user dictionary and stop
    Shutdown,
}

/// A running server: the owner thread and the way to reach it
pub struct Server {
    commands: Sender<Command>,
    next_conn: Arc<AtomicU64>,
    owner: Option<JoinHandle<()>>,
    stopped: StopSignal,
}

/// Tells, on any thread, that the owner thread of a [`Server`] has ended
///
/// It is set once the owner thread has freed every context, saved the user
/// dictionary, stopped its worker and freed the dictionaries: after a
/// [`Request::Stop`], or when the server is dropped.
#[derive(Clone, Default)]
pub struct StopSignal(Arc<(Mutex<bool>, Condvar)>);

impl StopSignal {
    fn set(&self) {
        let (stopped, changed) = &*self.0;
        *stopped.lock().unwrap_or_else(PoisonError::into_inner) = true;
        changed.notify_all();
    }

    /// Whether the owner thread has ended
    pub fn is_set(&self) -> bool {
        *self.0 .0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits until the owner thread has ended
    pub fn wait(&self) {
        let (stopped, changed) = &*self.0;
        let mut guard = stopped.lock().unwrap_or_else(PoisonError::into_inner);
        while !*guard {
            guard = changed.wait(guard).unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Waits at most `timeout` until the owner thread has ended; whether it has
    pub fn wait_timeout(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        let (stopped, changed) = &*self.0;
        let mut guard = stopped.lock().unwrap_or_else(PoisonError::into_inner);
        while !*guard {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            guard = changed
                .wait_timeout(guard, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        true
    }
}

impl Server {
    /// Starts the owner thread, which reads the settings file and opens the
    /// dictionaries of `config`, and returns once they are open
    ///
    /// A `ReloadSettings` request reads the settings file again; see
    /// [`sekka_protocol::Request::ReloadSettings`].
    ///
    /// So a server that can be reached (the pipe is made after this returns)
    /// can also answer: a client's first key does not wait for the
    /// dictionaries to open, which can take longer than the key's time limit.
    ///
    /// A dictionary that cannot be opened does not stop the server: it keeps
    /// running without it and says so in every `Hello` response. So does a
    /// settings file with invalid values: those items take their defaults.
    pub fn start(config: ServerConfig) -> Server {
        Server::spawn(move |to_owner| Owner::open(&config, to_owner))
    }

    /// [`Server::start`], with every save of the user dictionary taking
    /// `save_delay` longer, as a slow disk would
    #[cfg(test)]
    fn start_with_save_delay(config: ServerConfig, save_delay: Duration) -> Server {
        Server::spawn(move |to_owner| Owner {
            save_delay,
            ..Owner::open(&config, to_owner)
        })
    }

    /// Starts the owner thread with the owner `open` makes, and returns once
    /// it is made
    ///
    /// `open` gets a way to send the owner thread commands, for the worker
    /// that opens dictionaries for it.
    fn spawn(open: impl FnOnce(Sender<Command>) -> Owner + Send + 'static) -> Server {
        let (commands, receiver) = mpsc::channel();
        let (ready, opened) = mpsc::sync_channel(1);
        let to_owner = commands.clone();
        let stopped = StopSignal::default();
        let signal = stopped.clone();
        let owner = thread::Builder::new()
            .name("sekka-owner".to_string())
            .spawn(move || {
                let owner = open(to_owner);
                let _ = ready.send(());
                // `run` frees everything it holds before it returns, so the
                // user dictionary is saved and closed once the signal is set.
                owner.run(receiver);
                signal.set();
            })
            .expect("the owner thread starts");
        // An owner thread that died while opening drops `ready`; its server
        // then answers every connection with `Disconnected`, as before.
        let _ = opened.recv();
        Server {
            commands,
            next_conn: Arc::new(AtomicU64::new(1)),
            owner: Some(owner),
            stopped,
        }
    }

    /// A new connection in this process, with its own input context
    pub fn connect_in_process(&self) -> InProcessConnection {
        let id = self.next_conn.fetch_add(1, Ordering::Relaxed);
        let open = self.commands.send(Command::Open(id)).is_ok();
        InProcessConnection {
            id,
            commands: open.then(|| self.commands.clone()),
        }
    }

    /// What tells that the owner thread has ended, for another thread to wait on
    ///
    /// A [`Request::Stop`] from any connection ends it; the pipe server waits
    /// for that to end the process.
    pub fn stop_signal(&self) -> StopSignal {
        self.stopped.clone()
    }

    /// Waits at most `timeout` for the owner thread to end after a
    /// [`Request::Stop`]; whether it has ended
    ///
    /// Once it returns true, every context is freed and the user dictionary
    /// is saved and closed, so a new server can open the same one.
    pub fn wait_stopped(&self, timeout: Duration) -> bool {
        self.stopped.wait_timeout(timeout)
    }

    /// Stops the server: every context is freed and the user dictionary saved
    ///
    /// Connections still open get [`CallError::Disconnected`] from then on.
    pub fn shutdown(self) {
        // Drop does the work.
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Shutdown);
        if let Some(owner) = self.owner.take() {
            let _ = owner.join();
        }
    }
}

/// A connection to a [`Server`] in the same process
///
/// It behaves like the pipe client: a call that times out closes the
/// connection, and every later call returns [`CallError::Disconnected`].
/// Dropping it closes the connection.
pub struct InProcessConnection {
    id: u64,
    /// `None` once the connection is closed
    commands: Option<Sender<Command>>,
}

impl Transport for InProcessConnection {
    fn call(&mut self, request: &Request, timeout: Duration) -> Result<Response, CallError> {
        let commands = self.commands.as_ref().ok_or(CallError::Disconnected)?;
        let (reply, response) = mpsc::channel();
        let sent = commands.send(Command::Call {
            conn: self.id,
            request: request.clone(),
            reply,
        });
        if sent.is_err() {
            self.commands = None;
            return Err(CallError::Disconnected);
        }
        match response.recv_timeout(timeout) {
            Ok(response) => Ok(response),
            Err(RecvTimeoutError::Timeout) => {
                self.close();
                Err(CallError::Timeout)
            }
            Err(RecvTimeoutError::Disconnected) => {
                self.commands = None;
                Err(CallError::Disconnected)
            }
        }
    }
}

impl InProcessConnection {
    fn close(&mut self) {
        if let Some(commands) = self.commands.take() {
            let _ = commands.send(Command::Close(self.id));
        }
    }
}

impl Drop for InProcessConnection {
    fn drop(&mut self) {
        self.close();
    }
}

/// The state of the owner thread
///
/// The user dictionary is saved only when the server stops. What a connection
/// learns reaches the disk by sled's own background flush (libsekka opens it
/// with sled's default `flush_every_ms`, 500ms), so no answer waits for a
/// flush. The trade-off: if the server process is killed or the power fails,
/// about the last 500ms of learning can be lost.
struct Owner {
    config: ServerConfig,
    dicts: Dictionaries,
    /// Where the dictionaries in use came from
    master_place: Place,
    user_place: Place,
    /// What is wrong with each dictionary now, as a part of the notice
    master_problem: Option<String>,
    user_problem: Option<String>,
    /// The settings every new context gets, as last read
    settings: Settings,
    /// What is wrong with the settings as last read
    settings_notice: Option<String>,
    sessions: HashMap<u64, Session>,
    /// The line every `Hello` carries now
    notice: Option<String>,
    /// The line the connections were told last; a reload tells only another
    told: Option<String>,
    reload: Reload,
    /// The thread that opens and frees dictionaries off this one; `None` when
    /// it could not be started
    worker: Option<Worker>,
    /// How much longer each save of the user dictionary takes (tests only)
    #[cfg(test)]
    save_delay: Duration,
}

/// The `ReloadSettings` requests being answered and waiting
#[derive(Default)]
struct Reload {
    /// Whether dictionaries are being opened for the reload in progress
    opening: bool,
    /// Where to send `Reloaded` when the reload in progress is done
    answering: Vec<Sender<Response>>,
    /// Requests that came while dictionaries were being opened: one more
    /// reload answers them, so they see the file as it is then
    queued: Vec<Sender<Response>>,
}

impl Owner {
    fn open(config: &ServerConfig, to_owner: Sender<Command>) -> Owner {
        let loaded = read_settings(config);
        let settings = loaded.settings.clone();
        let (master_place, user_place) = places(config, &settings);
        thread::sleep(config.dictionary_open_delay);
        let master = DictHandle::open_master(&master_place);
        let user = DictHandle::open_user(&user_place);
        let master_problem = master
            .is_null()
            .then(|| master_problem(&master_place, false));
        let user_problem = user.is_null().then(|| user_problem(&user_place, false));
        let settings_notice = loaded.notice();
        let notice = joined_notice(
            dictionary_notice(&master_problem, &user_problem),
            settings_notice.clone(),
        );
        Owner {
            config: config.clone(),
            dicts: Dictionaries { master, user },
            master_place,
            user_place,
            master_problem,
            user_problem,
            settings,
            settings_notice,
            sessions: HashMap::new(),
            told: notice.clone(),
            notice,
            reload: Reload::default(),
            worker: Worker::start(to_owner, config.dictionary_open_delay),
            #[cfg(test)]
            save_delay: Duration::ZERO,
        }
    }

    fn save_user_dict(&self) {
        #[cfg(test)]
        thread::sleep(self.save_delay);
        self.dicts.user.save();
    }

    fn run(mut self, commands: Receiver<Command>) {
        // A closed channel (every sender gone) stops the thread like Shutdown.
        while let Ok(command) = commands.recv() {
            match command {
                Command::Open(conn) => {
                    let dicts = self.dicts.in_priority_order();
                    if let Some(session) = Session::new(&dicts, &self.settings) {
                        self.sessions.insert(conn, session);
                    }
                }
                Command::Call {
                    request: Request::ReloadSettings,
                    reply,
                    ..
                } => self.reload_settings(reply),
                Command::Call {
                    request: Request::Stop,
                    reply,
                    ..
                } => {
                    // Every request queued before this one has been answered
                    // (this thread answers them in order). The save below is
                    // this thread's last work, so no key waits behind it.
                    let _ = reply.send(Response::Stopping);
                    break;
                }
                Command::Call {
                    conn,
                    request,
                    reply,
                } => {
                    let response = match self.sessions.get_mut(&conn) {
                        Some(session) => session.respond(&request, self.notice.as_deref()),
                        None => Response::Error("no input context for this connection".to_string()),
                    };
                    let reply_delay = self.config.reply_delay;
                    if !reply_delay.is_zero() && !matches!(request, Request::Hello { .. }) {
                        thread::sleep(reply_delay);
                    }
                    let _ = reply.send(response);
                }
                Command::Opened(opened) => self.dictionaries_opened(opened),
                Command::Close(conn) => {
                    self.sessions.remove(&conn);
                }
                Command::Shutdown => break,
            }
        }
        // Contexts share the dictionaries, so they go first.
        self.sessions.clear();
        self.save_user_dict();
        // A reload's dictionaries still being opened, and old ones still to be
        // saved and freed, are finished first. What the worker sends back now
        // stays in `commands` and is freed with it, as are the requests that
        // came after the stop: their callers get `Disconnected`.
        if let Some(worker) = self.worker.take() {
            worker.stop();
        }
    }

    /// A `ReloadSettings` request: reload now, or once the dictionaries being
    /// opened for the reload in progress are in
    fn reload_settings(&mut self, reply: Sender<Response>) {
        if self.reload.opening {
            self.reload.queued.push(reply);
        } else {
            self.reload.answering.push(reply);
            self.start_reload();
        }
    }

    /// Reads the settings file again and applies it to every context, as
    /// fcitx5-sekka's `reloadConfig` does; a dictionary whose place changed is
    /// handed to the worker to open, and the reload finishes when it is in
    fn start_reload(&mut self) {
        let loaded = read_settings(&self.config);
        self.settings = loaded.settings.clone();
        self.settings_notice = loaded.notice();
        for session in self.sessions.values_mut() {
            session.apply(&self.settings);
        }

        let (master_place, user_place) = places(&self.config, &self.settings);
        let reopen = Reopen {
            master: (master_place != self.master_place).then_some(master_place),
            user: (user_place != self.user_place).then_some(user_place),
        };
        // An unchanged dictionary keeps what is wrong with it from the start,
        // and loses what a failed reopen added.
        if reopen.master.is_none() {
            self.master_problem = self
                .dicts
                .master
                .is_null()
                .then(|| master_problem(&self.master_place, false));
        }
        if reopen.user.is_none() {
            self.user_problem = self
                .dicts
                .user
                .is_null()
                .then(|| user_problem(&self.user_place, false));
        }
        if reopen.master.is_none() && reopen.user.is_none() {
            self.finish_reload();
            return;
        }

        self.reload.opening = true;
        let sent = match &self.worker {
            Some(worker) => worker.jobs.send(Job::Open(reopen)),
            None => Err(mpsc::SendError(Job::Open(reopen))),
        };
        if let Err(mpsc::SendError(Job::Open(reopen))) = sent {
            // No worker to open them: they could not be opened.
            self.dictionaries_opened(reopen.failed());
        }
    }

    /// The worker opened (or failed to open) the dictionaries of a reload:
    /// every context takes the ones that opened, a failed one leaves the
    /// dictionary in use as it is, and the reload finishes
    fn dictionaries_opened(&mut self, opened: Opened) {
        let mut retired = Vec::new();
        if let Some((place, dict)) = opened.master {
            if dict.is_null() {
                self.master_problem = Some(master_problem(&place, !self.dicts.master.is_null()));
            } else {
                retired.push(std::mem::replace(&mut self.dicts.master, dict));
                self.master_place = place;
                self.master_problem = None;
            }
        }
        if let Some((place, dict)) = opened.user {
            if dict.is_null() {
                self.user_problem = Some(user_problem(&place, !self.dicts.user.is_null()));
            } else {
                retired.push(std::mem::replace(&mut self.dicts.user, dict));
                self.user_place = place;
                self.user_problem = None;
            }
        }
        if !retired.is_empty() {
            let dicts = self.dicts.in_priority_order();
            for session in self.sessions.values_mut() {
                session.set_dictionaries(&dicts);
            }
        }
        // No context uses the retired handles now. Freeing the last reference
        // to a user dictionary flushes it, so the worker does that, not this
        // thread, where the next key would wait behind it.
        for dict in retired.into_iter().filter(|dict| !dict.is_null()) {
            if let Some(worker) = &self.worker {
                let _ = worker.jobs.send(Job::Free(dict));
            }
        }
        self.reload.opening = false;
        self.finish_reload();
    }

    /// Updates the notice, marks it on every connection when it is new, and
    /// answers the requests of this reload; then starts one more reload for
    /// the requests that came meanwhile
    fn finish_reload(&mut self) {
        let notice = joined_notice(
            dictionary_notice(&self.master_problem, &self.user_problem),
            self.settings_notice.clone(),
        );
        self.notice.clone_from(&notice);
        let new = match notice {
            None => {
                // Nothing wrong now: forget the last line, so the next problem
                // is told even when it is the same again.
                self.told = None;
                for session in self.sessions.values_mut() {
                    session.tell(None);
                }
                None
            }
            Some(_) if notice == self.told => None,
            Some(_) => {
                self.told.clone_from(&notice);
                for session in self.sessions.values_mut() {
                    session.tell(notice.clone());
                }
                notice
            }
        };
        for reply in self.reload.answering.drain(..) {
            let _ = reply.send(Response::Reloaded {
                notice: new.clone(),
            });
        }
        if !self.reload.queued.is_empty() {
            self.reload.answering = std::mem::take(&mut self.reload.queued);
            self.start_reload();
        }
    }
}

/// Where a dictionary is; `None` when there is no place for it (`APPDATA`
/// is not set)
type Place = Option<PathBuf>;

/// The places of the master and the user dictionary: the command line's,
/// else the settings', else the default ones
fn places(config: &ServerConfig, settings: &Settings) -> (Place, Place) {
    let master = config
        .master_dict
        .clone()
        .or_else(|| configured_path(&settings.dictionary_path))
        .or_else(default_master_dict);
    let user = config
        .user_dict
        .clone()
        .or_else(|| configured_path(&settings.user_dictionary_path))
        .or_else(default_user_dict);
    (master, user)
}

/// The part of the notice about a master dictionary that could not be
/// opened at `place`; `in_use` when an earlier one stays in use
fn master_problem(place: &Place, in_use: bool) -> String {
    let after = if in_use {
        "前の辞書のまま変換します。"
    } else {
        "漢字に変換できません。"
    };
    format!(
        "マスター辞書を開けませんでした（{}）。{after}",
        shown(place.as_deref())
    )
}

/// The part of the notice about a user dictionary that could not be opened
/// at `place`; `in_use` when an earlier one stays in use
fn user_problem(place: &Place, in_use: bool) -> String {
    let after = if in_use {
        "前のユーザー辞書を使い続けます。"
    } else {
        "学習した語は保存されません。"
    };
    format!(
        "ユーザー辞書を開けませんでした（{}）。{after}",
        shown(place.as_deref())
    )
}

/// The dictionaries' part of the notice, as one line
fn dictionary_notice(master: &Option<String>, user: &Option<String>) -> Option<String> {
    let problems = [master, user]
        .into_iter()
        .flatten()
        .map(String::as_str)
        .collect::<Vec<_>>();
    (!problems.is_empty()).then(|| format!("Sekka: {}", problems.join(" ")))
}

/// The dictionary handles in use
struct Dictionaries {
    master: DictHandle,
    user: DictHandle,
}

impl Dictionaries {
    /// The handles a context uses, the user dictionary first so it wins
    fn in_priority_order(&self) -> Vec<*mut SekkaDictionaryFfi> {
        [self.user.0, self.master.0]
            .into_iter()
            .filter(|dict| !dict.is_null())
            .collect()
    }
}

/// One libsekka dictionary handle (null when it could not be opened), freed
/// on drop
struct DictHandle(*mut SekkaDictionaryFfi);

// SAFETY: a handle is libsekka's Box of an `Arc` of its `ImmutableFileDict` or
// `UserDict`. Both hold only data that is safe to use from any thread (a file
// and its read-only mmap; a sled database, `RwLock`s and atomics), and the
// `Arc`'s count is atomic. A handle moves between threads only while one
// thread holds it: the worker opens it and hands it to the owner thread before
// any context gets it, and the owner thread hands it back to be freed only
// after every context has been given other dictionaries.
unsafe impl Send for DictHandle {}

impl DictHandle {
    /// Opens the master dictionary at `place`; null on failure
    fn open_master(place: &Place) -> DictHandle {
        DictHandle(place.as_deref().map_or(ptr::null_mut(), open_master))
    }

    /// Opens the user dictionary at `place`, creating its folder; null on failure
    fn open_user(place: &Place) -> DictHandle {
        DictHandle(place.as_deref().map_or(ptr::null_mut(), open_user))
    }

    fn is_null(&self) -> bool {
        self.0.is_null()
    }

    /// Saves the dictionary to disk (nothing for a master dictionary)
    fn save(&self) {
        if !self.0.is_null() {
            // SAFETY: `self.0` is a live handle owned by this struct.
            unsafe { capi::sekka_dictionary_save(self.0) };
        }
    }
}

impl Drop for DictHandle {
    fn drop(&mut self) {
        // SAFETY: the handle is null or came from libsekka, and is freed only
        // here; no context still to be used refers to it through this pointer.
        unsafe { capi::sekka_free_dictionary(self.0) };
    }
}

/// The dictionaries a reload opens: `Some` for each one whose place changed
struct Reopen {
    master: Option<Place>,
    user: Option<Place>,
}

impl Reopen {
    /// What opening them gives when none can be opened
    fn failed(self) -> Opened {
        Opened {
            master: self
                .master
                .map(|place| (place, DictHandle(ptr::null_mut()))),
            user: self.user.map(|place| (place, DictHandle(ptr::null_mut()))),
        }
    }
}

/// What the worker opened for a [`Reopen`]: the place and the handle (null
/// when it could not be opened) of each one asked for
struct Opened {
    master: Option<(Place, DictHandle)>,
    user: Option<(Place, DictHandle)>,
}

/// A job of the worker
enum Job {
    /// Open these dictionaries and send them to the owner thread
    Open(Reopen),
    /// Save and free a dictionary no context uses any more
    Free(DictHandle),
}

/// The thread that opens and frees dictionaries for the owner thread
///
/// Opening a dictionary, or freeing a user dictionary (which flushes it), can
/// take longer than a key's time limit; here no key waits for it. Its jobs run
/// in order, so a user dictionary is freed before the same file is opened
/// again.
struct Worker {
    jobs: Sender<Job>,
    thread: JoinHandle<()>,
}

impl Worker {
    /// Starts the worker; `None` when the thread cannot be started
    fn start(to_owner: Sender<Command>, open_delay: Duration) -> Option<Worker> {
        let (jobs, received) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("sekka-dictionaries".to_string())
            .spawn(move || {
                while let Ok(job) = received.recv() {
                    match job {
                        Job::Open(reopen) => {
                            thread::sleep(open_delay);
                            let opened = Opened {
                                master: reopen.master.map(|place| {
                                    let dict = DictHandle::open_master(&place);
                                    (place, dict)
                                }),
                                user: reopen.user.map(|place| {
                                    let dict = DictHandle::open_user(&place);
                                    (place, dict)
                                }),
                            };
                            // A stopped owner thread drops them, which frees them.
                            let _ = to_owner.send(Command::Opened(opened));
                        }
                        Job::Free(dict) => {
                            dict.save();
                            drop(dict);
                        }
                    }
                }
            })
            .ok()?;
        Some(Worker { jobs, thread })
    }

    /// Lets the worker finish its jobs, and waits for it
    fn stop(self) {
        drop(self.jobs);
        let _ = self.thread.join();
    }
}

/// The settings file of `config`, read; the defaults when there is no place
/// for it (`APPDATA` is not set)
fn read_settings(config: &ServerConfig) -> Loaded {
    match config.settings.clone().or_else(sekka_config::default_path) {
        Some(path) => sekka_config::load(&path),
        None => Loaded {
            settings: Settings::default(),
            invalid: Vec::new(),
            unreadable: false,
        },
    }
}

/// A dictionary path of the settings; `None` when it is empty
fn configured_path(path: &str) -> Option<PathBuf> {
    (!path.is_empty()).then(|| PathBuf::from(path))
}

/// The dictionaries' notice and the settings' notice as one line
fn joined_notice(dicts: Option<String>, settings: Option<String>) -> Option<String> {
    match (dicts, settings) {
        (Some(dicts), Some(settings)) => {
            let settings = settings.strip_prefix("Sekka: ").unwrap_or(&settings);
            Some(format!("{dicts} {settings}"))
        }
        (dicts, settings) => dicts.or(settings),
    }
}

/// How a dictionary path appears in the notice
fn shown(path: Option<&Path>) -> String {
    path.map_or_else(
        || "場所が分かりません".to_string(),
        |p| p.display().to_string(),
    )
}

/// The path as the NUL-terminated UTF-8 string libsekka takes
fn c_path(path: &Path) -> Option<CString> {
    CString::new(path.to_str()?).ok()
}

/// Opens the master dictionary; null on failure
fn open_master(path: &Path) -> *mut SekkaDictionaryFfi {
    let Some(path) = c_path(path) else {
        return ptr::null_mut();
    };
    let mut error: c_int = capi::SEKKA_DICT_OK;
    // SAFETY: `path` and `error` outlive the call; the encoding may be null.
    unsafe { capi::sekka_file_dict_new_with_error(path.as_ptr(), ptr::null(), &mut error) }
}

/// Opens the user dictionary, creating its folder; null on failure
fn open_user(path: &Path) -> *mut SekkaDictionaryFfi {
    if let Some(folder) = path.parent().filter(|f| !f.as_os_str().is_empty()) {
        // A failure shows up as the open below failing.
        let _ = std::fs::create_dir_all(folder);
    }
    let Some(path) = c_path(path) else {
        return ptr::null_mut();
    };
    // SAFETY: `path` outlives the call; the encoding may be null.
    unsafe { capi::sekka_user_dict_new(path.as_ptr(), ptr::null()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sekka_protocol::{KeyInput, Output, PROTOCOL_VERSION};
    use std::path::PathBuf;
    use std::time::Instant;

    /// A scratch folder of one test, removed on drop
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(test: &str) -> Scratch {
            let dir = std::env::temp_dir()
                .join(format!("sekka-server-unit-{}-{test}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Scratch(dir)
        }

        /// Dictionaries that are not there, so nothing outside this folder is touched
        fn config(&self) -> ServerConfig {
            ServerConfig {
                master_dict: Some(self.0.join("missing").join("master-dict.db")),
                user_dict: Some(self.0.join("user-dict.db")),
                settings: Some(self.0.join("missing").join("config.json")),
                reply_delay: Duration::ZERO,
                dictionary_open_delay: Duration::ZERO,
            }
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Regression: `start` used to return before the owner thread had opened
    /// the dictionaries, so the pipe listened while the first key still had
    /// to wait for them, past its 100ms limit
    #[test]
    fn start_returns_once_the_dictionaries_are_open() {
        let scratch = Scratch::new("ready");
        let user_dict = scratch.0.join("user").join("user-dict.db");
        let server = Server::start(ServerConfig {
            user_dict: Some(user_dict.clone()),
            ..scratch.config()
        });
        assert!(
            user_dict.exists(),
            "the user dictionary is open when start returns"
        );
        server.shutdown();
    }

    /// The TIP's time limit of one key (`KEY_BUDGET` in `tip/src/client.rs`)
    const KEY_BUDGET: Duration = Duration::from_millis(100);

    /// The press of one ASCII letter, with Shift when it is uppercase
    fn letter(c: char) -> KeyInput {
        let shift = if c.is_ascii_uppercase() { 0x1 } else { 0 };
        KeyInput {
            vk: c.to_ascii_uppercase() as u32,
            ch: c as u32,
            ch_plain: c as u32,
            modifiers: shift,
            ..KeyInput::default()
        }
    }

    /// Sends `request` within `deadline`, as the TIP does, and returns the output
    fn output(conn: &mut InProcessConnection, request: &Request, deadline: Instant) -> Output {
        let left = deadline.saturating_duration_since(Instant::now());
        match conn.call(request, left) {
            Ok(Response::Output(output)) => output,
            other => panic!("{request:?}: {other:?}"),
        }
    }

    /// Regression: closing a connection that had learned used to save the
    /// user dictionary on the owner thread, and the next connection's first
    /// key waited behind that flush, past its 100ms limit (the `Kanji` row of
    /// the TIP's key table lost its `Ka`)
    #[test]
    fn a_close_does_not_make_the_next_key_wait_for_a_save() {
        let scratch = Scratch::new("close-save");
        let server = Server::start_with_save_delay(scratch.config(), Duration::from_millis(300));

        // Connection A types, converts and commits (libsekka learns), then closes.
        let mut a = server.connect_in_process();
        let deadline = Instant::now() + Duration::from_secs(5);
        for c in "kanji".chars() {
            output(&mut a, &Request::ProcessKey(letter(c)), deadline);
        }
        let ctrl_j = KeyInput {
            vk: 0x4A,
            ch: 0x0A,
            ch_plain: 'j' as u32,
            modifiers: 0x4,
            ..KeyInput::default()
        };
        output(&mut a, &Request::ProcessKey(ctrl_j), deadline);
        let enter = KeyInput {
            vk: 0x0D,
            ch: 0x0D,
            ch_plain: 0x0D,
            ..KeyInput::default()
        };
        output(&mut a, &Request::ProcessKey(enter), deadline);
        drop(a);

        // Connection B's first key, Hello included, as the TIP sends it.
        let mut b = server.connect_in_process();
        let deadline = Instant::now() + KEY_BUDGET;
        let hello = b.call(
            &Request::Hello {
                version: PROTOCOL_VERSION,
            },
            deadline.saturating_duration_since(Instant::now()),
        );
        assert!(
            matches!(hello, Ok(Response::Hello { .. })),
            "Hello within the key budget: {hello:?}"
        );
        let mut last = output(&mut b, &Request::ProcessKey(letter('K')), deadline);
        for c in "anji".chars() {
            let deadline = Instant::now() + KEY_BUDGET;
            last = output(&mut b, &Request::ProcessKey(letter(c)), deadline);
        }
        assert_eq!(last.preedit, "Kanji", "Kanji: the romaji is the preedit");
        server.shutdown();
    }

    #[test]
    fn a_missing_master_dictionary_is_told_in_hello() {
        let scratch = Scratch::new("missing-master");
        let server = Server::start(scratch.config());
        let mut conn = server.connect_in_process();
        let hello = conn
            .call(
                &Request::Hello {
                    version: PROTOCOL_VERSION,
                },
                Duration::from_secs(5),
            )
            .unwrap();
        let Response::Hello { version, notice } = hello else {
            panic!("{hello:?}");
        };
        assert_eq!(version, PROTOCOL_VERSION);
        let notice = notice.expect("a notice");
        assert!(notice.contains("マスター辞書"), "{notice}");
        assert!(!notice.contains("ユーザー辞書"), "{notice}");
        assert!(!notice.contains('\n'));
        server.shutdown();
    }

    #[test]
    fn invalid_settings_are_told_in_hello_with_the_dictionaries() {
        let scratch = Scratch::new("settings-notice");
        let settings = scratch.0.join("settings").join("config.json");
        std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
        std::fs::write(&settings, r#"{"HintKey": "Ctrl+;"}"#).unwrap();
        let server = Server::start(ServerConfig {
            settings: Some(settings),
            ..scratch.config()
        });
        let mut conn = server.connect_in_process();
        let hello = conn
            .call(
                &Request::Hello {
                    version: PROTOCOL_VERSION,
                },
                Duration::from_secs(5),
            )
            .unwrap();
        let Response::Hello { notice, .. } = hello else {
            panic!("{hello:?}");
        };
        let notice = notice.expect("a notice");
        assert!(notice.starts_with("Sekka: "), "{notice}");
        assert!(notice.contains("マスター辞書"), "{notice}");
        assert!(notice.contains("HintKey"), "{notice}");
        assert_eq!(notice.matches("Sekka: ").count(), 1, "{notice}");
        assert!(!notice.contains('\n'));
        server.shutdown();
    }

    #[test]
    fn notices_join_into_one_line() {
        let dicts = Some("Sekka: 辞書".to_string());
        let settings = Some("Sekka: 設定".to_string());
        assert_eq!(
            joined_notice(dicts.clone(), settings.clone()).as_deref(),
            Some("Sekka: 辞書 設定")
        );
        assert_eq!(joined_notice(dicts.clone(), None), dicts);
        assert_eq!(joined_notice(None, settings.clone()), settings);
        assert_eq!(joined_notice(None, None), None);
    }

    #[test]
    fn another_protocol_version_is_an_error() {
        let scratch = Scratch::new("version");
        let server = Server::start(scratch.config());
        let mut conn = server.connect_in_process();
        let response = conn
            .call(&Request::Hello { version: 0 }, Duration::from_secs(5))
            .unwrap();
        assert!(matches!(response, Response::Error(_)), "{response:?}");
    }

    #[test]
    fn calls_after_shutdown_are_disconnected() {
        let scratch = Scratch::new("shutdown");
        let server = Server::start(scratch.config());
        let mut conn = server.connect_in_process();
        server.shutdown();
        let result = conn.call(&Request::Reset, Duration::from_secs(5));
        assert_eq!(result, Err(CallError::Disconnected));
    }

    #[test]
    fn a_timed_out_connection_stays_closed() {
        let scratch = Scratch::new("timeout");
        let server = Server::start(ServerConfig {
            reply_delay: Duration::from_millis(200),
            ..scratch.config()
        });
        let mut conn = server.connect_in_process();
        let hello = Request::Hello {
            version: PROTOCOL_VERSION,
        };
        assert!(
            conn.call(&hello, Duration::from_secs(5)).is_ok(),
            "Hello is never delayed"
        );
        assert_eq!(
            conn.call(&Request::Reset, Duration::from_millis(20)),
            Err(CallError::Timeout)
        );
        assert_eq!(
            conn.call(&Request::Reset, Duration::from_secs(5)),
            Err(CallError::Disconnected)
        );
    }
}
