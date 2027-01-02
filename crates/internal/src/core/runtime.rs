use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use crate::config::Config;
use crate::core::analytics::FrameMetrics;
use crate::core::entity_list::EntityList;
use crate::core::offsets::Offsets;
use crate::system;
use crate::ui::OverlayUi;

/// Thread-safe shared configuration accessible from render and gameplay hooks via `Arc<Config>`.
static SHARED_CONFIG: OnceLock<Mutex<Arc<Config>>> = OnceLock::new();

#[cold]
#[inline(never)]
fn init_shared_config() -> Mutex<Arc<Config>> {
    Mutex::new(Arc::new(Config::default()))
}

fn config_lock() -> &'static Mutex<Arc<Config>> {
    SHARED_CONFIG.get_or_init(init_shared_config)
}

pub fn config_snapshot() -> Arc<Config> {
    match config_lock().lock() {
        Ok(g) => Arc::clone(&g),
        Err(poisoned) => Arc::clone(&poisoned.into_inner()),
    }
}

pub struct Runtime {
    pub metrics: FrameMetrics,
    pub entities: EntityList,
    pub offsets: Offsets,
    pub ui: OverlayUi,
}

impl Runtime {
    pub fn new() -> Self {
        let cfg = config_snapshot();
        let offsets = Offsets::resolve_all();
        let ui = OverlayUi::new(&cfg);
        Self {
            metrics: FrameMetrics::new(),
            entities: EntityList::new(),
            offsets,
            ui,
        }
    }
}

thread_local! {
    static RUNTIME: RefCell<Option<Runtime>> = const { RefCell::new(None) };
}

static HOOKS_TRIED: AtomicBool = AtomicBool::new(false);
static RESOLVE_COOLDOWN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn ensure_hooks_installed(offsets: &Offsets) {
    crate::sdk::studio::set_studio_renderer(offsets.g_studio_renderer);
    if let Some(api) = crate::sdk::engine::EngineApi::from_addr(offsets.g_engfuncs) {
        let _ = crate::sdk::effects::install(api);
    }
    if offsets.studio_interface != 0 {
        let _ = crate::hooks::studio::install(offsets);
    }
    if offsets.cl_create_move == 0 || HOOKS_TRIED.swap(true, Ordering::AcqRel) {
        return;
    }
    let _ = crate::hooks::create_move::install(offsets);
    if offsets.s_start_dynamic_sound != 0 {
        let _ = crate::hooks::start_dynamic_sound::install(offsets);
    }
    if offsets.v_calc_refdef != 0 {
        let _ = crate::hooks::calc_refdef::install(offsets);
    }
    if offsets.cl_is_third_person != 0 {
        let _ = crate::hooks::is_third_person::install(offsets);
    }
    if offsets.hud_draw_transparent_triangles != 0 {
        let _ = crate::hooks::draw_transparent_triangles::install(offsets);
    }
    if offsets.netchan_can_packet != 0 {
        let _ = crate::hooks::netchan_can_packet::install(offsets);
    }
    if offsets.hud_post_run_cmd != 0 {
        let _ = crate::hooks::post_run_cmd::install(offsets);
    }
    if offsets.msg_func_set_fov != 0 {
        let _ = crate::hooks::set_fov::install(offsets);
    }
}

pub fn init() -> bool {
    let _ = config_lock();
    HOOKS_TRIED.store(false, Ordering::Release);
    RESOLVE_COOLDOWN.store(0, Ordering::Release);
    let ok = system::platform::install_hooks();
    let offsets = Offsets::resolve_all();
    ensure_hooks_installed(&offsets);
    ok
}

pub fn render_frame(width: f32, height: f32, dt: f32) {
    let mut cfg: Box<Config> = Box::new((*config_snapshot()).clone());
    let mut unload_requested = false;

    RUNTIME.with(|cell| {
        let mut guard = cell.borrow_mut();
        let rt = guard.get_or_insert_with(Runtime::new);
        if rt.offsets.g_engfuncs == 0 || rt.offsets.cl_create_move == 0 {
            let cd = RESOLVE_COOLDOWN.load(Ordering::Relaxed);
            if cd == 0 {
                rt.offsets = Offsets::resolve_all();
                RESOLVE_COOLDOWN.store(30, Ordering::Relaxed);
                if rt.offsets.cl_create_move != 0 {
                    HOOKS_TRIED.store(false, Ordering::Release);
                }
            } else {
                RESOLVE_COOLDOWN.store(cd - 1, Ordering::Relaxed);
            }
        }
        ensure_hooks_installed(&rt.offsets);
        rt.metrics.push_dt(dt);
        unload_requested = rt.ui.render_frame(
            [width, height],
            dt,
            &mut cfg,
            &rt.metrics,
            &rt.entities,
            &rt.offsets,
        );
    });

    if let Ok(mut shared) = config_lock().lock() {
        *shared = Arc::from(cfg);
    }

    if unload_requested {
        shutdown();
    }
}

