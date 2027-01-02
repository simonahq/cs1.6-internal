//! Render hook slot invoked once per frame inside the overlay pass.

use imgui::Ui;

use crate::config::Config;
use crate::core::analytics::FrameMetrics;
use crate::core::entity_list::EntityList;
use crate::core::offsets::Offsets;

/// Features register their per-frame overlay drawing calls here.
pub fn on_render(
    ui: &Ui,
    cfg: &Config,
    _metrics: &FrameMetrics,
    _entities: &EntityList,
    offsets: &Offsets,
) {
    crate::features::visuals::render(ui, cfg, offsets);
    crate::features::world_visuals::render(cfg, offsets);
    crate::features::grenade_prediction::render(ui, cfg, offsets);
    crate::features::esp::render(
        ui,
        cfg,
        offsets.g_engfuncs,
        offsets.g_player_extra_info,
        offsets.g_world_to_screen,
        offsets.engine_studio_interface,
    );
    crate::features::aimbot::render_fov(ui, cfg, offsets.g_engfuncs);
}
