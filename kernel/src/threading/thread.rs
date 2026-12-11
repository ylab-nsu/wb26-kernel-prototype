use crate::arch::traits::{TargetContext, TargetPlatform, TargetTrapFrame};
use crate::arch::{Context, Platform, TrapFrame};
use crate::sync::current_core_id;
use crate::threading::process::Process;
use crate::threading::scheduler::{reschedule, SchedulerPriority};
use alloc::sync::{Arc, Weak};
use cordyceps::mpsc_queue::Links;
use cordyceps::Linked;
use core::cell::{Cell, UnsafeCell};
use core::marker::PhantomData;
use core::mem::{offset_of, ManuallyDrop};
use core::num::NonZeroUsize;
use core::ops::Deref;
use core::ptr::NonNull;
use core::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use derive_setters::Setters;
use kernel_stack::KernelStackRef;
use pinned_init::{cast_init, init, InPlaceInit, Init};
use sync_unsafe_cell::SyncUnsafeCell;

mod kernel_stack {
    use core::{
        ptr::NonNull,
        sync::atomic::{AtomicBool, Ordering},
    };

    const KERNEL_STACK_SIZE: usize = 4096 * 16;
    const KERNEL_STACK_COUNT: usize = (4096 * 512) / KERNEL_STACK_SIZE;

    #[repr(C, align(4096))]
    struct KernelStack([u8; KERNEL_STACK_SIZE]);

    extern "C" {
        #[link_name = "__s_temp_kernel_stacks"]
        static mut KERNEL_STACKS: [KernelStack; KERNEL_STACK_COUNT];
    }

    static KERNEL_STACKS_USED: [AtomicBool; KERNEL_STACK_COUNT] =
        [const { AtomicBool::new(false) }; KERNEL_STACK_COUNT];

    #[derive(Debug, PartialEq, Eq)]
    pub struct KernelStackRef(usize);

    impl KernelStackRef {
        pub fn top(&self) -> NonNull<u8> {
            unsafe {
                let base = (&raw mut KERNEL_STACKS).cast::<KernelStack>();
                let end = base.add(self.0 + 1).cast::<u8>();
                NonNull::new_unchecked(end)
            }
        }
    }

    impl Drop for KernelStackRef {
        fn drop(&mut self) {
            KERNEL_STACKS_USED[self.0].store(false, Ordering::Release);
        }
    }

    #[derive(Debug)]
    pub struct NoStacks;

    pub fn allocate() -> Result<KernelStackRef, NoStacks> {
        // TODO: add a better kernel stack allocator
        for index in 0..KERNEL_STACK_COUNT {
            let state = &KERNEL_STACKS_USED[index];
            if !state.swap(true, Ordering::Acquire) {
                return Ok(KernelStackRef(index));
            }
        }
        Err(NoStacks)
    }
}

pub static CURRENT_THREAD_SET: SyncUnsafeCell<AtomicBool> =
    SyncUnsafeCell::new(AtomicBool::new(false));

#[deny(dead_code)]
#[derive(Default, Setters)]
pub struct ThreadBuilder {
    #[setters(strip_option)]
    initial_pc: Option<NonZeroUsize>,
    #[setters(strip_option)]
    initial_user_sp: Option<NonZeroUsize>,
    initial_arg0: usize,
    initial_arg1: usize,
    initial_arg2: usize,
    initial_arg3: usize,
    #[setters(strip_option)]
    process: Option<Arc<Process>>,
    not_valid: bool,
    #[setters(strip_option)]
    priority: Option<SchedulerPriority>,
}

