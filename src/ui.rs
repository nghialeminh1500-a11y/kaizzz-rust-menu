#![allow(non_snake_case)]

use std::ffi::c_void;
use std::sync::atomic::Ordering;
use std::sync::Once;

use objc::declare::ClassDecl;
use objc::runtime::{Class, Object, Sel, BOOL, NO, YES};
use objc::{class, msg_send, sel, sel_impl, Encode, Encoding};

use crate::engine::{HOOKS_ATTEMPTED, HOOKS_INSTALLED};
use crate::hook::INLINE_HOOKS_OK;
use crate::state::*;

static mut OVERLAY_WIN: *mut Object = std::ptr::null_mut();
static mut BUBBLE_BTN: *mut Object = std::ptr::null_mut();
static mut AIM_BUBBLE_BTN: *mut Object = std::ptr::null_mut();
static mut PANEL_VIEW: *mut Object = std::ptr::null_mut();
static mut HIDE_BTN: *mut Object = std::ptr::null_mut();
static mut FPS_BTN: *mut Object = std::ptr::null_mut();
static mut RANK_BTN: *mut Object = std::ptr::null_mut();
static mut STATUS_LBL: *mut Object = std::ptr::null_mut();
static mut CAM_VAL_LBL: *mut Object = std::ptr::null_mut();
static mut AIM_VAL_LBL: *mut Object = std::ptr::null_mut();
static mut TAB_PAGES: [*mut Object; 4] = [std::ptr::null_mut(); 4];
static mut TAB_BTNS: [*mut Object; 4] = [std::ptr::null_mut(); 4];
static REGISTER_ONCE: Once = Once::new();
static RETRY_COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[repr(C)]
#[derive(Copy, Clone)]
struct CGPoint {
    x: f64,
    y: f64,
}
#[repr(C)]
#[derive(Copy, Clone)]
struct CGSize {
    width: f64,
    height: f64,
}
#[repr(C)]
#[derive(Copy, Clone)]
struct CGRect {
    origin: CGPoint,
    size: CGSize,
}

