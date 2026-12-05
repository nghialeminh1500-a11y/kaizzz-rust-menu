#![allow(non_snake_case, dead_code)]

use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Bộ hook IL2CPP Data-Only (0 byte chạm vào vùng .text của UnityFramework):
/// 1) Ghi đè MethodInfo->methodPointer (cho il2cpp_runtime_invoke & indirect calls)
/// 2) Quét và vá chính xác cặp (orig_addr, method_info) trong Il2CppClass->vtable[]
///    (VirtualInvokeData = { methodPtr, method }) -> chặn mọi lời gọi virtual C#
///    mà KHÔNG cần vm_protect hay sửa mã máy .text -> an toàn tuyệt đối trước kiểm tra CRC .text.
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

    // 1. Vá MethodInfo->methodPointer (vùng dữ liệu ghi được)
    mi_slot.write_volatile(hook_fn);

    // 2. Vá VirtualInvokeData trong Il2CppClass->vtable[] (nếu phương thức là virtual)
    // Chỉ thay thế khi thấy đúng cặp liên tiếp [orig_addr, method_info] để đảm bảo an toàn 100%.
    if !klass.is_null() {
        let base = klass as usize;
        let mi_addr = method_info as usize;
        // Trên ARM64 IL2CPP, vtable nằm sau các field cố định của Il2CppClass (từ +0x80 trở đi)
        let start_words = 0x80 / std::mem::size_of::<usize>();
        let end_words = 0xC00 / std::mem::size_of::<usize>();
        let ptr = base as *mut usize;
        for i in start_words..end_words {
            let p_fn = ptr.add(i).read_volatile();
            if p_fn == orig_addr {
                let p_mi = ptr.add(i + 1).read_volatile();
                if p_mi == mi_addr {
                    ptr.add(i).write_volatile(hook_fn);
                }
            }
        }
    }

    true
}
