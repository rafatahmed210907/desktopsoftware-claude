// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Frame rate of the app in front, counted from Windows' own events.
//!
//! DirectX and the graphics kernel log an event (ETW) for every frame a
//! process presents. Counting them per process gives its frame rate without
//! opening, hooking or injecting into the game, so anti-cheat software has
//! nothing to object to. Windows only lets administrators (and members of
//! "Performance Log Users") listen to these events.

use std::collections::{HashMap, VecDeque};

use core_model::Metric;

/// One second in event timestamps (100 ns units).
const SECOND: i64 = 10_000_000;
/// Events are delivered in batches about once a second; a process silent for
/// longer than this has stopped drawing.
const STALE: i64 = 3 * SECOND;

/// Which API logged a frame. A DirectX frame is also seen by the kernel, so
/// the sources are counted apart and the most specific one is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Source {
    Dxgi,
    D3d9,
    /// Everything else, including Vulkan and OpenGL.
    Kernel,
}

/// Present times of the last second, per process and source.
#[derive(Debug, Default)]
struct Frames {
    recent: HashMap<(u32, Source), VecDeque<i64>>,
}

impl Frames {
    fn record(&mut self, pid: u32, source: Source, time: i64) {
        let times = self.recent.entry((pid, source)).or_default();
        times.push_back(time);
        while times.front().is_some_and(|first| time - first > SECOND) {
            times.pop_front();
        }
    }

    /// Average rate over the last second, or `None` if it isn't drawing.
    fn rate(&self, pid: u32, now: i64) -> Option<f32> {
        [Source::Dxgi, Source::D3d9, Source::Kernel]
            .into_iter()
            .find_map(|source| {
                let times = self.recent.get(&(pid, source))?;
                let (first, last) = (*times.front()?, *times.back()?);
                if now - last > STALE || times.len() < 2 || last <= first {
                    return None;
                }
                Some((times.len() - 1) as f32 * SECOND as f32 / (last - first) as f32)
            })
    }

    fn forget_stale(&mut self, now: i64) {
        self.recent
            .retain(|_, times| times.back().is_some_and(|last| now - last <= STALE));
    }
}

/// Counts frames while enabled; costs nothing while it isn't.
#[derive(Default)]
pub struct FrameCounter {
    session: Option<imp::Session>,
    /// Why the last start failed. Kept until disabled, so a refusal isn't
    /// retried every second.
    failure: Option<String>,
    last_pid: u32,
}

impl FrameCounter {
    pub fn set_enabled(&mut self, enabled: bool) {
        if !enabled {
            self.session = None;
            self.failure = None;
        } else if self.session.is_none() && self.failure.is_none() {
            match imp::Session::start() {
                Ok(session) => self.session = Some(session),
                Err(reason) => self.failure = Some(reason),
            }
        }
    }

    /// Why counting couldn't start, if it couldn't.
    pub fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    /// Frame rate of one process, or `None` if it isn't drawing.
    pub fn rate_of(&self, pid: u32) -> Option<f32> {
        self.session.as_ref()?.rate(pid)
    }

    /// Frame rate of the app in front.
    pub fn sample(&mut self) -> Metric<f32> {
        if let Some(reason) = &self.failure {
            return Metric::unavailable(reason.clone());
        }
        let Some(session) = &self.session else {
            return Metric::unavailable("Counted while the overlay is on and shows the frame rate");
        };
        // With this app's own overlay controls in front, stay on the game.
        let front = imp::foreground_pid();
        if front != 0 && front != std::process::id() {
            self.last_pid = front;
        }
        session
            .rate(self.last_pid)
            .map(Metric::available)
            .unwrap_or_else(|| Metric::unavailable("The app in front isn't drawing frames"))
    }
}