unsafe impl Encode for CGPoint {
    fn encode() -> Encoding {
        unsafe { Encoding::from_str("{CGPoint=dd}") }
    }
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

unsafe fn nsstr(s: &str) -> *mut Object {
    let c = std::ffi::CString::new(s).unwrap();
    msg_send![class!(NSString), stringWithUTF8String: c.as_ptr()]
}

unsafe fn rgba(r: f64, g: f64, b: f64, a: f64) -> *mut Object {
    msg_send![class!(UIColor), colorWithRed: r green: g blue: b alpha: a]
}

unsafe fn font(size: f64, bold: bool) -> *mut Object {
    if bold {
        msg_send![class!(UIFont), boldSystemFontOfSize: size]
    } else {
        msg_send![class!(UIFont), systemFontOfSize: size]
    }
}

unsafe fn point_in_view(win: &Object, pt: CGPoint, view: *mut Object) -> bool {
    if view.is_null() {
        return false;
    }
    let hidden: BOOL = msg_send![view, isHidden];
    if hidden == YES {
        return false;
    }
    let alpha: f64 = msg_send![view, alpha];
    if alpha < 0.01 {
        return false;
    }
    let local: CGPoint = msg_send![view, convertPoint: pt fromView: win];
    let inside: BOOL = msg_send![view, pointInside: local withEvent: std::ptr::null_mut::<Object>()];
    inside == YES
}

extern "C" fn win_hit_test(this: &Object, _cmd: Sel, pt: CGPoint, ev: *mut Object) -> *mut Object {
    unsafe {
        let hit_overlay = point_in_view(this, pt, PANEL_VIEW)
            || point_in_view(this, pt, BUBBLE_BTN)
            || point_in_view(this, pt, AIM_BUBBLE_BTN);
        if !hit_overlay {
            return std::ptr::null_mut();
        }
        msg_send![super(this, class!(UIWindow)), hitTest: pt withEvent: ev]
    }
}

fn switch_meta(
    tag: isize,
) -> Option<(
    &'static std::sync::atomic::AtomicBool,
    &'static str,
    &'static str,
)> {
    match tag {
        101 => Some((&HACK_MAP, "HackMap", "Hack Map (Hiện địch)")),
        102 => Some((&COOLDOWN_SHOW, "TDCooldownStyle", "Hiện hồi chiêu địch")),
        103 => Some((&MOD_VIP10, "TDVip", "Mod VIP 10")),
        104 => Some((&MOD_RANK, "TDRankEnabled", "Bật Mod Rank")),
        105 => Some((&MOD_SKIN, "ModSkin", "Mở khóa Mod Skin")),
        201 => Some((&AIM_BUBBLE_VISIBLE, "TDAimVisible", "Hiện nút Aim nổi")),
        202 => Some((&AIM_SKILL_1, "AimSkill1", "Aim Chiêu 1")),
        203 => Some((&AIM_SKILL_2, "AimSkill2", "Aim Chiêu 2")),
        204 => Some((&AIM_SKILL_3, "AimSkill3", "Aim Chiêu 3")),
        301 => Some((&AUTO_FLO, "MER.Florentino.Enabled", "Auto múa Florentino")),
        302 => Some((&AUTO_BIJAN, "MER438.bijan.drive", "Auto lái Bijan")),
        303 => Some((&AUTO_EDRAS, "MER.Edras.Enabled", "Macro Edras")),
        304 => Some((&ELANDOR_PREDICT, "MER438.elandor.predict", "Eland'orr Dự đoán")),
        305 => Some((&ELANDOR_CIRCLE, "MER438.elandor.circle", "Eland'orr Vòng bướm")),
        501 => Some((&MUSIC_ENABLED, "Music.function.music", "Âm thanh Menu")),
        _ => None,
    }
}

unsafe fn refresh_status_label() {
    if STATUS_LBL.is_null() {
        return;
    }
    let inst = HOOKS_INSTALLED.load(Ordering::Relaxed);
    let att = HOOKS_ATTEMPTED.load(Ordering::Relaxed);
    let inl = INLINE_HOOKS_OK.load(Ordering::Relaxed);
    let txt = if att == 0 {
        "Đang chờ Unity...".to_string()
    } else {
        format!("Hook {}/{} • Inline {}", inst, att, inl)
    };
    let col = if inl > 0 {
        rgba(0.25, 0.88, 0.48, 1.0)
    } else if inst > 0 {
        rgba(0.98, 0.78, 0.18, 1.0)
    } else {
        rgba(0.65, 0.68, 0.75, 1.0)
    };
    let _: () = msg_send![STATUS_LBL, setText: nsstr(&txt)];
    let _: () = msg_send![STATUS_LBL, setTextColor: col];
}

extern "C" fn act_toggle_menu(_this: &Object, _cmd: Sel, _sender: *mut Object) {
    unsafe {
        if PANEL_VIEW.is_null() {
            return;
        }
        let next = !MENU_VISIBLE.load(Ordering::Relaxed);
        MENU_VISIBLE.store(next, Ordering::Relaxed);
        if next {
            refresh_status_label();
        }
        let _: () = msg_send![PANEL_VIEW, setHidden: if next { NO } else { YES }];
    }
}

extern "C" fn rvc_supported_orientations(_this: &Object, _cmd: Sel) -> usize {
    // UIInterfaceOrientationMaskLandscape = LandscapeLeft (1<<4) | LandscapeRight (1<<3) = 24
    24usize
}

extern "C" fn rvc_should_autorotate(_this: &Object, _cmd: Sel) -> BOOL {
    YES
}

extern "C" fn rvc_prefers_status_bar_hidden(_this: &Object, _cmd: Sel) -> BOOL {
    YES
}

pub extern "C" fn refresh_status_on_main(_ctx: *mut c_void) {
    unsafe {
        refresh_status_label();
    }
}

extern "C" fn act_drag_view(_this: &Object, _cmd: Sel, pan: *mut Object) {
    unsafe {
        if pan.is_null() {
            return;
        }
        let target: *mut Object = msg_send![pan, view];
        let parent: *mut Object = msg_send![target, superview];
        let trans: CGPoint = msg_send![pan, translationInView: parent];
        let mut center: CGPoint = msg_send![target, center];
        let p_bounds: CGRect = msg_send![parent, bounds];
        let t_bounds: CGRect = msg_send![target, bounds];
        let hw = t_bounds.size.width * 0.5 + 4.0;
        let hh = t_bounds.size.height * 0.5 + 4.0;
        let max_x = (p_bounds.size.width - hw).max(hw);
        let max_y = (p_bounds.size.height - hh).max(hh);
        center.x = (center.x + trans.x).clamp(hw, max_x);
        center.y = (center.y + trans.y).clamp(hh, max_y);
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
                let bg = if active {
                    rgba(0.92, 0.70, 0.03, 1.0)
                } else {
                    rgba(0.11, 0.12, 0.16, 1.0)
                };
                let fg = if active {
                    rgba(0.05, 0.04, 0.03, 1.0)
                } else {
                    rgba(0.82, 0.84, 0.90, 1.0)
                };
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
            let _: () = msg_send![HIDE_BTN, setTitle: nsstr(if next { "HIDE: ON" } else { "HIDE" }) forState: 0usize];
        }
        if !BUBBLE_BTN.is_null() {
            let _: () = msg_send![BUBBLE_BTN, setAlpha: if next { 0.12f64 } else { 0.96f64 }];
        }
    }
}

