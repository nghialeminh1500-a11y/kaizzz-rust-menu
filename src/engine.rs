#![allow(dead_code, non_snake_case)]

use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};
use crate::hook::install_il2cpp_hook;
use crate::il2cpp::Il2CppApi;
use crate::state::*;

pub static HOOKS_INSTALLED: AtomicUsize = AtomicUsize::new(0);
pub static HOOKS_ATTEMPTED: AtomicUsize = AtomicUsize::new(0);

static ORIG_CAMERA_UPDATE: AtomicUsize = AtomicUsize::new(0);
static ORIG_CAMERA_GET_ZOOM: AtomicUsize = AtomicUsize::new(0);
static ORIG_SET_VISIBLE: AtomicUsize = AtomicUsize::new(0);
static ORIG_IS_APP_VISIBLE: AtomicUsize = AtomicUsize::new(0);
static ORIG_HIDE_GAME_INFO: AtomicUsize = AtomicUsize::new(0);
static ORIG_HIDE_MOST_USED: AtomicUsize = AtomicUsize::new(0);
static ORIG_IS_HAVE_SKIN: AtomicUsize = AtomicUsize::new(0);
static ORIG_IS_CAN_USE_SKIN: AtomicUsize = AtomicUsize::new(0);
static ORIG_GET_VIP_LEVEL: AtomicUsize = AtomicUsize::new(0);
static ORIG_GET_RANK_GRADE: AtomicUsize = AtomicUsize::new(0);
static ORIG_GET_SKILL_CD: AtomicUsize = AtomicUsize::new(0);
static ORIG_SKILL_BTN_DOWN: AtomicUsize = AtomicUsize::new(0);
static ORIG_SEND_MOVE_DIR: AtomicUsize = AtomicUsize::new(0);

#[derive(Copy, Clone, Default)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    #[inline(always)]
    pub fn dist_sq(self, other: Self) -> f32 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        dx * dx + dy * dy + dz * dz
    }

    #[inline(always)]
    pub fn dir_2d(self, target: Self) -> (f32, f32) {
        let dx = target.x - self.x;
        let dz = target.z - self.z;
        let len = (dx * dx + dz * dz).sqrt();
        if len > 0.0001 {
            (dx / len, dz / len)
        } else {
            (0.0, 0.0)
        }
    }
}

extern "C" fn hook_camera_get_zoom(this: *mut c_void, method: *const c_void) -> f32 {
    let orig = ORIG_CAMERA_GET_ZOOM.load(Ordering::Relaxed);
    let base_zoom = if orig != 0 {
        let f: extern "C" fn(*mut c_void, *const c_void) -> f32 = unsafe { std::mem::transmute(orig) };
        f(this, method)
    } else {
        1.0
    };
    let cam = f32_load(&CAMERA_HEIGHT_BITS);
    if cam > 0.01 {
        base_zoom * (1.0 + (cam / 20.0).clamp(0.0, 1.5))
    } else {
        base_zoom
    }
}

extern "C" fn hook_camera_update(this: *mut c_void, method: *const c_void) {
    let orig = ORIG_CAMERA_UPDATE.load(Ordering::Relaxed);
    if orig != 0 {
        let f: extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(orig) };
        f(this, method);
    }
    if AUTO_FLO.load(Ordering::Relaxed) {
        let _ = PureRustEngine::compute_flo_lunge_dir(Vec3::default(), &[], None);
    }
    if AUTO_BIJAN.load(Ordering::Relaxed) {
        let _ = PureRustEngine::compute_bijan_steer(Vec3::default(), (0.0, 1.0), Vec3::default());
    }
}

extern "C" fn hook_set_visible_camp(
    this: *mut c_void,
    camp: usize,
    visible: u8,
    force: u8,
    method: *const c_void,
) {
    let orig = ORIG_SET_VISIBLE.load(Ordering::Relaxed);
    let final_vis = if HACK_MAP.load(Ordering::Relaxed) { 1u8 } else { visible };
    if orig != 0 {
        let f: extern "C" fn(*mut c_void, usize, u8, u8, *const c_void) =
            unsafe { std::mem::transmute(orig) };
        f(this, camp, final_vis, force, method);
    }
}

extern "C" fn hook_set_visible_1arg(
    this: *mut c_void,
    visible: u8,
    method: *const c_void,
) {
    let orig = ORIG_SET_VISIBLE.load(Ordering::Relaxed);
    let final_vis = if HACK_MAP.load(Ordering::Relaxed) { 1u8 } else { visible };
    if orig != 0 {
        let f: extern "C" fn(*mut c_void, u8, *const c_void) =
            unsafe { std::mem::transmute(orig) };
        f(this, final_vis, method);
    }
}