/// Ends the event session on exit; Windows would keep it running otherwise.
pub fn stop_session() {
    imp::stop_by_name();
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::sync::{Arc, Mutex, PoisonError};
    use std::thread::JoinHandle;

    use windows::Win32::Foundation::{
        ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_SUCCESS, WIN32_ERROR,
    };
    use windows::Win32::System::Diagnostics::Etw::{
        CONTROLTRACE_HANDLE, CloseTrace, ControlTraceW, ENABLE_TRACE_PARAMETERS,
        ENABLE_TRACE_PARAMETERS_VERSION_2, EVENT_CONTROL_CODE_ENABLE_PROVIDER,
        EVENT_FILTER_DESCRIPTOR, EVENT_FILTER_TYPE_EVENT_ID, EVENT_HEADER_FLAG_32_BIT_HEADER,
        EVENT_RECORD, EVENT_TRACE_CONTROL_STOP, EVENT_TRACE_LOGFILEW, EVENT_TRACE_PROPERTIES,
        EVENT_TRACE_REAL_TIME_MODE, EnableTraceEx2, OpenTraceW, PROCESS_TRACE_MODE_EVENT_RECORD,
        PROCESS_TRACE_MODE_REAL_TIME, PROCESSTRACE_HANDLE, ProcessTrace, StartTraceW,
        TRACE_LEVEL_INFORMATION, WNODE_FLAG_TRACED_GUID,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    use windows::core::{GUID, PCWSTR, PWSTR, w};

    use super::{Frames, Source};

    const SESSION_NAME: PCWSTR = w!("WindowsAllInOneUtility-Frames");
    const NAME_CAPACITY: usize = 128;

    const DXGI: GUID = GUID::from_u128(0xca11c036_0102_4a2d_a6ad_f03cfed5d3c9);
    const D3D9: GUID = GUID::from_u128(0x783aca0a_790e_4d7f_8451_aa850511c6b9);
    const DXG_KERNEL: GUID = GUID::from_u128(0x802ec45a_1e99_4b83_9920_87c98277ba9d);

    const DXGI_PRESENT: u16 = 42;
    const DXGI_PRESENT_OVERLAY: u16 = 55;
    const D3D9_PRESENT: u16 = 1;
    const KERNEL_PRESENT: u16 = 184;
    /// The kernel provider's "Present" keyword; everything else stays off.
    const KERNEL_PRESENT_KEYWORD: u64 = 0x0800_0000;
    /// `DXGI_PRESENT_TEST`: asks whether presenting would work, draws nothing.
    const PRESENT_TEST: u32 = 1;

    #[repr(C)]
    struct Properties {
        base: EVENT_TRACE_PROPERTIES,
        name: [u16; NAME_CAPACITY],
    }

    impl Properties {
        fn new() -> Self {
            let mut base = EVENT_TRACE_PROPERTIES::default();
            base.Wnode.BufferSize = std::mem::size_of::<Self>() as u32;
            base.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
            base.Wnode.ClientContext = 1; // high-resolution clock
            base.LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
            base.BufferSize = 64;
            base.FlushTimer = 1;
            base.LoggerNameOffset = std::mem::offset_of!(Self, name) as u32;
            Self {
                base,
                name: [0; NAME_CAPACITY],
            }
        }
    }

    /// `EVENT_FILTER_EVENT_ID` with room for two ids.
    #[repr(C)]
    struct IdFilter {
        include: u8,
        reserved: u8,
        count: u16,
        ids: [u16; 2],
    }

    pub fn stop_by_name() {
        let mut properties = Properties::new();
        unsafe {
            let _ = ControlTraceW(
                CONTROLTRACE_HANDLE::default(),
                SESSION_NAME,
                (&raw mut properties).cast(),
                EVENT_TRACE_CONTROL_STOP,
            );
        }
    }

    pub fn foreground_pid() -> u32 {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
        pid
    }

    fn now() -> i64 {
        // Unix epoch to the FILETIME epoch (1601) the events use.
        const EPOCH: i64 = 116_444_736_000_000_000;
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| (elapsed.as_nanos() / 100) as i64 + EPOCH)
            .unwrap_or_default()
    }

    fn start_trace() -> (CONTROLTRACE_HANDLE, WIN32_ERROR) {
        let mut handle = CONTROLTRACE_HANDLE::default();
        let mut properties = Properties::new();
        let status =
            unsafe { StartTraceW(&mut handle, SESSION_NAME, (&raw mut properties).cast()) };
        (handle, status)
    }

    /// Turns on just the given events of one provider.
    fn enable(session: CONTROLTRACE_HANDLE, provider: &GUID, keyword: u64, ids: [u16; 2]) -> bool {
        let filter = IdFilter {
            include: 1,
            reserved: 0,
            count: ids.len() as u16,
            ids,
        };
        let mut descriptor = EVENT_FILTER_DESCRIPTOR {
            Ptr: (&raw const filter) as u64,
            Size: std::mem::size_of::<IdFilter>() as u32,
            Type: EVENT_FILTER_TYPE_EVENT_ID,
        };
        let parameters = ENABLE_TRACE_PARAMETERS {
            Version: ENABLE_TRACE_PARAMETERS_VERSION_2,
            EnableFilterDesc: &mut descriptor,
            FilterDescCount: 1,
            ..Default::default()
        };
        let status = unsafe {
            EnableTraceEx2(
                session,
                provider,
                EVENT_CONTROL_CODE_ENABLE_PROVIDER.0,
                TRACE_LEVEL_INFORMATION as u8,
                keyword,
                0,
                0,
                Some(&parameters),
            )
        };
        status == ERROR_SUCCESS
    }

    /// Called by Windows for every event, on the reader thread.
    unsafe extern "system" fn on_event(record: *mut EVENT_RECORD) {
        let Some(record) = (unsafe { record.as_ref() }) else {
            return;
        };
        let header = &record.EventHeader;
        let id = header.EventDescriptor.Id;
        let source = match header.ProviderId {
            DXGI if id == DXGI_PRESENT || id == DXGI_PRESENT_OVERLAY => {
                // Data: swap chain pointer, then the present flags.
                let pointer = if u32::from(header.Flags) & EVENT_HEADER_FLAG_32_BIT_HEADER != 0 {
                    4
                } else {
                    8
                };
                if usize::from(record.UserDataLength) >= pointer + 4 && !record.UserData.is_null() {
                    let flags = unsafe {
                        record
                            .UserData
                            .cast::<u8>()
                            .add(pointer)
                            .cast::<u32>()
                            .read_unaligned()
                    };
                    if flags & PRESENT_TEST != 0 {
                        return;
                    }
                }
                Source::Dxgi
            }
            D3D9 if id == D3D9_PRESENT => Source::D3d9,
            DXG_KERNEL if id == KERNEL_PRESENT => Source::Kernel,
            _ => return,
        };
        let frames = record.UserContext.cast::<Mutex<Frames>>();
        if let Some(frames) = unsafe { frames.as_ref() } {
            frames
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .record(header.ProcessId, source, header.TimeStamp);
        }
    }

    /// A running event session and the thread reading it.
    pub struct Session {
        trace: PROCESSTRACE_HANDLE,
        frames: Arc<Mutex<Frames>>,
        reader: Option<JoinHandle<()>>,
    }

    impl Session {
        pub fn start() -> Result<Self, String> {
            let (mut handle, mut status) = start_trace();
            if status == ERROR_ALREADY_EXISTS {
                // Left behind by a copy that was killed.
                stop_by_name();
                (handle, status) = start_trace();
            }
            if status == ERROR_ACCESS_DENIED {
                return Err("Counting frames needs administrator rights, or the permission on the Overlay page"
                    .to_owned());
            }
            if status != ERROR_SUCCESS {
                return Err(format!(
                    "Windows couldn't start counting frames (error {})",
                    status.0
                ));
            }

            let enabled = [
                enable(handle, &DXGI, 0, [DXGI_PRESENT, DXGI_PRESENT_OVERLAY]),
                enable(handle, &D3D9, 0, [D3D9_PRESENT, D3D9_PRESENT]),
                enable(
                    handle,
                    &DXG_KERNEL,
                    KERNEL_PRESENT_KEYWORD,
                    [KERNEL_PRESENT, KERNEL_PRESENT],
                ),
            ];
            if !enabled.contains(&true) {
                stop_by_name();
                return Err("Windows refused the frame events".to_owned());
            }

            let frames = Arc::new(Mutex::new(Frames::default()));
            let mut log = EVENT_TRACE_LOGFILEW {
                LoggerName: PWSTR(SESSION_NAME.as_ptr().cast_mut()),
                Context: Arc::as_ptr(&frames).cast_mut().cast::<c_void>(),
                ..Default::default()
            };
            log.Anonymous1.ProcessTraceMode =
                PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
            log.Anonymous2.EventRecordCallback = Some(on_event);
            let trace = unsafe { OpenTraceW(&mut log) };
            if trace.Value == u64::MAX {
                stop_by_name();
                return Err("Windows couldn't open the frame events".to_owned());
            }

            // The reader keeps its own reference, so the callback's context
            // outlives every event.
            let context = Arc::clone(&frames);
            let reader = std::thread::Builder::new()
                .name("frame-events".into())
                .spawn(move || {
                    unsafe {
                        let _ = ProcessTrace(&[trace], None, None);
                    }
                    drop(context);
                });
            match reader {
                Ok(reader) => Ok(Self {
                    trace,
                    frames,
                    reader: Some(reader),
                }),
                Err(error) => {
                    unsafe {
                        let _ = CloseTrace(trace);
                    }
                    stop_by_name();
                    Err(format!("couldn't start counting frames: {error}"))
                }
            }
        }

        pub fn rate(&self, pid: u32) -> Option<f32> {
            let now = now();
            let mut frames = self.frames.lock().unwrap_or_else(PoisonError::into_inner);
            frames.forget_stale(now);
            frames.rate(pid, now)
        }
    }

    impl Drop for Session {
        fn drop(&mut self) {
            // Stopping the session makes ProcessTrace return.
            stop_by_name();
            unsafe {
                let _ = CloseTrace(self.trace);
            }
            if let Some(reader) = self.reader.take() {
                let _ = reader.join();
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub struct Session;
    impl Session {
        pub fn start() -> Result<Self, String> {
            Err("Counting frames is only available on Windows".to_owned())
        }
        pub fn rate(&self, _pid: u32) -> Option<f32> {
            None
        }
    }
    pub fn stop_by_name() {}
    pub fn foreground_pid() -> u32 {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill(frames: &mut Frames, pid: u32, source: Source, fps: i64, seconds: i64) -> i64 {
        let mut time = 0;
        for frame in 0..=(fps * seconds) {
            time = frame * SECOND / fps;
            frames.record(pid, source, time);
        }
        time
    }

    #[test]
    fn rate_is_the_average_of_the_last_second() {
        let mut frames = Frames::default();
        let now = fill(&mut frames, 7, Source::Dxgi, 144, 3);
        assert!((frames.rate(7, now).unwrap() - 144.0).abs() < 0.5);
        assert_eq!(frames.rate(8, now), None);
    }

    #[test]
    fn a_directx_frame_is_not_counted_twice() {
        let mut frames = Frames::default();
        fill(&mut frames, 7, Source::Kernel, 120, 2);
        let now = fill(&mut frames, 7, Source::Dxgi, 60, 2);
        assert!((frames.rate(7, now).unwrap() - 60.0).abs() < 0.5);
    }

    #[test]
    fn vulkan_games_fall_back_to_kernel_events() {
        let mut frames = Frames::default();
        let now = fill(&mut frames, 7, Source::Kernel, 90, 2);
        assert!((frames.rate(7, now).unwrap() - 90.0).abs() < 0.5);
    }

    #[test]
    fn a_process_that_stopped_drawing_has_no_rate() {
        let mut frames = Frames::default();
        let now = fill(&mut frames, 7, Source::Dxgi, 60, 1);
        assert_eq!(frames.rate(7, now + STALE + 1), None);
        frames.forget_stale(now + STALE + 1);
        assert!(frames.recent.is_empty());
    }

    #[test]
    fn disabled_counter_says_so() {
        let mut counter = FrameCounter::default();
        counter.set_enabled(false);
        assert!(matches!(counter.sample(), Metric::Unavailable { .. }));
    }
}
