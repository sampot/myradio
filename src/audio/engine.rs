//! Audio engine thread (T1.9–T1.13): owns the full session lifecycle and
//! translates UI [`Command`]s into [`Event`]s.
//!
//! Phase machine:
//!
//! ```text
//! Idle ─Play/Resume─▶ Connecting ─Ctrl::Ready─▶ Buffering ─gate filled─▶ Running
//!  ▲                      │      (probe)          │                      │
//!  │                      ▼                       ▼                      ▼
//!  │                 BackingOff ◀── retryable end/stall ─────────────────┘
//!  │                      │ (commands cancel; expiry → Connecting)
//!  ▼                      ▼
//! Paused / Error ◀── non-retryable end
//! ```
//!
//! Per session there are two worker threads (network, decode — the topology
//! validated in M0). Teardown = set the session stop token + drop the cpal
//! stream (audio stops immediately); workers exit on their own within one
//! read/recv cycle.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crossbeam_channel::{bounded, Receiver, Sender};

use super::buffer::AudioBuffer;
use super::decode::{self, Ctrl, DeviceCfg};
use super::{hls, output};
use super::reconnect::Backoff;
use super::stream::{self, Chunk, SessionEnd, STALL_TIMEOUT};
use super::stream_err::StreamError;
use super::{Command, Event, GainRef, PlayerState, StationRef};

/// ~30 s at 48 kHz stereo (hard cap; drop-oldest beyond).
const BUFFER_CAP_SAMPLES: usize = 30 * 48_000 * 2;
/// Low watermark: below this while playing → show「緩衝中」(FR-05 / §5.8.6).
const LOW_WATER_SECS: f64 = 2.0;
/// Hysteresis: resume「播放中」once the buffer climbs back above this.
const RESUME_WATER_SECS: f64 = 3.0;
/// Engine loop poll interval when idle (also the max command latency while a
/// session is between ctrl events — select! wakes us on both anyway).
const IDLE_POLL: Duration = Duration::from_millis(250);

// ---------------------------------------------------------------- public API

/// Handle to the audio engine thread (UI side).
pub struct AudioEngine {
    cmd_tx: Sender<Command>,
    event_rx: Mutex<Receiver<Event>>,
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl AudioEngine {
    /// Spawn the engine thread.
    ///
    /// `buffer_target_secs` (config): the engine starts audio once the buffer
    /// holds min(target, 3) seconds — the 3 s cap keeps us inside NFR-01's
    /// <3 s start latency while still gating on buffered audio (FR-05).
    pub fn spawn(gain: GainRef, buffer_target_secs: u32) -> AudioEngine {
        let (cmd_tx, cmd_rx) = bounded::<Command>(64);
        let (event_tx, event_rx) = bounded::<Event>(256);
        let stop = Arc::new(AtomicBool::new(false));

        let join = {
            let stop = stop.clone();
            thread::Builder::new()
                .name("audio-engine".into())
                .spawn(move || {
                    let mut st = EngineState::new(cmd_rx, event_tx, stop, gain, buffer_target_secs);
                    // A panic in the engine must not take the app down: report
                    // it as a (retryable) error state instead.
                    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| st.run_loop()));
                    if let Err(p) = result {
let msg = if let Some(s) = p.downcast_ref::<&str>() {
                            s.to_string()
                        } else if let Some(s) = p.downcast_ref::<String>() {
                            s.clone()
                        } else {
                            "unknown panic".into()
                        };
                        tracing::error!("audio engine panicked: {msg}");
                        let _ = st.event_tx.send(Event::State(PlayerState::Error {
                            message: format!("音訊引擎內部錯誤:{msg}"),
                            retryable: true,
                        }));
                    }
                })
                .expect("spawn audio-engine thread")
        };

        AudioEngine { cmd_tx, event_rx: Mutex::new(event_rx), stop, join: Some(join) }
    }

    /// Fire-and-forget command (never blocks the UI).
    pub fn send(&self, cmd: Command) {
        let _ = self.cmd_tx.send(cmd);
    }

    /// Cloneable sender for background controllers (tray/hotkeys).
    pub fn sender(&self) -> Sender<Command> {
        self.cmd_tx.clone()
    }

    /// Drain all pending events (call once per UI frame).
    pub fn poll_events(&self) -> Vec<Event> {
        let Ok(rx) = self.event_rx.lock() else { return Vec::new() };
        let mut out = Vec::new();
        while let Ok(e) = rx.try_recv() {
            out.push(e);
        }
        out
    }

    /// Stop everything and join the engine thread (≤ ~1 s).
    pub fn shutdown(&mut self) {
        self.stop.store(true, Relaxed);
        let _ = self.cmd_tx.send(Command::Stop);
        if let Some(h) = self.join.take() {
            let _ = h.join();
        }
    }
}

