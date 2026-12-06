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
static mut SECURE_TF: *mut Object = std::ptr::null_mut();
static mut BUBBLE_BTN: *mut Object = std::ptr::null_mut();
static mut AIM_BUBBLE_BTN: *mut Object = std::ptr::null_mut();
static mut PANEL_VIEW: *mut Object = std::ptr::null_mut();
static mut HIDE_BTN: *mut Object = std::ptr::null_mut();
static mut FPS_BTN: *mut Object = std::ptr::null_mut();
static mut RANK_BTN: *mut Object = std::ptr::null_mut();
static mut STATUS_LBL: *mut Object = std::ptr::null_mut();
static mut PAGE_TITLE_LBL: *mut Object = std::ptr::null_mut();
static mut CAM_VAL_LBL: *mut Object = std::ptr::null_mut();
static mut KHOANG_CACH_VAL_LBL: *mut Object = std::ptr::null_mut();
static mut AIM_VAL_LBL: *mut Object = std::ptr::null_mut();
static mut TAB_PAGES: [*mut Object; 6] = [std::ptr::null_mut(); 6];
static mut TAB_BTNS: [*mut Object; 6] = [std::ptr::null_mut(); 6];
static mut TAB_ACCENTS: [*mut Object; 6] = [std::ptr::null_mut(); 6];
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
#[repr(C)]
#[derive(Copy, Clone)]
struct UIEdgeInsets {
    top: f64,
    left: f64,
    bottom: f64,
    right: f64,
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

unsafe fn sf_icon(name: &str, size: f64) -> *mut Object {
    let cfg: *mut Object = msg_send![
        class!(UIImageSymbolConfiguration),
        configurationWithPointSize: size weight: 6isize
    ];
    let img: *mut Object = msg_send![
        class!(UIImage),
        systemImageNamed: nsstr(name) withConfiguration: cfg
    ];
    if !img.is_null() {
        let templ: *mut Object = msg_send![img, imageWithRenderingMode: 2isize];
        return templ;
    }
    std::ptr::null_mut()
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

extern "C" fn rvc_supported_orientations(_this: &Object, _cmd: Sel) -> usize {
    24usize // UIInterfaceOrientationMaskLandscape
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

fn switch_meta(
    tag: isize,
) -> Option<(
    &'static std::sync::atomic::AtomicBool,
    &'static str,
    &'static str,
    &'static str,
)> {
    match tag {
        101 => Some((&HACK_MAP, "HackMap", "Hack Map", "eye.fill")),
        102 => Some((&COOLDOWN_SHOW, "showcd", "Hiện hồi chiêu địch", "timer")),
        103 => Some((&MOD_VIP10, "TDVip", "Mod VIP 10", "crown.fill")),
        104 => Some((&MOD_RANK, "TDRankEnabled", "Mod Rank", "rosette")),
        105 => Some((&MOD_SKIN, "ModSkin", "Mod Skin", "sparkles")),
        106 => Some((&COOLDOWN_STYLE_2, "TDCooldownStyle", "Hồi chiêu Style 2", "clock.badge.checkmark")),
        107 => Some((&ENEMY_HP, "EnemyHP", "Hiện máu địch", "heart.fill")),
        108 => Some((&CHECK_PROFILE, "TDCheckProfile", "Check Profile ẩn", "person.crop.circle.badge.checkmark")),
        109 => Some((&FAKE_NAME, "TDFakeNameEnabled", "Fake Name", "theatermasks.fill")),
        110 => Some((&MOD_TOP, "TDTopEnabled", "Mod Top Hero", "trophy.fill")),
        111 => Some((&MOD_KILL, "TDKillEnabled", "Mod Hiệu ứng Kill", "burst.fill")),
        112 => Some((&MOD_BUTTON, "TDButtonEnabled", "Mod Nút bấm", "circle.grid.2x2.fill")),
        113 => Some((&MOD_MINION, "TDMinionEnabled", "Mod Lính", "figure.walk")),
        201 => Some((&AIM_BUBBLE_VISIBLE, "TDAimVisible", "Hiện nút Aim nổi", "scope")),
        202 => Some((&AIM_SKILL_1, "AimSkill1", "Aim Skill 1", "1.circle.fill")),
        203 => Some((&AIM_SKILL_2, "AimSkill2", "Aim Skill 2", "2.circle.fill")),
        204 => Some((&AIM_SKILL_3, "AimSkill3", "Aim Skill 3", "3.circle.fill")),
        301 => Some((&AUTO_FLO, "MER.Florentino.Enabled", "Auto múa Florentino", "bolt.fill")),
        302 => Some((&AUTO_BIJAN, "MER438.bijan.drive", "Auto lái Bijan", "steeringwheel")),
        303 => Some((&AUTO_EDRAS, "MER.Edras.Enabled", "Macro Edras", "flame.fill")),
        304 => Some((&ELANDOR_PREDICT, "MER438.elandor.predict", "Eland'orr Dự đoán", "location.north.fill")),
        305 => Some((&ELANDOR_CIRCLE, "MER438.elandor.circle", "Eland'orr Vòng bướm", "circle.dashed")),
        306 => Some((&AUTO_TRUNG_TRI, "AutoTrungTri", "Auto Trừng Trị", "bolt.circle.fill")),
        307 => Some((&TT_BUA, "TTBua", "Trừng Trị Bùa", "flame")),
        308 => Some((&TT_BOSS, "TTBosst", "Trừng Trị Rồng/Caesar", "shield.lefthalf.filled")),
        309 => Some((&AUTO_BOC_PHA, "AutoBocPha", "Auto Bộc Phá", "sparkles")),
        310 => Some((&AUTO_BANG_SUONG, "AutoBangsuong", "Auto Băng Sương", "snowflake")),
        311 => Some((&AUTO_EQUIP, "TDAutoEquipment", "Lên / Đổi đồ nhanh", "bag.fill")),
        312 => Some((&FIX_3Y, "fix3y", "Fix 3Y", "hand.tap.fill")),
        501 => Some((&MUSIC_ENABLED, "Music.function.music", "Âm thanh Menu", "music.note")),
        502 => Some((&CAPTURE_SHIELD, "TDCaptureShield", "Chống lộ khi quay", "eye.slash.fill")),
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
        "Waiting Unity...".to_string()
    } else {
        format!("Hook {}/{} • Inl {}", inst, att, inl)
    };
    let col = if inl > 0 {
        rgba(0.25, 0.90, 0.52, 1.0)
    } else if inst > 0 {
        rgba(0.98, 0.78, 0.18, 1.0)
    } else {
        rgba(0.60, 0.64, 0.72, 1.0)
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
        let titles = ["MAIN", "AIMBOT", "MODSKIN", "AUTO", "MACRO", "FUNCTION"];
        if !PAGE_TITLE_LBL.is_null() && (idx as usize) < titles.len() {
            let _: () = msg_send![PAGE_TITLE_LBL, setText: nsstr(titles[idx as usize])];
        }
        for i in 0..6usize {
            let active = i as isize == idx;
            if !TAB_PAGES[i].is_null() {
                let _: () = msg_send![TAB_PAGES[i], setHidden: if active { NO } else { YES }];
            }
            if !TAB_BTNS[i].is_null() {
                let bg = if active {
                    rgba(0.95, 0.72, 0.06, 0.16)
                } else {
                    rgba(0.0, 0.0, 0.0, 0.0)
                };
                let fg = if active {
                    rgba(0.98, 0.78, 0.18, 1.0)
                } else {
                    rgba(0.68, 0.71, 0.78, 1.0)
                };
                let _: () = msg_send![TAB_BTNS[i], setBackgroundColor: bg];
                let _: () = msg_send![TAB_BTNS[i], setTitleColor: fg forState: 0usize];
                let _: () = msg_send![TAB_BTNS[i], setTintColor: fg];
            }
            if !TAB_ACCENTS[i].is_null() {
                let _: () = msg_send![TAB_ACCENTS[i], setHidden: if active { NO } else { YES }];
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
            let _: () = msg_send![FPS_BTN, setTitle: nsstr(&format!("{} FPS", next)) forState: 0usize];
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
        if let Some((atom, key, _label, _icon)) = switch_meta(tag) {
            let is_on: BOOL = msg_send![sender, isOn];
            let next = is_on == YES;
            atom.store(next, Ordering::Relaxed);
            save_bool(key, next);
            if tag == 201 && !AIM_BUBBLE_BTN.is_null() {
                let _: () = msg_send![AIM_BUBBLE_BTN, setHidden: if next { NO } else { YES }];
            } else if tag == 502 && !SECURE_TF.is_null() {
                let _: () = msg_send![SECURE_TF, setSecureTextEntry: if next { YES } else { NO }];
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
            403 => {
                f32_store(&KHOANG_CACH_BITS, val);
                if !KHOANG_CACH_VAL_LBL.is_null() {
                    let _: () = msg_send![KHOANG_CACH_VAL_LBL, setText: nsstr(&format!("{:.0}", val))];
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
            403 => {
                f32_store(&KHOANG_CACH_BITS, val);
                save_float("KhoangCach", val);
            }
            _ => {}
        }
    }
}

extern "C" fn tf_should_begin_editing(_this: &Object, _cmd: Sel, _tf: *mut Object) -> BOOL {
    NO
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
        decl.add_method(
            sel!(textFieldShouldBeginEditing:),
            tf_should_begin_editing as extern "C" fn(&Object, Sel, *mut Object) -> BOOL,
        );
        decl.register();
    });
}

unsafe fn make_td_row(page: *mut Object, y: f64, width: f64, tag: isize, handler: *mut Object) {
    if let Some((atom, _key, label, icon_name)) = switch_meta(tag) {
        let on = atom.load(Ordering::Relaxed);
        let row: *mut Object = msg_send![class!(UIView), alloc];
        let row: *mut Object = msg_send![row, initWithFrame: CGRect { origin: CGPoint { x: 0.0, y }, size: CGSize { width, height: 42.0 } }];
        let _: () = msg_send![row, setBackgroundColor: rgba(0.11, 0.125, 0.17, 0.92)];
        let rl: *mut Object = msg_send![row, layer];
        let _: () = msg_send![rl, setCornerRadius: 11.0f64];
        let _: () = msg_send![rl, setBorderWidth: 0.6f64];
        let bc: *mut Object = rgba(1.0, 1.0, 1.0, 0.08);
        let bc_cg: *mut c_void = msg_send![bc, CGColor];
        let _: () = msg_send![rl, setBorderColor: bc_cg];

        let icon_img = sf_icon(icon_name, 14.0);
        if !icon_img.is_null() {
            let iv: *mut Object = msg_send![class!(UIImageView), alloc];
            let iv: *mut Object = msg_send![iv, initWithFrame: CGRect { origin: CGPoint { x: 12.0, y: 12.0 }, size: CGSize { width: 18.0, height: 18.0 } }];
            let _: () = msg_send![iv, setImage: icon_img];
            let _: () = msg_send![iv, setContentMode: 1isize];
            let _: () = msg_send![iv, setTintColor: rgba(0.98, 0.78, 0.18, 1.0)];
            let _: () = msg_send![row, addSubview: iv];
        }

        let lbl: *mut Object = msg_send![class!(UILabel), alloc];
        let lbl: *mut Object = msg_send![lbl, initWithFrame: CGRect { origin: CGPoint { x: 38.0, y: 0.0 }, size: CGSize { width: width - 102.0, height: 42.0 } }];
        let _: () = msg_send![lbl, setText: nsstr(label)];
        let _: () = msg_send![lbl, setTextColor: rgba(0.95, 0.96, 0.98, 1.0)];
        let _: () = msg_send![lbl, setFont: font(13.0, true)];
        let _: () = msg_send![row, addSubview: lbl];

        let sw: *mut Object = msg_send![class!(UISwitch), alloc];
        let sw: *mut Object = msg_send![sw, initWithFrame: CGRect { origin: CGPoint { x: width - 60.0, y: 5.5 }, size: CGSize { width: 51.0, height: 31.0 } }];
        let _: () = msg_send![sw, setTag: tag];
        let _: () = msg_send![sw, setOn: if on { YES } else { NO } animated: NO];
        let _: () = msg_send![sw, setOnTintColor: rgba(0.92, 0.70, 0.03, 1.0)];
        let _: () = msg_send![sw, addTarget: handler action: sel!(switchChanged:) forControlEvents: 4096usize];
        let _: () = msg_send![row, addSubview: sw];

        let _: () = msg_send![page, addSubview: row];
    }
}

unsafe fn make_td_slider(
    page: *mut Object,
    y: f64,
    width: f64,
    tag: isize,
    title: &str,
    min: f32,
    max: f32,
    handler: *mut Object,
) {
    let row: *mut Object = msg_send![class!(UIView), alloc];
    let row: *mut Object = msg_send![row, initWithFrame: CGRect { origin: CGPoint { x: 0.0, y }, size: CGSize { width, height: 60.0 } }];
    let _: () = msg_send![row, setBackgroundColor: rgba(0.11, 0.125, 0.17, 0.92)];
    let rl: *mut Object = msg_send![row, layer];
    let _: () = msg_send![rl, setCornerRadius: 11.0f64];
    let _: () = msg_send![rl, setBorderWidth: 0.6f64];
    let bc: *mut Object = rgba(1.0, 1.0, 1.0, 0.08);
    let bc_cg: *mut c_void = msg_send![bc, CGColor];
    let _: () = msg_send![rl, setBorderColor: bc_cg];

    let lbl: *mut Object = msg_send![class!(UILabel), alloc];
    let lbl: *mut Object = msg_send![lbl, initWithFrame: CGRect { origin: CGPoint { x: 12.0, y: 6.0 }, size: CGSize { width: width - 90.0, height: 18.0 } }];
    let _: () = msg_send![lbl, setText: nsstr(title)];
    let _: () = msg_send![lbl, setTextColor: rgba(0.92, 0.94, 0.97, 1.0)];
    let _: () = msg_send![lbl, setFont: font(12.5, true)];
    let _: () = msg_send![row, addSubview: lbl];

    let init_val = match tag {
        401 => f32_load(&CAMERA_HEIGHT_BITS),
        402 => f32_load(&DO_LECH_AIM_BITS),
        403 => f32_load(&KHOANG_CACH_BITS),
        _ => min,
    };
    let val_txt = match tag {
        401 => format!("{:.2}x", 1.0 + (init_val / 20.0).clamp(0.0, 1.5)),
        403 => format!("{:.0}", init_val),
        _ => format!("{:.0}%", init_val),
    };
    let vlbl: *mut Object = msg_send![class!(UILabel), alloc];
    let vlbl: *mut Object = msg_send![vlbl, initWithFrame: CGRect { origin: CGPoint { x: width - 78.0, y: 6.0 }, size: CGSize { width: 66.0, height: 18.0 } }];
    let _: () = msg_send![vlbl, setText: nsstr(&val_txt)];
    let _: () = msg_send![vlbl, setTextAlignment: 2isize];
    let _: () = msg_send![vlbl, setTextColor: rgba(0.98, 0.78, 0.18, 1.0)];
    let _: () = msg_send![vlbl, setFont: font(12.5, true)];
    let _: () = msg_send![row, addSubview: vlbl];
    if tag == 401 {
        CAM_VAL_LBL = vlbl;
    } else if tag == 402 {
        AIM_VAL_LBL = vlbl;
    } else if tag == 403 {
        KHOANG_CACH_VAL_LBL = vlbl;
    }

    let sld: *mut Object = msg_send![class!(UISlider), alloc];
    let sld: *mut Object = msg_send![sld, initWithFrame: CGRect { origin: CGPoint { x: 12.0, y: 27.0 }, size: CGSize { width: width - 24.0, height: 26.0 } }];
    let _: () = msg_send![sld, setTag: tag];
    let _: () = msg_send![sld, setMinimumValue: min];
    let _: () = msg_send![sld, setMaximumValue: max];
    let _: () = msg_send![sld, setValue: init_val animated: NO];
    let _: () = msg_send![sld, setMinimumTrackTintColor: rgba(0.92, 0.70, 0.03, 1.0)];
    let _: () = msg_send![sld, setMaximumTrackTintColor: rgba(0.24, 0.26, 0.34, 1.0)];
    let _: () = msg_send![sld, addTarget: handler action: sel!(sliderChanged:) forControlEvents: 4096usize];
    let _: () = msg_send![sld, addTarget: handler action: sel!(sliderCommit:) forControlEvents: 64usize | 128usize | 256usize];
    let _: () = msg_send![row, addSubview: sld];

    let _: () = msg_send![page, addSubview: row];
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

        // TDCaptureShield: UITextField secureTextEntry canvas ẩn menu khi quay/chụp màn hình
        let tf: *mut Object = msg_send![class!(UITextField), alloc];
        let tf: *mut Object = msg_send![tf, initWithFrame: bounds];
        let _: () = msg_send![tf, setBackgroundColor: clear];
        let _: () = msg_send![tf, setUserInteractionEnabled: YES];
        let _: () = msg_send![tf, setDelegate: handler];
        let _: () = msg_send![tf, setSecureTextEntry: if CAPTURE_SHIELD.load(Ordering::Relaxed) { YES } else { NO }];
        let _: () = msg_send![root_view, addSubview: tf];
        SECURE_TF = tf;
        let tf_subs: *mut Object = msg_send![tf, subviews];
        let tf_sub_cnt: usize = msg_send![tf_subs, count];
        let ui_host: *mut Object = if tf_sub_cnt > 0 {
            let first: *mut Object = msg_send![tf_subs, objectAtIndex: 0usize];
            let _: () = msg_send![first, setUserInteractionEnabled: YES];
            first
        } else {
            root_view
        };

        // Nút nổi TDMenuButton kiểu Tumadam
        let bubble: *mut Object = msg_send![class!(UIButton), buttonWithType: 1isize];
        let _: () = msg_send![bubble, setFrame: CGRect { origin: CGPoint { x: 22.0, y: 86.0 }, size: CGSize { width: 46.0, height: 46.0 } }];
        let _: () = msg_send![bubble, setTitle: nsstr("KZ") forState: 0usize];
        let _: () = msg_send![bubble, setBackgroundColor: rgba(0.06, 0.07, 0.10, 0.94)];
        let _: () = msg_send![bubble, setTitleColor: rgba(0.98, 0.78, 0.18, 1.0) forState: 0usize];
        let blbl: *mut Object = msg_send![bubble, titleLabel];
        let _: () = msg_send![blbl, setFont: font(15.0, true)];
        let b_layer: *mut Object = msg_send![bubble, layer];
        let _: () = msg_send![b_layer, setCornerRadius: 23.0f64];
        let _: () = msg_send![b_layer, setBorderWidth: 1.8f64];
        let gcol: *mut Object = rgba(0.95, 0.72, 0.06, 0.92);
        let gcg: *mut c_void = msg_send![gcol, CGColor];
        let _: () = msg_send![b_layer, setBorderColor: gcg];
        let _: () = msg_send![b_layer, setDrawsAsynchronously: YES];
        let _: () = msg_send![bubble, addTarget: handler action: sel!(toggleMenu:) forControlEvents: 64usize];
        let pan1: *mut Object = msg_send![class!(UIPanGestureRecognizer), alloc];
        let pan1: *mut Object = msg_send![pan1, initWithTarget: handler action: sel!(dragView:)];
        let _: () = msg_send![bubble, addGestureRecognizer: pan1];
        let _: () = msg_send![ui_host, addSubview: bubble];
        BUBBLE_BTN = bubble;

        // Nút Aim nổi
        let aim_b: *mut Object = msg_send![class!(UIButton), buttonWithType: 1isize];
        let _: () = msg_send![aim_b, setFrame: CGRect { origin: CGPoint { x: 23.0, y: 144.0 }, size: CGSize { width: 44.0, height: 44.0 } }];
        let aim_ic = sf_icon("scope", 18.0);
        if !aim_ic.is_null() {
            let _: () = msg_send![aim_b, setImage: aim_ic forState: 0usize];
            let _: () = msg_send![aim_b, setTintColor: rgba(1.0, 1.0, 1.0, 1.0)];
        } else {
            let _: () = msg_send![aim_b, setTitle: nsstr("AIM") forState: 0usize];
        }
        let _: () = msg_send![aim_b, setBackgroundColor: rgba(0.82, 0.14, 0.16, 0.92)];
        let ab_layer: *mut Object = msg_send![aim_b, layer];
        let _: () = msg_send![ab_layer, setCornerRadius: 22.0f64];
        let _: () = msg_send![ab_layer, setDrawsAsynchronously: YES];
        let _: () = msg_send![aim_b, setHidden: if AIM_BUBBLE_VISIBLE.load(Ordering::Relaxed) { NO } else { YES }];
        let pan2: *mut Object = msg_send![class!(UIPanGestureRecognizer), alloc];
        let pan2: *mut Object = msg_send![pan2, initWithTarget: handler action: sel!(dragView:)];
        let _: () = msg_send![aim_b, addGestureRecognizer: pan2];
        let _: () = msg_send![ui_host, addSubview: aim_b];
        AIM_BUBBLE_BTN = aim_b;

        // Bảng Dashboard Ngang kiểu Tumadam (540 x 316, tự co trên màn nhỏ)
        let land_w = bounds.size.width.max(bounds.size.height);
        let land_h = bounds.size.width.min(bounds.size.height);
        let panel_w = (land_w - 40.0).clamp(440.0, 548.0);
        let panel_h = (land_h - 32.0).clamp(272.0, 322.0);
        let px = ((land_w - panel_w) * 0.5).max(16.0);
        let py = ((land_h - panel_h) * 0.5).max(12.0);

        let panel: *mut Object = msg_send![class!(UIView), alloc];
        let panel: *mut Object = msg_send![panel, initWithFrame: CGRect { origin: CGPoint { x: px, y: py }, size: CGSize { width: panel_w, height: panel_h } }];
        let _: () = msg_send![panel, setBackgroundColor: rgba(0.055, 0.063, 0.088, 0.94)];
        let p_layer: *mut Object = msg_send![panel, layer];
        let _: () = msg_send![p_layer, setCornerRadius: 18.0f64];
        let _: () = msg_send![p_layer, setBorderWidth: 1.0f64];
        let border_col: *mut Object = rgba(1.0, 1.0, 1.0, 0.14);
        let cg_col: *mut c_void = msg_send![border_col, CGColor];
        let _: () = msg_send![p_layer, setBorderColor: cg_col];
        let _: () = msg_send![p_layer, setDrawsAsynchronously: YES];
        let _: () = msg_send![p_layer, setMasksToBounds: YES];
        let _: () = msg_send![panel, setHidden: YES];

        let pan3: *mut Object = msg_send![class!(UIPanGestureRecognizer), alloc];
        let pan3: *mut Object = msg_send![pan3, initWithTarget: handler action: sel!(dragView:)];
        let _: () = msg_send![panel, addGestureRecognizer: pan3];

        // Sidebar bên trái (134pt) giống Tumadam
        let side_w = 134.0;
        let sidebar: *mut Object = msg_send![class!(UIView), alloc];
        let sidebar: *mut Object = msg_send![sidebar, initWithFrame: CGRect { origin: CGPoint { x: 0.0, y: 0.0 }, size: CGSize { width: side_w, height: panel_h } }];
        let _: () = msg_send![sidebar, setBackgroundColor: rgba(0.04, 0.045, 0.065, 0.98)];
        let _: () = msg_send![panel, addSubview: sidebar];

        let sep_v: *mut Object = msg_send![class!(UIView), alloc];
        let sep_v: *mut Object = msg_send![sep_v, initWithFrame: CGRect { origin: CGPoint { x: side_w, y: 0.0 }, size: CGSize { width: 1.0, height: panel_h } }];
        let _: () = msg_send![sep_v, setBackgroundColor: rgba(1.0, 1.0, 1.0, 0.08)];
        let _: () = msg_send![panel, addSubview: sep_v];

        let brand: *mut Object = msg_send![class!(UILabel), alloc];
        let brand: *mut Object = msg_send![brand, initWithFrame: CGRect { origin: CGPoint { x: 14.0, y: 12.0 }, size: CGSize { width: side_w - 20.0, height: 20.0 } }];
        let _: () = msg_send![brand, setText: nsstr("KAIZZZ")];
        let _: () = msg_send![brand, setTextColor: rgba(0.98, 0.78, 0.18, 1.0)];
        let _: () = msg_send![brand, setFont: font(15.5, true)];
        let _: () = msg_send![sidebar, addSubview: brand];

        let st_lbl: *mut Object = msg_send![class!(UILabel), alloc];
        let st_lbl: *mut Object = msg_send![st_lbl, initWithFrame: CGRect { origin: CGPoint { x: 14.0, y: 31.0 }, size: CGSize { width: side_w - 18.0, height: 14.0 } }];
        let _: () = msg_send![st_lbl, setFont: font(10.0, true)];
        let _: () = msg_send![sidebar, addSubview: st_lbl];
        STATUS_LBL = st_lbl;
        refresh_status_label();

        // 6 Tab Sidebar kiểu Tumadam: MAIN, AIMBOT, MODSKIN, AUTO, MACRO, FUNCTION
        let tabs = [
            ("MAIN", "house.fill"),
            ("AIMBOT", "scope"),
            ("MODSKIN", "sparkles"),
            ("AUTO", "arrow.triangle.2.circlepath"),
            ("MACRO", "bolt.fill"),
            ("FUNCTION", "gearshape.fill"),
        ];
        let content_x = side_w + 12.0;
        let content_w = panel_w - content_x - 12.0;

        for (i, (tname, icon_name)) in tabs.iter().enumerate() {
            let y = 54.0 + (i as f64) * 38.0;
            let tb: *mut Object = msg_send![class!(UIButton), buttonWithType: 1isize];
            let _: () = msg_send![tb, setFrame: CGRect { origin: CGPoint { x: 8.0, y }, size: CGSize { width: side_w - 16.0, height: 34.0 } }];
            let _: () = msg_send![tb, setTag: i as isize];
            let _: () = msg_send![tb, setTitle: nsstr(&format!("  {}", tname)) forState: 0usize];
            let _: () = msg_send![tb, setContentHorizontalAlignment: 1isize]; // Left
            let _: () = msg_send![tb, setContentEdgeInsets: UIEdgeInsets { top: 0.0, left: 10.0, bottom: 0.0, right: 6.0 }];
            let ic = sf_icon(icon_name, 13.0);
            if !ic.is_null() {
                let _: () = msg_send![tb, setImage: ic forState: 0usize];
            }
            let tbl: *mut Object = msg_send![tb, titleLabel];
            let _: () = msg_send![tbl, setFont: font(11.5, true)];
            let tl: *mut Object = msg_send![tb, layer];
            let _: () = msg_send![tl, setCornerRadius: 9.0f64];
            let _: () = msg_send![tb, addTarget: handler action: sel!(selectTab:) forControlEvents: 64usize];
            let _: () = msg_send![sidebar, addSubview: tb];
            TAB_BTNS[i] = tb;

            let bar: *mut Object = msg_send![class!(UIView), alloc];
            let bar: *mut Object = msg_send![bar, initWithFrame: CGRect { origin: CGPoint { x: 0.0, y: 7.0 }, size: CGSize { width: 3.0, height: 20.0 } }];
            let _: () = msg_send![bar, setBackgroundColor: rgba(0.98, 0.78, 0.18, 1.0)];
            let bl: *mut Object = msg_send![bar, layer];
            let _: () = msg_send![bl, setCornerRadius: 1.5f64];
            let _: () = msg_send![tb, addSubview: bar];
            TAB_ACCENTS[i] = bar;

            let page: *mut Object = msg_send![class!(UIScrollView), alloc];
            let page: *mut Object = msg_send![page, initWithFrame: CGRect { origin: CGPoint { x: content_x, y: 52.0 }, size: CGSize { width: content_w, height: panel_h - 62.0 } }];
            let _: () = msg_send![page, setContentSize: CGSize { width: content_w, height: 270.0 }];
            let _: () = msg_send![page, setShowsVerticalScrollIndicator: NO];
            let _: () = msg_send![page, setHidden: if i == 0 { NO } else { YES }];
            let _: () = msg_send![panel, addSubview: page];
            TAB_PAGES[i] = page;
        }

        // Top Bar phía trên Content (Title + HIDE HACK + FPS + X)
        let ptitle: *mut Object = msg_send![class!(UILabel), alloc];
        let ptitle: *mut Object = msg_send![ptitle, initWithFrame: CGRect { origin: CGPoint { x: content_x, y: 12.0 }, size: CGSize { width: 110.0, height: 26.0 } }];
        let _: () = msg_send![ptitle, setText: nsstr("MAIN")];
        let _: () = msg_send![ptitle, setTextColor: rgba(0.96, 0.97, 0.99, 1.0)];
        let _: () = msg_send![ptitle, setFont: font(14.5, true)];
        let _: () = msg_send![panel, addSubview: ptitle];
        PAGE_TITLE_LBL = ptitle;

        let sep_h: *mut Object = msg_send![class!(UIView), alloc];
        let sep_h: *mut Object = msg_send![sep_h, initWithFrame: CGRect { origin: CGPoint { x: content_x, y: 44.0 }, size: CGSize { width: content_w, height: 1.0 } }];
        let _: () = msg_send![sep_h, setBackgroundColor: rgba(1.0, 1.0, 1.0, 0.08)];
        let _: () = msg_send![panel, addSubview: sep_h];

        let close_x = panel_w - 38.0;
        let close_btn: *mut Object = msg_send![class!(UIButton), buttonWithType: 1isize];
        let _: () = msg_send![close_btn, setFrame: CGRect { origin: CGPoint { x: close_x, y: 11.0 }, size: CGSize { width: 26.0, height: 26.0 } }];
        let x_ic = sf_icon("xmark", 12.0);
        if !x_ic.is_null() {
            let _: () = msg_send![close_btn, setImage: x_ic forState: 0usize];
            let _: () = msg_send![close_btn, setTintColor: rgba(1.0, 1.0, 1.0, 1.0)];
        } else {
            let _: () = msg_send![close_btn, setTitle: nsstr("X") forState: 0usize];
        }
        let _: () = msg_send![close_btn, setBackgroundColor: rgba(0.45, 0.14, 0.16, 0.95)];
        let cl: *mut Object = msg_send![close_btn, layer];
        let _: () = msg_send![cl, setCornerRadius: 13.0f64];
        let _: () = msg_send![close_btn, addTarget: handler action: sel!(toggleMenu:) forControlEvents: 64usize];
        let _: () = msg_send![panel, addSubview: close_btn];

        let fps_btn: *mut Object = msg_send![class!(UIButton), buttonWithType: 1isize];
        let _: () = msg_send![fps_btn, setFrame: CGRect { origin: CGPoint { x: close_x - 66.0, y: 11.0 }, size: CGSize { width: 60.0, height: 26.0 } }];
        let _: () = msg_send![fps_btn, setTitle: nsstr("60 FPS") forState: 0usize];
        let _: () = msg_send![fps_btn, setBackgroundColor: rgba(0.12, 0.135, 0.18, 1.0)];
        let _: () = msg_send![fps_btn, setTitleColor: rgba(0.95, 0.96, 0.98, 1.0) forState: 0usize];
        let fbl: *mut Object = msg_send![fps_btn, titleLabel];
        let _: () = msg_send![fbl, setFont: font(10.5, true)];
        let fl: *mut Object = msg_send![fps_btn, layer];
        let _: () = msg_send![fl, setCornerRadius: 8.0f64];
        let _: () = msg_send![fps_btn, addTarget: handler action: sel!(cycleFps:) forControlEvents: 64usize];
        let _: () = msg_send![panel, addSubview: fps_btn];
        FPS_BTN = fps_btn;

        let hide_btn: *mut Object = msg_send![class!(UIButton), buttonWithType: 1isize];
        let _: () = msg_send![hide_btn, setFrame: CGRect { origin: CGPoint { x: close_x - 178.0, y: 11.0 }, size: CGSize { width: 106.0, height: 26.0 } }];
        let _: () = msg_send![hide_btn, setTitle: nsstr(if HIDE_HACK.load(Ordering::Relaxed) { "HIDE HACK: ON" } else { "HIDE HACK: OFF" }) forState: 0usize];
        let _: () = msg_send![hide_btn, setBackgroundColor: rgba(0.12, 0.135, 0.18, 1.0)];
        let _: () = msg_send![hide_btn, setTitleColor: rgba(0.98, 0.78, 0.18, 1.0) forState: 0usize];
        let hbl: *mut Object = msg_send![hide_btn, titleLabel];
        let _: () = msg_send![hbl, setFont: font(10.0, true)];
        let hl: *mut Object = msg_send![hide_btn, layer];
        let _: () = msg_send![hl, setCornerRadius: 8.0f64];
        let _: () = msg_send![hide_btn, addTarget: handler action: sel!(toggleHide:) forControlEvents: 64usize];
        let _: () = msg_send![panel, addSubview: hide_btn];
        HIDE_BTN = hide_btn;

        // Tab 0: MAIN
        make_td_row(TAB_PAGES[0], 0.0, content_w, 101, handler);
        make_td_row(TAB_PAGES[0], 48.0, content_w, 102, handler);
        make_td_row(TAB_PAGES[0], 96.0, content_w, 106, handler);
        make_td_row(TAB_PAGES[0], 144.0, content_w, 107, handler);
        make_td_row(TAB_PAGES[0], 192.0, content_w, 108, handler);
        make_td_row(TAB_PAGES[0], 240.0, content_w, 109, handler);
        make_td_slider(TAB_PAGES[0], 288.0, content_w, 401, "Cam Xa (CameraHeight)", 0.0, 20.0, handler);
        make_td_slider(TAB_PAGES[0], 354.0, content_w, 403, "Khoảng cách (KhoangCach)", 0.0, 100.0, handler);
        let _: () = msg_send![TAB_PAGES[0], setContentSize: CGSize { width: content_w, height: 430.0 }];

        // Tab 1: AIMBOT
        make_td_row(TAB_PAGES[1], 0.0, content_w, 201, handler);
        make_td_row(TAB_PAGES[1], 48.0, content_w, 202, handler);
        make_td_row(TAB_PAGES[1], 96.0, content_w, 203, handler);
        make_td_row(TAB_PAGES[1], 144.0, content_w, 204, handler);
        make_td_slider(TAB_PAGES[1], 192.0, content_w, 402, "Độ lệch Aim (DoLechAim)", 0.0, 100.0, handler);
        let _: () = msg_send![TAB_PAGES[1], setContentSize: CGSize { width: content_w, height: 270.0 }];

        // Tab 2: MODSKIN
        make_td_row(TAB_PAGES[2], 0.0, content_w, 105, handler);
        make_td_row(TAB_PAGES[2], 48.0, content_w, 103, handler);
        make_td_row(TAB_PAGES[2], 96.0, content_w, 104, handler);
        let rbtn: *mut Object = msg_send![class!(UIButton), buttonWithType: 1isize];
        let _: () = msg_send![rbtn, setFrame: CGRect { origin: CGPoint { x: 0.0, y: 144.0 }, size: CGSize { width: content_w, height: 42.0 } }];
        let _: () = msg_send![rbtn, setTitle: nsstr("Bậc Rank: Chiến Tướng") forState: 0usize];
        let _: () = msg_send![rbtn, setBackgroundColor: rgba(0.11, 0.125, 0.17, 0.92)];
        let _: () = msg_send![rbtn, setTitleColor: rgba(0.98, 0.78, 0.18, 1.0) forState: 0usize];
        let rbl: *mut Object = msg_send![rbtn, titleLabel];
        let _: () = msg_send![rbl, setFont: font(13.0, true)];
        let rl: *mut Object = msg_send![rbtn, layer];
        let _: () = msg_send![rl, setCornerRadius: 11.0f64];
        let _: () = msg_send![rbtn, addTarget: handler action: sel!(cycleRank:) forControlEvents: 64usize];
        let _: () = msg_send![TAB_PAGES[2], addSubview: rbtn];
        RANK_BTN = rbtn;
        make_td_row(TAB_PAGES[2], 192.0, content_w, 110, handler);
        make_td_row(TAB_PAGES[2], 240.0, content_w, 111, handler);
        make_td_row(TAB_PAGES[2], 288.0, content_w, 112, handler);
        make_td_row(TAB_PAGES[2], 336.0, content_w, 113, handler);
        let _: () = msg_send![TAB_PAGES[2], setContentSize: CGSize { width: content_w, height: 394.0 }];

        // Tab 3: AUTO
        make_td_row(TAB_PAGES[3], 0.0, content_w, 301, handler);
        make_td_row(TAB_PAGES[3], 48.0, content_w, 302, handler);
        make_td_row(TAB_PAGES[3], 96.0, content_w, 304, handler);
        make_td_row(TAB_PAGES[3], 144.0, content_w, 305, handler);
        make_td_row(TAB_PAGES[3], 192.0, content_w, 306, handler);
        make_td_row(TAB_PAGES[3], 240.0, content_w, 307, handler);
        make_td_row(TAB_PAGES[3], 288.0, content_w, 308, handler);
        make_td_row(TAB_PAGES[3], 336.0, content_w, 309, handler);
        make_td_row(TAB_PAGES[3], 384.0, content_w, 310, handler);
        make_td_row(TAB_PAGES[3], 432.0, content_w, 311, handler);
        let _: () = msg_send![TAB_PAGES[3], setContentSize: CGSize { width: content_w, height: 490.0 }];

        // Tab 4: MACRO
        make_td_row(TAB_PAGES[4], 0.0, content_w, 303, handler);
        make_td_row(TAB_PAGES[4], 48.0, content_w, 312, handler);

        // Tab 5: FUNCTION
        make_td_row(TAB_PAGES[5], 0.0, content_w, 501, handler);
        make_td_row(TAB_PAGES[5], 48.0, content_w, 502, handler);

        act_select_tab(&*handler, sel!(selectTab:), TAB_BTNS[0]);
        let _: () = msg_send![ui_host, addSubview: panel];
        PANEL_VIEW = panel;
    }
}
