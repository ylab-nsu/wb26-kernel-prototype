use crate::arch::TrapFrame;
use crate::{
    arch::{
        traits::{TargetTrapFrame, TargetInterruptController, TargetPlatform},
        threading::trap::{
            TrapCause, GlobalTrapHandlerRegistrationError,
            ExceptionKind, GlobalTrapHandler, SysCallContext,
        },
        riscv::platform::RiscvPlatform,
    }
};
use spin::{
    once::Once,
    mutex::Mutex,
    relax::Spin,
};
use alloc::{ 
    boxed::Box,
    sync::Arc,
};
use riscv::interrupt::{Exception, Interrupt, Trap};
use riscv::register::mtvec::TrapMode;
use riscv::register::stvec::Stvec;

#[repr(C)]
#[derive(Debug, Default, Clone)]
pub struct RiscvTrapFrame {
    pc: usize,
    ra: usize,
    sp: usize,
    gp: usize,
    tp: usize,
    t0: usize,
    t1: usize,
    t2: usize,
    s0: usize,
    s1: usize,
    a0: usize,
    a1: usize,
    a2: usize,
    a3: usize,
    a4: usize,
    a5: usize,
    a6: usize,
    a7: usize,
    s2: usize,
    s3: usize,
    s4: usize,
    s5: usize,
    s6: usize,
    s7: usize,
    s8: usize,
    s9: usize,
    s10: usize,
    s11: usize,
    t3: usize,
    t4: usize,
    t5: usize,
    t6: usize,
    sstatus: usize,
    padding: usize,
}

const _: () = {
    assert!(size_of::<TrapFrame>() % 16 == 0);
};

impl TargetTrapFrame for RiscvTrapFrame {
    fn with_pc(mut self, pc: usize) -> Self {
        self.pc = pc;
        self
    }

    fn with_sp(mut self, sp: usize) -> Self {
        self.sp = sp;
        self
    }

    fn with_arg0(mut self, arg0: usize) -> Self {
        self.a0 = arg0;
        self
    }

    fn with_arg1(mut self, arg1: usize) -> Self {
        self.a1 = arg1;
        self
    }

    fn with_arg2(mut self, arg2: usize) -> Self {
        self.a2 = arg2;
        self
    }

    fn with_arg3(mut self, arg3: usize) -> Self {
        self.a3 = arg3;
        self
    }

    fn with_usermode(mut self, is_usermode: bool) -> Self {
        const SSTATUS_SPP: usize = 0x100;
        const SSTATUS_SPIE: usize = 0x20;
        self.sstatus &= !SSTATUS_SPP;
        self.sstatus |= if is_usermode { 0 } else { SSTATUS_SPP };
        self.sstatus |= SSTATUS_SPIE;
        self
    }

    fn set_pc(&mut self, value: usize) {
        self.pc = value;
    }
    fn set_sp(&mut self, value: usize) {
        self.sp = value;
    }
    fn set_arg0(&mut self, value: usize) {
        self.a0 = value;
    }
}

static INTERRUPT_CONTROLLER: Once<RiscvInterruptController> = Once::new();

pub struct RiscvInterruptController {
    global_trap_handler: Mutex<Option<Arc<GlobalTrapHandler>>, Spin>,
}

pub struct GlobalTrapHandlerGuard<'a> {
    state: &'a Mutex<Option<Arc<GlobalTrapHandler>>, Spin>,
}

impl RiscvInterruptController {
    const fn new() -> Self {
        RiscvInterruptController {
            global_trap_handler: Mutex::new(None),
        }
    }

    fn handle_trap(&self, cause: TrapCause) -> bool {
        let interrupt_state = RiscvPlatform::interrupts_enabled();
        RiscvPlatform::disable_interrupts();

        let maybe_arc_handler = {
            (*self.global_trap_handler.lock()).clone()
        };

        unsafe {
            RiscvPlatform::set_interrupts_enabled(interrupt_state);
        }

        if let Some(arc_handler) = maybe_arc_handler {
            (*arc_handler)(cause)
        }
        else {
            false
        }
    }

    pub fn take() -> Option<&'static Self> {
        let mut controller = Some(RiscvInterruptController::new());
        let res = INTERRUPT_CONTROLLER.call_once(|| controller.take().unwrap());

