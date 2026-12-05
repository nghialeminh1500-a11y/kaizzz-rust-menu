#![allow(dead_code)]

use std::sync::atomic::Ordering;
use crate::il2cpp::Il2CppApi;
use crate::state::*;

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

/// Bộ máy thuần Rust giải quyết đúng các lớp/hàm IL2CPP trích xuất từ Tumadam (Project_d.dll)
pub struct PureRustEngine {
    pub il2cpp: Option<Il2CppApi>,
    pub camera_update_ptr: usize,
    pub camera_zoom_ptr: usize,
    pub hide_game_info_ptr: usize,
    pub hide_most_used_ptr: usize,
    pub hero_select_skin_ptr: usize,
    pub banpick_skin_ptr: usize,
    pub player_center_ptr: usize,
}

impl PureRustEngine {
    pub unsafe fn init() -> Self {
        let il2cpp = Il2CppApi::load();
        let mut eng = Self {
            il2cpp,
            camera_update_ptr: 0,
            camera_zoom_ptr: 0,
            hide_game_info_ptr: 0,
            hide_most_used_ptr: 0,
            hero_select_skin_ptr: 0,
            banpick_skin_ptr: 0,
            player_center_ptr: 0,
        };
        if let Some(ref api) = eng.il2cpp {
            let asm = crate::obf!("Project_d.dll");
            let ns_fw = crate::obf!("Assets.Scripts.Framework");
            let ns_gs = crate::obf!("Assets.Scripts.GameSystem");

            if let Some(mi) = api.find_method_info(&asm, &ns_fw, &crate::obf!("CameraSystem"), &crate::obf!("Update"), 0) {
                eng.camera_update_ptr = Il2CppApi::method_pointer(mi).unwrap_or(0);
            }
            if let Some(mi) = api.find_method_info(&asm, &ns_fw, &crate::obf!("CameraSystem"), &crate::obf!("GetZoomRate"), 0) {
                eng.camera_zoom_ptr = Il2CppApi::method_pointer(mi).unwrap_or(0);
            }
            if let Some(mi) = api.find_method_info(&asm, &ns_gs, &crate::obf!("CPlayerInfoSystems"), &crate::obf!("IsNeedHideGameInfo"), 0) {
                eng.hide_game_info_ptr = Il2CppApi::method_pointer(mi).unwrap_or(0);
            }
            if let Some(mi) = api.find_method_info(&asm, &ns_gs, &crate::obf!("CPlayerInfoSystems"), &crate::obf!("IsNeedHideMostUsedHeros"), 0) {
                eng.hide_most_used_ptr = Il2CppApi::method_pointer(mi).unwrap_or(0);
            }
            if let Some(mi) = api.find_method_info(&asm, &ns_gs, &crate::obf!("HeroSelectNormalWindow"), &crate::obf!("OnSkinSelect"), 1) {
                eng.hero_select_skin_ptr = Il2CppApi::method_pointer(mi).unwrap_or(0);
            }
            if let Some(mi) = api.find_method_info(&asm, &ns_gs, &crate::obf!("HeroSelectBanPickWindow"), &crate::obf!("InitTeamHeroList"), 0) {
                eng.banpick_skin_ptr = Il2CppApi::method_pointer(mi).unwrap_or(0);
            }
            if let Some(mi) = api.find_method_info(&asm, &crate::obf!("Kyrios"), &crate::obf!("KyriosFramework"), &crate::obf!("get_playerCenter"), 0) {
                eng.player_center_ptr = Il2CppApi::method_pointer(mi).unwrap_or(0);
            }
        }
        eng
    }

    /// Tính hướng lướt hoa Florentino bằng phép toán f32 thuần (0 cấp phát heap)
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

    /// Tính góc bẻ lái Bijan thuần f32 (không cập nhật UIKit trong tick -> giữ 60 FPS)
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

    /// Tính điểm đón đầu Aimbot theo DoLechAim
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
