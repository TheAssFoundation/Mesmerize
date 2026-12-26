// SPDX-License-Identifier: GPL-3.0-only
//! One upscaler process, the images shared with it, and the thread that listens to it.

use std::{
    io::{IoSlice, IoSliceMut},
    mem::MaybeUninit,
    os::{
        fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd},
        unix::process::CommandExt,
    },
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use rustix::net::{
    AddressFamily, RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, SendAncillaryBuffer, SendAncillaryMessage,
    SendFlags, Shutdown, SocketFlags, SocketType, recvmsg, sendmsg, shutdown, socketpair,
};
use smithay::backend::{
    allocator::{
        Fourcc, Modifier,
        dmabuf::{Dmabuf, DmabufFlags},
    },
    drm::DrmNode,
    renderer::sync::SyncPoint,
};
use tracing::{debug, info};

use super::{
    Config, STREAMS, next_serial,
    protocol::{self, INPUTS, Message, OUTPUTS, Plane},
    status, wake,
};

/// Not drawn for this long (another workspace, minimized): the upscaler ends and its memory is free.
const UNUSED: Duration = Duration::from_secs(5);
/// How long it may take to start. The first time the driver compiles FSR's shaders, about a second here.
const PATIENCE: Duration = Duration::from_secs(30);
/// How long it may take to finish a picture. The last one stands on the screen meanwhile.
const STUCK: Duration = Duration::from_millis(750);
/// A picture that was replaced may still be read by a frame on its way to the screen.
const READ_OUT: Duration = Duration::from_millis(12);

static RUNNING: AtomicUsize = AtomicUsize::new(0);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Use {
    /// Free from this moment.
    Free(Instant),
    /// The upscaler has it.
    Busy,
    /// The newest finished picture.
    Shown,
}

#[derive(Debug)]
struct Images {
    dmabufs: Vec<Dmabuf>,
    /// The upscaler has it since.
    inputs: [Option<Instant>; INPUTS],
    outputs: [Use; OUTPUTS],
    latest: Option<(usize, usize)>,
    memory_mib: u32,
    gpu_ms: f32,
}

impl Images {
    /// An input the upscaler is done with and an output nothing reads any more, the one unused for longest.
    fn free(&self, now: Instant) -> Option<(usize, usize)> {
        let input = self.inputs.iter().position(Option::is_none)?;
        let (output, _) = self
            .outputs
            .iter()
            .enumerate()
            .filter_map(|(i, used)| match used {
                Use::Free(since) if *since <= now => Some((i, *since)),
                _ => None,
            })
            .min_by_key(|(_, since)| *since)?;
        Some((input, output))
    }

    fn finished(&mut self, input: usize, output: usize, now: Instant) {
        if let Some((old, _)) = self.latest
            && old != output
        {
            self.outputs[old] = Use::Free(now + READ_OUT);
        }
        self.inputs[input] = None;
        self.outputs[output] = Use::Shown;
        self.latest = Some((output, next_serial()));
    }
}

#[derive(Debug)]
enum Phase {
    Starting,
    Running(Images),
    /// Ended because nothing was drawn with it.
    Ended,
    Failed(String),
}

#[derive(Debug)]
struct Shared {
    socket: OwnedFd,
    phase: Mutex<Phase>,
    used: Mutex<Instant>,
}

impl Shared {
    fn fail(&self, reason: String) {
        let mut phase = self.phase.lock().unwrap();
        if !matches!(*phase, Phase::Failed(_) | Phase::Ended) {
            *phase = Phase::Failed(reason);
        }
        drop(phase);
        let _ = shutdown(&self.socket, Shutdown::Both);
    }
}

#[derive(Debug)]
pub struct Stream {
    pub config: Config,
    shared: Arc<Shared>,
}

impl Drop for Stream {
    fn drop(&mut self) {
        // the thread and the process end by this
        let _ = shutdown(&self.shared.socket, Shutdown::Both);
    }
}

/// Draw again after `delay`, though nothing changes.
pub fn wake_after(delay: Duration) {
    let _ = std::thread::Builder::new().name("auto-fsr-wake".into()).spawn(move || {
        std::thread::sleep(delay + Duration::from_millis(5));
        wake();
    });
}

fn program() -> (String, String) {
    let of = |name: &str, default: &str| std::env::var(name).unwrap_or_else(|_| default.into());
    (
        of("MESMERIZE_UPSCALER", "/usr/lib/cosmic-hdr/mesmerize-upscaler"),
        of("MESMERIZE_FSR_LIBRARY", "/usr/lib/cosmic-hdr/fsr"),
    )
}

