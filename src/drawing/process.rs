//! One drawing process, seen from the program that asks. Its memory is limited, and it never
//! outlives this struct or this program.

use std::io::{self, BufReader, BufWriter, ErrorKind};
use std::os::windows::io::AsRawHandle;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::OnceLock;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::Duration;
use std::{env, mem, thread};

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_ACTIVE_PROCESS,
    JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOB_OBJECT_LIMIT_PROCESS_MEMORY, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectExtendedLimitInformation, SetInformationJobObject,
};
use windows::core::{Owned, PCWSTR};

use super::{Order, server, wire};
use crate::cli::DRAW;

const MAX_MEMORY: usize = 512 * 1024 * 1024;

static PROGRAM: OnceLock<PathBuf> = OnceLock::new();

/// For tests, which run in an executable of their own that cannot draw.
pub fn set_program(path: impl Into<PathBuf>) {
    let _ = PROGRAM.set(path.into());
}

pub struct Process {
    child: Child,
    requests: BufWriter<ChildStdin>,
    replies: Receiver<(u8, String)>,
    /// Closing it ends the process, also when this program crashes.
    _job: Owned<HANDLE>,
}

impl Process {
    pub fn start() -> io::Result<Self> {
        let program = PROGRAM.get().cloned().map_or_else(env::current_exe, Ok)?;
        let mut child = Command::new(program)
            .arg(DRAW)
            // With these the diagram library copies fonts to a cache folder and trusts it.
            .env_remove("HOME")
            .env_remove("XDG_CACHE_HOME")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let connected = limit(&child).and_then(|job| Ok((job, connect(&mut child)?)));
        match connected {
            Ok((job, (requests, replies))) => Ok(Self {
                child,
                requests,
                replies,
                _job: job,
            }),
            Err(error) => {
                let _ = child.kill();
                Err(error)
            }
        }
    }

    pub fn ask(&mut self, order: &Order) -> io::Result<()> {
        wire::write(&mut self.requests, order.kind.tag(), order.source)
    }

    /// `None` while the process is busy, and `Some(Ok(None))` when it says it cannot draw this.
    /// After an error it is not usable.
    pub fn answer(&self, patience: Duration) -> Option<io::Result<Option<String>>> {
        match self.replies.recv_timeout(patience) {
            Ok((tag, drawing)) => Some(Ok((tag == server::DONE).then_some(drawing))),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => Some(Err(ErrorKind::BrokenPipe.into())),
        }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.child.kill();
        // Until then it still takes up memory, and must count as running.
        let _ = self.child.wait();
    }
}

type Connection = (BufWriter<ChildStdin>, Receiver<(u8, String)>);

/// Reads on a thread, because a pipe cannot be read with a time limit.
fn connect(child: &mut Child) -> io::Result<Connection> {
    let requests = child.stdin.take().ok_or(ErrorKind::BrokenPipe)?;
    let output = child.stdout.take().ok_or(ErrorKind::BrokenPipe)?;
    let (sender, replies) = mpsc::channel();
    thread::Builder::new().spawn(move || {
        let mut output = BufReader::new(output);
        while let Ok(reply) = wire::read(&mut output) {
            if sender.send(reply).is_err() {
                break;
            }
        }
    })?;
    Ok((BufWriter::new(requests), replies))
}

fn limit(child: &Child) -> io::Result<Owned<HANDLE>> {
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION
        | JOB_OBJECT_LIMIT_ACTIVE_PROCESS
        | JOB_OBJECT_LIMIT_PROCESS_MEMORY;
    limits.BasicLimitInformation.ActiveProcessLimit = 1;
    limits.ProcessMemoryLimit = MAX_MEMORY;
    // SAFETY: the new handle is owned only here, the pointer and size describe `limits`, and
    // the handle of the child stays open while `child` is borrowed.
    unsafe {
        let job = Owned::new(CreateJobObjectW(None, PCWSTR::null())?);
        SetInformationJobObject(
            *job,
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            mem::size_of_val(&limits) as u32,
        )?;
        AssignProcessToJobObject(*job, HANDLE(child.as_raw_handle()))?;
        Ok(job)
    }
}