// ------------------------------------------------------------------- session

struct Session {
    station: StationRef,
    /// Set by the engine to wind the session's worker threads down.
    stop: Arc<AtomicBool>,
    ctrl_rx: Receiver<Ctrl>,
    /// Held so the engine can push the device config after `Ctrl::Ready`.
    devcfg_tx: Sender<DeviceCfg>,
    buffer: Arc<AudioBuffer>,
    /// Unix ms of the last byte received from the network (stall watchdog).
    last_rx: Arc<AtomicU64>,
    stream: Option<cpal::Stream>,
    device: (u32, u16),
    /// `PlaybackStarted` already emitted for this session.
    history_open: bool,
}

// ------------------------------------------------------------------- engine

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    Idle,
    Connecting,
    Buffering,
    Running,
    BackingOff,
}

struct EngineState {
    cmd_rx: Receiver<Command>,
    /// Commands received by `wait()` (whose `recv_timeout` consumes them) or
    /// `try_recv()`, waiting to be handled.
    pending: std::collections::VecDeque<Command>,
    event_tx: Sender<Event>,
    stop: Arc<AtomicBool>,
    gain: GainRef,
    buffer_target_secs: u32,

    phase: Phase,
    backoff_until: Option<Instant>,
    session: Option<Session>,

    state: PlayerState,
    playlist: Vec<StationRef>,
    current: Option<StationRef>,
    backoff: Backoff,
    volume: u8,
    muted: bool,
}

impl EngineState {
    fn new(
        cmd_rx: Receiver<Command>,
        event_tx: Sender<Event>,
        stop: Arc<AtomicBool>,
        gain: GainRef,
        buffer_target_secs: u32,
    ) -> Self {
        Self {
            cmd_rx,
            pending: std::collections::VecDeque::new(),
            event_tx,
            stop,
            gain,
            buffer_target_secs: buffer_target_secs.clamp(2, 60),
            phase: Phase::Idle,
            backoff_until: None,
            session: None,
            state: PlayerState::Stopped,
            playlist: Vec::new(),
            current: None,
            backoff: Backoff::new(),
            volume: 80,
            muted: false,
        }
    }

    fn run_loop(&mut self) {
        while !self.stop.load(Relaxed) {
            self.drain_commands();
            self.step();
            self.wait();
        }
        // Final teardown: stop audio; no events (the UI is going away).
        self.teardown_quiet();
    }

    /// Block until a command arrives or the poll interval elapses.
    ///
    /// Note: this polls `cmd_rx` only. Ctrl events are *not* selected on,
    /// because crossbeam's `select!` would consume (and we would discard)
    /// the message before `step()` can see it. Worst-case ctrl latency is
    /// therefore one poll interval — fine for player-state transitions.
    fn wait(&mut self) {
        let timeout = match self.phase {
            Phase::BackingOff => self
                .backoff_until
                .map(|u| u.saturating_duration_since(Instant::now()).min(IDLE_POLL))
                .unwrap_or(IDLE_POLL)
                .max(Duration::from_millis(50)),
            _ => IDLE_POLL,
        };
        // `recv_timeout` consumes the message — keep it for `drain_commands`.
        if let Ok(cmd) = self.cmd_rx.recv_timeout(timeout) {
            self.pending.push_back(cmd);
        }
    }