impl Stream {
    pub fn start(config: Config, modifiers: Vec<u64>, node: DrmNode) -> Result<Stream, String> {
        let (program, library) = program();
        if !std::path::Path::new(&program).exists() {
            return Err("the upscaler is not installed".into());
        }
        if RUNNING.fetch_add(1, Ordering::SeqCst) >= STREAMS {
            RUNNING.fetch_sub(1, Ordering::SeqCst);
            return Err("other windows are being upscaled already".into());
        }
        let run = || -> std::io::Result<Stream> {
            let (ours, theirs) =
                socketpair(AddressFamily::UNIX, SocketType::SEQPACKET, SocketFlags::CLOEXEC, None)?;
            let shared = Arc::new(Shared {
                socket: ours,
                phase: Mutex::new(Phase::Starting),
                used: Mutex::new(Instant::now()),
            });
            let for_thread = shared.clone();
            std::thread::Builder::new().name("auto-fsr".into()).spawn(move || {
                let started = Instant::now();
                match spawn(&program, &library, node.minor(), theirs) {
                    Ok(child) => {
                        let result = listen(&for_thread, config, &modifiers, node, started);
                        debug!(?result, "Auto FSR: upscaler ends");
                        if result.is_ok() {
                            *for_thread.phase.lock().unwrap() = Phase::Ended;
                        }
                        for_thread.fail(result.err().unwrap_or_default());
                        end(child);
                    }
                    Err(err) => for_thread.fail(format!("{program}: {err}")),
                }
                RUNNING.fetch_sub(1, Ordering::SeqCst);
                status::idle();
                wake();
            })?;
            Ok(Stream { config, shared })
        };
        run().map_err(|err| {
            RUNNING.fetch_sub(1, Ordering::SeqCst);
            err.to_string()
        })
    }

    pub fn failure(&self) -> Option<String> {
        *self.shared.used.lock().unwrap() = Instant::now();
        match &*self.shared.phase.lock().unwrap() {
            Phase::Failed(reason) => Some(reason.clone()),
            _ => None,
        }
    }

    /// It ended because the surface was not drawn for a while.
    pub fn ended(&self) -> bool {
        matches!(*self.shared.phase.lock().unwrap(), Phase::Ended)
    }

    pub fn fail(&self, reason: String) {
        self.shared.fail(reason);
    }

    pub fn free_images(&self) -> Option<(usize, usize, Dmabuf)> {
        match &*self.shared.phase.lock().unwrap() {
            Phase::Running(images) => {
                images.free(Instant::now()).map(|(input, output)| (input, output, images.dmabufs[input].clone()))
            }
            _ => None,
        }
    }

    /// `elapsed`: since the last picture; `None`: it has nothing to do with this one.
    pub fn submit(&self, input: usize, output: usize, elapsed: Option<Duration>, sharpness: f32, drawn: SyncPoint) {
        let fence = drawn.export();
        if fence.is_none() {
            // no fence to hand over (not with Mesa): the picture has to be finished
            let _ = drawn.wait();
        }
        if let Phase::Running(images) = &mut *self.shared.phase.lock().unwrap() {
            images.inputs[input] = Some(Instant::now());
            images.outputs[output] = Use::Busy;
        }
        let milliseconds = elapsed.map_or(16.7, |elapsed| elapsed.as_secs_f32() * 1000.0);
        let data = protocol::frame(input, output, elapsed.is_none(), milliseconds, sharpness);
        // never waits: with two inputs there is always room for the message
        if let Err(err) = send(self.shared.socket.as_fd(), &data, fence.as_ref()) {
            self.fail(format!("the upscaler is gone: {err}"));
        }
    }

    /// The newest finished picture and its serial number.
    pub fn latest(&self) -> Option<(Dmabuf, usize)> {
        match &*self.shared.phase.lock().unwrap() {
            Phase::Running(images) => {
                images.latest.map(|(output, serial)| (images.dmabufs[INPUTS + output].clone(), serial))
            }
            _ => None,
        }
    }

    /// Milliseconds of GPU time per picture and megabytes FSR says it uses.
    pub fn numbers(&self) -> (f32, u32) {
        match &*self.shared.phase.lock().unwrap() {
            Phase::Running(images) => (images.gpu_ms, images.memory_mib),
            _ => (0.0, 0),
        }
    }
}

