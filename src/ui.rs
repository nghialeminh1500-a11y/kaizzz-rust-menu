#![allow(non_snake_case)]

use std::ffi::c_void;
use std::sync::atomic::Ordering;
use std::sync::Once;

use objc::declare::ClassDecl;
use objc::runtime::{Class, Object, Sel, BOOL, NO, YES};
use objc::{class, msg_send, sel, sel_impl};

use crate::state::*;

static mut BUBBLE_BTN: *mut Object = std::ptr::null_mut();
static mut AIM_BUBBLE_BTN: *mut Object = std::ptr::null_mut();
static mut PANEL_VIEW: *mut Object = std::ptr::null_mut();
static mut HIDE_BTN: *mut Object = std::ptr::null_mut();
static mut FPS_BTN: *mut Object = std::ptr::null_mut();
static mut RANK_BTN: *mut Object = std::ptr::null_mut();
static mut TAB_PAGES: [*mut Object; 4] = [std::ptr::null_mut(); 4];
static mut TAB_BTNS: [*mut Object; 4] = [std::ptr::null_mut(); 4];
static REGISTER_ONCE: Once = Once::new();

#[repr(C)]
#[derive(Copy, Clone)]
struct CGPoint { x: f64, y: f64 }
#[repr(C)]
#[derive(Copy, Clone)]
struct CGSize { width: f64, height: f64 }
#[repr(C)]
#[derive(Copy, Clone)]
struct CGRect { origin: CGPoint, size: CGSize }

unsafe fn nsstr(s: &str) -> *mut Object {
    let c = std::ffi::CString::new(s).unwrap();
    msg_send![class!(NSString), stringWithUTF8String: c.as_ptr()]
}

unsafe fn rgba(r: f64, g: f64, b: f64, a: f64) -> *mut Object {
    msg_send![class!(UIColor), colorWithRed: r green: g blue: b alpha: a]
}

unsafe fn font(size: f64, bold: bool) -> *mut Object {
    if bold { msg_send![class!(UIFont), boldSystemFontOfSize: size] }
    else { msg_send![class!(UIFont), systemFontOfSize: size] }
}

unsafe fn find_key_window() -> *mut Object {
    let app: *mut Object = msg_send![class!(UIApplication), sharedApplication];
    let windows: *mut Object = msg_send![app, windows];
    let count: usize = msg_send![windows, count];
    let mut fallback: *mut Object = std::ptr::null_mut();
    for i in 0..count {
        let win: *mut Object = msg_send![windows, objectAtIndex: i];
        let hidden: BOOL = msg_send![win, isHidden];
        if hidden == YES { continue; }
        let rvc: *mut Object = msg_send![win, rootViewController];
        if rvc.is_null() { continue; }
        if fallback.is_null() { fallback = win; }
        let is_key: BOOL = msg_send![win, isKeyWindow];
        if is_key == YES { return win; }
    }
    fallback
}

fn switch_meta(tag: isize) -> Option<(&'static std::sync::atomic::AtomicBool, &'static str, &'static str)> {
    match tag {
        101 => Some((&HACK_MAP, "HackMap", "Hack Map")),
        102 => Some((&COOLDOWN_SHOW, "TDCooldownStyle", "Hiện hồi chiêu địch")),
        103 => Some((&MOD_VIP10, "TDVip", "Mod VIP 10")),
        104 => Some((&MOD_RANK, "TDRankEnabled", "Mod Rank")),
        105 => Some((&MOD_SKIN, "ModSkin", "Mod Skin")),
        201 => Some((&AIM_BUBBLE_VISIBLE, "TDAimVisible", "Hiện nút Aim")),
        202 => Some((&AIM_SKILL_1, "AimSkill1", "Aim Skill 1")),
        203 => Some((&AIM_SKILL_2, "AimSkill2", "Aim Skill 2")),
        204 => Some((&AIM_SKILL_3, "AimSkill3", "Aim Skill 3")),
        301 => Some((&AUTO_FLO, "MER.Florentino.Enabled", "Tự múa Florentino")),
        302 => Some((&AUTO_BIJAN, "MER438.bijan.drive", "Tự lái Bijan")),
        303 => Some((&AUTO_EDRAS, "MER.Edras.Enabled", "Macro Edras")),
        304 => Some((&ELANDOR_PREDICT, "MER438.elandor.predict", "Elandorr Dự đoán")),
        305 => Some((&ELANDOR_CIRCLE, "MER438.elandor.circle", "Elandorr Vòng bướm")),
        501 => Some((&MUSIC_ENABLED, "Music.function.music", "Nhạc nền Menu")),
        _ => None,
    }
}