extern "C" fn act_cycle_fps(_this: &Object, _cmd: Sel, _sender: *mut Object) {
    unsafe {
        let next = match MENU_FPS.load(Ordering::Relaxed) {
            30 => 60,
            60 => 90,
            90 => 120,
            _ => 30,
        };
        MENU_FPS.store(next, Ordering::Relaxed);
        save_int("RavenMenuFPS", next);
        if !FPS_BTN.is_null() {
            let _: () = msg_send![FPS_BTN, setTitle: nsstr(&format!("{}Hz", next)) forState: 0usize];
        }
    }
}

extern "C" fn act_cycle_rank(_this: &Object, _cmd: Sel, _sender: *mut Object) {
    unsafe {
        let ranks = [
            "Đồng",
            "Bạc",
            "Vàng",
            "Bạch Kim",
            "Kim Cương",
            "Tinh Anh",
            "Cao Thủ",
            "Chiến Tướng",
            "Thách Đấu",
        ];
        let next = (RANK_INDEX.load(Ordering::Relaxed) + 1) % (ranks.len() as i32);
        RANK_INDEX.store(next, Ordering::Relaxed);
        save_int("TDRankIndex", next);
        if !RANK_BTN.is_null() {
            let _: () = msg_send![RANK_BTN, setTitle: nsstr(&format!("Bậc Rank: {}", ranks[next as usize])) forState: 0usize];
        }
    }
}

extern "C" fn act_switch_changed(_this: &Object, _cmd: Sel, sender: *mut Object) {
    unsafe {
        let tag: isize = msg_send![sender, tag];
        if let Some((atom, key, _label)) = switch_meta(tag) {
            let is_on: BOOL = msg_send![sender, isOn];
            let next = is_on == YES;
            atom.store(next, Ordering::Relaxed);
            save_bool(key, next);
            if tag == 201 && !AIM_BUBBLE_BTN.is_null() {
                let _: () = msg_send![AIM_BUBBLE_BTN, setHidden: if next { NO } else { YES }];
            }
        }
    }
}

extern "C" fn act_slider_changed(_this: &Object, _cmd: Sel, sender: *mut Object) {
    unsafe {
        let tag: isize = msg_send![sender, tag];
        let val: f32 = msg_send![sender, value];
        match tag {
            401 => {
                f32_store(&CAMERA_HEIGHT_BITS, val);
                if !CAM_VAL_LBL.is_null() {
                    let zoom = 1.0 + (val / 20.0).clamp(0.0, 1.5);
                    let _: () = msg_send![CAM_VAL_LBL, setText: nsstr(&format!("{:.2}x", zoom))];
                }
            }
            402 => {
                f32_store(&DO_LECH_AIM_BITS, val);
                if !AIM_VAL_LBL.is_null() {
                    let _: () = msg_send![AIM_VAL_LBL, setText: nsstr(&format!("{:.0}%", val))];
                }
            }
            _ => {}
        }
    }
}

extern "C" fn act_slider_commit(_this: &Object, _cmd: Sel, sender: *mut Object) {
    unsafe {
        let tag: isize = msg_send![sender, tag];
        let val: f32 = msg_send![sender, value];
        match tag {
            401 => {
                f32_store(&CAMERA_HEIGHT_BITS, val);
                save_float("CameraHeight", val);
            }
            402 => {
                f32_store(&DO_LECH_AIM_BITS, val);
                save_float("DoLechAim", val);
            }
            _ => {}
        }
    }
}

unsafe fn register_classes() {
    REGISTER_ONCE.call_once(|| {
        let mut rvc_decl =
            ClassDecl::new("AWSMetricsRootViewController", class!(UIViewController)).unwrap();
        rvc_decl.add_method(
            sel!(supportedInterfaceOrientations),
            rvc_supported_orientations as extern "C" fn(&Object, Sel) -> usize,
        );
        rvc_decl.add_method(
            sel!(shouldAutorotate),
            rvc_should_autorotate as extern "C" fn(&Object, Sel) -> BOOL,
        );
        rvc_decl.add_method(
            sel!(prefersStatusBarHidden),
            rvc_prefers_status_bar_hidden as extern "C" fn(&Object, Sel) -> BOOL,
        );
        rvc_decl.register();

        let mut wdecl =
            ClassDecl::new("AWSMetricsOverlayWindow", class!(UIWindow)).unwrap();
        wdecl.add_method(
            sel!(hitTest:withEvent:),
            win_hit_test as extern "C" fn(&Object, Sel, CGPoint, *mut Object) -> *mut Object,
        );
        wdecl.register();

        let mut decl =
            ClassDecl::new("AWSMetricsLayoutCoordinator", class!(NSObject)).unwrap();
        decl.add_method(
            sel!(toggleMenu:),
            act_toggle_menu as extern "C" fn(&Object, Sel, *mut Object),
        );
        decl.add_method(
            sel!(dragView:),
            act_drag_view as extern "C" fn(&Object, Sel, *mut Object),
        );
        decl.add_method(
            sel!(selectTab:),
            act_select_tab as extern "C" fn(&Object, Sel, *mut Object),
        );
        decl.add_method(
            sel!(toggleHide:),
            act_toggle_hide as extern "C" fn(&Object, Sel, *mut Object),
        );
        decl.add_method(
            sel!(cycleFps:),
            act_cycle_fps as extern "C" fn(&Object, Sel, *mut Object),
        );
        decl.add_method(
            sel!(cycleRank:),
            act_cycle_rank as extern "C" fn(&Object, Sel, *mut Object),
        );
        decl.add_method(
            sel!(switchChanged:),
            act_switch_changed as extern "C" fn(&Object, Sel, *mut Object),
        );
        decl.add_method(
            sel!(sliderChanged:),
            act_slider_changed as extern "C" fn(&Object, Sel, *mut Object),
        );
        decl.add_method(
            sel!(sliderCommit:),
            act_slider_commit as extern "C" fn(&Object, Sel, *mut Object),
        );
        decl.register();
    });
}