        match controller {
            Some(_) => None,
            None => Some(res),
        }
    }
}

impl TargetInterruptController for RiscvInterruptController {
    type GlobalTrapHandlerGuard<'a> = GlobalTrapHandlerGuard<'a>
        where Self: 'a;


    fn register_global_trap_handler(&self, handler: Box<GlobalTrapHandler>) -> Result<GlobalTrapHandlerGuard<'_>, GlobalTrapHandlerRegistrationError> 
    {
        let interrupt_state = RiscvPlatform::interrupts_enabled();
        RiscvPlatform::disable_interrupts();

        let res = {
            let mut guard = self.global_trap_handler.lock();
            match *guard {
                None => {
                    *guard = Some(Arc::from(handler));
                    Ok(GlobalTrapHandlerGuard { state: &self.global_trap_handler })
                },
                Some(_) => { 
                    Err(GlobalTrapHandlerRegistrationError::AlreadyOccupied)
                },
            }
        };

        unsafe {
            RiscvPlatform::set_interrupts_enabled(interrupt_state);
        }

        return res;
    }
}

impl Drop for GlobalTrapHandlerGuard<'_> {
    fn drop(&mut self) {
        RiscvPlatform::interrupt_free(|| {
            *self.state.lock() = None;
        });
    }
}

pub fn setup_trap() {
    extern "C" {
        fn _start_trap();
    }
    unsafe {
        riscv::register::stvec::write(Stvec::new(
            _start_trap as *const () as usize,
            TrapMode::Direct,
        ))
    }
}

#[export_name = "_handle_trap_rust"]
extern "C" fn handle_trap(frame: &mut RiscvTrapFrame) -> bool {
    debug_assert!((frame as *const RiscvTrapFrame).addr() % 16 == 0);
    let x: Trap<Interrupt, Exception> = riscv::register::scause::read().cause().try_into().unwrap();

    // Special bypass for direct SBI calls such as sbi_print!
    // Useful to print information immediately instead of waiting in queue for driver
    if matches!(x, Trap::Exception(Exception::UserEnvCall)) && frame.a7 >= (('A' as usize) * 256) {
        // println!("Redirecting UserEnvCall to SBI");
        unsafe {
            core::arch::asm!(
            "ecall",
            inlateout("a0") frame.a0 => frame.a0,
            inlateout("a1") frame.a1 => frame.a1,
            in("a2") frame.a2,
            in("a3") frame.a3,
            in("a4") frame.a4,
            in("a5") frame.a5,
            in("a6") frame.a6,
            in("a7") frame.a7,
            options(nostack),
            );
        }
        frame.pc += 4;
        return false;
    }

    info!("Trap cause: {x:?}");

    if let Some(controller) = INTERRUPT_CONTROLLER.get() {
        match x {
            Trap::Interrupt(Interrupt::SupervisorTimer) => {
                controller.handle_trap(TrapCause::Timer)
            },
            Trap::Interrupt(Interrupt::SupervisorExternal) => {
                // Sending some fixed interrupt vector for now
                // TODO: Read an actual interrupt vector from PLIC
                controller.handle_trap(TrapCause::ExternalInterrupt(0))
            },
            Trap::Exception(Exception::UserEnvCall) => {
                // println!("Received non-SBI UserEnvCall");
                let ret = controller.handle_trap(TrapCause::SysCall(SysCallContext {
                        syscall_number: frame.a7,
                        arg1: frame.a0, 
                        arg2: frame.a1, 
                        arg3: frame.a2, 
                        arg4: frame.a3,
                }));
                frame.pc += 4;
                ret
            },
            Trap::Exception(Exception::InstructionFault) => {
                let epc = riscv::register::sepc::read();
                controller.handle_trap(TrapCause::Exception(ExceptionKind::InstructionFault{ address: epc }))
            },
            Trap::Interrupt(cause) => {
                println!("interrupt:{cause:?}");
                false
            },
            Trap::Exception(_) => {
                controller.handle_trap(TrapCause::Exception(ExceptionKind::Unknown));
                false
            },
        }
    } else { false }
}