extern "C" fn act_toggle_menu(_this: &Object, _cmd: Sel, _sender: *mut Object) {
    unsafe {
        if PANEL_VIEW.is_null() { return; }
        let next = !MENU_VISIBLE.load(Ordering::Relaxed);
        MENU_VISIBLE.store(next, Ordering::Relaxed);
        let _: () = msg_send![PANEL_VIEW, setHidden: if next { NO } else { YES }];
    }
}

extern "C" fn act_drag_view(_this: &Object, _cmd: Sel, pan: *mut Object) {
    unsafe {
        if pan.is_null() { return; }
        let target: *mut Object = msg_send![pan, view];
        let parent: *mut Object = msg_send![target, superview];
        let trans: CGPoint = msg_send![pan, translationInView: parent];
        let mut center: CGPoint = msg_send![target, center];
        center.x += trans.x;
        center.y += trans.y;
        let _: () = msg_send![target, setCenter: center];
        let _: () = msg_send![pan, setTranslation: CGPoint { x: 0.0, y: 0.0 } inView: parent];
    }
}

extern "C" fn act_select_tab(_this: &Object, _cmd: Sel, sender: *mut Object) {
    unsafe {
        let idx: isize = msg_send![sender, tag];
        ACTIVE_TAB.store(idx as i32, Ordering::Relaxed);
        for i in 0..4usize {
            let active = i as isize == idx;
            if !TAB_PAGES[i].is_null() {
                let _: () = msg_send![TAB_PAGES[i], setHidden: if active { NO } else { YES }];
            }
            if !TAB_BTNS[i].is_null() {
                let bg = if active { rgba(0.92, 0.70, 0.03, 1.0) } else { rgba(0.14, 0.14, 0.17, 0.85) };
                let fg = if active { rgba(0.05, 0.04, 0.03, 1.0) } else { rgba(0.88, 0.88, 0.90, 1.0) };
                let _: () = msg_send![TAB_BTNS[i], setBackgroundColor: bg];
                let _: () = msg_send![TAB_BTNS[i], setTitleColor: fg forState: 0usize];
            }
        }
    }
}

extern "C" fn act_toggle_hide(_this: &Object, _cmd: Sel, _sender: *mut Object) {
    unsafe {
        let next = !HIDE_HACK.load(Ordering::Relaxed);
        HIDE_HACK.store(next, Ordering::Relaxed);
        save_bool("HideHacker", next);
        if !HIDE_BTN.is_null() {
            let _: () = msg_send![HIDE_BTN, setTitle: nsstr(if next { "HIDE HACK: ON" } else { "HIDE HACK: OFF" }) forState: 0usize];
        }
        if !BUBBLE_BTN.is_null() {
            let _: () = msg_send![BUBBLE_BTN, setAlpha: if next { 0.12f64 } else { 0.95f64 }];
        }
    }
}

extern "C" fn act_cycle_fps(_this: &Object, _cmd: Sel, _sender: *mut Object) {
    unsafe {
        let next = match MENU_FPS.load(Ordering::Relaxed) {
            30 => 60, 60 => 90, 90 => 120, _ => 30,
        };
        MENU_FPS.store(next, Ordering::Relaxed);
        save_int("RavenMenuFPS", next);
        if !FPS_BTN.is_null() {
            let _: () = msg_send![FPS_BTN, setTitle: nsstr(&format!("{} FPS", next)) forState: 0usize];
        }
    }
}

