use crate::threading::switch::switch_to;
use crate::threading::thread::{with_current, Thread, ThreadRef};
use cordyceps::MpscQueue;
use core::sync::atomic::Ordering;

#[repr(usize)]
#[derive(Debug, Clone, Copy)]
pub enum SchedulerPriority {
    P0 = 0,
    P1 = 1,
    P2 = 2,
    P3 = 3,
    P4 = 4,
}

impl SchedulerPriority {
    pub const P_HIGHEST: SchedulerPriority = SchedulerPriority::P0;
    pub const P_LOWEST: SchedulerPriority = SchedulerPriority::P4;
    const COUNT: usize = 5;
}

const _: () = {
    assert!(SchedulerPriority::P_HIGHEST as usize == 0);
    assert!(SchedulerPriority::P_LOWEST as usize + 1 == SchedulerPriority::COUNT);
    assert!(SchedulerPriority::P_HIGHEST as usize <= SchedulerPriority::P_LOWEST as usize);
    assert!(SCHEDULER_QUEUES.len() == SchedulerPriority::COUNT);
};

// For now here are static scheduler queues of multiple priorities for single_core systems
static SCHEDULER_STUB_0: Thread = unsafe { Thread::new_stub() };
static SCHEDULER_QUEUE_0: MpscQueue<Thread> =
    unsafe { MpscQueue::new_with_static_stub(&SCHEDULER_STUB_0) };

static SCHEDULER_STUB_1: Thread = unsafe { Thread::new_stub() };
static SCHEDULER_QUEUE_1: MpscQueue<Thread> =
    unsafe { MpscQueue::new_with_static_stub(&SCHEDULER_STUB_1) };

static SCHEDULER_STUB_2: Thread = unsafe { Thread::new_stub() };
static SCHEDULER_QUEUE_2: MpscQueue<Thread> =
    unsafe { MpscQueue::new_with_static_stub(&SCHEDULER_STUB_2) };

static SCHEDULER_STUB_3: Thread = unsafe { Thread::new_stub() };
static SCHEDULER_QUEUE_3: MpscQueue<Thread> =
    unsafe { MpscQueue::new_with_static_stub(&SCHEDULER_STUB_3) };

static SCHEDULER_STUB_4: Thread = unsafe { Thread::new_stub() };
static SCHEDULER_QUEUE_4: MpscQueue<Thread> =
    unsafe { MpscQueue::new_with_static_stub(&SCHEDULER_STUB_4) };

static SCHEDULER_QUEUES: [&'static MpscQueue<Thread>; SchedulerPriority::COUNT] = [
    &SCHEDULER_QUEUE_0,
    &SCHEDULER_QUEUE_1,
    &SCHEDULER_QUEUE_2,
    &SCHEDULER_QUEUE_3,
    &SCHEDULER_QUEUE_4,
];

#[export_name = "_reschedule_rust"]
pub extern "C" fn reschedule() {
    let (prev_is_valid, prev_priority) =
        with_current(|current| (current.is_not_dead(), current.priority));

    let next = if prev_is_valid {
        match next_valid_thread(SchedulerPriority::P_LOWEST) {
            Some(t) => t,
            None => {
                info!("Scheduler queue is empty, returning back to previous thread");
                return;
            }
        }
    } else {
        match next_valid_thread(prev_priority) {
            Some(t) => t,
            None => panic!("Scheduler queue is empty, and previous thread is invalid"),
        }
    };

    let next = next.try_claim().unwrap(); // No multithreading yet, can unwrap

    unsafe {
        switch_to(next, prev_is_valid);
    }
}

#[inline]
pub fn schedule_thread(thread: ThreadRef) {
    thread
        .is_enqueued
        .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
        .expect("Thread is already scheduled in another queue");
    SCHEDULER_QUEUES[thread.priority as usize].enqueue(thread);
}

#[inline]
fn next_valid_thread(minimum_priority: SchedulerPriority) -> Option<ThreadRef> {
    loop {
        let thread = dequeue_thread(minimum_priority);
        match thread {
            Some(thread) if thread.is_not_dead() => break Some(thread),
            None => break None,
            _ => (),
        }
    }
}

#[inline]
fn dequeue_thread(minimum_priority: SchedulerPriority) -> Option<ThreadRef> {
    for p in (SchedulerPriority::P_HIGHEST as usize)..=(minimum_priority as usize) {
        if let Some(thread) = SCHEDULER_QUEUES[p].dequeue() {
            debug_assert!(thread.is_enqueued.load(Ordering::Relaxed) == true);
            thread.is_enqueued.store(false, Ordering::Release);
            return Some(thread);
        }
    }
    None
}
