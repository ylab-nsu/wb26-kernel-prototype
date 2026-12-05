use alloc::{sync::Arc, vec::Vec};
use derive_setters::Setters;

use crate::{
    arch::AddressSpace,
    sync::Mutex,
    threading::{
        scheduler::reschedule,
        thread::{with_current, ThreadRef, ThreadWeak},
    },
};

#[deny(dead_code)]
#[derive(Default, Setters)]
pub struct ProcessBuilder {
    #[setters(strip_option)]
    id: Option<usize>,
    #[setters(strip_option)]
    address_space: Option<AddressSpace>,
    is_kernel: bool,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum ProcessBuildError {
    NoProcessId,
    NoAddressSpace,
}

impl ProcessBuilder {
    pub fn build(self) -> Result<Arc<Process>, ProcessBuildError> {
        let id = self.id.ok_or(ProcessBuildError::NoProcessId)?;
        let address_space = self
            .address_space
            .ok_or(ProcessBuildError::NoAddressSpace)?;
        let is_kernel = self.is_kernel;

        Ok(Arc::new(Process {
            id,
            address_space,
            is_kernel,
            result: Arc::new(ProcessResult::new()),
            inner: Mutex::new(ProcessInner {
                threads: Vec::new(),
                terminated: false,
            }),
        }))
    }
}

pub struct Process {
    pub id: usize,
    pub address_space: AddressSpace,
    pub is_kernel: bool,
    pub result: Arc<ProcessResult>,
    inner: Mutex<ProcessInner>,
}

struct ProcessInner {
    threads: Vec<ThreadWeak>,
    terminated: bool,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum TerminateError {
    AlreadyTerminated,
    CannotTerminateKernel,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub(super) enum AddThreadError {
    AlreadyTerminated,
    InvalidProcessInThread,
}

impl Process {
    pub fn terminate(&self, status: ExitStatus) -> Result<(), TerminateError> {
        if self.is_kernel {
            return Err(TerminateError::CannotTerminateKernel);
        }

        let mut stop_current: bool = false;

        {
            let mut inner = self.inner.lock();
            if inner.terminated {
                return Err(TerminateError::AlreadyTerminated);
            }
            inner.terminated = true;
            self.result.set_status(status);

            for thread_ref in &inner.threads {
                let Some(thread) = thread_ref.upgrade() else {
                    continue;
                };
                if with_current(|current| core::ptr::eq(&*thread, &**current)) {
                    stop_current = true;
                }
                _ = thread.terminate();
            }
        };

        info!("Process {} exited with {:?}", self.id, status);

        with_current(|current| {
            if stop_current {
                current.exit();
            }
        });

        Ok(())
    }

    pub(super) fn add_thread(&self, thread: ThreadRef) -> Result<(), AddThreadError> {
        let mut inner = self.inner.lock();
        if inner.terminated {
            return Err(AddThreadError::AlreadyTerminated);
        }

        match &thread.process {
            Some(process) if core::ptr::eq(&**process, self) => (),
            _ => return Err(AddThreadError::InvalidProcessInThread),
        }

        inner.threads.retain(|tw| tw.is_alive());
        inner.threads.push(thread.downgrade());

        Ok(())
    }
}

impl core::fmt::Debug for Process {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Process")
            .field("id", &self.id)
            .field("address_space", &self.address_space)
            .field("is_kernel", &self.is_kernel)
            .field("result", &self.result)
            .finish()
    }
}

#[derive(Debug)]
pub struct ProcessResult {
    status: Mutex<Option<ExitStatus>>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum ExitStatus {
    ExitCode(i32),
    Aborted,
}

impl ProcessResult {
    fn new() -> Self {
        ProcessResult {
            status: Mutex::new(None),
        }
    }

    fn set_status(&self, exit_code: ExitStatus) {
        *self.status.lock() = Some(exit_code);
    }

    pub fn wait(&self) -> ExitStatus {
        loop {
            if let Some(status) = { *self.status.lock() } {
                return status;
            } else {
                reschedule();
            }
        }
    }
}

impl From<ExitStatus> for ProcessResult {
    fn from(value: ExitStatus) -> Self {
        ProcessResult {
            status: Mutex::new(Some(value)),
        }
    }
}