extern "C" fn act_cycle_rank(_this: &Object, _cmd: Sel, _sender: *mut Object) {
    unsafe {
        let ranks = ["Đồng", "Bạc", "Vàng", "Bạch Kim", "Kim Cương", "Tinh Anh", "Cao Thủ", "Chiến Tướng", "Thách Đấu"];
        let next = (RANK_INDEX.load(Ordering::Relaxed) + 1) % (ranks.len() as i32);
        RANK_INDEX.store(next, Ordering::Relaxed);
        save_int("TDRankIndex", next);
        if !RANK_BTN.is_null() {
            let _: () = msg_send![RANK_BTN, setTitle: nsstr(&format!("Bậc Rank: {}", ranks[next as usize])) forState: 0usize];
        }
    }
}

extern "C" fn act_toggle_switch(_this: &Object, _cmd: Sel, sender: *mut Object) {
    unsafe {
        let tag: isize = msg_send![sender, tag];
        if let Some((atom, key, label)) = switch_meta(tag) {
            let next = !atom.load(Ordering::Relaxed);
            atom.store(next, Ordering::Relaxed);
            save_bool(key, next);
            if tag == 201 && !AIM_BUBBLE_BTN.is_null() {
                let _: () = msg_send![AIM_BUBBLE_BTN, setHidden: if next { NO } else { YES }];
            }
            let title = nsstr(&format!("{}: {}", label, if next { "ON" } else { "OFF" }));
            let _: () = msg_send![sender, setTitle: title forState: 0usize];
            let bg = if next { rgba(0.92, 0.70, 0.03, 1.0) } else { rgba(0.16, 0.16, 0.20, 0.90) };
            let fg = if next { rgba(0.05, 0.04, 0.03, 1.0) } else { rgba(0.95, 0.95, 0.97, 1.0) };
            let _: () = msg_send![sender, setBackgroundColor: bg];
            let _: () = msg_send![sender, setTitleColor: fg forState: 0usize];
        }
    }
}

extern "C" fn act_slider_changed(_this: &Object, _cmd: Sel, sender: *mut Object) {
    unsafe {
        let tag: isize = msg_send![sender, tag];
        let val: f32 = msg_send![sender, value];
        match tag {
            401 => f32_store(&CAMERA_HEIGHT_BITS, val),
            402 => f32_store(&DO_LECH_AIM_BITS, val),
            _ => {}
        }
    }
}

extern "C" fn act_slider_commit(_this: &Object, _cmd: Sel, sender: *mut Object) {
    unsafe {
        let tag: isize = msg_send![sender, tag];
        let val: f32 = msg_send![sender, value];
        match tag {
            401 => { f32_store(&CAMERA_HEIGHT_BITS, val); save_float("CameraHeight", val); }
            402 => { f32_store(&DO_LECH_AIM_BITS, val); save_float("DoLechAim", val); }
            _ => {}
        }
    }
}

unsafe fn get_handler() -> *mut Object {
    REGISTER_ONCE.call_once(|| {
        let mut decl = ClassDecl::new("AWSMetricsLayoutCoordinator", class!(NSObject)).unwrap();
        decl.add_method(sel!(toggleMenu:), act_toggle_menu as extern "C" fn(&Object, Sel, *mut Object));
        decl.add_method(sel!(dragView:), act_drag_view as extern "C" fn(&Object, Sel, *mut Object));
        decl.add_method(sel!(selectTab:), act_select_tab as extern "C" fn(&Object, Sel, *mut Object));
        decl.add_method(sel!(toggleHide:), act_toggle_hide as extern "C" fn(&Object, Sel, *mut Object));
        decl.add_method(sel!(cycleFps:), act_cycle_fps as extern "C" fn(&Object, Sel, *mut Object));
        decl.add_method(sel!(cycleRank:), act_cycle_rank as extern "C" fn(&Object, Sel, *mut Object));
        decl.add_method(sel!(toggleSwitch:), act_toggle_switch as extern "C" fn(&Object, Sel, *mut Object));
        decl.add_method(sel!(sliderChanged:), act_slider_changed as extern "C" fn(&Object, Sel, *mut Object));
        decl.add_method(sel!(sliderCommit:), act_slider_commit as extern "C" fn(&Object, Sel, *mut Object));
        decl.register();
    });
    let cls = Class::get("AWSMetricsLayoutCoordinator").unwrap();
    msg_send![cls, new]
}

