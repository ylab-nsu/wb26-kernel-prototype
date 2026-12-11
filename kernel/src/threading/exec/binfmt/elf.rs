use core::num::NonZeroUsize;

use alloc::sync::Arc;
use alloc::vec::Vec;
use object::read;
use object::read::elf::{FileHeader, ProgramHeader};
use object::{elf, NativeEndian, ReadRef};

use super::BinaryFormat;
use crate::arch::traits::{
    TargetAddress, TargetAddressSpace, TargetPhysicalAllocator, TargetVirtualAddress,
};
use crate::arch::{
    map_kernel_sections, AddressSpace, PhysicalAllocator, VirtualAddress, TARGET_ELF_MACHINE,
};
use crate::threading::exec::binfmt::ProcessImage;
use crate::threading::exec::ImageReader;
use crate::vm::{MappingFlags, MappingPermissions};

const USER_STACK_VMA_START: usize = 0x8BFF_0000;
const USER_STACK_VMA_END: usize = 0x8C00_0000;
const USER_STACK_SIZE: usize = USER_STACK_VMA_END - USER_STACK_VMA_START;

/// Alias for the native ELF header structure.
///
/// This is needed instead of the NativeElfFile provided by the object crate
/// because uses FileHeader32 only if the target pointer width is 32-bit.
/// We potentially want to support CdM-16, which has 16-bit pointers but uses 32-bit ELFs.
pub type NativeElfHeader = cfg_select! {
    target_pointer_width = "64" => {
        object::elf::FileHeader64<NativeEndian>
    }
    _ => {
        object::elf::FileHeader32<NativeEndian>
    }
};

pub struct Elf;

impl BinaryFormat for Elf {
    fn match_format(&self, reader: &ImageReader) -> bool {
        let Ok(bytes) = reader.read_bytes(&mut 0, elf::ELFMAG.len() as u64) else {
            return false;
        };
        bytes.starts_with(&elf::ELFMAG)
    }

    fn load(&self, reader: &ImageReader) -> Result<ProcessImage, super::LoadError> {
        load_elf(reader)
    }
}

fn load_elf(reader: &ImageReader) -> Result<ProcessImage, super::LoadError> {
    let endian = NativeEndian;

    let elf_file = NativeElfHeader::parse(reader)?;
    check_elf_compatible(elf_file)?;

    let program_headers = elf_file.program_headers(endian, reader)?;
    let segments = read_segments(program_headers)?;
    let address_space = make_address_space(&segments, reader)?;

    let image = ProcessImage {
        address_space,
        // e_entry is checked for 0 in check_elf_compat
        user_pc: NonZeroUsize::new(elf_file.e_entry(endian) as usize).unwrap(),
        user_sp: NonZeroUsize::new(USER_STACK_VMA_END).unwrap(),
    };

    Ok(image)
}

fn check_elf_compatible(header: &NativeElfHeader) -> Result<(), CompatError> {
    let endian = NativeEndian;
    if header.endian() != Ok(endian) {
        return Err(CompatError::UnsupprtedEndianness);
    }
    if header.e_machine(endian) != TARGET_ELF_MACHINE {
        return Err(CompatError::UnsupprtedMachine);
    }
    if header.e_type(endian) != elf::ET_EXEC
        || header.e_phnum(endian) == 0
        || header.e_phoff(endian) == Default::default()
        || header.e_entry(endian) == Default::default()
    {
        return Err(CompatError::FileNotExecutable);
    }
    Ok(())
}

fn read_segments(
    program_headers: &[<NativeElfHeader as FileHeader>::ProgramHeader],
) -> Result<Vec<Segment>, SegmentError> {
    let endian = NativeEndian;

    let mut segments: Vec<Segment> = Vec::with_capacity(program_headers.len());
    for program_header in program_headers {
        match program_header.p_type(endian) {
            elf::PT_LOAD => {
                let segment = Segment::try_from(program_header)?;
                segments.push(segment);
            }
            elf::PT_INTERP => {
                return Err(SegmentError::UnsupportedType);
            }
            elf::PT_DYNAMIC => {
                return Err(SegmentError::UnsupportedType);
            }
            elf::PT_TLS => {
                return Err(SegmentError::UnsupportedType);
            }
            _ => {}
        }
    }
    segments.sort();

    Ok(segments)
}