unsafe fn make_switch_card(page: *mut Object, y: f64, tag: isize, handler: *mut Object) {
    if let Some((atom, _key, label)) = switch_meta(tag) {
        let on = atom.load(Ordering::Relaxed);
        let card: *mut Object = msg_send![class!(UIView), alloc];
        let card: *mut Object = msg_send![card, initWithFrame: CGRect { origin: CGPoint { x: 8.0, y }, size: CGSize { width: 304.0, height: 42.0 } }];
        let _: () = msg_send![card, setBackgroundColor: rgba(0.10, 0.11, 0.15, 0.96)];
        let cl: *mut Object = msg_send![card, layer];
        let _: () = msg_send![cl, setCornerRadius: 11.0f64];
        let _: () = msg_send![cl, setBorderWidth: 0.7f64];
        let bc: *mut Object = rgba(1.0, 1.0, 1.0, 0.08);
        let bc_cg: *mut c_void = msg_send![bc, CGColor];
        let _: () = msg_send![cl, setBorderColor: bc_cg];

        let lbl: *mut Object = msg_send![class!(UILabel), alloc];
        let lbl: *mut Object = msg_send![lbl, initWithFrame: CGRect { origin: CGPoint { x: 12.0, y: 0.0 }, size: CGSize { width: 228.0, height: 42.0 } }];
        let _: () = msg_send![lbl, setText: nsstr(label)];
        let _: () = msg_send![lbl, setTextColor: rgba(0.95, 0.96, 0.98, 1.0)];
        let _: () = msg_send![lbl, setFont: font(13.0, true)];
        let _: () = msg_send![card, addSubview: lbl];

        let sw: *mut Object = msg_send![class!(UISwitch), alloc];
        let sw: *mut Object = msg_send![sw, initWithFrame: CGRect { origin: CGPoint { x: 244.0, y: 5.5 }, size: CGSize { width: 51.0, height: 31.0 } }];
        let _: () = msg_send![sw, setTag: tag];
        let _: () = msg_send![sw, setOn: if on { YES } else { NO } animated: NO];
        let _: () = msg_send![sw, setOnTintColor: rgba(0.92, 0.70, 0.03, 1.0)];
        let _: () = msg_send![sw, addTarget: handler action: sel!(switchChanged:) forControlEvents: 4096usize];
        let _: () = msg_send![card, addSubview: sw];

        let _: () = msg_send![page, addSubview: card];
    }
}

