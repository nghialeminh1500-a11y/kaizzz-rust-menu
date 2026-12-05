#![allow(non_snake_case, dead_code)]

use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};

const VM_PROT_READ: i32 = 0x01;
const VM_PROT_WRITE: i32 = 0x02;
const VM_PROT_EXECUTE: i32 = 0x04;
const VM_PROT_COPY: i32 = 0x10;
const VM_FLAGS_ANYWHERE: i32 = 0x01;

pub static INLINE_HOOKS_OK: AtomicUsize = AtomicUsize::new(0);

extern "C" {
    static mach_task_self_: u32;
    fn getpagesize() -> i32;
    fn vm_allocate(target_task: u32, address: *mut usize, size: usize, flags: i32) -> i32;
    fn vm_protect(
        target_task: u32,
        address: usize,
        size: usize,
        set_maximum: i32,
        new_protection: i32,
    ) -> i32;
    fn sys_icache_invalidate(start: *mut c_void, len: usize);
}

#[inline(always)]
fn write_abs_jump(dst: *mut u8, target: usize) {
    unsafe {
        // LDR X16, #8  (0x58000050)
        // BR  X16      (0xD61F0200)
        // .quad target
        let words = dst as *mut u32;
        words.write_unaligned(0x5800_0050);
        words.add(1).write_unaligned(0xD61F_0200);
        (dst.add(8) as *mut u64).write_unaligned(target as u64);
    }
}

#[inline(always)]
fn is_pc_relative_insn(insn: u32) -> bool {
    // B / BL
    if (insn & 0x7C00_0000) == 0x1400_0000 {
        return true;
    }
    // CBZ / CBNZ / B.cond / TBZ / TBNZ
    if (insn & 0x7E00_0000) == 0x3400_0000
        || (insn & 0xFE00_0000) == 0x5400_0000
        || (insn & 0x7E00_0000) == 0x3600_0000
    {
        return true;
    }
    // ADR / ADRP
    if (insn & 0x1F00_0000) == 0x1000_0000 {
        return true;
    }
    // LDR literal
    if (insn & 0x3B00_0000) == 0x1800_0000 {
        return true;
    }
    false
}

unsafe fn build_trampoline(orig_addr: usize) -> Option<usize> {
    let page_sz = (getpagesize().max(4096)) as usize;
    let mut tramp: usize = 0;
    if vm_allocate(mach_task_self_, &mut tramp, page_sz, VM_FLAGS_ANYWHERE) != 0 || tramp == 0 {
        return None;
    }

    let mut insns = [0u32; 4];
    for i in 0..4 {
        insns[i] = *((orig_addr + i * 4) as *const u32);
    }

    let mut cursor = tramp;
    for (idx, &insn) in insns.iter().enumerate() {
        let pc = orig_addr + idx * 4;
        // ADRP Xd, imm
        if (insn & 0x9F00_0000) == 0x9000_0000 {
            let rd = insn & 0x1F;
            let immlo = ((insn >> 29) & 0x3) as i64;
            let immhi = ((insn >> 5) & 0x7_FFFF) as i64;
            let mut imm = (immhi << 2) | immlo;
            if (imm & (1 << 20)) != 0 {
                imm |= !((1 << 21) - 1);
            }
            let target = ((pc as i64) & !0xFFF).wrapping_add(imm << 12) as u64;
            let w0 = 0xD280_0000 | (((target & 0xFFFF) as u32) << 5) | rd;
            let w1 = 0xF2A0_0000 | ((((target >> 16) & 0xFFFF) as u32) << 5) | rd;
            let w2 = 0xF2C0_0000 | ((((target >> 32) & 0xFFFF) as u32) << 5) | rd;
            (cursor as *mut u32).write_unaligned(w0);
            ((cursor + 4) as *mut u32).write_unaligned(w1);
            ((cursor + 8) as *mut u32).write_unaligned(w2);
            cursor += 12;
        } else if is_pc_relative_insn(insn) {
            return None;
        } else {
            (cursor as *mut u32).write_unaligned(insn);
            cursor += 4;
        }
    }

    write_abs_jump(cursor as *mut u8, orig_addr + 16);
    if vm_protect(
        mach_task_self_,
        tramp,
        page_sz,
        0,
        VM_PROT_READ | VM_PROT_EXECUTE,
    ) != 0
    {
        return None;
    }
    sys_icache_invalidate(tramp as *mut c_void, cursor + 16 - tramp);
    Some(tramp)
}

/// Cài đặt hook 3 lớp cho một IL2CPP MethodInfo*:
/// 1) MethodInfo->methodPointer
/// 2) Il2CppClass->vtable[] (VirtualInvokeData)
/// 3) ARM64 Inline Hook (vm_protect + trampoline) để chặn cả lệnh gọi BL trực tiếp trong UnityFramework
pub unsafe fn install_il2cpp_hook(
    klass: *mut c_void,
    method_info: *mut c_void,
    hook_fn: usize,
    orig_out: &AtomicUsize,
) -> bool {
    if method_info.is_null() || hook_fn == 0 {
        return false;
    }

    let mi_slot = method_info as *mut usize;
    let orig_addr = mi_slot.read_volatile();
    if orig_addr == 0 || orig_addr == hook_fn {
        return false;
    }

    orig_out.store(orig_addr, Ordering::Relaxed);

    // Lớp 1: MethodInfo->methodPointer
    mi_slot.write_volatile(hook_fn);

    // Lớp 2: Il2CppClass->vtable[]
    if !klass.is_null() {
        let base = klass as usize;
        let mi_addr = method_info as usize;
        let start_words = 0x80 / std::mem::size_of::<usize>();
        let end_words = 0xC00 / std::mem::size_of::<usize>();
        let ptr = base as *mut usize;
        for i in start_words..end_words {
            if ptr.add(i).read_volatile() == orig_addr && ptr.add(i + 1).read_volatile() == mi_addr
            {
                ptr.add(i).write_volatile(hook_fn);
            }
        }
    }

    // Lớp 3: ARM64 Inline Hook trên .text (bắt cả lời gọi BL tĩnh của IL2CPP AOT)
    if let Some(tramp) = build_trampoline(orig_addr) {
        let page_sz = (getpagesize().max(4096)) as usize;
        let page_start = orig_addr & !(page_sz - 1);
        let span = if (orig_addr + 16) > (page_start + page_sz) {
            page_sz * 2
        } else {
            page_sz
        };

        if vm_protect(
            mach_task_self_,
            page_start,
            span,
            0,
            VM_PROT_READ | VM_PROT_WRITE | VM_PROT_COPY,
        ) == 0
        {
            write_abs_jump(orig_addr as *mut u8, hook_fn);
            let _ = vm_protect(
                mach_task_self_,
                page_start,
                span,
                0,
                VM_PROT_READ | VM_PROT_EXECUTE,
            );
            sys_icache_invalidate(orig_addr as *mut c_void, 16);
            orig_out.store(tramp, Ordering::Relaxed);
            INLINE_HOOKS_OK.fetch_add(1, Ordering::Relaxed);
        }
    }

    true
}
