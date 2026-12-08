//! Implementation of an event flag.
//!
//! This is a synchronization primitive that implements
//! `wait()`/`notify()` semantics.
//!
//! # Examples
//!
//! ## Usage as static value
//! ```
//! static a: EventFlag<Async> = EventFlag::new_async();
//!
//! a.notify_from_isr();
//! Executor::get().spawn(async {
//!     loop {
//!         debug!("BEFORE NOTIFF");
//!         a.notified().await;
//!         debug!("AFTER NOTIFF");
//!     }
//! });
//!
//! TIMER_QUEUE.enqueue_oneshot(
//!     |_| {
//!         debug!("NOTIFF");
//!         a.notify_from_isr();
//!     },
//!     Duration::from_secs(4),
//! );
//! ```
//!
//! ## Usage as owned value
//! ```
//! let a = Arc::new(EventFlag::new_async());
//! let a_clone = a.clone();
//!
//! a.notify_from_isr();
//!
//! Executor::get().spawn(async move {
//!     loop {
//!         debug!("BEFORE NOTIFF");
//!
//!         a.notified().await;
//!
//!         debug!("AFTER NOTIFF");
//!     }
//! });
//!
//! TIMER_QUEUE.enqueue_oneshot(
//!     move |_| {
//!         debug!("NOTIFF");
//!         a_clone.notify_from_isr();
//!     },
//!     Duration::from_secs(4),
//! );
//! ```

use core::{
    future::Future,
    marker::PhantomData,
    pin::Pin,
    task::{Context, Poll, Waker},
};

use alloc::{collections::VecDeque, sync::Arc};

use crate::{sync::InterruptMutex, threading::thread::ThreadRef};

#[derive(Debug)]
pub enum Waiter {
    Thread(ThreadRef),
    Task(Waker),
}

pub enum EventFlagState {
    Unset,
    Set,
}

struct EventFlagInner {
    state: EventFlagState,
    queue: VecDeque<Waiter>,
}

impl EventFlagInner {
    const fn new() -> Self {
        EventFlagInner {
            state: EventFlagState::Unset,
            queue: VecDeque::new(),
        }
    }

    fn add_to_waiting_queue(&mut self, waiter: Waiter) {
        self.queue.push_back(waiter);
    }

    fn pop_from_waiting_queue(&mut self) -> Option<Waiter> {
        self.queue.pop_front()
    }
}

struct Blocking;
pub(crate) struct Async;

pub trait EventFlagFlavor {}
impl EventFlagFlavor for Blocking {}
impl EventFlagFlavor for Async {}

pub struct EventFlag<T>
where
    T: EventFlagFlavor,
{
    inner: InterruptMutex<EventFlagInner>,
    phantom: PhantomData<T>,
}

impl EventFlag<Blocking> {
    pub const fn new() -> Self {
        EventFlag {
            inner: InterruptMutex::new(EventFlagInner::new()),
            phantom: PhantomData,
        }
    }

    pub fn wait(&self) {
        // let mut inner = self.inner.lock();

        // match inner.state {
        //     EventFlagState::Unset => {
        //         inner.add_to_waiting_queue(Waiter::Thread(..));
        //     }
        //     EventFlagState::Set => {}
        // }

        todo!()
    }

    pub fn to_async(self: &EventFlag<Blocking>) -> &'_ EventFlag<Async> {
        unsafe { core::mem::transmute(self) }
    }

    pub fn to_async_arc(self: Arc<EventFlag<Blocking>>) -> Arc<EventFlag<Async>> {
        unsafe { core::mem::transmute(self) }
    }
}

impl EventFlag<Async> {
    pub const fn new_async() -> Self {
        EventFlag {
            inner: InterruptMutex::new(EventFlagInner::new()),
            phantom: PhantomData,
        }
    }

    pub fn notified(&self) -> impl Future<Output = ()> + '_ {
        EventFlagFuture {
            event_flag: self,
            waiter_registred: false,
        }
    }

    pub fn to_blocking(self: &EventFlag<Async>) -> &'_ EventFlag<Blocking> {
        unsafe { core::mem::transmute(self) }
    }

    pub fn to_blocking_arc(self: Arc<EventFlag<Async>>) -> Arc<EventFlag<Blocking>> {
        unsafe { core::mem::transmute(self) }
    }
}

impl<T> EventFlag<T>
where
    T: EventFlagFlavor,
{
    pub fn notify(&self) {
        // let mut inner = self.inner.lock();

        self.notify_from_isr();
    }

    pub fn notify_from_isr(&self) {
        let mut inner = self.inner.try_lock().unwrap_or_else(|| {
            unreachable!("failed to acquire event flag lock from ISR, something is very broken")
        });

        inner.state = EventFlagState::Set;

        if let Some(to_wake) = inner.pop_from_waiting_queue() {
            match to_wake {
                Waiter::Thread(_thread_ref) => todo!(),
                Waiter::Task(waker) => {
                    waker.wake();
                }
            }
        }
    }
}

struct EventFlagFuture<'a> {
    event_flag: &'a EventFlag<Async>,
    waiter_registred: bool,
}

impl<'a> Future for EventFlagFuture<'a> {
    type Output = ();

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let mut inner = self.event_flag.inner.lock();

        match inner.state {
            EventFlagState::Unset => {
                if !self.waiter_registred {
                    inner.add_to_waiting_queue(Waiter::Task(cx.waker().clone()));

                    self.get_mut().waiter_registred = true;
                }

                Poll::Pending
            }
            EventFlagState::Set => {
                inner.state = EventFlagState::Unset;

                Poll::Ready(())
            }
        }
    }
}
