#![allow(non_snake_case, dead_code)]

use std::ffi::{c_char, c_void, CStr, CString};

extern "C" {
    fn dlopen(filename: *const c_char, flag: i32) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn _dyld_image_count() -> u32;
    fn _dyld_get_image_name(image_index: u32) -> *const c_char;
    fn _dyld_get_image_header(image_index: u32) -> *const c_void;
}

/// Tìm địa chỉ base (Mach-O header = slide khi __TEXT vmaddr == 0) của UnityFramework trong bộ nhớ
pub unsafe fn find_unity_framework_base() -> Option<usize> {
    let count = _dyld_image_count();
    let needle = crate::obf!("UnityFramework");
    for i in 0..count {
        let name_ptr = _dyld_get_image_name(i);
        if name_ptr.is_null() {
            continue;
        }
        let name = CStr::from_ptr(name_ptr).to_string_lossy();
        if name.ends_with("/UnityFramework") || name.contains(&needle) {
            let hdr = _dyld_get_image_header(i) as usize;
            if hdr != 0 {
                return Some(hdr);
            }
        }
    }
    None
}

/// Giao diện kết nối trực tiếp UnityFramework IL2CPP thuần Rust
pub struct Il2CppApi {
    pub handle: *mut c_void,
    pub domain_get: extern "C" fn() -> *mut c_void,
    pub domain_get_assemblies: extern "C" fn(*mut c_void, *mut usize) -> *const *mut c_void,
    pub assembly_get_image: extern "C" fn(*mut c_void) -> *mut c_void,
    pub image_get_name: extern "C" fn(*mut c_void) -> *const c_char,
    pub class_from_name: extern "C" fn(*mut c_void, *const c_char, *const c_char) -> *mut c_void,
    pub class_get_method_from_name: extern "C" fn(*mut c_void, *const c_char, i32) -> *mut c_void,
    pub class_get_field_from_name: extern "C" fn(*mut c_void, *const c_char) -> *mut c_void,
    pub field_get_offset: extern "C" fn(*mut c_void) -> usize,
    pub runtime_invoke:
        extern "C" fn(*mut c_void, *mut c_void, *mut *mut c_void, *mut *mut c_void) -> *mut c_void,
    pub thread_attach: extern "C" fn(*mut c_void) -> *mut c_void,
}

impl Il2CppApi {
    pub unsafe fn load() -> Option<Self> {
        let fw_path = crate::obf!("@rpath/UnityFramework.framework/UnityFramework");
        let c_path = CString::new(fw_path).ok()?;
        let mut handle = dlopen(c_path.as_ptr(), 1 /* RTLD_LAZY */);
        if handle.is_null() {
            // Darwin RTLD_DEFAULT = (void*)-2
            handle = (-2isize) as *mut c_void;
        }
        let test_sym = CString::new(crate::obf!("il2cpp_domain_get")).ok()?;
        if dlsym(handle, test_sym.as_ptr()).is_null() {
            handle = (-2isize) as *mut c_void;
            if dlsym(handle, test_sym.as_ptr()).is_null() {
                return None;
            }
        }
        macro_rules! resolve {
            ($sym:expr) => {{
                let s = CString::new(crate::obf!($sym)).ok()?;
                let p = dlsym(handle, s.as_ptr());
                if p.is_null() {
                    return None;
                }
                std::mem::transmute(p)
            }};
        }
        Some(Self {
            handle,
            domain_get: resolve!("il2cpp_domain_get"),
            domain_get_assemblies: resolve!("il2cpp_domain_get_assemblies"),
            assembly_get_image: resolve!("il2cpp_assembly_get_image"),
            image_get_name: resolve!("il2cpp_image_get_name"),
            class_from_name: resolve!("il2cpp_class_from_name"),
            class_get_method_from_name: resolve!("il2cpp_class_get_method_from_name"),
            class_get_field_from_name: resolve!("il2cpp_class_get_field_from_name"),
            field_get_offset: resolve!("il2cpp_field_get_offset"),
            runtime_invoke: resolve!("il2cpp_runtime_invoke"),
            thread_attach: resolve!("il2cpp_thread_attach"),
        })
    }

    pub unsafe fn find_class(&self, image_substr: &str, ns: &str, cls_name: &str) -> Option<*mut c_void> {
        let domain = (self.domain_get)();
        if domain.is_null() {
            return None;
        }
        let mut count: usize = 0;
        let assemblies = (self.domain_get_assemblies)(domain, &mut count);
        let c_ns = CString::new(ns).ok()?;
        let c_cls = CString::new(cls_name).ok()?;
        for i in 0..count {
            let asm = *assemblies.add(i);
            let img = (self.assembly_get_image)(asm);
            if img.is_null() {
                continue;
            }
            let img_name = CStr::from_ptr((self.image_get_name)(img)).to_string_lossy();
            if img_name.contains(image_substr) {
                let klass = (self.class_from_name)(img, c_ns.as_ptr(), c_cls.as_ptr());
                if !klass.is_null() {
                    return Some(klass);
                }
            }
        }
        None
    }

    pub unsafe fn find_method_info(
        &self,
        image_substr: &str,
        ns: &str,
        cls_name: &str,
        method: &str,
        arg_count: i32,
    ) -> Option<*mut c_void> {
        let klass = self.find_class(image_substr, ns, cls_name)?;
        let c_m = CString::new(method).ok()?;
        let mi = (self.class_get_method_from_name)(klass, c_m.as_ptr(), arg_count);
        if mi.is_null() && arg_count >= 0 {
            let mi_any = (self.class_get_method_from_name)(klass, c_m.as_ptr(), -1);
            if mi_any.is_null() {
                None
            } else {
                Some(mi_any)
            }
        } else if mi.is_null() {
            None
        } else {
            Some(mi)
        }
    }

    pub unsafe fn find_method_multi_ns(
        &self,
        namespaces: &[&str],
        cls_name: &str,
        method: &str,
        arg_count: i32,
    ) -> Option<(*mut c_void, *mut c_void)> {
        let domain = (self.domain_get)();
        if domain.is_null() {
            return None;
        }
        let mut count: usize = 0;
        let assemblies = (self.domain_get_assemblies)(domain, &mut count);
        let c_cls = CString::new(cls_name).ok()?;
        let c_m = CString::new(method).ok()?;
        for &ns in namespaces {
            let Ok(c_ns) = CString::new(ns) else { continue };
            for i in 0..count {
                let asm = *assemblies.add(i);
                let img = (self.assembly_get_image)(asm);
                if img.is_null() {
                    continue;
                }
                let klass = (self.class_from_name)(img, c_ns.as_ptr(), c_cls.as_ptr());
                if !klass.is_null() {
                    let mi = (self.class_get_method_from_name)(klass, c_m.as_ptr(), arg_count);
                    if !mi.is_null() {
                        return Some((klass, mi));
                    }
                    if arg_count >= 0 {
                        let mi_any = (self.class_get_method_from_name)(klass, c_m.as_ptr(), -1);
                        if !mi_any.is_null() {
                            return Some((klass, mi_any));
                        }
                    }
                }
            }
        }
        None
    }

    /// Lấy con trỏ hàm gốc (methodPointer) nằm ở offset 0 của struct MethodInfo trong IL2CPP arm64
    pub unsafe fn method_pointer(method_info: *mut c_void) -> Option<usize> {
        if method_info.is_null() {
            return None;
        }
        let ptr = *(method_info as *const usize);
        if ptr == 0 {
            None
        } else {
            Some(ptr)
        }
    }
}
