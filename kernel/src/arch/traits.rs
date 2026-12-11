use crate::threading::thread::{CurrentThread, RunningThreadRaw};
use crate::{
    allocator::AllocatorError,
    arch::{Mapping, PhysicalAddress, PhysicalAllocation, VirtualAddress},
    vm::{MappingFlags, MappingPermissions},
};
use alloc::sync::Arc;
use core::mem::ManuallyDrop;
use core::ptr::NonNull;
use pinned_init::Init;

pub trait TargetPlatform {
    fn init();
    fn ipi();
    fn sleep();
    fn shutdown();
    fn wfi();
    fn disable_interrupts();
    unsafe fn enable_interrupts();
    fn interrupts_enabled() -> bool;
    unsafe fn set_interrupts_enabled(enable: bool);
    fn interrupt_free<F, R>(f: F) -> R
    where
        F: FnOnce() -> R;
    fn micros() -> u64;
    // ...

    // interrupts/excs (hooks)
    // timers

    // todo: remove after switching to a sane memory manager
    fn get_user_va_offset() -> usize;

    /// Set current thread in arch-specific storage for this cpu core.
    ///
    /// Transfer the Arc ownership stored in RunningThreadRaw to that storage.
    ///
    /// # Safety
    ///
    /// This function must be called during initialization or thread switching.
    unsafe fn set_current_thread_raw(raw: RunningThreadRaw);

    /// Get a pointer to the current thread from the arch-specific storage for this cpu core.
    ///
    /// Do not take the Arc ownership.
    ///
    /// # Safety
    ///
    /// The storage must be initialized, which means `set_current_thread_raw` was called before.
    unsafe fn get_current_thread_ptr() -> NonNull<CurrentThread>;

    /// Replace the previous pointer to the current thread in arch-specific storage
    /// for this cpu core with a new one. Return the old pointer.
    ///
    /// The ownership for corresponding Arc's is transferred in both ways.
    ///
    /// # Safety
    ///
    /// This function must be called during thread switching.
    /// The storage must be initialized, which means `set_current_thread_raw` was called before.
    unsafe fn swap_current_thread_raw(next: RunningThreadRaw) -> RunningThreadRaw;
}

pub trait TargetAddressSpace {
    fn map(
        &self,
        virt_addr: VirtualAddress,
        phys_alloc: Arc<PhysicalAllocation>,
        permissions: MappingPermissions,
        flags: MappingFlags,
    ) -> Mapping;

    unsafe fn unmap(&self, mapping: &impl TargetMapping);

    fn map_shared(&self, src: &impl TargetMapping, dest_vaddr: VirtualAddress) -> Mapping;

    unsafe fn switch_guarded(&self) -> impl TargetAddressSpaceGuard;

    unsafe fn switch(&self) {
        ManuallyDrop::new(unsafe { self.switch_guarded() });
    }
}

pub trait TargetAddressSpaceGuard {}

pub trait TargetMapping {
    fn virt_addr(&self) -> VirtualAddress;
    fn phys_addr(&self) -> PhysicalAddress;
    fn size(&self) -> usize;
    fn permissions(&self) -> MappingPermissions;
    fn flags(&self) -> MappingFlags;
    fn alloc(&self) -> &Arc<PhysicalAllocation>;
}

pub trait TargetDebugWriter: core::fmt::Write {
    fn new() -> Self;
}

pub trait TargetAddress:
    PartialEq
    + Eq
    + PartialOrd
    + Ord
    + Copy
    + Sized
    + TryFrom<usize, Error: core::fmt::Debug>
    + TryInto<usize, Error: core::fmt::Debug>
    + core::fmt::Binary
    + core::fmt::LowerHex
    + core::fmt::UpperHex
    + core::fmt::Octal
    + core::fmt::Pointer
{
    fn byte_add(self, count: usize) -> Self;
    fn byte_sub(self, count: usize) -> Self;
    fn byte_offset(self, count: isize) -> Self;
    fn byte_offset_from(&self, origin: Self) -> isize;
    fn byte_offset_from_unsigned(self, origin: Self) -> usize;
}