unsafe fn make_switch_row(page: *mut Object, y: f64, tag: isize, handler: *mut Object) {
    if let Some((atom, _key, label)) = switch_meta(tag) {
        let on = atom.load(Ordering::Relaxed);
        let btn: *mut Object = msg_send![class!(UIButton), buttonWithType: 1isize];
        let _: () = msg_send![btn, setFrame: CGRect { origin: CGPoint { x: 10.0, y }, size: CGSize { width: 290.0, height: 32.0 } }];
        let _: () = msg_send![btn, setTag: tag];
        let _: () = msg_send![btn, setTitle: nsstr(&format!("{}: {}", label, if on { "ON" } else { "OFF" })) forState: 0usize];
        let bg = if on { rgba(0.92, 0.70, 0.03, 1.0) } else { rgba(0.16, 0.16, 0.20, 0.90) };
        let fg = if on { rgba(0.05, 0.04, 0.03, 1.0) } else { rgba(0.95, 0.95, 0.97, 1.0) };
        let _: () = msg_send![btn, setBackgroundColor: bg];
        let _: () = msg_send![btn, setTitleColor: fg forState: 0usize];
        let lbl: *mut Object = msg_send![btn, titleLabel];
        let _: () = msg_send![lbl, setFont: font(12.5, true)];
        let layer: *mut Object = msg_send![btn, layer];
        let _: () = msg_send![layer, setCornerRadius: 9.0f64];
        let _: () = msg_send![btn, addTarget: handler action: sel!(toggleSwitch:) forControlEvents: 64usize];
        let _: () = msg_send![page, addSubview: btn];
    }
}

unsafe fn make_slider_row(page: *mut Object, y: f64, tag: isize, title: &str, min: f32, max: f32, handler: *mut Object) {
    let lbl: *mut Object = msg_send![class!(UILabel), alloc];
    let lbl: *mut Object = msg_send![lbl, initWithFrame: CGRect { origin: CGPoint { x: 12.0, y }, size: CGSize { width: 280.0, height: 16.0 } }];
    let _: () = msg_send![lbl, setText: nsstr(title)];
    let _: () = msg_send![lbl, setTextColor: rgba(0.85, 0.85, 0.88, 1.0)];
    let _: () = msg_send![lbl, setFont: font(11.5, true)];
    let _: () = msg_send![page, addSubview: lbl];

    let sld: *mut Object = msg_send![class!(UISlider), alloc];
    let sld: *mut Object = msg_send![sld, initWithFrame: CGRect { origin: CGPoint { x: 12.0, y: y + 16.0 }, size: CGSize { width: 286.0, height: 22.0 } }];
    let _: () = msg_send![sld, setTag: tag];
    let _: () = msg_send![sld, setMinimumValue: min];
    let _: () = msg_send![sld, setMaximumValue: max];
    let init_val = match tag {
        401 => f32_load(&CAMERA_HEIGHT_BITS),
        402 => f32_load(&DO_LECH_AIM_BITS),
        _ => min,
    };
    let _: () = msg_send![sld, setValue: init_val animated: NO];
    let _: () = msg_send![sld, setMinimumTrackTintColor: rgba(0.92, 0.70, 0.03, 1.0)];
    let _: () = msg_send![sld, addTarget: handler action: sel!(sliderChanged:) forControlEvents: 4096usize];
    let _: () = msg_send![sld, addTarget: handler action: sel!(sliderCommit:) forControlEvents: 64usize | 128usize | 256usize];
    let _: () = msg_send![page, addSubview: sld];
}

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