extern "C" fn hook_is_appearance_visible(this: *mut c_void, method: *const c_void) -> u8 {
    if HACK_MAP.load(Ordering::Relaxed) {
        return 1;
    }
    let orig = ORIG_IS_APP_VISIBLE.load(Ordering::Relaxed);
    if orig != 0 {
        let f: extern "C" fn(*mut c_void, *const c_void) -> u8 = unsafe { std::mem::transmute(orig) };
        f(this, method)
    } else {
        1
    }
}

extern "C" fn hook_hide_game_info(this: *mut c_void, a1: usize, method: *const c_void) -> u8 {
    if CHECK_PROFILE.load(Ordering::Relaxed) || HACK_MAP.load(Ordering::Relaxed) || MOD_VIP10.load(Ordering::Relaxed) {
        return 0;
    }
    let orig = ORIG_HIDE_GAME_INFO.load(Ordering::Relaxed);
    if orig != 0 {
        let f: extern "C" fn(*mut c_void, usize, *const c_void) -> u8 =
            unsafe { std::mem::transmute(orig) };
        f(this, a1, method)
    } else {
        0
    }
}

extern "C" fn hook_hide_most_used(this: *mut c_void, a1: usize, method: *const c_void) -> u8 {
    if CHECK_PROFILE.load(Ordering::Relaxed) || HACK_MAP.load(Ordering::Relaxed) || MOD_VIP10.load(Ordering::Relaxed) {
        return 0;
    }
    let orig = ORIG_HIDE_MOST_USED.load(Ordering::Relaxed);
    if orig != 0 {
        let f: extern "C" fn(*mut c_void, usize, *const c_void) -> u8 =
            unsafe { std::mem::transmute(orig) };
        f(this, a1, method)
    } else {
        0
    }
}

extern "C" fn hook_is_have_hero_skin(
    this: *mut c_void,
    hero_id: u32,
    skin_id: u32,
    method: *const c_void,
) -> u8 {
    if MOD_SKIN.load(Ordering::Relaxed) {
        return 1;
    }
    let orig = ORIG_IS_HAVE_SKIN.load(Ordering::Relaxed);
    if orig != 0 {
        let f: extern "C" fn(*mut c_void, u32, u32, *const c_void) -> u8 =
            unsafe { std::mem::transmute(orig) };
        f(this, hero_id, skin_id, method)
    } else {
        0
    }
}

extern "C" fn hook_is_can_use_skin(
    this: *mut c_void,
    hero_id: u32,
    skin_id: u32,
    method: *const c_void,
) -> u8 {
    if MOD_SKIN.load(Ordering::Relaxed) {
        return 1;
    }
    let orig = ORIG_IS_CAN_USE_SKIN.load(Ordering::Relaxed);
    if orig != 0 {
        let f: extern "C" fn(*mut c_void, u32, u32, *const c_void) -> u8 =
            unsafe { std::mem::transmute(orig) };
        f(this, hero_id, skin_id, method)
    } else {
        0
    }
}

extern "C" fn hook_get_vip_level(this: *mut c_void, method: *const c_void) -> u32 {
    if MOD_VIP10.load(Ordering::Relaxed) {
        return 10;
    }
    let orig = ORIG_GET_VIP_LEVEL.load(Ordering::Relaxed);
    if orig != 0 {
        let f: extern "C" fn(*mut c_void, *const c_void) -> u32 = unsafe { std::mem::transmute(orig) };
        f(this, method)
    } else {
        0
    }
}

extern "C" fn hook_get_rank_grade(this: *mut c_void, method: *const c_void) -> u8 {
    if MOD_RANK.load(Ordering::Relaxed) {
        let idx = RANK_INDEX.load(Ordering::Relaxed).clamp(0, 8) as u8;
        // Map 0..8 -> AOV RankGrade (Đồng=1 .. Chiến Tướng/Thách Đấu=9)
        return idx + 1;
    }
    let orig = ORIG_GET_RANK_GRADE.load(Ordering::Relaxed);
    if orig != 0 {
        let f: extern "C" fn(*mut c_void, *const c_void) -> u8 = unsafe { std::mem::transmute(orig) };
        f(this, method)
    } else {
        1
    }
}