pub trait TargetVirtualAddress: TargetAddress {
    /// Rounds the address down to the nearest [TargetMapping] start address.
    fn round_down_to_mapping(self) -> Self;

    /// Rounds the address up to the nearest [TargetMapping] end address.
    fn round_up_to_mapping(self) -> Option<Self>;
}

pub trait TargetPhysicalAllocator {
    fn alloc_contiguous(size: usize) -> Result<PhysicalAllocation, AllocatorError>;
    fn alloc_contiguous_aligned(
        size: usize,
        alignment: usize,
    ) -> Result<PhysicalAllocation, AllocatorError>;
    fn alloc_contiguous_at(
        addr: PhysicalAddress,
        size: usize,
    ) -> Result<PhysicalAllocation, AllocatorError>;
}

pub trait TargetPhysicalAllocation: core::fmt::Debug + core::fmt::Display {
    fn addr(&self) -> PhysicalAddress;
    fn size(&self) -> usize;
}

pub trait TargetTrapFrame: Default + Clone {
    fn is_usermode(&self) -> bool;

    fn with_pc(self, pc: usize) -> Self;
    fn with_sp(self, sp: usize) -> Self;
    fn with_arg0(self, arg0: usize) -> Self;
    fn with_arg1(self, arg1: usize) -> Self;
    fn with_arg2(self, arg2: usize) -> Self;
    fn with_arg3(self, arg3: usize) -> Self;
    fn with_usermode(self, is_usermode: bool) -> Self;

    // todo another interface
    fn set_pc(&mut self, value: usize);
    fn set_sp(&mut self, value: usize);
    fn set_arg0(&mut self, value: usize);
}

/// Memory where callee-saved registers are stored when switching threads.
/// After being initialized, can only be used as the argument for `switch_thread`.
/// The first switch to a context corresponds to the start of a new thread.
pub trait TargetContext: Clone {
    /// Must provide valid initial state (destination) so after `switch_thread`
    /// a new thread will correctly continue its execution.
    ///
    /// The recommended destination is the point in the trap handler
    /// right after the Rust code executed and returned into assembly
    /// (_initial_return_trap).
    fn init(pc: usize, sp: usize) -> impl Init<Self>;
    /// To be used when creating a stub nodes for an intrusive queue
    const NEW_STUB: Self;
}

pub trait TargetTimer {
    type Ticks;

    fn now(&self) -> Self::Ticks;
}

pub trait TargetTimeConverter {
    type Ticks: Sized;
    type Temporal: Sized;

    fn try_from_nanos(&self, nanos: Self::Temporal) -> Option<Self::Ticks>;
    fn try_from_micros(&self, micros: Self::Temporal) -> Option<Self::Ticks>;
    fn try_from_millis(&self, millis: Self::Temporal) -> Option<Self::Ticks>;
    fn try_from_secs(&self, secs: Self::Temporal) -> Option<Self::Ticks>;

    fn try_from_nanos_floor(&self, nanos: Self::Temporal) -> Option<Self::Ticks>;
    fn try_from_micros_floor(&self, micros: Self::Temporal) -> Option<Self::Ticks>;
    fn try_from_millis_floor(&self, millis: Self::Temporal) -> Option<Self::Ticks>;
    fn try_from_secs_floor(&self, secs: Self::Temporal) -> Option<Self::Ticks>;

    fn to_nanos(&self, ticks: Self::Ticks) -> Self::Temporal;
    fn to_micros(&self, ticks: Self::Ticks) -> Self::Temporal;
    fn to_millis(&self, ticks: Self::Ticks) -> Self::Temporal;
    fn to_secs(&self, ticks: Self::Ticks) -> Self::Temporal;
}

pub trait TargetAlarm {
    type Ticks;

    fn set_next(&self, ticks: Self::Ticks) -> Result<(), ()>;
}