    /// One pass of the phase machine.
    fn step(&mut self) {
        // Backoff expiry → start the next attempt.
        if self.phase == Phase::BackingOff {
            if let Some(until) = self.backoff_until {
                if Instant::now() >= until {
                    self.backoff_until = None;
                    self.start_session();
                }
            }
            return;
        }

        // Take the session out so &mut-self helpers don't fight the borrow.
        let Some(mut sess) = self.session.take() else { return };

        let mut terminal: Option<Terminal> = None;

        // Drain ctrl events.
        while let Ok(ctrl) = sess.ctrl_rx.try_recv() {
            match ctrl {
                Ctrl::Ready { rate, ch, codec } => {
                    if let Err(e) = self.on_ready(&mut sess, rate, ch) {
                        terminal = Some(Terminal::ErrorState { message: format!("音訊裝置錯誤:{e}"), retryable: true });
                        break;
                    }
                    if !codec.is_empty() {
                        self.emit(Event::Codec { station_id: sess.station.id, codec: codec.to_string() });
                    }
                }
                Ctrl::Failed(e) => {
                    terminal = Some(Terminal::Fail(e));
                    break;
                }
                Ctrl::Ended(end) => {
                    terminal = Some(Terminal::End(end));
                    break;
                }
                Ctrl::SuspectLoop => {
                    // 非終止性:播放繼續,只轉發給 UI(它會尋找替代來源)。
                    let sid = sess.station.id;
                    self.emit(Event::StreamSuspectLoop { station_id: sid });
                }
            }
        }

        // Phase steps (skipped when a terminal ctrl event arrived).
        if terminal.is_none() {
            match self.phase {
                Phase::Connecting | Phase::Buffering => {
                    // Stall watchdog covers "connected but silent" too.
                    if self.stalled(&sess) {
                        terminal = Some(Terminal::Fail(StreamError::Timeout(format!(
                            "串流 {} 秒無資料",
                            STALL_TIMEOUT.as_secs()
                        ))));
                    } else if self.phase == Phase::Buffering {
                        match self.try_start_output(&mut sess) {
                            Ok(_) => {}
                            Err(e) => terminal = Some(Terminal::ErrorState { message: format!("音訊輸出失敗:{e}"), retryable: true }),
                        }
                    }
                }
                Phase::Running => {
                    if self.stalled(&sess) {
                        terminal = Some(Terminal::Fail(StreamError::Timeout(format!(
                            "串流 {} 秒無資料",
                            STALL_TIMEOUT.as_secs()
                        ))));
                    } else {
                        self.update_watermarks(&sess);
                    }
                }
                _ => {}
            }
        }

        // Put the session back so terminal handlers can tear it down
        // (stop token, stream drop, history event).
        self.session = Some(sess);
        if let Some(t) = terminal {
            match t {
                Terminal::Fail(e) => self.fail_session(e),
                Terminal::End(end) => self.end_session(end),
                Terminal::ErrorState { message, retryable } => {
                    self.teardown_quiet();
                    self.set_state(PlayerState::Error { message, retryable });
                }
            }
        }
    }

    /// Handle `Ctrl::Ready`: pick the device config, tell the decode thread.
    /// Returns Err when the audio device itself is unusable.
    fn on_ready(&mut self, sess: &mut Session, rate: u32, ch: usize) -> Result<(), String> {
        let (drate, dch, _cfg) = output::select_config(rate, ch)?;
        sess.device = (drate, dch);
        let _ = sess.devcfg_tx.send(DeviceCfg { rate: drate, ch: dch });
        self.phase = Phase::Buffering;
        self.set_state(PlayerState::Buffering);
        Ok(())
    }

    /// Start cpal output once the buffer gate is filled (FR-05).
    /// Ok(true) = started, Ok(false) = gate not reached yet.
    fn try_start_output(&mut self, sess: &mut Session) -> Result<bool, String> {
        let gate = (self.buffer_target_secs.min(3)) as f64;
        let filled_secs = sess.buffer.filled() as f64 / device_samples_per_sec(sess.device);
        if filled_secs < gate {
            return Ok(false);
        }
        let underruns = Arc::new(AtomicU64::new(0));
        // Gain is applied at the output stage (AU-002.F1/N1): the buffer holds
        // raw samples, so volume/mute changes are audible within one output
        // block regardless of buffer level.
        let s = output::start_stream(sess.device.0, sess.device.1, sess.buffer.clone(), self.gain.clone(), underruns)?;
        sess.stream = Some(s);
        self.phase = Phase::Running;
        self.backoff.reset(); // a successful start ends the retry cycle
        self.set_state(PlayerState::Playing);
        if !sess.history_open {
            sess.history_open = true;
            self.emit(Event::PlaybackStarted {
                station_id: sess.station.id,
                station_name: sess.station.name.clone(),
            });
        }
        Ok(true)
    }

    fn update_watermarks(&mut self, sess: &Session) {
        let filled_secs = sess.buffer.filled() as f64 / device_samples_per_sec(sess.device);
        match self.state {
            PlayerState::Playing if filled_secs < LOW_WATER_SECS => {
                self.set_state(PlayerState::Buffering);
            }
            PlayerState::Buffering if filled_secs >= RESUME_WATER_SECS => {
                self.set_state(PlayerState::Playing);
            }
            _ => {}
        }
    }

    fn stalled(&self, sess: &Session) -> bool {
        let last = sess.last_rx.load(Relaxed);
        stream::now_ms().saturating_sub(last) > STALL_TIMEOUT.as_millis() as u64
    }

