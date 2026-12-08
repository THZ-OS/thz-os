//! 32 MiB free-list coalescing heap allocator backed by UEFI `AllocatePages`
//! so `alloc` continues working seamlessly after `ExitBootServices()`.

use core::alloc::{GlobalAlloc, Layout};
use core::cell::UnsafeCell;
use core::ptr;

use crate::uefi::{BootServices, EFI_SUCCESS};

const EFI_LOADER_DATA: u32 = 2;
const HEAP_PAGES: usize = 8192; // 8192 * 4 KiB = 32 MiB
const HEAP_BYTES: usize = HEAP_PAGES * 4096;

#[repr(C)]
struct BlockHeader {
    size: usize,
    next: *mut BlockHeader,
}

struct HeapState {
    head: *mut BlockHeader,
}

struct SyncHeap(UnsafeCell<HeapState>);
unsafe impl Sync for SyncHeap {}

static HEAP: SyncHeap = SyncHeap(UnsafeCell::new(HeapState {
    head: ptr::null_mut(),
}));

pub fn init(bs: *mut BootServices) -> bool {
    let mut base: u64 = 0;
    let status = unsafe { ((*bs).allocate_pages)(0, EFI_LOADER_DATA, HEAP_PAGES, &mut base) };
    if status != EFI_SUCCESS || base == 0 {
        return false;
    }
    let first = base as *mut BlockHeader;
    unsafe {
        (*first).size = HEAP_BYTES;
        (*first).next = ptr::null_mut();
        (*HEAP.0.get()).head = first;
    }
    true
}

pub struct UefiHeapAllocator;

unsafe impl GlobalAlloc for UefiHeapAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let align = layout.align().max(16);
        let needed_payload = layout.size().max(16);
        let state = &mut *HEAP.0.get();

        let mut prev: *mut BlockHeader = ptr::null_mut();
        let mut cur = state.head;

        while !cur.is_null() {
            let block_addr = cur as usize;
            let block_size = (*cur).size;
            let header_sz = core::mem::size_of::<usize>();
            let raw_start = block_addr + core::mem::size_of::<BlockHeader>();
            let user_addr = (raw_start + header_sz + align - 1) & !(align - 1);
            let total_needed = (user_addr - block_addr) + needed_payload;

            if block_size >= total_needed {
                let rem = block_size - total_needed;
                if rem >= core::mem::size_of::<BlockHeader>() + 32 {
                    let next_block = (block_addr + total_needed) as *mut BlockHeader;
                    (*next_block).size = rem;
                    (*next_block).next = (*cur).next;
                    if prev.is_null() {
                        state.head = next_block;
                    } else {
                        (*prev).next = next_block;
                    }
                    let meta_ptr = (user_addr - header_sz) as *mut usize;
                    *meta_ptr = block_addr;
                    let size_ptr = (user_addr - header_sz * 2) as *mut usize;
                    *size_ptr = total_needed;
                } else {
                    if prev.is_null() {
                        state.head = (*cur).next;
                    } else {
                        (*prev).next = (*cur).next;
                    }
                    let meta_ptr = (user_addr - header_sz) as *mut usize;
                    *meta_ptr = block_addr;
                    let size_ptr = (user_addr - header_sz * 2) as *mut usize;
                    *size_ptr = block_size;
                }
                return user_addr as *mut u8;
            }
            prev = cur;
            cur = (*cur).next;
        }
        ptr::null_mut()
    }

    unsafe fn dealloc(&self, ptr: *mut u8, _layout: Layout) {
        if ptr.is_null() {
            return;
        }
        let header_sz = core::mem::size_of::<usize>();
        let user_addr = ptr as usize;
        let block_addr = *((user_addr - header_sz) as *const usize);
        let block_size = *((user_addr - header_sz * 2) as *const usize);

        let state = &mut *HEAP.0.get();
        let node = block_addr as *mut BlockHeader;
        (*node).size = block_size;

        // Insert sorted by address and coalesce adjacent blocks
        let mut prev: *mut BlockHeader = ptr::null_mut();
        let mut cur = state.head;
        while !cur.is_null() && (cur as usize) < block_addr {
            prev = cur;
            cur = (*cur).next;
        }
        (*node).next = cur;
        if prev.is_null() {
            state.head = node;
        } else {
            (*prev).next = node;
        }

        // Coalesce with next
        if !(*node).next.is_null()
            && (node as usize + (*node).size) == ((*node).next as usize)
        {
            (*node).size += (*(*node).next).size;
            (*node).next = (*(*node).next).next;
        }
        // Coalesce with prev
        if !prev.is_null() && (prev as usize + (*prev).size) == (node as usize) {
            (*prev).size += (*node).size;
            (*prev).next = (*node).next;
        }
    }
}

#[global_allocator]
static ALLOCATOR: UefiHeapAllocator = UefiHeapAllocator;