fn spawn(program: &str, library: &str, minor: u32, socket: OwnedFd) -> std::io::Result<Child> {
    let mut command = Command::new(program);
    command
        .args(["--library", library, "--render-minor", &minor.to_string(), "--socket", "3"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        // nothing of the session it could use or be steered by
        .env_clear();
    for name in ["XDG_CACHE_HOME", "HOME", "LANG"] {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    let fd = socket.as_raw_fd();
    // SAFETY: only async-signal-safe calls between fork and exec
    unsafe {
        command.pre_exec(move || {
            let done = if fd == 3 { libc::fcntl(3, libc::F_SETFD, 0) } else { libc::dup2(fd, 3) };
            if done < 0 || libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    command.spawn()
}

/// The socket is shut: it ends by itself, unless something in it hangs.
fn end(mut child: Child) {
    let since = Instant::now();
    while since.elapsed() < Duration::from_secs(3) {
        if !matches!(child.try_wait(), Ok(None)) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    info!("Auto FSR: the upscaler hangs and is killed");
    let _ = child.kill();
    let _ = child.wait();
}

fn send(socket: BorrowedFd<'_>, data: &[u8], fd: Option<&OwnedFd>) -> rustix::io::Result<()> {
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
    let mut control = SendAncillaryBuffer::new(&mut space);
    let fds = fd.map(|fd| [fd.as_fd()]);
    if let Some(fds) = &fds {
        control.push(SendAncillaryMessage::ScmRights(fds));
    }
    sendmsg(socket, &[IoSlice::new(data)], &mut control, SendFlags::NOSIGNAL | SendFlags::DONTWAIT).map(|_| ())
}

/// `None`: the other side is gone.
fn receive(socket: BorrowedFd<'_>) -> rustix::io::Result<Option<(Vec<u8>, Vec<OwnedFd>)>> {
    let mut data = vec![0; 1024];
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(16))];
    let mut control = RecvAncillaryBuffer::new(&mut space);
    let got = rustix::io::retry_on_intr(|| {
        recvmsg(socket, &mut [IoSliceMut::new(&mut data)], &mut control, RecvFlags::CMSG_CLOEXEC)
    })?;
    let fds = control
        .drain()
        .filter_map(|message| match message {
            RecvAncillaryMessage::ScmRights(fds) => Some(fds),
            _ => None,
        })
        .flatten()
        .collect();
    data.truncate(got.bytes);
    Ok((got.bytes > 0).then_some((data, fds)))
}

/// Whether there is something to read (for a fence: it has signalled) within `patience`.
fn readable(fd: BorrowedFd<'_>, patience: Duration) -> bool {
    let until = Instant::now() + patience;
    loop {
        let left = until.saturating_duration_since(Instant::now()).as_millis() as i32;
        let mut poll = libc::pollfd { fd: fd.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        // SAFETY: one valid pollfd
        match unsafe { libc::poll(&mut poll, 1, left) } {
            0 => return false,
            -1 if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted => continue,
            -1 => return false,
            _ => return true,
        }
    }
}

fn image(size: (u32, u32), plane: Plane, fd: OwnedFd, node: DrmNode) -> Option<Dmabuf> {
    let size = (size.0 as i32, size.1 as i32);
    let mut builder =
        Dmabuf::builder(size, Fourcc::Abgr2101010, Modifier::from(plane.modifier), DmabufFlags::empty());
    builder.add_plane(fd, plane.offset, plane.stride);
    builder.set_node(node);
    builder.build()
}

fn listen(shared: &Shared, config: Config, modifiers: &[u64], node: DrmNode, started: Instant) -> Result<(), String> {
    let socket = shared.socket.as_fd();
    send(socket, &protocol::setup(config.source, config.target, config.pq, modifiers), None)
        .map_err(|err| format!("the upscaler did not start: {err}"))?;
    loop {
        if !readable(socket, Duration::from_millis(250)) {
            if let Phase::Running(images) = &*shared.phase.lock().unwrap()
                && images.inputs.iter().flatten().any(|since| since.elapsed() > STUCK)
            {
                return Err("the upscaler does not answer".into());
            }
            let starting = matches!(*shared.phase.lock().unwrap(), Phase::Starting);
            if starting && started.elapsed() > PATIENCE {
                return Err("the upscaler did not get ready".into());
            }
            if shared.used.lock().unwrap().elapsed() > UNUSED {
                return Ok(());
            }
            continue;
        }
        let Some((data, fds)) = receive(socket).map_err(|err| err.to_string())? else {
            return Err("the upscaler ended".into());
        };
        match protocol::read(&data).ok_or("the upscaler said something that makes no sense")? {
            Message::Failed(reason) => return Err(reason),
            Message::Ready { memory_mib, planes } => {
                let dmabufs: Vec<Dmabuf> = planes
                    .into_iter()
                    .zip(fds)
                    .enumerate()
                    .filter_map(|(i, (plane, fd))| {
                        image(if i < INPUTS { config.source } else { config.target }, plane, fd, node)
                    })
                    .collect();
                if dmabufs.len() != INPUTS + OUTPUTS {
                    return Err("the upscaler did not share its images".into());
                }
                info!(source = ?config.source, target = ?config.target, pq = config.pq, memory_mib,
                    ms = started.elapsed().as_millis() as u64, "Auto FSR: FSR 4.1.2 is ready");
                let mut phase = shared.phase.lock().unwrap();
                if matches!(*phase, Phase::Starting) {
                    *phase = Phase::Running(Images {
                        dmabufs,
                        inputs: [None; INPUTS],
                        outputs: [Use::Free(started); OUTPUTS],
                        latest: None,
                        memory_mib,
                        gpu_ms: 0.0,
                    });
                }
            }
            Message::Queued { input, output, gpu_ms } => {
                if let Some(fence) = fds.first()
                    && !readable(fence.as_fd(), STUCK)
                {
                    return Err("the GPU did not finish a picture".into());
                }
                if let Phase::Running(images) = &mut *shared.phase.lock().unwrap() {
                    images.finished(input, output, Instant::now());
                    if gpu_ms > 0.0 {
                        images.gpu_ms = if images.gpu_ms > 0.0 { images.gpu_ms * 0.9 + gpu_ms * 0.1 } else { gpu_ms };
                    }
                }
            }
        }
        wake();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn images(now: Instant) -> Images {
        Images {
            dmabufs: Vec::new(),
            inputs: [None; INPUTS],
            outputs: [Use::Free(now); OUTPUTS],
            latest: None,
            memory_mib: 0,
            gpu_ms: 0.0,
        }
    }

    /// Whatever order pictures finish in, the one being shown and the one shown just before are never written to.
    #[test]
    fn a_picture_that_may_be_read_is_not_overwritten() {
        let start = Instant::now();
        let mut i = images(start);
        let mut shown: Vec<(usize, Instant)> = Vec::new();
        for frame in 0..200u64 {
            let now = start + Duration::from_micros(8333 * frame);
            let (input, output) = i.free(now).expect("an image is free at 120 pictures a second");
            assert_ne!(i.latest.map(|(latest, _)| latest), Some(output));
            for (old, replaced) in &shown {
                assert!(*old != output || now >= *replaced + READ_OUT);
            }
            i.inputs[input] = Some(now);
            i.outputs[output] = Use::Busy;
            let done = now + Duration::from_micros(7000);
            if let Some((latest, _)) = i.latest {
                shown.retain(|(old, _)| *old != latest);
                shown.push((latest, done));
            }
            i.finished(input, output, done);
        }
    }

    #[test]
    fn nothing_is_handed_out_twice() {
        let now = Instant::now();
        let mut i = images(now);
        for _ in 0..INPUTS {
            let (input, output) = i.free(now).unwrap();
            i.inputs[input] = Some(now);
            i.outputs[output] = Use::Busy;
        }
        assert_eq!(i.free(now), None);
    }

    #[test]
    fn a_dead_upscaler_is_a_failure_and_not_a_hang() {
        let node = DrmNode::from_dev_id(libc::makedev(226, 128));
        let Ok(node) = node else { return };
        // SAFETY: tests of this file that read these variables run in this one test
        unsafe { std::env::set_var("MESMERIZE_UPSCALER", "/usr/bin/false") };
        let config = Config { source: (1920, 1080), target: (3840, 2160), pq: false };
        let stream = Stream::start(config, vec![0], node).unwrap();
        let since = Instant::now();
        while stream.failure().is_none() {
            assert!(since.elapsed() < Duration::from_secs(4), "no answer");
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(stream.latest().is_none() && stream.free_images().is_none());
        drop(stream);
        while RUNNING.load(Ordering::SeqCst) != 0 {
            assert!(since.elapsed() < Duration::from_secs(8), "the thread stays");
            std::thread::sleep(Duration::from_millis(10));
        }
        // SAFETY: as above
        unsafe { std::env::set_var("MESMERIZE_UPSCALER", "/nonexistent") };
        assert!(Stream::start(config, vec![0], node).is_err());
        assert_eq!(RUNNING.load(Ordering::SeqCst), 0);
    }
}