unsafe fn make_slider_card(
    page: *mut Object,
    y: f64,
    tag: isize,
    title: &str,
    min: f32,
    max: f32,
    handler: *mut Object,
) {
    let card: *mut Object = msg_send![class!(UIView), alloc];
    let card: *mut Object = msg_send![card, initWithFrame: CGRect { origin: CGPoint { x: 8.0, y }, size: CGSize { width: 304.0, height: 62.0 } }];
    let _: () = msg_send![card, setBackgroundColor: rgba(0.10, 0.11, 0.15, 0.96)];
    let cl: *mut Object = msg_send![card, layer];
    let _: () = msg_send![cl, setCornerRadius: 11.0f64];
    let _: () = msg_send![cl, setBorderWidth: 0.7f64];
    let bc: *mut Object = rgba(1.0, 1.0, 1.0, 0.08);
    let bc_cg: *mut c_void = msg_send![bc, CGColor];
    let _: () = msg_send![cl, setBorderColor: bc_cg];

    let lbl: *mut Object = msg_send![class!(UILabel), alloc];
    let lbl: *mut Object = msg_send![lbl, initWithFrame: CGRect { origin: CGPoint { x: 12.0, y: 6.0 }, size: CGSize { width: 210.0, height: 18.0 } }];
    let _: () = msg_send![lbl, setText: nsstr(title)];
    let _: () = msg_send![lbl, setTextColor: rgba(0.92, 0.93, 0.96, 1.0)];
    let _: () = msg_send![lbl, setFont: font(12.5, true)];
    let _: () = msg_send![card, addSubview: lbl];

    let init_val = match tag {
        401 => f32_load(&CAMERA_HEIGHT_BITS),
        402 => f32_load(&DO_LECH_AIM_BITS),
        _ => min,
    };
    let val_txt = if tag == 401 {
        format!("{:.2}x", 1.0 + (init_val / 20.0).clamp(0.0, 1.5))
    } else {
        format!("{:.0}%", init_val)
    };
    let vlbl: *mut Object = msg_send![class!(UILabel), alloc];
    let vlbl: *mut Object = msg_send![vlbl, initWithFrame: CGRect { origin: CGPoint { x: 224.0, y: 6.0 }, size: CGSize { width: 68.0, height: 18.0 } }];
    let _: () = msg_send![vlbl, setText: nsstr(&val_txt)];
    let _: () = msg_send![vlbl, setTextAlignment: 2isize];
    let _: () = msg_send![vlbl, setTextColor: rgba(0.98, 0.78, 0.18, 1.0)];
    let _: () = msg_send![vlbl, setFont: font(12.5, true)];
    let _: () = msg_send![card, addSubview: vlbl];
    if tag == 401 {
        CAM_VAL_LBL = vlbl;
    } else if tag == 402 {
        AIM_VAL_LBL = vlbl;
    }

    let sld: *mut Object = msg_send![class!(UISlider), alloc];
    let sld: *mut Object = msg_send![sld, initWithFrame: CGRect { origin: CGPoint { x: 12.0, y: 28.0 }, size: CGSize { width: 280.0, height: 26.0 } }];
    let _: () = msg_send![sld, setTag: tag];
    let _: () = msg_send![sld, setMinimumValue: min];
    let _: () = msg_send![sld, setMaximumValue: max];
    let _: () = msg_send![sld, setValue: init_val animated: NO];
    let _: () = msg_send![sld, setMinimumTrackTintColor: rgba(0.92, 0.70, 0.03, 1.0)];
    let _: () = msg_send![sld, setMaximumTrackTintColor: rgba(0.24, 0.26, 0.34, 1.0)];
    let _: () = msg_send![sld, addTarget: handler action: sel!(sliderChanged:) forControlEvents: 4096usize];
    let _: () = msg_send![sld, addTarget: handler action: sel!(sliderCommit:) forControlEvents: 64usize | 128usize | 256usize];
    let _: () = msg_send![card, addSubview: sld];

    let _: () = msg_send![page, addSubview: card];
}

