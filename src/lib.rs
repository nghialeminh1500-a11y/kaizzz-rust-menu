#![allow(non_snake_case, unexpected_cfgs)]

mod engine;
mod il2cpp;
mod obf;
mod state;
mod stealth;
mod ui;

use std::ffi::c_void;
use ctor::ctor;

extern "C" {
    static _dispatch_main_q: c_void;
    fn dispatch_time(when: u64, delta: i64) -> u64;
    fn dispatch_after_f(
        when: u64,
        queue: *const c_void,
        ctx: *mut c_void,
        work: extern "C" fn(*mut c_void),
    );
}

#[ctor]
fn entry() {
    unsafe {
        stealth::install_identity_stealth();
        let _engine = engine::PureRustEngine::init();
        let when = dispatch_time(0, 500_000_000);
        dispatch_after_f(when, &_dispatch_main_q, std::ptr::null_mut(), ui::install_menu);
    }
}
