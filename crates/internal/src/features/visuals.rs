//! Local visual removals: NoFlash (`g_screenfade`) and NoScope (`gHUD.m_iFOV` + sniper crosshair).

use std::sync::atomic::{AtomicBool, Ordering};

use imgui::Ui;

use crate::config::Config;
use crate::core::offsets::Offsets;
use crate::sdk::cl_entity::{is_local_player_spectating, local_viewmodel_name};
use crate::sdk::engine::EngineApi;
use crate::sdk::player_move;
use crate::sdk::screenfade;
use crate::sdk::weapons::WeaponSlot;

static SCOPED_ACTIVE: AtomicBool = AtomicBool::new(false);

/// Returns `true` while `NoScope` is actively suppressing an in-game sniper scope.
#[inline]
pub fn is_noscope_active() -> bool {
    SCOPED_ACTIVE.load(Ordering::Relaxed)
}

fn holding_sniper(offsets: &Offsets) -> bool {
    let Some(api) = EngineApi::from_addr(offsets.g_engfuncs) else {
        return false;
    };
    let Some(name) = local_viewmodel_name(api) else {
        return false;
    };
    WeaponSlot::from_viewmodel(&name).is_some_and(WeaponSlot::is_sniper)
}

fn local_alive_player(offsets: &Offsets) -> bool {
    if let Some(state) = unsafe { player_move::read_state_from_ptr_var(offsets.pmove_ptr_addr) }
        && (state.dead || state.spectator)
    {
        return false;
    }
    if let Some(api) = EngineApi::from_addr(offsets.g_engfuncs)
        && is_local_player_spectating(api, offsets.g_player_extra_info)
    {
        return false;
    }
    true
}

/// Applies per-frame local visual removals (`NoFlash`, `NoScope`).
pub fn render(ui: &Ui, cfg: &Config, offsets: &Offsets) {
    if cfg.visuals.no_flash.value
        && let Some(api) = EngineApi::from_addr(offsets.g_engfuncs)
    {
        screenfade::clear_flash(api, offsets.g_screenfade);
    }

    if !cfg.visuals.no_scope.value || !local_alive_player(offsets) || !holding_sniper(offsets) {
        SCOPED_ACTIVE.store(false, Ordering::Relaxed);
        return;
    }

    if offsets.g_hud_fov != 0 {
        let fov_ptr = offsets.g_hud_fov as *mut i32;
        let cur_fov = unsafe { fov_ptr.read_volatile() };
        if cur_fov > 0 && cur_fov < 90 {
            SCOPED_ACTIVE.store(true, Ordering::Relaxed);
            unsafe { fov_ptr.write_volatile(90) };
            if offsets.g_last_fov != 0 {
                unsafe { (offsets.g_last_fov as *mut f32).write_volatile(90.0) };
            }
            if let Some(api) = EngineApi::from_addr(offsets.g_engfuncs) {
                api.clear_crosshair();
            }
        } else if cur_fov == 0
            || cur_fov > 90
            || (!crate::hooks::set_fov::is_server_scoped()
                && !crate::hooks::post_run_cmd::is_scoped())
        {
            SCOPED_ACTIVE.store(false, Ordering::Relaxed);
        }
    } else {
        SCOPED_ACTIVE.store(
            crate::hooks::set_fov::is_server_scoped() || crate::hooks::post_run_cmd::is_scoped(),
            Ordering::Relaxed,
        );
    }

    let scoped_now =
        crate::hooks::set_fov::is_server_scoped() || SCOPED_ACTIVE.load(Ordering::Relaxed);
    if scoped_now {
        let [w, h] = ui.io().display_size;
        if w > 0.0 && h > 0.0 {
            let dl = ui.get_background_draw_list();
            let col = [0.0, 0.0, 0.0, 0.92];
            dl.add_line([w * 0.5, 0.0], [w * 0.5, h], col)
                .thickness(1.0)
                .build();
            dl.add_line([0.0, h * 0.5], [w, h * 0.5], col)
                .thickness(1.0)
                .build();
        }
    }
}
