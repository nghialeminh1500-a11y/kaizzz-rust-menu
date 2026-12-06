use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use objc::runtime::Object;
use objc::{class, msg_send, sel, sel_impl};

pub static MENU_VISIBLE: AtomicBool = AtomicBool::new(false);
pub static HIDE_HACK: AtomicBool = AtomicBool::new(false);
pub static MENU_FPS: AtomicI32 = AtomicI32::new(60);
pub static ACTIVE_TAB: AtomicI32 = AtomicI32::new(0);

// Tab 0: MAIN
pub static HACK_MAP: AtomicBool = AtomicBool::new(false);
pub static COOLDOWN_SHOW: AtomicBool = AtomicBool::new(false);
pub static COOLDOWN_STYLE_2: AtomicBool = AtomicBool::new(false);
pub static ENEMY_HP: AtomicBool = AtomicBool::new(false);
pub static CHECK_PROFILE: AtomicBool = AtomicBool::new(false);
pub static FAKE_NAME: AtomicBool = AtomicBool::new(false);
pub static CAMERA_HEIGHT_BITS: AtomicU32 = AtomicU32::new(0);

// Tab 1: AIMBOT
pub static AIM_BUBBLE_VISIBLE: AtomicBool = AtomicBool::new(false);
pub static AIM_SKILL_1: AtomicBool = AtomicBool::new(false);
pub static AIM_SKILL_2: AtomicBool = AtomicBool::new(false);
pub static AIM_SKILL_3: AtomicBool = AtomicBool::new(false);
pub static KHOANG_CACH_BITS: AtomicU32 = AtomicU32::new(0);
pub static DO_LECH_AIM_BITS: AtomicU32 = AtomicU32::new(0);

// Tab 2: MODSKIN
pub static MOD_SKIN: AtomicBool = AtomicBool::new(false);
pub static MOD_VIP10: AtomicBool = AtomicBool::new(false);
pub static MOD_RANK: AtomicBool = AtomicBool::new(false);
pub static RANK_INDEX: AtomicI32 = AtomicI32::new(7);
pub static MOD_TOP: AtomicBool = AtomicBool::new(false);
pub static MOD_KILL: AtomicBool = AtomicBool::new(false);
pub static MOD_BUTTON: AtomicBool = AtomicBool::new(false);
pub static MOD_MINION: AtomicBool = AtomicBool::new(false);

// Tab 3: AUTO
pub static AUTO_FLO: AtomicBool = AtomicBool::new(false);
pub static AUTO_BIJAN: AtomicBool = AtomicBool::new(false);
pub static ELANDOR_PREDICT: AtomicBool = AtomicBool::new(false);
pub static ELANDOR_CIRCLE: AtomicBool = AtomicBool::new(false);
pub static AUTO_TRUNG_TRI: AtomicBool = AtomicBool::new(false);
pub static TT_BUA: AtomicBool = AtomicBool::new(false);
pub static TT_BOSS: AtomicBool = AtomicBool::new(false);
pub static AUTO_BOC_PHA: AtomicBool = AtomicBool::new(false);
pub static AUTO_BANG_SUONG: AtomicBool = AtomicBool::new(false);
pub static AUTO_EQUIP: AtomicBool = AtomicBool::new(false);

// Tab 4: MACRO
pub static AUTO_EDRAS: AtomicBool = AtomicBool::new(false);
pub static FIX_3Y: AtomicBool = AtomicBool::new(false);

// Tab 5: FUNCTION
pub static MUSIC_ENABLED: AtomicBool = AtomicBool::new(false);
pub static CAPTURE_SHIELD: AtomicBool = AtomicBool::new(false);

pub fn f32_load(atom: &AtomicU32) -> f32 {
    f32::from_bits(atom.load(Ordering::Relaxed))
}

pub fn f32_store(atom: &AtomicU32, val: f32) {
    atom.store(val.to_bits(), Ordering::Relaxed);
}

unsafe fn nsstr(s: &str) -> *mut Object {
    let cstr = std::ffi::CString::new(s).unwrap();
    msg_send![class!(NSString), stringWithUTF8String: cstr.as_ptr()]
}

pub unsafe fn save_bool(key: &str, val: bool) {
    let ud: *mut Object = msg_send![class!(NSUserDefaults), standardUserDefaults];
    let _: () = msg_send![ud, setBool: if val { 1i8 } else { 0i8 } forKey: nsstr(key)];
}