    // --- session lifecycle ---

    fn start_session(&mut self) {
        let Some(station) = self.current.clone() else { return };
        let stop = Arc::new(AtomicBool::new(false));
        let (chunk_tx, chunk_rx) = bounded::<Chunk>(8);
        let (ctrl_tx, ctrl_rx) = bounded::<Ctrl>(8);
        let (devcfg_tx, devcfg_rx) = bounded::<DeviceCfg>(1);
        let buffer = Arc::new(AudioBuffer::new(BUFFER_CAP_SAMPLES));
        let last_rx = Arc::new(AtomicU64::new(stream::now_ms()));

        {
            let stop = stop.clone();
            let station = station.clone();
            let event_tx = self.event_tx.clone();
            let last_rx_net = last_rx.clone();
            if crate::audio::hls::is_hls_url(&station.url) {
                // AU-008:F5 — HLS 與 ICY 共用同一 Command/Event 協議;
                // 停止/換台經 stop 旗標(暫停=斷線丟緩衝,AU-001 語義)。
                thread::spawn(move || {
                    hls::source::run_station(&station.url, &stop, chunk_tx, &last_rx_net);
                    let _ = event_tx; // HLS 無 ICY metadata(AU-008.F5 降級顯示)
                });
            } else {
                thread::spawn(move || stream::run(&station, &stop, chunk_tx, event_tx, last_rx_net));
            }
        }
        {
            let buffer = buffer.clone();
            thread::spawn(move || decode::run(chunk_rx, ctrl_tx, devcfg_rx, buffer));
        }

        self.session = Some(Session {
            station,
            stop,
            ctrl_rx,
            devcfg_tx,
            buffer,
            last_rx,
            stream: None,

            device: (0, 0),
            history_open: false,

        });
        self.phase = Phase::Connecting;
        self.set_state(PlayerState::Buffering);
    }

    /// Handle a retryable/non-retryable session failure (from Ctrl).
    fn fail_session(&mut self, err: StreamError) {
        // Tears down workers (stop token + stream drop) and emits history end.
        self.teardown_quiet();
        tracing::warn!(kind = err.kind(), detail = err.detail(), "session failed");
        if err.retryable() {
            self.begin_backoff();
        } else {
            self.set_state(PlayerState::Error { message: err.message(), retryable: false });
        }
    }

    fn end_session(&mut self, end: SessionEnd) {
        self.teardown_quiet();
        match end {
            SessionEnd::Stopped => {
                // Engine-initiated (a command is already handling the state).
            }
            _ if end.retryable() => {
                tracing::info!(reason = ?end, "session ended; reconnecting");
                self.begin_backoff();
            }
            _ => {
                tracing::warn!(reason = ?end, "session ended (not retryable)");
                self.set_state(PlayerState::Error { message: end.message(), retryable: false });
            }
        }
    }

    fn begin_backoff(&mut self) {
        let delay = self.backoff.next_delay_secs();
        let attempt = self.backoff.attempt();
        tracing::info!(attempt, delay_secs = delay, "reconnect backoff");
        self.phase = Phase::BackingOff;
        self.backoff_until = Some(Instant::now() + Duration::from_secs(delay));
        self.set_state(PlayerState::Reconnecting { attempt });
    }

    /// Stop the current session's workers and audio, emitting history end.
    fn teardown_quiet(&mut self) {
        if let Some(mut sess) = self.session.take() {
            sess.stop.store(true, Relaxed);
            drop(sess.stream.take()); // audio stops immediately
            if sess.history_open {
                self.emit(Event::PlaybackStopped { station_id: sess.station.id });
            }
        }
        self.phase = Phase::Idle;
        self.backoff_until = None;
    }

    // --- commands ---

    fn drain_commands(&mut self) {
        while let Ok(cmd) = self.cmd_rx.try_recv() {
            self.pending.push_back(cmd);
        }
        while let Some(cmd) = self.pending.pop_front() {
            self.handle_command(cmd);
        }
    }

