use core::{
    num::NonZeroUsize,
    sync::atomic::{AtomicUsize, Ordering},
};

use alloc::{sync::Arc, vec::Vec};
use derive_setters::Setters;
use hashbrown::HashMap;
pub use almond_user_abi::wait::{ ExitStatus, ExitCode };

use crate::{
    arch::AddressSpace,
    sync::Mutex,
    threading::{
        scheduler::{reschedule, SchedulerPriority},
        thread::{ThreadBuilder, ThreadRef, ThreadWeak},
    },
};

static PROCESS_COUNT: AtomicUsize = AtomicUsize::new(0);

#[deny(dead_code)]
#[derive(Default, Setters)]
pub struct ProcessBuilder {
    #[setters(strip_option)]
    address_space: Option<AddressSpace>,
    is_kernel: bool,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum ProcessBuildError {
    NoAddressSpace,
}

impl ProcessBuilder {
    pub fn build(self) -> Result<Arc<Process>, ProcessBuildError> {
        let id = PROCESS_COUNT.fetch_add(1, Ordering::Relaxed);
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
                next_child_id: 0,
                children: HashMap::new(),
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

    next_child_id: usize,
    children: HashMap<usize, Arc<ProcessResult>>,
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
                _ = thread.terminate();
            }
        };

        info!("Process {} exited with {:?}", self.id, status);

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

    pub fn add_child(&self, child: Arc<ProcessResult>) -> usize {
        let mut inner = self.inner.lock();

        let id = inner.next_child_id;
        inner.next_child_id += 1;

        inner.children.insert(id, child);

        id
    }

    pub fn wait_child(&self, child_id: usize) -> Option<ExitStatus> {
        let waitee = {
            let mut inner = self.inner.lock();

            inner.children.remove(&child_id)
        };

        waitee.map(|res| res.wait())
    }

    pub fn spawn_user(
        self: &Arc<Self>,
        user_pc: NonZeroUsize,
        user_sp: NonZeroUsize,
        user_arg0: usize,
        priority: SchedulerPriority,
    ) -> ThreadRef {
        let thread = ThreadBuilder::default()
            .process(self.clone())
            .initial_pc(user_pc)
            .initial_user_sp(user_sp)
            .initial_arg0(user_arg0)
            .priority(priority)
            .build();
        thread
    }

    pub fn spawn_kernel(
        self: &Arc<Self>,
        f: extern "C" fn() -> !,
        priority: SchedulerPriority,
    ) -> ThreadRef {
        let thread = ThreadBuilder::default()
            .process(self.clone())
            .initial_pc(unsafe { NonZeroUsize::new_unchecked(f as usize) })
            .priority(priority)
            .build();
        thread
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

impl Drop for Process {
    fn drop(&mut self) {
        if !self.result.is_set() {
            self.result.set_status(ExitStatus::ExitCode(ExitCode::SUCCESS));
        }
    }
}

#[derive(Debug)]
pub struct ProcessResult {
    status: Mutex<Option<ExitStatus>>,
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

    pub fn is_set(&self) -> bool {
        *self.status.lock() != None
    }

    pub fn wait(&self) -> ExitStatus {
        loop {
            // In Rust 2021 edition we must first copy the status to this variable,
            // so MutexGuard is droped at the end of this statement.
            // Otherwise, the lifetime of the MutexGuard would be extended to whole loop iteration,
            // so the lock would be held when we call reschedule.
            let status = { *self.status.lock() };
            if let Some(status) = status {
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
