use crate::arch::traits::{TargetAddressSpace, TargetPlatform};
use crate::arch::Platform;
use crate::threading::scheduler::schedule_thread;
use crate::threading::thread::{
    ClaimedThreadRef, CurrentThread, RunningThreadRaw, CURRENT_THREAD_SET,
};
use core::ptr::NonNull;
use core::sync::atomic::Ordering;

#[allow(improper_ctypes)]
extern "C" {
    fn _switch_thread(
        prev_context: RunningThreadRaw,
        schedule_prev: bool,
        next_context: NonNull<CurrentThread>,
    ) -> usize;
}

pub unsafe fn switch_to(next: ClaimedThreadRef, schedule_prev: bool) {
    // TODO: need to disable interrupts here and save previous state
    let next = next.run();
    let next_id = next.id;

    unsafe {
        next.process
            .as_ref()
            .expect("Trying to switch to thread without process")
            .address_space
            .switch();
    }

    let next = next.into_raw();
    let next_for_switch = next.as_ptr();

    assert!(unsafe { &*CURRENT_THREAD_SET.get() }.load(Ordering::Relaxed));
    let prev = unsafe { Platform::swap_current_thread_raw(next) };
    let prev_id = prev.as_ref().id;

    info!("Switching threads from {} to {}", prev_id, next_id);

    unsafe {
        _switch_thread(prev, schedule_prev, next_for_switch);
    }
}

#[export_name = "_finish_switch_rust"]
extern "C" fn finish_switch(prev: RunningThreadRaw, schedule_prev: bool) {
    let prev = prev.into_ref();
    let prev = unsafe { prev.stop() };
    if schedule_prev {
        schedule_thread(prev);
    }
    // TODO: need to restore interrupts state
}