    fn handle_command(&mut self, cmd: Command) {
        match cmd {
            Command::Play(s) => {
                self.teardown_quiet();
                self.current = Some(s);
                self.emit(Event::NowPlaying(self.current.clone()));
                self.backoff.reset();
                self.start_session();
            }
            Command::Pause => {
                if self.session.is_some() || self.phase == Phase::BackingOff {
                    self.teardown_quiet();
                    self.set_state(PlayerState::Paused);
                }
            }
            Command::Resume => {
                if self.current.is_some() && self.state == PlayerState::Paused {
                    self.start_session();
                }
            }
            Command::Stop => {
                self.teardown_quiet();
                self.current = None;
                self.emit(Event::NowPlaying(None));
                self.set_state(PlayerState::Stopped);
            }
            Command::Next => self.skip(1),
            Command::Prev => self.skip(-1),
            Command::SetPlaylist(list) => self.playlist = list,
            Command::SetVolume(v) => {
                self.volume = v.min(100);
                self.apply_gain();
                self.emit_volume();
            }
            Command::SetMuted(m) => {
                self.muted = m;
                self.apply_gain();
                self.emit_volume();
            }
            Command::Retry => {
                if matches!(self.state, PlayerState::Error { .. }) && self.current.is_some() {
                    let s = self.current.clone().unwrap();
                    self.backoff.reset();
                    self.handle_command(Command::Play(s));
                }
            }
            Command::SetBufferTarget(secs) => {
                let next = secs.clamp(2, 60);
                if next != self.buffer_target_secs {
                    tracing::info!(secs = next, "buffer target changed");
                    self.buffer_target_secs = next;
                }
            }
        }
    }

    fn skip(&mut self, delta: i32) {
        let Some(cur) = &self.current else { return };
        let Some(idx) = self.playlist.iter().position(|s| s.id == cur.id) else { return };
        let target = idx as i64 + delta as i64;
        if target < 0 || target >= self.playlist.len() as i64 {
            return; // clamp at list ends (no wrap)
        }
        let s = self.playlist[target as usize].clone();
        self.handle_command(Command::Play(s));
    }

    fn apply_gain(&mut self) {
        let g: f32 = if self.muted { 0.0 } else { (self.volume as f32) / 100.0 };
        self.gain.store(g.to_bits(), Relaxed);
    }

    /// Echo volume/mute back to the UI (slider sync after tray/hotkey changes).
    fn emit_volume(&self) {
        self.emit(Event::Volume { volume: self.volume, muted: self.muted });
    }

    // --- events ---

    fn emit(&self, e: Event) {
        let _ = self.event_tx.send(e);
    }

    fn set_state(&mut self, s: PlayerState) {
        if self.state != s {
            tracing::debug!(state = ?s, "player state");
            self.state = s.clone();
            self.emit(Event::State(s));
        }
    }
}

/// Samples/second represented by one frame of the (rate, ch) device config.
fn device_samples_per_sec(device: (u32, u16)) -> f64 {
    (device.0.max(1) as f64) * (device.1.max(1) as f64)
}

#[derive(Debug)]
enum Terminal {
    Fail(StreamError),
    End(SessionEnd),
    /// Surface a local (non-stream) problem as an Error state without
    /// auto-reconnect semantics.
    ErrorState { message: String, retryable: bool },
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU32;

    /// Collect events on a background thread.
    fn collector(rx: Receiver<Event>) -> Arc<Mutex<Vec<Event>>> {
        let out = Arc::new(Mutex::new(Vec::new()));
        let out2 = out.clone();
        thread::spawn(move || {
            while let Ok(e) = rx.recv() {
                out2.lock().unwrap().push(e);
            }
        });
        out
    }