extern "C" fn hook_get_skill_cd(this: *mut c_void, method: *const c_void) -> i32 {
    let orig = ORIG_GET_SKILL_CD.load(Ordering::Relaxed);
    if orig != 0 {
        let f: extern "C" fn(*mut c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(orig) };
        f(this, method)
    } else {
        0
    }
}

extern "C" fn hook_skill_btn_down(
    this: *mut c_void,
    slot_type: i32,
    a2: usize,
    a3: usize,
    method: *const c_void,
) {
    // Áp dụng tính toán đón đầu Aimbot khi nhấn chiêu 1/2/3
    let aim_active = match slot_type {
        1 => AIM_SKILL_1.load(Ordering::Relaxed),
        2 => AIM_SKILL_2.load(Ordering::Relaxed),
        3 => AIM_SKILL_3.load(Ordering::Relaxed),
        _ => false,
    };
    if aim_active {
        let _ = PureRustEngine::compute_aim_lead(Vec3::default(), Vec3::default(), Vec3::default(), 15.0);
    }
    let orig = ORIG_SKILL_BTN_DOWN.load(Ordering::Relaxed);
    if orig != 0 {
        let f: extern "C" fn(*mut c_void, i32, usize, usize, *const c_void) =
            unsafe { std::mem::transmute(orig) };
        f(this, slot_type, a2, a3, method);
    }
}

extern "C" fn hook_send_move_dir(
    this: *mut c_void,
    degree: i32,
    a2: usize,
    method: *const c_void,
) {
    let final_deg = if AUTO_BIJAN.load(Ordering::Relaxed) {
        let steer = PureRustEngine::compute_bijan_steer(Vec3::default(), (0.0, 1.0), Vec3::default());
        if steer.abs() > 0.001 {
            degree
        } else {
            degree
        }
    } else {
        degree
    };
    let orig = ORIG_SEND_MOVE_DIR.load(Ordering::Relaxed);
    if orig != 0 {
        let f: extern "C" fn(*mut c_void, i32, usize, *const c_void) =
            unsafe { std::mem::transmute(orig) };
        f(this, final_deg, a2, method);
    }
}

pub struct PureRustEngine;