/// Creates an address space for the process. The `segments` array must be sorted by start VMA.
fn make_address_space(
    segments: &[Segment],
    reader: &ImageReader,
) -> Result<AddressSpace, MappingError> {
    let user_as = AddressSpace::new();
    let write_as = AddressSpace::new();

    map_segments(segments, &user_as, &write_as)?;

    map_kernel_sections(&user_as);
    map_kernel_sections(&write_as);

    write_segments(segments, reader, &write_as)?;

    Ok(user_as)
}

fn map_segments(
    segments: &[Segment],
    user_as: &AddressSpace,
    write_as: &AddressSpace,
) -> Result<(), MappingError> {
    if segments.len() == 0 {
        return Err(MappingError::NoSegments);
    }

    // Map the stack
    let stack_start: VirtualAddress = USER_STACK_VMA_START.try_into().unwrap();
    let stack_end: VirtualAddress = USER_STACK_VMA_END.try_into().unwrap();
    let Ok(physical) = PhysicalAllocator::alloc_contiguous(USER_STACK_SIZE) else {
        return Err(MappingError::OutOfMemory);
    };
    let stack_physical = Arc::new(physical);
    let _ = user_as.map(
        stack_start,
        stack_physical.clone(),
        MappingPermissions::new().with_read(true).with_write(true),
        MappingFlags::new().with_user(true),
    );
    let _ = write_as.map(
        stack_start,
        stack_physical,
        MappingPermissions::new().with_read(true).with_write(true),
        MappingFlags::new(),
    );

    let mut last_perms = segments[0].permissions;
    let mut last_virt_addr = segments[0].map_start;
    for segment in segments {
        // Map the ELF segments
        if segment.map_start < last_virt_addr && last_perms != segment.permissions {
            return Err(MappingError::ConflictingPerms);
        }
        let actual_map_start = core::cmp::max(last_virt_addr, segment.map_start);
        let actual_map_end = segment.map_end;

        if actual_map_start < stack_end && stack_start < actual_map_end {
            return Err(MappingError::ConflictWithStack);
        }

        if actual_map_start < actual_map_end {
            let actual_size: usize = actual_map_end
                .byte_offset_from_unsigned(actual_map_start)
                .try_into()
                .unwrap();

            let Ok(physical) = PhysicalAllocator::alloc_contiguous(actual_size) else {
                return Err(MappingError::OutOfMemory);
            };
            let physical = Arc::new(physical);

            let _ = user_as.map(
                actual_map_start,
                physical.clone(),
                segment.permissions,
                MappingFlags::new().with_user(true),
            );
            let _ = write_as.map(
                actual_map_start,
                physical,
                MappingPermissions::new().with_read(true).with_write(true),
                MappingFlags::new(),
            );
        }

        last_perms = segment.permissions;
        last_virt_addr = core::cmp::max(last_virt_addr, segment.map_end);
    }

    Ok(())
}

fn write_segments(
    segments: &[Segment],
    reader: &ImageReader,
    write_as: &AddressSpace,
) -> Result<(), MappingError> {
    if segments.len() == 0 {
        return Err(MappingError::NoSegments);
    }

    // SAFETY: we don't access anything from the old user AS, we have also mapped the kernel
    let _guard = unsafe { write_as.switch_guarded() };

    unsafe {
        // Initialize the stack
        core::ptr::write_bytes(USER_STACK_VMA_START as *mut u8, 0, USER_STACK_SIZE);
    }

    let mut last_virt_addr = segments[0].map_start;
    for segment in segments {
        // Copy the ELF segments
        let zero_start: usize = core::cmp::max(last_virt_addr, segment.map_start)
            .try_into()
            .unwrap();
        let zero_end: usize = segment.map_end.try_into().unwrap();
        if zero_start < zero_end {
            unsafe {
                core::ptr::write_bytes(zero_start as *mut u8, 0, zero_end - zero_start);
            }
        }

        let copy_size = segment.file_size;
        if copy_size != 0 {
            let mut file_offset = segment.file_offset as u64;
            let Ok(copy_src) = reader.read_bytes(&mut file_offset, segment.file_size as u64) else {
                return Err(MappingError::FileReadError);
            };

            let map_start: usize = segment.map_start.try_into().unwrap();
            let copy_dst = map_start + segment.map_padding;

            unsafe {
                core::ptr::copy_nonoverlapping(copy_src.as_ptr(), copy_dst as *mut u8, copy_size);
            }
        }

        last_virt_addr = core::cmp::max(last_virt_addr, segment.map_end);
    }
    Ok(())
}