pub unsafe fn save_int(key: &str, val: i32) {
    let ud: *mut Object = msg_send![class!(NSUserDefaults), standardUserDefaults];
    let _: () = msg_send![ud, setInteger: val as isize forKey: nsstr(key)];
}

pub unsafe fn save_float(key: &str, val: f32) {
    let ud: *mut Object = msg_send![class!(NSUserDefaults), standardUserDefaults];
    let _: () = msg_send![ud, setFloat: val forKey: nsstr(key)];
}

pub unsafe fn load_bool(key: &str) -> bool {
    let ud: *mut Object = msg_send![class!(NSUserDefaults), standardUserDefaults];
    let b: i8 = msg_send![ud, boolForKey: nsstr(key)];
    b != 0
}

pub unsafe fn load_float(key: &str) -> f32 {
    let ud: *mut Object = msg_send![class!(NSUserDefaults), standardUserDefaults];
    msg_send![ud, floatForKey: nsstr(key)]
}

pub unsafe fn load_all_from_defaults() {
    HIDE_HACK.store(load_bool("HideHacker"), Ordering::Relaxed);
    HACK_MAP.store(load_bool("HackMap"), Ordering::Relaxed);
    COOLDOWN_SHOW.store(load_bool("showcd"), Ordering::Relaxed);
    COOLDOWN_STYLE_2.store(load_bool("TDCooldownStyle"), Ordering::Relaxed);
    ENEMY_HP.store(load_bool("EnemyHP"), Ordering::Relaxed);
    CHECK_PROFILE.store(load_bool("TDCheckProfile"), Ordering::Relaxed);
    FAKE_NAME.store(load_bool("TDFakeNameEnabled"), Ordering::Relaxed);

    MOD_VIP10.store(load_bool("TDVip"), Ordering::Relaxed);
    MOD_RANK.store(load_bool("TDRankEnabled"), Ordering::Relaxed);
    MOD_SKIN.store(load_bool("ModSkin"), Ordering::Relaxed);
    MOD_TOP.store(load_bool("TDTopEnabled"), Ordering::Relaxed);
    MOD_KILL.store(load_bool("TDKillEnabled"), Ordering::Relaxed);
    MOD_BUTTON.store(load_bool("TDButtonEnabled"), Ordering::Relaxed);
    MOD_MINION.store(load_bool("TDMinionEnabled"), Ordering::Relaxed);

    AIM_BUBBLE_VISIBLE.store(load_bool("TDAimVisible"), Ordering::Relaxed);
    AIM_SKILL_1.store(load_bool("AimSkill1"), Ordering::Relaxed);
    AIM_SKILL_2.store(load_bool("AimSkill2"), Ordering::Relaxed);
    AIM_SKILL_3.store(load_bool("AimSkill3"), Ordering::Relaxed);

    AUTO_FLO.store(load_bool("MER.Florentino.Enabled"), Ordering::Relaxed);
    AUTO_BIJAN.store(load_bool("MER438.bijan.drive"), Ordering::Relaxed);
    ELANDOR_PREDICT.store(load_bool("MER438.elandor.predict"), Ordering::Relaxed);
    ELANDOR_CIRCLE.store(load_bool("MER438.elandor.circle"), Ordering::Relaxed);
    AUTO_TRUNG_TRI.store(load_bool("AutoTrungTri"), Ordering::Relaxed);
    TT_BUA.store(load_bool("TTBua"), Ordering::Relaxed);
    TT_BOSS.store(load_bool("TTBosst"), Ordering::Relaxed);
    AUTO_BOC_PHA.store(load_bool("AutoBocPha"), Ordering::Relaxed);
    AUTO_BANG_SUONG.store(load_bool("AutoBangsuong"), Ordering::Relaxed);
    AUTO_EQUIP.store(load_bool("TDAutoEquipment"), Ordering::Relaxed);

    AUTO_EDRAS.store(load_bool("MER.Edras.Enabled"), Ordering::Relaxed);
    FIX_3Y.store(load_bool("fix3y"), Ordering::Relaxed);

    MUSIC_ENABLED.store(load_bool("Music.function.music"), Ordering::Relaxed);
    CAPTURE_SHIELD.store(load_bool("TDCaptureShield"), Ordering::Relaxed);

    f32_store(&CAMERA_HEIGHT_BITS, load_float("CameraHeight").clamp(0.0, 20.0));
    f32_store(&KHOANG_CACH_BITS, load_float("KhoangCach").clamp(0.0, 100.0));
    f32_store(&DO_LECH_AIM_BITS, load_float("DoLechAim").clamp(0.0, 100.0));
}