impl ThreadBuilder {
    pub fn build(self) -> ThreadRef {
        let ThreadBuilder {
            initial_pc,
            initial_user_sp,
            initial_arg0,
            initial_arg1,
            initial_arg2,
            initial_arg3,
            process,
            not_valid,
            priority,
        } = self;

        let id = THREAD_COUNT.fetch_add(1, Ordering::Relaxed);

        let priority = priority.expect("priority must be set for a thread");

        let kernel_stack = kernel_stack::allocate().expect("no kernel stacks available");
        let kernel_stack_top = kernel_stack.top().as_ptr();
        let trap_alignment: usize = align_of::<TrapFrame>();
        let trap_frame = kernel_stack_top.wrapping_byte_sub(size_of::<TrapFrame>());
        let offset = trap_frame.align_offset(trap_alignment);
        let trap_frame = trap_frame.wrapping_byte_sub((trap_alignment - offset) % trap_alignment);
        let trap_frame = trap_frame as *mut TrapFrame;

        debug_assert!(!trap_frame.is_null());
        debug_assert!(trap_frame.is_aligned());

        let process = match (process, not_valid) {
            (Some(t), _) => Some(t),
            (None, false) => panic!("Must specify a process for a valid thread"),
            (None, true) => None,
        };

        let is_user = if let Some(ref process) = process {
            !process.is_kernel
        } else {
            false
        };

        let initial_user_sp: usize = match (initial_user_sp, is_user) {
            (Some(user_sp), true) => user_sp.get(),
            (Some(_), false) => panic!("user_sp must not be set for a kernel thread"),
            (None, true) => panic!("user_sp must be set for a user thread"),
            (None, false) => 0,
        };

        unsafe {
            trap_frame.write(
                TrapFrame::default()
                    .with_pc(usize::from(
                        initial_pc.expect("initial_pc must be set for a thread"),
                    ))
                    .with_sp(initial_user_sp)
                    .with_arg0(initial_arg0)
                    .with_arg1(initial_arg1)
                    .with_arg2(initial_arg2)
                    .with_arg3(initial_arg3)
                    .with_usermode(is_user),
            );
        }

        extern "C" {
            fn _initial_return_trap() -> !;
        }

        let proc_ref = process.clone();
        let thread = ThreadRef(
            Arc::init(init!(Thread {
                id,
                context <- unsafe_cell_init(
                    Context::init(_initial_return_trap as *const () as usize, trap_frame.addr())
                ),
                process: proc_ref,
                state: AtomicThreadState::from_valid(!not_valid),
                kernel_stack: Some(kernel_stack),
                claimed_lock: AtomicUsize::new(usize::MAX),
                used_lock: AtomicBool::new(false),
                is_enqueued: AtomicBool::new(false),
                links: Links::default(),
                priority,
            }))
            .expect("out of memory while creating a thread"), // Will not work on stable Rust
        );

        if let Some(process) = process {
            process.add_thread(thread.clone())
                .expect("Could not add thread to process");
        }

        thread
    }
}

#[derive(Debug)]
#[repr(C)]
pub struct Thread {
    pub context: UnsafeCell<Context>,
    pub id: usize,
    pub process: Option<Arc<Process>>,
    state: AtomicThreadState,
    kernel_stack: Option<KernelStackRef>,
    claimed_lock: AtomicUsize,
    used_lock: AtomicBool,
    pub is_enqueued: AtomicBool,
    links: Links<Thread>,
    pub priority: SchedulerPriority,
}

const _: () = assert!(offset_of!(Thread, context) == 0);
unsafe impl Sync for Thread {}
unsafe impl Send for Thread {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlreadyDead;

impl Thread {
    pub fn terminate(&self) -> Result<(), AlreadyDead> {
        self.state.set_terminating()
    }

    pub fn is_not_dead(&self) -> bool {
        self.state.is_not_dead()
    }

    pub fn is_terminating(&self) -> bool {
        self.state.is_terminating()
    }

    /// Create the stub element for a new intrusive queue.
    /// Must not use this Thread the same way as a normal thread.
    pub const unsafe fn new_stub() -> Thread {
        Thread {
            id: usize::MAX,
            context: UnsafeCell::new(Context::NEW_STUB),
            process: None,
            state: AtomicThreadState::new(ThreadState::Dead),
            kernel_stack: None,
            claimed_lock: AtomicUsize::new(usize::MAX),
            used_lock: AtomicBool::new(false),
            is_enqueued: AtomicBool::new(false),
            links: Links::new_stub(),
            priority: SchedulerPriority::P_LOWEST,
        }
    }
}

unsafe impl Linked<Links<Thread>> for Thread {
    type Handle = ThreadRef;

    fn into_ptr(handle: ThreadRef) -> NonNull<Self> {
        handle.into_raw().as_ptr()
    }

    unsafe fn from_ptr(ptr: NonNull<Self>) -> ThreadRef {
        unsafe { ThreadRaw::from_ptr(ptr) }.into_ref()
    }

    unsafe fn links(target: NonNull<Self>) -> NonNull<Links<Thread>> {
        unsafe { NonNull::new_unchecked(&raw mut (*target.as_ptr()).links) }
    }
}

#[repr(u8)]
enum ThreadState {
    Alive = 0,
    Terminating = 1,
    Dead = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct InvalidState;

impl TryFrom<u8> for ThreadState {
    type Error = InvalidState;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(ThreadState::Alive),
            1 => Ok(ThreadState::Terminating),
            2 => Ok(ThreadState::Dead),
            _ => Err(InvalidState),
        }
    }
}

impl Into<u8> for ThreadState {
    fn into(self) -> u8 {
        self as u8
    }
}

#[derive(Debug)]
struct AtomicThreadState(AtomicU8);