/// Cross-platform entry point invoked by `CL_CreateMove` hooks.
#[allow(clippy::too_many_arguments)]
pub fn on_create_move(
    frametime: f32,
    cmd: &mut crate::sdk::user_cmd::UserCmd,
    state: crate::sdk::player_move::PlayerMoveState,
    engfuncs_addr: usize,
    extra_info_addr: usize,
    studio_iface_addr: usize,
) {
    let cfg = config_snapshot();
    crate::hooks::create_move::on_create_move_state(
        &cfg,
        frametime,
        cmd,
        state,
        engfuncs_addr,
        extra_info_addr,
        studio_iface_addr,
    );
}

pub fn toggle_menu() {
    if let Ok(mut shared) = config_lock().lock() {
        let cfg = Arc::make_mut(&mut *shared);
        cfg.menu_open = !cfg.menu_open;
    }
}

pub fn is_menu_open() -> bool {
    config_lock()
        .lock()
        .map(|cfg| cfg.menu_open)
        .unwrap_or(false)
}

pub fn set_mouse_pos(x: f32, y: f32) {
    RUNTIME.with(|cell| {
        if let Some(rt) = cell.borrow_mut().as_mut() {
            rt.ui.set_mouse_pos(x, y);
        }
    });
}

pub fn set_mouse_button(button: usize, down: bool) {
    RUNTIME.with(|cell| {
        if let Some(rt) = cell.borrow_mut().as_mut() {
            rt.ui.set_mouse_button(button, down);
        }
    });
}

#[allow(dead_code)]
pub fn set_mouse_wheel(x: f32, y: f32) {
    RUNTIME.with(|cell| {
        if let Some(rt) = cell.borrow_mut().as_mut() {
            rt.ui.set_mouse_wheel(x, y);
        }
    });
}

#[allow(dead_code)]
pub fn set_key(key: imgui::Key, down: bool) {
    RUNTIME.with(|cell| {
        if let Some(rt) = cell.borrow_mut().as_mut() {
            rt.ui.set_key(key, down);
        }
    });
}

#[allow(dead_code)]
pub fn handle_key_event(event: simona_ui::backend::input::KeyInputEvent) {
    RUNTIME.with(|cell| {
        if let Some(rt) = cell.borrow_mut().as_mut() {
            rt.ui.handle_key_event(event);
        }
    });
}

#[allow(dead_code)]
pub fn reset_input() {
    RUNTIME.with(|cell| {
        if let Some(rt) = cell.borrow_mut().as_mut() {
            rt.ui.reset_input();
        }
    });
}

#[allow(dead_code)]
pub fn add_input_char(ch: char) {
    RUNTIME.with(|cell| {
        if let Some(rt) = cell.borrow_mut().as_mut() {
            rt.ui.add_input_char(ch);
        }
    });
}

pub fn shutdown() {
    RUNTIME.with(|cell| {
        if let Some(rt) = cell.borrow().as_ref() {
            crate::features::world_visuals::restore(&rt.offsets);
        }
    });
    crate::hooks::set_fov::uninstall();
    crate::hooks::post_run_cmd::uninstall();
    crate::hooks::netchan_can_packet::uninstall();
    crate::hooks::draw_transparent_triangles::uninstall();
    crate::hooks::is_third_person::uninstall();
    crate::hooks::calc_refdef::uninstall();
    crate::hooks::start_dynamic_sound::uninstall();
    crate::hooks::studio::uninstall();
    crate::sdk::studio::set_studio_renderer(0);
    crate::hooks::create_move::uninstall();
    crate::sdk::effects::uninstall();
    system::platform::uninstall_hooks();
    RUNTIME.with(|cell| {
        *cell.borrow_mut() = None;
    });
}
