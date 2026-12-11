pub mod address_space;
pub mod page_table;

use bitfield_struct::bitfield;

use crate::arch::{
    macros::impl_address,
    traits::{TargetAddress, TargetVirtualAddress},
};

pub const PAGE_SIZE: usize = 4096;

#[bitfield(u64)]
pub struct Sv39VirtualAddress {
    #[bits(12)]
    offset: usize,

    #[bits(9)]
    vpn_0: usize,
    #[bits(9)]
    vpn_1: usize,
    #[bits(9)]
    vpn_2: usize,

    #[bits(25)]
    __: usize,
}

impl_address!(Sv39VirtualAddress, u64);

impl TargetVirtualAddress for Sv39VirtualAddress {
    fn round_down_to_mapping(self) -> Self {
        self.with_offset(0)
    }

    fn round_up_to_mapping(self) -> Option<Self> {
        // Here we don't check if the address is a valid Sv39 address, we just check for overflows.
        if self.into_bits() > 0xffff_ffff_ffff_f000 {
            return None;
        }
        if self.offset() > 0usize {
            Some(self.with_offset(0).byte_add(PAGE_SIZE))
        } else {
            Some(self)
        }
    }
}

#[bitfield(u64)]
pub struct Sv39PhysicalAddress {
    #[bits(12)]
    offset: usize,

    #[bits(9)]
    ppn_0: usize,
    #[bits(9)]
    ppn_1: usize,
    #[bits(26)]
    ppn_2: usize,

    #[bits(8)]
    __: usize,
}

impl_address!(Sv39PhysicalAddress, u64);
