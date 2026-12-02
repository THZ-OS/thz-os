//! Global allocator backed by UEFI `BootServices->AllocatePool` / `FreePool`.

use core::alloc::{GlobalAlloc, Layout};
use core::ptr;
use core::sync::atomic::{AtomicPtr, Ordering};

use crate::uefi::{BootServices, EFI_SUCCESS};

const EFI_LOADER_DATA: u32 = 2;

static BOOT_SERVICES: AtomicPtr<BootServices> = AtomicPtr::new(ptr::null_mut());

pub fn init(bs: *mut BootServices) {
    BOOT_SERVICES.store(bs, Ordering::SeqCst);
}

pub struct UefiAllocator;

unsafe impl GlobalAlloc for UefiAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let bs = BOOT_SERVICES.load(Ordering::Acquire);
        if bs.is_null() {
            return ptr::null_mut();
        }
        let align = layout.align().max(8);
        let size = layout.size().max(1) + align + core::mem::size_of::<usize>();
        let mut raw: *mut u8 = ptr::null_mut();
        let status = ((*bs).allocate_pool)(EFI_LOADER_DATA, size, &mut raw);
        if status != EFI_SUCCESS || raw.is_null() {
            return ptr::null_mut();
        }
        let raw_addr = raw as usize;
        let aligned_addr = (raw_addr + core::mem::size_of::<usize>() + align - 1) & !(align - 1);
        let header_ptr = (aligned_addr - core::mem::size_of::<usize>()) as *mut usize;
        *header_ptr = raw_addr;
        aligned_addr as *mut u8
    }

    unsafe fn dealloc(&self, ptr: *mut u8, _layout: Layout) {
        if ptr.is_null() {
            return;
        }
        let bs = BOOT_SERVICES.load(Ordering::Acquire);
        if bs.is_null() {
            return;
        }
        let header_ptr = (ptr as usize - core::mem::size_of::<usize>()) as *const usize;
        let raw = (*header_ptr) as *mut u8;
        let _ = ((*bs).free_pool)(raw);
    }
}

#[global_allocator]
static ALLOCATOR: UefiAllocator = UefiAllocator;
