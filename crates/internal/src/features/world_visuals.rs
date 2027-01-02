//! World atmosphere visuals: Nightmode (`pfnSetFilter*`) and Skybox Changer
//! (`movevars.skyName` + `R_LoadSkys`).

use std::sync::{Mutex, OnceLock};

use crate::config::Config;
use crate::config::config::SKYBOX_PRESETS;
use crate::core::constants::world_visuals;
use crate::core::offsets::{Offsets, movevars};
use crate::sdk::engine::EngineApi;

type RLoadSkysFn = unsafe extern "C" fn();

struct WorldVisualsState {
    nightmode_active: bool,
    last_night_rgb: [f32; 3],
    last_night_bright: f32,
    original_sky: Option<String>,
    applied_sky: Option<String>,
    last_sky_apply_time: f32,
}

static STATE: OnceLock<Mutex<WorldVisualsState>> = OnceLock::new();

fn state() -> &'static Mutex<WorldVisualsState> {
    STATE.get_or_init(|| {
        Mutex::new(WorldVisualsState {
            nightmode_active: false,
            last_night_rgb: [0.0; 3],
            last_night_bright: 0.0,
            original_sky: None,
            applied_sky: None,
            last_sky_apply_time: -10.0,
        })
    })
}

fn read_movevars_sky(mv_ptr: usize) -> Option<&'static str> {
    if mv_ptr == 0 {
        return None;
    }
    let slice = unsafe {
        std::slice::from_raw_parts(
            (mv_ptr + movevars::SKY_NAME) as *const u8,
            movevars::SKY_NAME_LEN,
        )
    };
    let len = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    let s = std::str::from_utf8(&slice[..len]).ok()?.trim();
    (!s.is_empty()).then_some(s)
}

fn write_movevars_sky(mv_ptr: usize, name: &str) {
    if mv_ptr == 0 {
        return;
    }
    let dst = unsafe {
        std::slice::from_raw_parts_mut((mv_ptr + movevars::SKY_NAME) as *mut u8, movevars::SKY_NAME_LEN)
    };
    dst.fill(0);
    let bytes = name.as_bytes();
    let n = bytes.len().min(movevars::SKY_NAME_LEN - 1);
    dst[..n].copy_from_slice(&bytes[..n]);
}

fn reload_sky_textures(offsets: &Offsets) {
    if offsets.r_load_skys == 0 || offsets.g_load_sky == 0 {
        return;
    }
    unsafe {
        (offsets.g_load_sky as *mut i32).write_volatile(1);
        let f: RLoadSkysFn = std::mem::transmute(offsets.r_load_skys);
        f();
    }
}

/// Applies Nightmode and Skybox Changer updates once per frame on the render thread.
/// Engine FFI calls execute strictly after releasing the state mutex.
pub fn render(cfg: &Config, offsets: &Offsets) {
    let Some(api) = EngineApi::from_addr(offsets.g_engfuncs) else {
        return;
    };

    let night_cmd = {
        let Ok(mut st) = state().lock() else {
            return;
        };
        if !cfg.visuals.nightmode.value {
            if st.nightmode_active {
                st.nightmode_active = false;
                Some(None)
            } else {
                None
            }
        } else {
            let c = cfg.visuals.nightmode_color;
            let bright = cfg
                .visuals
                .nightmode_brightness
                .effective_value()
                .clamp(0.05, 1.0);
            let rgb = [c[0] * bright, c[1] * bright, c[2] * bright];
            let changed = !st.nightmode_active
                || (rgb[0] - st.last_night_rgb[0]).abs() > 0.002
                || (rgb[1] - st.last_night_rgb[1]).abs() > 0.002
                || (rgb[2] - st.last_night_rgb[2]).abs() > 0.002
                || (bright - st.last_night_bright).abs() > 0.002;
            if changed {
                st.nightmode_active = true;
                st.last_night_rgb = rgb;
                st.last_night_bright = bright;
                Some(Some(rgb))
            } else {
                None
            }
        }
    };

    match night_cmd {
        Some(Some(rgb)) => {
            api.set_filter_mode(1);
            api.set_filter_color(rgb[0], rgb[1], rgb[2]);
            api.set_filter_brightness(1.0);
        }
        Some(None) => api.set_filter_mode(0),
        None => {}
    }

    let mv_ptr = crate::hooks::calc_refdef::last_movevars();
    if mv_ptr == 0 {
        return;
    }
    let now = api.client_time().unwrap_or(0.0);
    let current = read_movevars_sky(mv_ptr);

    let sky_cmd: Option<String> = {
        let Ok(mut st) = state().lock() else {
            return;
        };
        if now < st.last_sky_apply_time {
            st.applied_sky = None;
            st.last_sky_apply_time = 0.0;
        }
        if let (Some(cur), Some(applied)) = (current, st.applied_sky.as_deref())
            && cur != applied
            && now >= st.last_sky_apply_time + world_visuals::SKY_RELOAD_MIN_INTERVAL_SECS
        {
            st.original_sky = Some(cur.to_owned());
            st.applied_sky = None;
        }

        let target = if cfg.visuals.skybox.value {
            SKYBOX_PRESETS
                .get(cfg.visuals.skybox_preset)
                .map(|&(_, name)| name)
                .filter(|name| !name.is_empty())
        } else {
            None
        };

        match target {
            Some(name) => {
                if st.applied_sky.as_deref() == Some(name)
                    || (now >= st.last_sky_apply_time
                        && now - st.last_sky_apply_time < world_visuals::SKY_RELOAD_MIN_INTERVAL_SECS)
                {
                    None
                } else {
                    if st.original_sky.is_none() {
                        st.original_sky = current.map(str::to_owned);
                    }
                    st.applied_sky = Some(name.to_owned());
                    st.last_sky_apply_time = now;
                    Some(name.to_owned())
                }
            }
            None => {
                if st.applied_sky.take().is_some() {
                    st.last_sky_apply_time = now;
                    st.original_sky.clone()
                } else {
                    None
                }
            }
        }
    };

    if let Some(name) = sky_cmd {
        write_movevars_sky(mv_ptr, &name);
        api.cvar_set("sv_skyname", &name);
        reload_sky_textures(offsets);
    }
}

/// Restores engine filter and original skybox when unloading.
pub fn restore(offsets: &Offsets) {
    let Some(api) = EngineApi::from_addr(offsets.g_engfuncs) else {
        return;
    };
    let (disable_night, restore_sky) = {
        let Ok(mut st) = state().lock() else {
            return;
        };
        let night = st.nightmode_active;
        st.nightmode_active = false;
        let sky = if st.applied_sky.take().is_some() {
            st.original_sky.clone()
        } else {
            None
        };
        (night, sky)
    };
    if disable_night {
        api.set_filter_mode(0);
    }
    if let Some(orig) = restore_sky {
        let mv_ptr = crate::hooks::calc_refdef::last_movevars();
        write_movevars_sky(mv_ptr, &orig);
        api.cvar_set("sv_skyname", &orig);
        reload_sky_textures(offsets);
    }
    crate::system::gl::apply_world_fog(false, [0.0; 4], 0.0, 0.0);
}
