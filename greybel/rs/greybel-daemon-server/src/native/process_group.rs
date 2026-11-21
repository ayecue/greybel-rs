//! The processes of a task: its program and the processes the program starts, which end together.

use tokio::process::Child;

/// The process group of a task's program on Unix, which the program's children join.
#[cfg(unix)]
pub(super) struct ProcessGroup {
    pid: Option<u32>,
}

#[cfg(unix)]
impl ProcessGroup {
    /// The group of `child`, which it leads as it was started with `process_group(0)`.
    pub(super) fn of(child: &Child) -> Self {
        Self { pid: child.id() }
    }

    /// Ends every process of the group.
    pub(super) fn kill(&self) {
        use rustix::process::{Pid, Signal, kill_process_group};

        if let Some(pid) = self
            .pid
            .and_then(|pid| i32::try_from(pid).ok())
            .and_then(Pid::from_raw)
        {
            let _ = kill_process_group(pid, Signal::KILL);
        }
    }
}

/// A job object with a task's program on Windows, which the processes it starts join, as a process group does on Unix.
/// A process the program starts before it joins the job, right after its start, stays outside of it.
#[cfg(windows)]
pub(super) struct ProcessGroup {
    job: Option<windows_sys::Win32::Foundation::HANDLE>,
}

#[cfg(windows)]
impl ProcessGroup {
    /// A job with `child`; none when Windows refuses one, so that only `child` itself ends.
    pub(super) fn of(child: &Child) -> Self {
        use windows_sys::Win32::System::JobObjects::{AssignProcessToJobObject, CreateJobObjectW};

        let Some(process) = child.raw_handle() else {
            return Self { job: None };
        };

        // SAFETY: the calls get null attributes and name, and the open process handle of `child`.
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());

            if job.is_null() {
                return Self { job: None };
            }

            if AssignProcessToJobObject(job, process.cast()) == 0 {
                windows_sys::Win32::Foundation::CloseHandle(job);

                return Self { job: None };
            }

            Self { job: Some(job) }
        }
    }

    /// Ends every process of the job.
    pub(super) fn kill(&self) {
        if let Some(job) = self.job {
            // SAFETY: `job` is an open job handle until drop.
            unsafe {
                windows_sys::Win32::System::JobObjects::TerminateJobObject(job, 1);
            }
        }
    }
}

#[cfg(windows)]
impl Drop for ProcessGroup {
    fn drop(&mut self) {
        if let Some(job) = self.job.take() {
            // SAFETY: `job` is an open job handle; closing it doesn't end the processes in it.
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(job);
            }
        }
    }
}