impl AtomicThreadState {
    pub const fn new(value: ThreadState) -> Self {
        AtomicThreadState(AtomicU8::new(value as u8))
    }

    pub const fn from_valid(value: bool) -> Self {
        AtomicThreadState(AtomicU8::new(if value {
            ThreadState::Alive
        } else {
            ThreadState::Dead
        } as u8))
    }

    pub fn is_not_dead(&self) -> bool {
        self.0.load(Ordering::Relaxed) != ThreadState::Dead.into()
    }

    pub fn is_terminating(&self) -> bool {
        self.0.load(Ordering::Relaxed) == ThreadState::Terminating.into()
    }

    pub fn set_terminating(&self) -> Result<(), AlreadyDead> {
        self.0
            .compare_exchange(
                ThreadState::Alive.into(),
                ThreadState::Terminating.into(),
                Ordering::Relaxed,
                Ordering::Relaxed,
            )
            .map(|_| ())
            .map_err(|_| AlreadyDead)
    }

    fn set_dead(&self) -> Result<(), AlreadyDead> {
        if self.0.swap(ThreadState::Dead.into(), Ordering::Relaxed) == ThreadState::Dead.into() {
            Err(AlreadyDead)
        } else {
            Ok(())
        }
    }
}

/// Thread wrapper for exclusive access when the thread is being executed
/// on this CPU. Provides methods that allow access to exclusive fields.
/// Some accesses may still need some synchronization such as disabling
/// interrupts.
#[repr(transparent)]
#[derive(Debug)]
pub struct CurrentThread(Thread);

impl Deref for CurrentThread {
    type Target = Thread;
    fn deref(&self) -> &Thread {
        &self.0
    }
}

impl CurrentThread {
    pub fn exit(&self) -> ! {
        _ = self.state.set_dead();
        reschedule();
        panic!("Should have exited the current thread!");
    }
}

macro_rules! convert_arc {
    ($arc:expr) => {{
        Arc::from_raw(Arc::into_raw($arc) as *const _)
    }};
}

macro_rules! convert_weak {
    ($weak:expr) => {{
        Weak::from_raw(Weak::into_raw($weak) as *const _)
    }};
}

// Check that two types certainly have the same layout
// Even if it failed, the conversion would be valid,
// but may be not zero-cost
const _: () = {
    assert!(size_of::<Arc<Thread>>() == size_of::<Arc<CurrentThread>>());
    assert!(align_of::<Arc<Thread>>() == align_of::<Arc<CurrentThread>>());
};

static THREAD_COUNT: AtomicUsize = AtomicUsize::new(0);

/**
Thread wrappers
**/

// Clone Sync Send
#[repr(transparent)]
#[derive(Clone, Debug)]
pub struct ThreadRef(Arc<Thread>);

impl ThreadRef {
    pub fn try_claim(self) -> Result<ClaimedThreadRef, ThreadRef> {
        match self.0.claimed_lock.compare_exchange(
            usize::MAX,
            current_core_id(),
            Ordering::Acquire,
            Ordering::Relaxed,
        ) {
            Ok(_) => Ok(ClaimedThreadRef(
                unsafe { convert_arc!(self.0) },
                PhantomData,
            )),
            Err(_) => Err(self),
        }
    }

    pub fn downgrade(&self) -> ThreadWeak {
        ThreadWeak(Arc::downgrade(&self.0))
    }

    pub fn into_raw(self) -> ThreadRaw {
        let this = ManuallyDrop::new(self);
        let arc = unsafe { core::ptr::read(&this.0) };
        unsafe { ThreadRaw(NonNull::new_unchecked(Arc::into_raw(arc).cast_mut())) }
    }
}

impl Deref for ThreadRef {
    type Target = Thread;
    fn deref(&self) -> &Thread {
        &self.0
    }
}

// !Clone !Copy !Sync Send
#[must_use = ""]
#[repr(transparent)]
pub struct ThreadRaw(NonNull<Thread>);
unsafe impl Send for ThreadRaw {}

impl ThreadRaw {
    pub fn into_ref(self) -> ThreadRef {
        ThreadRef(unsafe { Arc::from_raw(self.0.as_ptr()) })
    }

    #[inline]
    pub fn as_ptr(&self) -> NonNull<Thread> {
        self.0
    }

    #[inline]
    pub unsafe fn from_ptr(ptr: NonNull<Thread>) -> Self {
        Self(ptr)
    }
}

impl AsRef<Thread> for ThreadRaw {
    fn as_ref(&self) -> &Thread {
        unsafe { self.0.as_ref() }
    }
}