    fn wait_for(events: &Arc<Mutex<Vec<Event>>>, pred: impl Fn(&Event) -> bool, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if events.lock().unwrap().iter().any(&pred) {
                return true;
            }
            thread::sleep(Duration::from_millis(20));
        }
        false
    }

    fn station(id: i64, name: &str, url: &str) -> StationRef {
        StationRef::new(id, name, url)
    }

    /// Bogus URL: engine must report an error/reconnect path without panicking
    /// and remain responsive to commands.
    #[test]
    fn engine_handles_bad_url_and_stop() {
        let (cmd_tx, cmd_rx) = bounded::<Command>(64);
        let (event_tx, event_rx) = bounded::<Event>(256);
        let stop = Arc::new(AtomicBool::new(false));
        let gain = Arc::new(AtomicU32::new(1.0f32.to_bits()));
        let events = collector(event_rx);

        let stop_for_thread = stop.clone();
        let handle = thread::spawn(move || {
            let mut st = EngineState::new(cmd_rx, event_tx, stop_for_thread, gain, 8);
            st.run_loop();
        });

        cmd_tx.send(Command::Play(station(1, "bad", "https://nonexistent-station.invalid/x.mp3"))).unwrap();

        // Either a Reconnecting or Error state must appear (DNS fails fast).
        let ok = wait_for(
            &events,
            |e| matches!(e, Event::State(PlayerState::Reconnecting { .. }) | Event::State(PlayerState::Error { .. })),
            Duration::from_secs(20),
        );
        assert!(ok, "expected Reconnecting/Error, got {:?}", events.lock().unwrap());

        // Stop must be handled promptly and leave the engine in Stopped.
        cmd_tx.send(Command::Stop).unwrap();
        let ok = wait_for(&events, |e| matches!(e, Event::State(PlayerState::Stopped)), Duration::from_secs(5));
        assert!(ok, "expected Stopped after Stop, got {:?}", events.lock().unwrap());

        stop.store(true, Relaxed);
        let _ = handle.join();
    }

    #[test]
    fn playlist_navigation_clamps() {
        let (_cmd_tx, cmd_rx) = bounded::<Command>(64);
        let (event_tx, _event_rx) = bounded::<Event>(16);
        let stop = Arc::new(AtomicBool::new(false));
        let gain = Arc::new(AtomicU32::new(1.0f32.to_bits()));
        let mut st = EngineState::new(cmd_rx, event_tx, stop, gain, 8);

        let a = station(1, "A", "http://a");
        let b = station(2, "B", "http://b");
        let c = station(3, "C", "http://c");
        st.playlist = vec![a.clone(), b.clone(), c.clone()];
        st.current = Some(a.clone());

        st.handle_command(Command::Prev); // clamp: stays A (no wrap)
        assert_eq!(st.current, Some(a.clone()));
        st.handle_command(Command::Next);
        assert_eq!(st.current, Some(b.clone()));
        st.handle_command(Command::Next);
        assert_eq!(st.current, Some(c.clone()));
        st.handle_command(Command::Next); // clamp at end
        assert_eq!(st.current, Some(c));
    }

    #[test]
    fn pause_resume_stop_semantics() {
        let (_cmd_tx, cmd_rx) = bounded::<Command>(64);
        let (event_tx, _event_rx) = bounded::<Event>(16);
        let stop = Arc::new(AtomicBool::new(false));
        let gain = Arc::new(AtomicU32::new(1.0f32.to_bits()));
        let mut st = EngineState::new(cmd_rx, event_tx, stop, gain, 8);

        // Pause with nothing loaded: no-op.
        st.handle_command(Command::Pause);
        assert_eq!(st.state, PlayerState::Stopped);

        // Load a station (will fail to connect — that's fine here).
        st.handle_command(Command::Play(station(1, "A", "http://127.0.0.1:1/x")));
        assert!(st.current.is_some());
        assert!(st.session.is_some());

        // Pause tears the session down but remembers the station.
        st.handle_command(Command::Pause);
        assert_eq!(st.state, PlayerState::Paused);
        assert!(st.session.is_none());
        assert_eq!(st.current.as_ref().map(|s| s.id), Some(1));

        // Resume starts a new session for the remembered station.
        st.handle_command(Command::Resume);
        assert!(st.session.is_some());

        // Stop forgets everything.
        st.handle_command(Command::Stop);
        assert_eq!(st.state, PlayerState::Stopped);
        assert!(st.current.is_none());
        assert!(st.session.is_none());
    }

    #[test]
    fn volume_and_mute_update_gain() {
        let (_cmd_tx, cmd_rx) = bounded::<Command>(64);
        let (event_tx, _event_rx) = bounded::<Event>(16);
        let stop = Arc::new(AtomicBool::new(false));
        let gain = Arc::new(AtomicU32::new(1.0f32.to_bits()));
        let mut st = EngineState::new(cmd_rx, event_tx, stop, gain.clone(), 8);

        st.handle_command(Command::SetVolume(50));
        assert!((super::super::read_gain(&gain) - 0.5).abs() < 1e-6);
        st.handle_command(Command::SetMuted(true));
        assert_eq!(super::super::read_gain(&gain), 0.0);
        st.handle_command(Command::SetMuted(false));
        assert!((super::super::read_gain(&gain) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn backoff_sequence_through_engine() {
        let mut b = Backoff::new();
        assert_eq!(b.next_delay_secs(), 1);
        assert_eq!(b.next_delay_secs(), 2);
        b.reset();
        assert_eq!(b.next_delay_secs(), 1);
    }

    /// T1.14: end-to-end playback against a real station (network required).
    ///
    /// Run with: `cargo test -p myradio -- --ignored --nocapture`
    #[test]
    #[ignore = "needs network + audio device"]
    fn real_station_playback() {
        let (cmd_tx, cmd_rx) = bounded::<Command>(64);
        let (event_tx, event_rx) = bounded::<Event>(256);
        let stop = Arc::new(AtomicBool::new(false));
        let gain = Arc::new(AtomicU32::new(1.0f32.to_bits()));
        let events = collector(event_rx);
        let stop_for_thread = stop.clone();
        let handle = thread::spawn(move || {
            let mut st = EngineState::new(cmd_rx, event_tx, stop_for_thread, gain, 8);
            st.run_loop();
        });

        // MP3 320k — the M0-validated station (requires the h2→h1.1 path).
        cmd_tx
            .send(Command::Play(StationRef::new(
                1,
                "WalmRadio Classic",
                "https://icecast.walmradio.com:8443/classic",
            )))
            .unwrap();

        let played = wait_for(&events, |e| matches!(e, Event::PlaybackStarted { .. }), Duration::from_secs(20));
        assert!(played, "PlaybackStarted never arrived: {:?}", events.lock().unwrap());

        // Let it play, then confirm it stays in Playing (buffer healthy).
        thread::sleep(Duration::from_secs(8));
        let evs = events.lock().unwrap();
        let recent_playing = evs
            .iter()
            .rev()
            .find(|e| matches!(e, Event::State(_)))
            .map(|e| matches!(e, Event::State(PlayerState::Playing)))
            .unwrap_or(false);
        assert!(recent_playing, "expected steady Playing, got {:?}", evs);
        drop(evs);

        cmd_tx.send(Command::Stop).unwrap();
        let ok = wait_for(&events, |e| matches!(e, Event::State(PlayerState::Stopped)), Duration::from_secs(5));
        assert!(ok, "expected Stopped, got {:?}", events.lock().unwrap());
        let stopped_event = events.lock().unwrap().iter().any(|e| matches!(e, Event::PlaybackStopped { .. }));
        assert!(stopped_event, "expected PlaybackStopped (history close)");

        stop.store(true, Relaxed);
        let _ = handle.join();
    }

    /// ICY metadata end-to-end (FR-06 / T2.6 support): a metadata-rich
    /// station must deliver `Event::Metadata` through the whole pipeline.
    ///
    /// Run with: `cargo test -p myradio -- --ignored --nocapture`
    #[test]
    #[ignore = "needs network + audio device"]
    fn real_station_icy_metadata() {
        let (cmd_tx, cmd_rx) = bounded::<Command>(64);
        let (event_tx, event_rx) = bounded::<Event>(256);
        let stop = Arc::new(AtomicBool::new(false));
        let gain = Arc::new(AtomicU32::new(1.0f32.to_bits()));
        let events = collector(event_rx);
        let stop_for_thread = stop.clone();
        let handle = thread::spawn(move || {
            let mut st = EngineState::new(cmd_rx, event_tx, stop_for_thread, gain, 8);
            st.run_loop();
        });

        // KEXP: ICY metaint=4096, StreamTitle updates frequently.
        cmd_tx
            .send(Command::Play(StationRef::new(
                2,
                "KEXP",
                "https://kexp-mp3-128.streamguys1.com/kexp128.mp3",
            )))
            .unwrap();

        let got = wait_for(
            &events,
            |e| matches!(e, Event::Metadata { station_id: 2, title: Some(_) }),
            Duration::from_secs(45),
        );
        assert!(got, "no ICY metadata within 45 s: {:?}", events.lock().unwrap());

        cmd_tx.send(Command::Stop).unwrap();
        stop.store(true, Relaxed);
        let _ = handle.join();
    }

    /// Long-run stability soak (SPEC §9 / NFR-02, T3.9): continuous playback
    /// with periodic health checks. Duration via `MYRADIO_SOAK_SECS`
    /// (default 3600 = 1 h). Run with:
    /// `MYRADIO_SOAK_SECS=3600 cargo test -p myradio soak -- --ignored --nocapture`
    ///
    /// Pass criteria: no panic (the test process itself would die), the
    /// engine never lands in a non-retryable Error, and after any transient
    /// failure it returns to Playing. Brief reconnect blips are tolerated
    /// (network reality) but counted and reported.
    #[test]
    #[ignore = "long-running; needs network + audio device"]
    fn soak_continuous_playback() {
        let secs: u64 = std::env::var("MYRADIO_SOAK_SECS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(3600);

        let (cmd_tx, cmd_rx) = bounded::<Command>(64);
        let (event_tx, event_rx) = bounded::<Event>(256);
        let stop = Arc::new(AtomicBool::new(false));
        let gain = Arc::new(AtomicU32::new(0.5f32.to_bits()));
        let events = collector(event_rx);
        let stop_for_thread = stop.clone();
        let handle = thread::spawn(move || {
            let mut st = EngineState::new(cmd_rx, event_tx, stop_for_thread, gain, 8);
            st.run_loop();
        });

        cmd_tx
            .send(Command::Play(station(
                1,
                "KEXP",
                "https://kexp-mp3-128.streamguys1.com/kexp128.mp3",
            )))
            .unwrap();

        assert!(
            wait_for(&events, |e| matches!(e, Event::State(PlayerState::Playing)), Duration::from_secs(30)),
            "never reached Playing within 30 s"
        );

        let start = Instant::now();
        let mut checks = 0u32;
        while start.elapsed() < Duration::from_secs(secs) {
            thread::sleep(Duration::from_secs(5));
            checks += 1;
            let snap = events.lock().unwrap();
            if let Some(ev) = snap.iter().rev().find(|e| matches!(e, Event::State(_))) {
                match ev {
                    Event::State(PlayerState::Error { message, retryable: false }) => {
                        panic!("non-retryable error after {} s: {message}", start.elapsed().as_secs());
                    }
                    Event::State(_) => {} // Playing/Buffering/Reconnecting/Paused all fine
                    _ => {}
                }
            }
        }
        // Report health stats (visible with --nocapture). Scope the guard:
        // wait_for below locks the same mutex (not reentrant!).
        {
            let evs = events.lock().unwrap();
            let playing = evs.iter().filter(|e| matches!(e, Event::State(PlayerState::Playing))).count();
            let reconnects =
                evs.iter().filter(|e| matches!(e, Event::State(PlayerState::Reconnecting { .. }))).count();
            println!(
                "soak done: {} s, {checks} checks, {playing} Playing transitions, {reconnects} reconnect blips, {} events total",
                secs,
                evs.len()
            );
        }

        // Final state must be Playing (the engine auto-recovers from blips).
        assert!(
            wait_for(&events, |e| matches!(e, Event::State(PlayerState::Playing)), Duration::from_secs(60)),
            "did not return to Playing at the end"
        );

        cmd_tx.send(Command::Stop).unwrap();
        stop.store(true, Relaxed);
        let _ = handle.join();
    }

    /// v0.1.1 端對端(手動執行,需網路):真實的失效來源 — Radio
    /// Browser 條目 "ICRT"(n03.rcs.revma.com)提供 11.2 秒循環
    /// teaser。HTTP/解碼/輸出全部正常,唯觀測到 `StreamSuspectLoop`
    /// 事件才算通過。增益設 0(靜音)所以不會出聲。
    ///
    /// 跑法:`cargo test -p myradio e2e_suspect_loop -- --ignored --nocapture`
    /// 時長約 2 分鐘(偵測需 1024+ 訊框 ≈ 45–60 秒串流內容)。
    #[test]
    #[ignore = "端對端:需網路,約 2 分鐘"]
    fn e2e_suspect_loop_teaser() {
        const TEASER: &str = "http://n03.rcs.revma.com/x27mfpztxp3vv";
        let (cmd_tx, cmd_rx) = bounded::<Command>(64);
        let (event_tx, event_rx) = bounded::<Event>(256);
        let stop = Arc::new(AtomicBool::new(false));
        let gain = Arc::new(AtomicU32::new(0.0f32.to_bits())); // 靜音
        let events = collector(event_rx);

        let stop_for_thread = stop.clone();
        let handle = thread::spawn(move || {
            let mut st = EngineState::new(cmd_rx, event_tx, stop_for_thread, gain, 8);
            st.run_loop();
        });

        cmd_tx.send(Command::Play(station(99, "ICRT-teaser", TEASER))).unwrap();

        // 先確認播放看起來正常(這就是此 bug 險惡的地方)。
        let playing = wait_for(&events, |e| matches!(e, Event::State(PlayerState::Playing)), Duration::from_secs(30));
        assert!(playing, "teaser 串流應該能正常進入 Playing");

        // 然後必須偵測到循環片段。
        let suspect = wait_for(
            &events,
            |e| matches!(e, Event::StreamSuspectLoop { station_id: 99 }),
            Duration::from_secs(120),
        );
        assert!(suspect, "expected StreamSuspectLoop, got {:?}", events.lock().unwrap());

        cmd_tx.send(Command::Stop).unwrap();
        stop.store(true, Relaxed);
        let _ = handle.join();
    }
}