impl From<read::Error> for super::LoadError {
    fn from(_: read::Error) -> Self {
        Self::InvalidFile("Invalid ELF file")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CompatError {
    UnsupprtedEndianness,
    UnsupprtedMachine,
    FileNotExecutable,
}

impl From<CompatError> for super::LoadError {
    fn from(value: CompatError) -> Self {
        match value {
            CompatError::UnsupprtedEndianness => {
                super::LoadError::InvalidFile("Unsupported ELF endianness")
            }
            CompatError::UnsupprtedMachine => {
                super::LoadError::InvalidFile("Unsupported ELF machine")
            }
            CompatError::FileNotExecutable => {
                super::LoadError::InvalidFile("ELF file is not executable")
            }
        }
    }
}

#[derive(PartialEq, Eq)]
struct Segment {
    map_start: VirtualAddress,
    map_end: VirtualAddress,
    map_size: usize,
    map_padding: usize,
    file_offset: usize,
    file_size: usize,
    permissions: MappingPermissions,
}

impl Segment {
    fn try_from(
        program_header: &<NativeElfHeader as FileHeader>::ProgramHeader,
    ) -> Result<Self, SegmentError> {
        let endian = NativeEndian;

        let virt_addr_start = program_header.p_vaddr(endian) as usize;
        let mem_size = program_header.p_memsz(endian) as usize;
        let virt_addr_end = virt_addr_start
            .checked_add(mem_size)
            .ok_or_else(|| SegmentError::InvalidVirtualAddress)?;
        let file_offset = program_header.p_offset(endian) as usize;
        let file_size = program_header.p_filesz(endian) as usize;

        if mem_size < file_size {
            return Err(SegmentError::InvalidSize);
        }

        let map_start = VirtualAddress::try_from(virt_addr_start)
            .map(|addr| addr.round_down_to_mapping())
            .map_err(|_| SegmentError::InvalidVirtualAddress)?;
        let map_end = VirtualAddress::try_from(virt_addr_end)
            .map(|addr| addr.round_up_to_mapping())
            .map_err(|_| SegmentError::InvalidVirtualAddress)
            .and_then(|opt| opt.ok_or(SegmentError::InvalidVirtualAddress))?;

        let map_start_usize: usize = map_start.try_into().unwrap();
        let map_end_usize: usize = map_end.try_into().unwrap();
        let map_size: usize = map_end_usize - map_start_usize;
        let map_padding: usize = virt_addr_start - map_start_usize;

        let flags = program_header.p_flags(endian).0;
        let permissions = MappingPermissions::new()
            .with_read(flags & elf::PF_R.0 != 0)
            .with_write(flags & elf::PF_W.0 != 0)
            .with_execute(flags & elf::PF_X.0 != 0);

        Ok(Self {
            map_start,
            map_end,
            map_size,
            map_padding,
            file_offset,
            file_size,
            permissions,
        })
    }
}

impl Ord for Segment {
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        match self.map_start.cmp(&other.map_start) {
            core::cmp::Ordering::Equal => {}
            ord => return ord,
        }
        match self.map_end.cmp(&other.map_end) {
            core::cmp::Ordering::Equal => {}
            ord => return ord,
        }
        core::cmp::Ordering::Equal
    }
}

impl PartialOrd for Segment {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SegmentError {
    InvalidVirtualAddress,
    InvalidSize,
    UnsupportedType,
}

impl From<SegmentError> for super::LoadError {
    fn from(error: SegmentError) -> Self {
        match error {
            SegmentError::InvalidVirtualAddress => {
                Self::InvalidFile("Invalid virtual address in ELF segment")
            }
            SegmentError::InvalidSize => Self::InvalidFile("Invalid ELF segment size"),
            SegmentError::UnsupportedType => Self::InvalidFile("Unsupported ELF segment type"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MappingError {
    NoSegments,
    ConflictingPerms,
    FileReadError,
    OutOfMemory,
    ConflictWithStack,
}

impl From<MappingError> for super::LoadError {
    fn from(error: MappingError) -> Self {
        match error {
            MappingError::NoSegments => Self::InvalidFile("No segments in ELF file"),
            MappingError::ConflictingPerms => {
                Self::InvalidFile("Permission conflict in overlapping ELF segments")
            }
            MappingError::ConflictWithStack => {
                Self::InvalidFile("One or more ELF segments intersects with the stack")
            }
            MappingError::FileReadError => Self::InvalidFile("File read error"),
            MappingError::OutOfMemory => Self::InvalidFile("Out of memory"),
        }
    }
}