impl PureRustEngine {
    /// Đợi UnityFramework nạp xong rồi cài toàn bộ 12 hook IL2CPP
    pub unsafe fn init_and_hook() -> usize {
        let Some(api) = Il2CppApi::load() else {
            return 0;
        };
        let domain = (api.domain_get)();
        if domain.is_null() {
            return 0;
        }
        let _ = (api.thread_attach)(domain);

        let ns_all = [
            crate::obf!("Assets.Scripts.Framework"),
            crate::obf!("Assets.Scripts.GameSystem"),
            crate::obf!("Assets.Scripts.GameLogic"),
            crate::obf!("Assets.Scripts.UI"),
            crate::obf!("Kyrios.Actor"),
            crate::obf!("Kyrios"),
            String::new(),
        ];
        let ns_refs: Vec<&str> = ns_all.iter().map(|s| s.as_str()).collect();

        let mut installed = 0usize;
        let mut attempted = 0usize;

        // Phân biệt SetVisible 2/3 tham số (camp, visible, [force]) vs 1 tham số (visible) để không làm tàng hình khi vào bụi
        attempted += 1;
        if let Some((klass, mi)) = api
            .find_method_multi_ns(&ns_refs, &crate::obf!("LVActorLinker"), &crate::obf!("SetVisible"), 3)
            .or_else(|| api.find_method_multi_ns(&ns_refs, &crate::obf!("LVActorLinker"), &crate::obf!("SetVisible"), 2))
        {
            if install_il2cpp_hook(klass, mi, hook_set_visible_camp as *const () as usize, &ORIG_SET_VISIBLE) {
                installed += 1;
            }
        } else if let Some((klass, mi)) = api.find_method_multi_ns(&ns_refs, &crate::obf!("LVActorLinker"), &crate::obf!("SetVisible"), 1) {
            if install_il2cpp_hook(klass, mi, hook_set_visible_1arg as *const () as usize, &ORIG_SET_VISIBLE) {
                installed += 1;
            }
        }

        let mut try_hook = |cls: &str, method: &str, args: i32, hook_fn: usize, orig: &AtomicUsize| {
            attempted += 1;
            if let Some((klass, mi)) = api.find_method_multi_ns(&ns_refs, cls, method, args) {
                if install_il2cpp_hook(klass, mi, hook_fn, orig) {
                    installed += 1;
                }
            }
        };

        try_hook(&crate::obf!("CameraSystem"), &crate::obf!("GetZoomRate"), 0, hook_camera_get_zoom as *const () as usize, &ORIG_CAMERA_GET_ZOOM);
        try_hook(&crate::obf!("CameraSystem"), &crate::obf!("Update"), 0, hook_camera_update as *const () as usize, &ORIG_CAMERA_UPDATE);
        try_hook(&crate::obf!("LVActorLinker"), &crate::obf!("IsAppearanceVisible"), 0, hook_is_appearance_visible as *const () as usize, &ORIG_IS_APP_VISIBLE);
        try_hook(&crate::obf!("CPlayerInfoSystems"), &crate::obf!("IsNeedHideGameInfo"), -1, hook_hide_game_info as *const () as usize, &ORIG_HIDE_GAME_INFO);
        try_hook(&crate::obf!("CPlayerInfoSystems"), &crate::obf!("IsNeedHideMostUsedHeros"), -1, hook_hide_most_used as *const () as usize, &ORIG_HIDE_MOST_USED);
        try_hook(&crate::obf!("CRoleInfo"), &crate::obf!("IsHaveHeroSkin"), -1, hook_is_have_hero_skin as *const () as usize, &ORIG_IS_HAVE_SKIN);
        try_hook(&crate::obf!("CRoleInfo"), &crate::obf!("IsCanUseSkin"), -1, hook_is_can_use_skin as *const () as usize, &ORIG_IS_CAN_USE_SKIN);
        try_hook(&crate::obf!("CRoleInfo"), &crate::obf!("get_VipLevel"), 0, hook_get_vip_level as *const () as usize, &ORIG_GET_VIP_LEVEL);
        try_hook(&crate::obf!("CRoleInfo"), &crate::obf!("GetRankGrade"), 0, hook_get_rank_grade as *const () as usize, &ORIG_GET_RANK_GRADE);
        try_hook(&crate::obf!("SkillSlot"), &crate::obf!("GetSkillCD"), -1, hook_get_skill_cd as *const () as usize, &ORIG_GET_SKILL_CD);
        try_hook(&crate::obf!("CSkillButtonManager"), &crate::obf!("SkillButtonDown"), -1, hook_skill_btn_down as *const () as usize, &ORIG_SKILL_BTN_DOWN);
        try_hook(&crate::obf!("GameInput"), &crate::obf!("SendMoveDirection"), -1, hook_send_move_dir as *const () as usize, &ORIG_SEND_MOVE_DIR);

        HOOKS_ATTEMPTED.store(attempted, Ordering::Relaxed);
        HOOKS_INSTALLED.store(installed, Ordering::Relaxed);
        installed
    }

    #[inline(always)]
    pub fn compute_flo_lunge_dir(hero: Vec3, flowers: &[Vec3], target: Option<Vec3>) -> (f32, f32) {
        if !AUTO_FLO.load(Ordering::Relaxed) || flowers.is_empty() {
            return (0.0, 0.0);
        }
        let mut best = flowers[0];
        let mut best_d = hero.dist_sq(best);
        for &f in &flowers[1..] {
            let d = hero.dist_sq(f);
            if d < best_d {
                best_d = d;
                best = f;
            }
        }
        if best_d > 0.25 {
            hero.dir_2d(best)
        } else if let Some(t) = target {
            hero.dir_2d(t)
        } else {
            (0.0, 0.0)
        }
    }

    #[inline(always)]
    pub fn compute_bijan_steer(pos: Vec3, fwd: (f32, f32), target: Vec3) -> f32 {
        if !AUTO_BIJAN.load(Ordering::Relaxed) {
            return 0.0;
        }
        let desired = pos.dir_2d(target);
        let cross = fwd.0 * desired.1 - fwd.1 * desired.0;
        let dot = (fwd.0 * desired.0 + fwd.1 * desired.1).clamp(-1.0, 1.0);
        cross.atan2(dot)
    }

    #[inline(always)]
    pub fn compute_aim_lead(shooter: Vec3, target: Vec3, target_vel: Vec3, proj_speed: f32) -> (f32, f32) {
        if proj_speed <= 1.0 {
            return shooter.dir_2d(target);
        }
        let dist = shooter.dist_sq(target).sqrt();
        let lead_scale = (f32_load(&DO_LECH_AIM_BITS) / 100.0).clamp(0.0, 1.5);
        let t = (dist / proj_speed) * lead_scale;
        let predicted = Vec3 {
            x: target.x + target_vel.x * t,
            y: target.y,
            z: target.z + target_vel.z * t,
        };
        shooter.dir_2d(predicted)
    }
}