static RETRY_COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub extern "C" fn install_menu(_ctx: *mut c_void) {
    unsafe {
        let win = find_key_window();
        if win.is_null() {
            if RETRY_COUNT.fetch_add(1, Ordering::Relaxed) < 20 {
                let when = dispatch_time(0, 500_000_000);
                dispatch_after_f(when, &_dispatch_main_q, std::ptr::null_mut(), install_menu);
            }
            return;
        }
        load_all_from_defaults();
        let handler = get_handler();

        // Nút nổi chính
        let bubble: *mut Object = msg_send![class!(UIButton), buttonWithType: 1isize];
        let _: () = msg_send![bubble, setFrame: CGRect { origin: CGPoint { x: 24.0, y: 110.0 }, size: CGSize { width: 46.0, height: 46.0 } }];
        let _: () = msg_send![bubble, setTitle: nsstr("KZ") forState: 0usize];
        let _: () = msg_send![bubble, setBackgroundColor: rgba(0.92, 0.70, 0.03, 0.95)];
        let _: () = msg_send![bubble, setTitleColor: rgba(0.05, 0.04, 0.03, 1.0) forState: 0usize];
        let b_layer: *mut Object = msg_send![bubble, layer];
        let _: () = msg_send![b_layer, setCornerRadius: 23.0f64];
        let _: () = msg_send![b_layer, setDrawsAsynchronously: YES];
        let _: () = msg_send![bubble, addTarget: handler action: sel!(toggleMenu:) forControlEvents: 64usize];
        let pan1: *mut Object = msg_send![class!(UIPanGestureRecognizer), alloc];
        let pan1: *mut Object = msg_send![pan1, initWithTarget: handler action: sel!(dragView:)];
        let _: () = msg_send![bubble, addGestureRecognizer: pan1];
        let _: () = msg_send![win, addSubview: bubble];
        BUBBLE_BTN = bubble;

        // Nút Aim nổi
        let aim_b: *mut Object = msg_send![class!(UIButton), buttonWithType: 1isize];
        let _: () = msg_send![aim_b, setFrame: CGRect { origin: CGPoint { x: 24.0, y: 170.0 }, size: CGSize { width: 44.0, height: 44.0 } }];
        let _: () = msg_send![aim_b, setTitle: nsstr("AIM") forState: 0usize];
        let _: () = msg_send![aim_b, setBackgroundColor: rgba(0.85, 0.15, 0.15, 0.90)];
        let _: () = msg_send![aim_b, setTitleColor: rgba(1.0, 1.0, 1.0, 1.0) forState: 0usize];
        let ab_layer: *mut Object = msg_send![aim_b, layer];
        let _: () = msg_send![ab_layer, setCornerRadius: 22.0f64];
        let _: () = msg_send![aim_b, setHidden: if AIM_BUBBLE_VISIBLE.load(Ordering::Relaxed) { NO } else { YES }];
        let pan2: *mut Object = msg_send![class!(UIPanGestureRecognizer), alloc];
        let pan2: *mut Object = msg_send![pan2, initWithTarget: handler action: sel!(dragView:)];
        let _: () = msg_send![aim_b, addGestureRecognizer: pan2];
        let _: () = msg_send![win, addSubview: aim_b];
        AIM_BUBBLE_BTN = aim_b;

        // Khung nền tối bán trong suốt tối ưu GPU (không dùng UIVisualEffectView để tránh lag game Metal)
        let panel_rect = CGRect { origin: CGPoint { x: 82.0, y: 70.0 }, size: CGSize { width: 320.0, height: 312.0 } };
        let panel: *mut Object = msg_send![class!(UIView), alloc];
        let panel: *mut Object = msg_send![panel, initWithFrame: panel_rect];
        let _: () = msg_send![panel, setBackgroundColor: rgba(0.05, 0.05, 0.08, 0.88)];
        let p_layer: *mut Object = msg_send![panel, layer];
        let _: () = msg_send![p_layer, setCornerRadius: 18.0f64];
        let _: () = msg_send![p_layer, setBorderWidth: 1.0f64];
        let border_col: *mut Object = rgba(0.92, 0.70, 0.03, 0.45);
        let cg_col: *mut c_void = msg_send![border_col, CGColor];
        let _: () = msg_send![p_layer, setBorderColor: cg_col];
        let _: () = msg_send![p_layer, setDrawsAsynchronously: YES];
        let _: () = msg_send![p_layer, setMasksToBounds: YES];
        let _: () = msg_send![panel, setHidden: YES];

        let pan3: *mut Object = msg_send![class!(UIPanGestureRecognizer), alloc];
        let pan3: *mut Object = msg_send![pan3, initWithTarget: handler action: sel!(dragView:)];
        let _: () = msg_send![panel, addGestureRecognizer: pan3];

        // Header
        let hide_btn: *mut Object = msg_send![class!(UIButton), buttonWithType: 1isize];
        let _: () = msg_send![hide_btn, setFrame: CGRect { origin: CGPoint { x: 10.0, y: 10.0 }, size: CGSize { width: 122.0, height: 28.0 } }];
        let _: () = msg_send![hide_btn, setTitle: nsstr(if HIDE_HACK.load(Ordering::Relaxed) { "HIDE HACK: ON" } else { "HIDE HACK: OFF" }) forState: 0usize];
        let _: () = msg_send![hide_btn, setBackgroundColor: rgba(0.16, 0.16, 0.20, 0.90)];
        let _: () = msg_send![hide_btn, setTitleColor: rgba(0.98, 0.82, 0.25, 1.0) forState: 0usize];
        let hl: *mut Object = msg_send![hide_btn, layer];
        let _: () = msg_send![hl, setCornerRadius: 8.0f64];
        let _: () = msg_send![hide_btn, addTarget: handler action: sel!(toggleHide:) forControlEvents: 64usize];
        let _: () = msg_send![panel, addSubview: hide_btn];
        HIDE_BTN = hide_btn;

        let fps_btn: *mut Object = msg_send![class!(UIButton), buttonWithType: 1isize];
        let _: () = msg_send![fps_btn, setFrame: CGRect { origin: CGPoint { x: 138.0, y: 10.0 }, size: CGSize { width: 76.0, height: 28.0 } }];
        let _: () = msg_send![fps_btn, setTitle: nsstr("60 FPS") forState: 0usize];
        let _: () = msg_send![fps_btn, setBackgroundColor: rgba(0.16, 0.16, 0.20, 0.90)];
        let _: () = msg_send![fps_btn, setTitleColor: rgba(0.95, 0.95, 0.97, 1.0) forState: 0usize];
        let fl: *mut Object = msg_send![fps_btn, layer];
        let _: () = msg_send![fl, setCornerRadius: 8.0f64];
        let _: () = msg_send![fps_btn, addTarget: handler action: sel!(cycleFps:) forControlEvents: 64usize];
        let _: () = msg_send![panel, addSubview: fps_btn];
        FPS_BTN = fps_btn;

        let close_btn: *mut Object = msg_send![class!(UIButton), buttonWithType: 1isize];
        let _: () = msg_send![close_btn, setFrame: CGRect { origin: CGPoint { x: 278.0, y: 10.0 }, size: CGSize { width: 32.0, height: 28.0 } }];
        let _: () = msg_send![close_btn, setTitle: nsstr("X") forState: 0usize];
        let _: () = msg_send![close_btn, setBackgroundColor: rgba(0.45, 0.14, 0.14, 0.95)];
        let _: () = msg_send![close_btn, setTitleColor: rgba(1.0, 1.0, 1.0, 1.0) forState: 0usize];
        let cl: *mut Object = msg_send![close_btn, layer];
        let _: () = msg_send![cl, setCornerRadius: 8.0f64];
        let _: () = msg_send![close_btn, addTarget: handler action: sel!(toggleMenu:) forControlEvents: 64usize];
        let _: () = msg_send![panel, addSubview: close_btn];

        // 4 Tabs
        let tab_names = ["Chức năng", "Aimbot", "Auto Tướng", "Cài đặt"];
        for (i, tname) in tab_names.iter().enumerate() {
            let tb: *mut Object = msg_send![class!(UIButton), buttonWithType: 1isize];
            let _: () = msg_send![tb, setFrame: CGRect { origin: CGPoint { x: 10.0 + (i as f64) * 76.0, y: 46.0 }, size: CGSize { width: 72.0, height: 28.0 } }];
            let _: () = msg_send![tb, setTag: i as isize];
            let _: () = msg_send![tb, setTitle: nsstr(tname) forState: 0usize];
            let tbl: *mut Object = msg_send![tb, titleLabel];
            let _: () = msg_send![tbl, setFont: font(11.0, true)];
            let tl: *mut Object = msg_send![tb, layer];
            let _: () = msg_send![tl, setCornerRadius: 7.0f64];
            let _: () = msg_send![tb, addTarget: handler action: sel!(selectTab:) forControlEvents: 64usize];
            let _: () = msg_send![panel, addSubview: tb];
            TAB_BTNS[i] = tb;

            let page: *mut Object = msg_send![class!(UIView), alloc];
            let page: *mut Object = msg_send![page, initWithFrame: CGRect { origin: CGPoint { x: 5.0, y: 80.0 }, size: CGSize { width: 310.0, height: 226.0 } }];
            let _: () = msg_send![page, setHidden: if i == 0 { NO } else { YES }];
            let _: () = msg_send![panel, addSubview: page];
            TAB_PAGES[i] = page;
        }

        make_switch_row(TAB_PAGES[0], 4.0, 101, handler);
        make_switch_row(TAB_PAGES[0], 40.0, 102, handler);
        make_switch_row(TAB_PAGES[0], 76.0, 103, handler);
        make_switch_row(TAB_PAGES[0], 112.0, 105, handler);
        make_slider_row(TAB_PAGES[0], 148.0, 401, "Góc Camera (CameraHeight)", 0.0, 20.0, handler);

        make_switch_row(TAB_PAGES[1], 4.0, 201, handler);
        make_switch_row(TAB_PAGES[1], 40.0, 202, handler);
        make_switch_row(TAB_PAGES[1], 76.0, 203, handler);
        make_switch_row(TAB_PAGES[1], 112.0, 204, handler);
        make_slider_row(TAB_PAGES[1], 148.0, 402, "Độ lệch Aim (DoLechAim)", 0.0, 100.0, handler);

        make_switch_row(TAB_PAGES[2], 4.0, 301, handler);
        make_switch_row(TAB_PAGES[2], 40.0, 302, handler);
        make_switch_row(TAB_PAGES[2], 76.0, 303, handler);
        make_switch_row(TAB_PAGES[2], 112.0, 304, handler);
        make_switch_row(TAB_PAGES[2], 148.0, 305, handler);

        make_switch_row(TAB_PAGES[3], 4.0, 104, handler);
        let rbtn: *mut Object = msg_send![class!(UIButton), buttonWithType: 1isize];
        let _: () = msg_send![rbtn, setFrame: CGRect { origin: CGPoint { x: 10.0, y: 40.0 }, size: CGSize { width: 290.0, height: 32.0 } }];
        let _: () = msg_send![rbtn, setTitle: nsstr("Bậc Rank: Chiến Tướng") forState: 0usize];
        let _: () = msg_send![rbtn, setBackgroundColor: rgba(0.16, 0.16, 0.20, 0.90)];
        let _: () = msg_send![rbtn, setTitleColor: rgba(0.95, 0.95, 0.97, 1.0) forState: 0usize];
        let rl: *mut Object = msg_send![rbtn, layer];
        let _: () = msg_send![rl, setCornerRadius: 9.0f64];
        let _: () = msg_send![rbtn, addTarget: handler action: sel!(cycleRank:) forControlEvents: 64usize];
        let _: () = msg_send![TAB_PAGES[3], addSubview: rbtn];
        RANK_BTN = rbtn;
        make_switch_row(TAB_PAGES[3], 76.0, 501, handler);

        act_select_tab(&*handler, sel!(selectTab:), TAB_BTNS[0]);
        let _: () = msg_send![win, addSubview: panel];
        PANEL_VIEW = panel;
    }
}