pub extern "C" fn install_menu(_ctx: *mut c_void) {
    unsafe {
        let app: *mut Object = msg_send![class!(UIApplication), sharedApplication];
        let windows: *mut Object = msg_send![app, windows];
        let count: usize = msg_send![windows, count];
        if count == 0 {
            if RETRY_COUNT.fetch_add(1, Ordering::Relaxed) < 20 {
                let when = dispatch_time(0, 500_000_000);
                dispatch_after_f(when, &_dispatch_main_q, std::ptr::null_mut(), install_menu);
            }
            return;
        }

        load_all_from_defaults();
        register_classes();

        let cls = Class::get("AWSMetricsLayoutCoordinator").unwrap();
        let handler: *mut Object = msg_send![cls, new];

        // Tạo UIWindow độc lập (Passthrough) để menu KHÔNG bị lag theo UnityView
        let scr: *mut Object = msg_send![class!(UIScreen), mainScreen];
        let bounds: CGRect = msg_send![scr, bounds];
        let win_cls = Class::get("AWSMetricsOverlayWindow").unwrap();
        let win: *mut Object = msg_send![win_cls, alloc];
        let win: *mut Object = msg_send![win, initWithFrame: bounds];
        let _: () = msg_send![win, setWindowLevel: 2000.0f64];
        let clear: *mut Object = msg_send![class!(UIColor), clearColor];
        let _: () = msg_send![win, setBackgroundColor: clear];
        let rvc_cls = Class::get("AWSMetricsRootViewController").unwrap();
        let rvc: *mut Object = msg_send![rvc_cls, new];
        let _: () = msg_send![win, setRootViewController: rvc];
        let root_view: *mut Object = msg_send![rvc, view];
        let _: () = msg_send![root_view, setBackgroundColor: clear];
        let _: () = msg_send![win, setHidden: NO];
        OVERLAY_WIN = win;

        // Nút nổi chính
        let bubble: *mut Object = msg_send![class!(UIButton), buttonWithType: 1isize];
        let _: () = msg_send![bubble, setFrame: CGRect { origin: CGPoint { x: 22.0, y: 90.0 }, size: CGSize { width: 48.0, height: 48.0 } }];
        let _: () = msg_send![bubble, setTitle: nsstr("KZ") forState: 0usize];
        let _: () = msg_send![bubble, setBackgroundColor: rgba(0.07, 0.08, 0.11, 0.95)];
        let _: () = msg_send![bubble, setTitleColor: rgba(0.98, 0.78, 0.18, 1.0) forState: 0usize];
        let blbl: *mut Object = msg_send![bubble, titleLabel];
        let _: () = msg_send![blbl, setFont: font(15.0, true)];
        let b_layer: *mut Object = msg_send![bubble, layer];
        let _: () = msg_send![b_layer, setCornerRadius: 24.0f64];
        let _: () = msg_send![b_layer, setBorderWidth: 2.0f64];
        let gcol: *mut Object = rgba(0.92, 0.70, 0.03, 0.95);
        let gcg: *mut c_void = msg_send![gcol, CGColor];
        let _: () = msg_send![b_layer, setBorderColor: gcg];
        let _: () = msg_send![b_layer, setDrawsAsynchronously: YES];
        let _: () = msg_send![bubble, addTarget: handler action: sel!(toggleMenu:) forControlEvents: 64usize];
        let pan1: *mut Object = msg_send![class!(UIPanGestureRecognizer), alloc];
        let pan1: *mut Object = msg_send![pan1, initWithTarget: handler action: sel!(dragView:)];
        let _: () = msg_send![bubble, addGestureRecognizer: pan1];
        let _: () = msg_send![root_view, addSubview: bubble];
        BUBBLE_BTN = bubble;

        // Nút Aim nổi
        let aim_b: *mut Object = msg_send![class!(UIButton), buttonWithType: 1isize];
        let _: () = msg_send![aim_b, setFrame: CGRect { origin: CGPoint { x: 24.0, y: 150.0 }, size: CGSize { width: 44.0, height: 44.0 } }];
        let _: () = msg_send![aim_b, setTitle: nsstr("AIM") forState: 0usize];
        let _: () = msg_send![aim_b, setBackgroundColor: rgba(0.85, 0.15, 0.15, 0.92)];
        let _: () = msg_send![aim_b, setTitleColor: rgba(1.0, 1.0, 1.0, 1.0) forState: 0usize];
        let ab_lbl: *mut Object = msg_send![aim_b, titleLabel];
        let _: () = msg_send![ab_lbl, setFont: font(12.0, true)];
        let ab_layer: *mut Object = msg_send![aim_b, layer];
        let _: () = msg_send![ab_layer, setCornerRadius: 22.0f64];
        let _: () = msg_send![ab_layer, setDrawsAsynchronously: YES];
        let _: () = msg_send![aim_b, setHidden: if AIM_BUBBLE_VISIBLE.load(Ordering::Relaxed) { NO } else { YES }];
        let pan2: *mut Object = msg_send![class!(UIPanGestureRecognizer), alloc];
        let pan2: *mut Object = msg_send![pan2, initWithTarget: handler action: sel!(dragView:)];
        let _: () = msg_send![aim_b, addGestureRecognizer: pan2];
        let _: () = msg_send![root_view, addSubview: aim_b];
        AIM_BUBBLE_BTN = aim_b;

        // Bảng Menu Dark-Gold Card UI (cố định trong vùng màn hình ngang)
        let land_w = bounds.size.width.max(bounds.size.height);
        let land_h = bounds.size.width.min(bounds.size.height);
        let px = ((land_w - 336.0) * 0.5).max(16.0);
        let py = ((land_h - 360.0) * 0.5).max(12.0);
        let panel_h = (land_h - 24.0).clamp(280.0, 392.0);
        let panel_rect = CGRect {
            origin: CGPoint { x: px, y: py },
            size: CGSize {
                width: 336.0,
                height: panel_h,
            },
        };
        let panel: *mut Object = msg_send![class!(UIView), alloc];
        let panel: *mut Object = msg_send![panel, initWithFrame: panel_rect];
        let _: () = msg_send![panel, setBackgroundColor: rgba(0.055, 0.062, 0.086, 0.95)];
        let p_layer: *mut Object = msg_send![panel, layer];
        let _: () = msg_send![p_layer, setCornerRadius: 18.0f64];
        let _: () = msg_send![p_layer, setBorderWidth: 1.2f64];
        let border_col: *mut Object = rgba(0.92, 0.70, 0.03, 0.65);
        let cg_col: *mut c_void = msg_send![border_col, CGColor];
        let _: () = msg_send![p_layer, setBorderColor: cg_col];
        let _: () = msg_send![p_layer, setDrawsAsynchronously: YES];
        let _: () = msg_send![p_layer, setMasksToBounds: YES];
        let _: () = msg_send![panel, setHidden: YES];

        let pan3: *mut Object = msg_send![class!(UIPanGestureRecognizer), alloc];
        let pan3: *mut Object = msg_send![pan3, initWithTarget: handler action: sel!(dragView:)];
        let _: () = msg_send![panel, addGestureRecognizer: pan3];

        // Header
        let brand: *mut Object = msg_send![class!(UILabel), alloc];
        let brand: *mut Object = msg_send![brand, initWithFrame: CGRect { origin: CGPoint { x: 14.0, y: 10.0 }, size: CGSize { width: 140.0, height: 20.0 } }];
        let _: () = msg_send![brand, setText: nsstr("kaizZz • Pure Rust")];
        let _: () = msg_send![brand, setTextColor: rgba(0.98, 0.78, 0.18, 1.0)];
        let _: () = msg_send![brand, setFont: font(14.5, true)];
        let _: () = msg_send![panel, addSubview: brand];

        let st_lbl: *mut Object = msg_send![class!(UILabel), alloc];
        let st_lbl: *mut Object = msg_send![st_lbl, initWithFrame: CGRect { origin: CGPoint { x: 14.0, y: 29.0 }, size: CGSize { width: 170.0, height: 14.0 } }];
        let _: () = msg_send![st_lbl, setFont: font(10.5, true)];
        let _: () = msg_send![panel, addSubview: st_lbl];
        STATUS_LBL = st_lbl;
        refresh_status_label();

        let hide_btn: *mut Object = msg_send![class!(UIButton), buttonWithType: 1isize];
        let _: () = msg_send![hide_btn, setFrame: CGRect { origin: CGPoint { x: 190.0, y: 12.0 }, size: CGSize { width: 58.0, height: 26.0 } }];
        let _: () = msg_send![hide_btn, setTitle: nsstr(if HIDE_HACK.load(Ordering::Relaxed) { "HIDE: ON" } else { "HIDE" }) forState: 0usize];
        let _: () = msg_send![hide_btn, setBackgroundColor: rgba(0.14, 0.15, 0.20, 1.0)];
        let _: () = msg_send![hide_btn, setTitleColor: rgba(0.98, 0.82, 0.25, 1.0) forState: 0usize];
        let hbl: *mut Object = msg_send![hide_btn, titleLabel];
        let _: () = msg_send![hbl, setFont: font(10.5, true)];
        let hl: *mut Object = msg_send![hide_btn, layer];
        let _: () = msg_send![hl, setCornerRadius: 7.0f64];
        let _: () = msg_send![hide_btn, addTarget: handler action: sel!(toggleHide:) forControlEvents: 64usize];
        let _: () = msg_send![panel, addSubview: hide_btn];
        HIDE_BTN = hide_btn;

        let fps_btn: *mut Object = msg_send![class!(UIButton), buttonWithType: 1isize];
        let _: () = msg_send![fps_btn, setFrame: CGRect { origin: CGPoint { x: 252.0, y: 12.0 }, size: CGSize { width: 44.0, height: 26.0 } }];
        let _: () = msg_send![fps_btn, setTitle: nsstr("60Hz") forState: 0usize];
        let _: () = msg_send![fps_btn, setBackgroundColor: rgba(0.14, 0.15, 0.20, 1.0)];
        let _: () = msg_send![fps_btn, setTitleColor: rgba(0.95, 0.95, 0.97, 1.0) forState: 0usize];
        let fbl: *mut Object = msg_send![fps_btn, titleLabel];
        let _: () = msg_send![fbl, setFont: font(10.5, true)];
        let fl: *mut Object = msg_send![fps_btn, layer];
        let _: () = msg_send![fl, setCornerRadius: 7.0f64];
        let _: () = msg_send![fps_btn, addTarget: handler action: sel!(cycleFps:) forControlEvents: 64usize];
        let _: () = msg_send![panel, addSubview: fps_btn];
        FPS_BTN = fps_btn;

        let close_btn: *mut Object = msg_send![class!(UIButton), buttonWithType: 1isize];
        let _: () = msg_send![close_btn, setFrame: CGRect { origin: CGPoint { x: 300.0, y: 12.0 }, size: CGSize { width: 26.0, height: 26.0 } }];
        let _: () = msg_send![close_btn, setTitle: nsstr("✕") forState: 0usize];
        let _: () = msg_send![close_btn, setBackgroundColor: rgba(0.45, 0.14, 0.14, 0.95)];
        let _: () = msg_send![close_btn, setTitleColor: rgba(1.0, 1.0, 1.0, 1.0) forState: 0usize];
        let cbl: *mut Object = msg_send![close_btn, titleLabel];
        let _: () = msg_send![cbl, setFont: font(12.0, true)];
        let cl: *mut Object = msg_send![close_btn, layer];
        let _: () = msg_send![cl, setCornerRadius: 7.0f64];
        let _: () = msg_send![close_btn, addTarget: handler action: sel!(toggleMenu:) forControlEvents: 64usize];
        let _: () = msg_send![panel, addSubview: close_btn];

        // 4 Pill Tabs
        let tab_names = ["Chính", "Aimbot", "Tướng", "Cài đặt"];
        for (i, tname) in tab_names.iter().enumerate() {
            let tb: *mut Object = msg_send![class!(UIButton), buttonWithType: 1isize];
            let _: () = msg_send![tb, setFrame: CGRect { origin: CGPoint { x: 10.0 + (i as f64) * 80.0, y: 50.0 }, size: CGSize { width: 76.0, height: 30.0 } }];
            let _: () = msg_send![tb, setTag: i as isize];
            let _: () = msg_send![tb, setTitle: nsstr(tname) forState: 0usize];
            let tbl: *mut Object = msg_send![tb, titleLabel];
            let _: () = msg_send![tbl, setFont: font(11.5, true)];
            let tl: *mut Object = msg_send![tb, layer];
            let _: () = msg_send![tl, setCornerRadius: 8.0f64];
            let _: () = msg_send![tb, addTarget: handler action: sel!(selectTab:) forControlEvents: 64usize];
            let _: () = msg_send![panel, addSubview: tb];
            TAB_BTNS[i] = tb;

            let page: *mut Object = msg_send![class!(UIScrollView), alloc];
            let page: *mut Object = msg_send![page, initWithFrame: CGRect { origin: CGPoint { x: 8.0, y: 88.0 }, size: CGSize { width: 320.0, height: panel_h - 96.0 } }];
            let _: () = msg_send![page, setContentSize: CGSize { width: 320.0, height: 310.0 }];
            let _: () = msg_send![page, setShowsVerticalScrollIndicator: NO];
            let _: () = msg_send![page, setHidden: if i == 0 { NO } else { YES }];
            let _: () = msg_send![panel, addSubview: page];
            TAB_PAGES[i] = page;
        }

        // Tab 0: Chức năng chính
        make_switch_card(TAB_PAGES[0], 4.0, 101, handler);
        make_switch_card(TAB_PAGES[0], 52.0, 102, handler);
        make_switch_card(TAB_PAGES[0], 100.0, 103, handler);
        make_switch_card(TAB_PAGES[0], 148.0, 105, handler);
        make_slider_card(TAB_PAGES[0], 196.0, 401, "Góc Camera (Zoom)", 0.0, 20.0, handler);

        // Tab 1: Aimbot
        make_switch_card(TAB_PAGES[1], 4.0, 201, handler);
        make_switch_card(TAB_PAGES[1], 52.0, 202, handler);
        make_switch_card(TAB_PAGES[1], 100.0, 203, handler);
        make_switch_card(TAB_PAGES[1], 148.0, 204, handler);
        make_slider_card(TAB_PAGES[1], 196.0, 402, "Độ lệch Aim", 0.0, 100.0, handler);

        // Tab 2: Auto Tướng
        make_switch_card(TAB_PAGES[2], 4.0, 301, handler);
        make_switch_card(TAB_PAGES[2], 52.0, 302, handler);
        make_switch_card(TAB_PAGES[2], 100.0, 303, handler);
        make_switch_card(TAB_PAGES[2], 148.0, 304, handler);
        make_switch_card(TAB_PAGES[2], 196.0, 305, handler);

        // Tab 3: Cài đặt
        make_switch_card(TAB_PAGES[3], 4.0, 104, handler);
        let rbtn: *mut Object = msg_send![class!(UIButton), buttonWithType: 1isize];
        let _: () = msg_send![rbtn, setFrame: CGRect { origin: CGPoint { x: 8.0, y: 52.0 }, size: CGSize { width: 304.0, height: 42.0 } }];
        let _: () = msg_send![rbtn, setTitle: nsstr("Bậc Rank: Chiến Tướng") forState: 0usize];
        let _: () = msg_send![rbtn, setBackgroundColor: rgba(0.10, 0.11, 0.15, 0.96)];
        let _: () = msg_send![rbtn, setTitleColor: rgba(0.98, 0.78, 0.18, 1.0) forState: 0usize];
        let rbl: *mut Object = msg_send![rbtn, titleLabel];
        let _: () = msg_send![rbl, setFont: font(13.0, true)];
        let rl: *mut Object = msg_send![rbtn, layer];
        let _: () = msg_send![rl, setCornerRadius: 11.0f64];
        let _: () = msg_send![rbtn, addTarget: handler action: sel!(cycleRank:) forControlEvents: 64usize];
        let _: () = msg_send![TAB_PAGES[3], addSubview: rbtn];
        RANK_BTN = rbtn;
        make_switch_card(TAB_PAGES[3], 100.0, 501, handler);

        act_select_tab(&*handler, sel!(selectTab:), TAB_BTNS[0]);
        let _: () = msg_send![root_view, addSubview: panel];
        PANEL_VIEW = panel;
    }
}
