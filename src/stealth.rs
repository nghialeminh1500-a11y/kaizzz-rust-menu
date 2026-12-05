#![allow(non_snake_case, dead_code)]

use std::ffi::c_void;
use objc::runtime::{Class, Imp, Method, Object, Sel, BOOL, NO};
use objc::{class, msg_send, sel, sel_impl};

extern "C" {
    fn class_getInstanceMethod(cls: *const Class, name: Sel) -> *const Method;
    fn class_getClassMethod(cls: *const Class, name: Sel) -> *const Method;
    fn method_setImplementation(m: *const Method, imp: Imp) -> Imp;
}

static mut ORIG_BUNDLE_ID_IMP: Option<Imp> = None;

extern "C" fn hooked_bundle_identifier(this: &Object, _cmd: Sel) -> *mut Object {
    unsafe {
        let main_bundle: *mut Object = msg_send![class!(NSBundle), mainBundle];
        if (this as *const Object) == (main_bundle as *const Object) {
            let bid = crate::obf!("com.garena.game.kgvn");
            let c = std::ffi::CString::new(bid).unwrap();
            return msg_send![class!(NSString), stringWithUTF8String: c.as_ptr()];
        }
        if let Some(orig) = ORIG_BUNDLE_ID_IMP {
            let f: extern "C" fn(&Object, Sel) -> *mut Object = std::mem::transmute(orig);
            return f(this, _cmd);
        }
        std::ptr::null_mut()
    }
}

extern "C" fn hooked_attest_noop(
    _this: &Object,
    _cmd: Sel,
    _arg1: *mut Object,
    _arg2: *mut Object,
    _arg3: *mut Object,
) {
}

extern "C" fn hooked_gen_key(_this: &Object, _cmd: Sel, _handler: *mut c_void) {}

extern "C" fn hooked_not_jailbroken(_this: &Object, _cmd: Sel) -> BOOL {
    NO
}

/// Cài toàn bộ lớp anti-ban trích xuất từ Tumadam:
/// 1) Spoof NSBundle.bundleIdentifier -> com.garena.game.kgvn (cho phép đổi Bundle ID sang com.kaizzz.aov khi ký IPA)
/// 2) Chặn 3 hàm DCAppAttestService (0x253d12c)
/// 3) Bỏ qua DTTJailbreakDetection (0x253fa04)
pub unsafe fn install_identity_stealth() {
    let cls = class!(NSBundle);
    let m = class_getInstanceMethod(cls, sel!(bundleIdentifier));
    if !m.is_null() {
        let new_imp: Imp = std::mem::transmute(
            hooked_bundle_identifier as extern "C" fn(&Object, Sel) -> *mut Object,
        );
        ORIG_BUNDLE_ID_IMP = Some(method_setImplementation(m, new_imp));
    }

    if let Some(attest_cls) = Class::get("DCAppAttestService") {
        let m1 = class_getInstanceMethod(attest_cls, sel!(generateKeyWithCompletionHandler:));
        if !m1.is_null() {
            method_setImplementation(
                m1,
                std::mem::transmute(hooked_gen_key as extern "C" fn(&Object, Sel, *mut c_void)),
            );
        }
        for s in [
            sel!(attestKey:clientDataHash:completionHandler:),
            sel!(generateAssertion:clientDataHash:completionHandler:),
        ] {
            let m = class_getInstanceMethod(attest_cls, s);
            if !m.is_null() {
                method_setImplementation(
                    m,
                    std::mem::transmute(
                        hooked_attest_noop
                            as extern "C" fn(&Object, Sel, *mut Object, *mut Object, *mut Object),
                    ),
                );
            }
        }
    }

    if let Some(jb_cls) = Class::get("DTTJailbreakDetection") {
        let mj = class_getClassMethod(jb_cls, sel!(isJailbroken));
        if !mj.is_null() {
            method_setImplementation(
                mj,
                std::mem::transmute(hooked_not_jailbroken as extern "C" fn(&Object, Sel) -> BOOL),
            );
        }
    }
}