// Clone Sync Send
#[repr(transparent)]
#[derive(Clone)]
pub struct ThreadWeak(Weak<Thread>);

impl ThreadWeak {
    pub fn upgrade(&self) -> Option<ThreadRef> {
        self.0.upgrade().map(ThreadRef)
    }

    pub fn is_alive(&self) -> bool {
        self.0.strong_count() > 0
    }
}

// !Clone !Sync Send
#[must_use = ""]
#[repr(transparent)]
pub struct ClaimedThreadRef(Arc<CurrentThread>, PhantomData<Cell<()>>);

impl ClaimedThreadRef {
    pub fn release(self) -> ThreadRef {
        let this = ManuallyDrop::new(self);
        this.0.claimed_lock.store(usize::MAX, Ordering::Release);
        ThreadRef(unsafe { convert_arc!(core::ptr::read(&this.0)) })
    }

    pub fn run(self) -> RunningThreadRef {
        while self.used_lock.load(Ordering::Relaxed) {
            core::hint::spin_loop();
        }
        let _ = self.used_lock.load(Ordering::Acquire);
        self.used_lock.store(true, Ordering::Release);
        let this = ManuallyDrop::new(self);
        RunningThreadRef(unsafe { core::ptr::read(&this.0) }, PhantomData)
    }

    pub fn copy_ref(&self) -> ThreadRef {
        ThreadRef(unsafe { convert_arc!(self.0.clone()) })
    }

    pub fn downgrade(&self) -> ThreadWeak {
        ThreadWeak(unsafe { convert_weak!(Arc::downgrade(&self.0)) })
    }
}

impl Deref for ClaimedThreadRef {
    type Target = CurrentThread;
    fn deref(&self) -> &CurrentThread {
        &self.0
    }
}

impl Drop for ClaimedThreadRef {
    fn drop(&mut self) {
        /*const*/
        {
            panic!("ThreadRefClaimed must be consumed!")
        }
    }
}

// !Clone !Sync !Send
#[must_use = ""]
#[repr(transparent)]
pub struct RunningThreadRef(Arc<CurrentThread>, PhantomData<Cell<()>>);

impl RunningThreadRef {
    pub unsafe fn stop(self) -> ThreadRef {
        (*self.0).claimed_lock.store(usize::MAX, Ordering::Release);
        (*self.0).used_lock.store(false, Ordering::Release);
        let this = ManuallyDrop::new(self);
        ThreadRef(unsafe { convert_arc!(core::ptr::read(&this.0)) })
    }

    pub fn copy_ref(&self) -> ThreadRef {
        ThreadRef(unsafe { convert_arc!(self.0.clone()) })
    }

    pub fn downgrade(&self) -> ThreadWeak {
        ThreadWeak(unsafe { convert_weak!(Arc::downgrade(&self.0)) })
    }

    pub fn into_raw(self) -> RunningThreadRaw {
        let this = ManuallyDrop::new(self);
        let arc = unsafe { core::ptr::read(&this.0) };
        unsafe { RunningThreadRaw(NonNull::new_unchecked(Arc::into_raw(arc).cast_mut())) }
    }
}

impl Deref for RunningThreadRef {
    type Target = CurrentThread;
    fn deref(&self) -> &CurrentThread {
        &self.0
    }
}

impl Drop for RunningThreadRef {
    fn drop(&mut self) {
        /*const*/
        {
            panic!("ThreadRefRunning must be consumed!")
        }
    }
}

pub fn with_current<R>(f: impl FnOnce(&CurrentThread) -> R) -> R {
    assert!(unsafe { &*CURRENT_THREAD_SET.get() }.load(Ordering::Relaxed));
    f(unsafe { Platform::get_current_thread_ptr().as_ref() })
}

// !Clone !Copy !Sync !Send
#[must_use = ""]
#[repr(transparent)]
pub struct RunningThreadRaw(NonNull<CurrentThread>);

impl RunningThreadRaw {
    pub fn into_ref(self) -> RunningThreadRef {
        RunningThreadRef(unsafe { Arc::from_raw(self.0.as_ptr()) }, PhantomData)
    }

    #[inline]
    pub fn as_ptr(&self) -> NonNull<CurrentThread> {
        self.0
    }

    #[inline]
    pub unsafe fn from_ptr(ptr: NonNull<CurrentThread>) -> Self {
        Self(ptr)
    }
}

impl AsRef<CurrentThread> for RunningThreadRaw {
    fn as_ref(&self) -> &CurrentThread {
        unsafe { self.0.as_ref() }
    }
}

#[inline]
fn unsafe_cell_init<T>(init: impl Init<T>) -> impl Init<UnsafeCell<T>> {
    unsafe { cast_init(init) }
}
