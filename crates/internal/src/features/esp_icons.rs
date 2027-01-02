//! Crisp zero-allocation vector silhouettes for ESP weapons, grenades, C4, defuse kits, and items.

use imgui::DrawListMut;

use crate::sdk::cl_entity::DropKind;

/// Compact silhouette category rendered in ESP for weapons and world drops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EspIconKind {
    Rifle,
    Sniper,
    Smg,
    Shotgun,
    Pistol,
    Knife,
    Grenade,
    Bomb,
    DefuseKit,
    Item,
}

/// Maps a weapon/drop display label (and optional `DropKind`) to an [`EspIconKind`].
pub fn icon_for_label(label: &str, drop_kind: Option<DropKind>) -> EspIconKind {
    match drop_kind {
        Some(DropKind::Bomb) => return EspIconKind::Bomb,
        Some(DropKind::DefuseKit) => return EspIconKind::DefuseKit,
        Some(DropKind::Grenade) => return EspIconKind::Grenade,
        Some(DropKind::Item) => return EspIconKind::Item,
        _ => {}
    }
    match label.to_ascii_uppercase().as_str() {
        "AWP" | "SCOUT" | "G3SG1" | "SG550" => EspIconKind::Sniper,
        "AK-47" | "M4A1" | "FAMAS" | "GALIL" | "AUG" | "SG552" | "M249" => EspIconKind::Rifle,
        "MP5" | "P90" | "UMP" | "UMP-45" | "MAC10" | "MAC-10" | "TMP" => EspIconKind::Smg,
        "M3" | "XM1014" => EspIconKind::Shotgun,
        "DEAGLE" | "USP" | "GLOCK" | "P228" | "5-7" | "FIVE-SEVEN" | "ELITE" | "DUALIES" => {
            EspIconKind::Pistol
        }
        "KNIFE" => EspIconKind::Knife,
        "HE" | "FLASH" | "SMOKE" => EspIconKind::Grenade,
        "C4" => EspIconKind::Bomb,
        "DEFUSE KIT" => EspIconKind::DefuseKit,
        _ => EspIconKind::Item,
    }
}

/// Aspect-ratio preserving `[width, height]` for `kind` at the requested pixel `height`.
#[inline]
pub fn icon_size(kind: EspIconKind, height: f32) -> [f32; 2] {
    let ratio = match kind {
        EspIconKind::Sniper => 2.8,
        EspIconKind::Rifle => 2.4,
        EspIconKind::Shotgun => 2.4,
        EspIconKind::Smg => 2.0,
        EspIconKind::Knife => 1.9,
        EspIconKind::Pistol => 1.5,
        EspIconKind::Bomb => 1.25,
        EspIconKind::DefuseKit => 1.25,
        EspIconKind::Grenade => 0.9,
        EspIconKind::Item => 1.0,
    };
    [height * ratio, height]
}

#[inline]
fn outlined_rect(
    dl: &DrawListMut<'_>,
    min: [f32; 2],
    max: [f32; 2],
    color: [f32; 4],
    outline: [f32; 4],
) {
    dl.add_rect(
        [min[0] - 0.8, min[1] - 0.8],
        [max[0] + 0.8, max[1] + 0.8],
        outline,
    )
    .filled(true)
    .build();
    dl.add_rect(min, max, color).filled(true).build();
}

/// Renders a crisp outlined vector silhouette anchored at top-left `pos` with height `h`.
pub fn draw_esp_icon(
    dl: &DrawListMut<'_>,
    pos: [f32; 2],
    h: f32,
    kind: EspIconKind,
    color: [f32; 4],
    outline: [f32; 4],
) {
    let [x, y] = pos;
    let [w, _] = icon_size(kind, h);
    match kind {
        EspIconKind::Sniper => {
            outlined_rect(
                dl,
                [x + w * 0.02, y + h * 0.32],
                [x + w * 0.24, y + h * 0.62],
                color,
                outline,
            );
            outlined_rect(
                dl,
                [x + w * 0.24, y + h * 0.34],
                [x + w * 0.62, y + h * 0.56],
                color,
                outline,
            );
            outlined_rect(
                dl,
                [x + w * 0.62, y + h * 0.38],
                [x + w * 0.98, y + h * 0.48],
                color,
                outline,
            );
            outlined_rect(
                dl,
                [x + w * 0.30, y + h * 0.14],
                [x + w * 0.56, y + h * 0.28],
                color,
                outline,
            );
            outlined_rect(
                dl,
                [x + w * 0.34, y + h * 0.56],
                [x + w * 0.42, y + h * 0.88],
                color,
                outline,
            );
        }
        EspIconKind::Rifle => {
            outlined_rect(
                dl,
                [x + w * 0.02, y + h * 0.30],
                [x + w * 0.22, y + h * 0.64],
                color,
                outline,
            );
            outlined_rect(
                dl,
                [x + w * 0.22, y + h * 0.30],
                [x + w * 0.66, y + h * 0.56],
                color,
                outline,
            );
            outlined_rect(
                dl,
                [x + w * 0.66, y + h * 0.34],
                [x + w * 0.96, y + h * 0.46],
                color,
                outline,
            );
            outlined_rect(
                dl,
                [x + w * 0.30, y + h * 0.56],
                [x + w * 0.38, y + h * 0.86],
                color,
                outline,
            );
            outlined_rect(
                dl,
                [x + w * 0.48, y + h * 0.56],
                [x + w * 0.58, y + h * 0.92],
                color,
                outline,
            );
        }
        EspIconKind::Shotgun => {
            outlined_rect(
                dl,
                [x + w * 0.02, y + h * 0.38],
                [x + w * 0.24, y + h * 0.68],
                color,
                outline,
            );
            outlined_rect(
                dl,
                [x + w * 0.24, y + h * 0.32],
                [x + w * 0.96, y + h * 0.52],
                color,
                outline,
            );
            outlined_rect(
                dl,
                [x + w * 0.46, y + h * 0.52],
                [x + w * 0.72, y + h * 0.66],
                color,
                outline,
            );
        }
        EspIconKind::Smg => {
            outlined_rect(
                dl,
                [x + w * 0.06, y + h * 0.32],
                [x + w * 0.24, y + h * 0.54],
                color,
                outline,
            );
            outlined_rect(
                dl,
                [x + w * 0.24, y + h * 0.26],
                [x + w * 0.78, y + h * 0.54],
                color,
                outline,
            );
            outlined_rect(
                dl,
                [x + w * 0.78, y + h * 0.32],
                [x + w * 0.96, y + h * 0.44],
                color,
                outline,
            );
            outlined_rect(
                dl,
                [x + w * 0.32, y + h * 0.54],
                [x + w * 0.42, y + h * 0.88],
                color,
                outline,
            );
            outlined_rect(
                dl,
                [x + w * 0.56, y + h * 0.54],
                [x + w * 0.66, y + h * 0.92],
                color,
                outline,
            );
        }
        EspIconKind::Pistol => {
            outlined_rect(
                dl,
                [x + w * 0.10, y + h * 0.22],
                [x + w * 0.92, y + h * 0.50],
                color,
                outline,
            );
            outlined_rect(
                dl,
                [x + w * 0.14, y + h * 0.50],
                [x + w * 0.40, y + h * 0.92],
                color,
                outline,
            );
        }
        EspIconKind::Knife => {
            outlined_rect(
                dl,
                [x + w * 0.04, y + h * 0.40],
                [x + w * 0.36, y + h * 0.66],
                color,
                outline,
            );
            let p0 = [x + w * 0.36, y + h * 0.32];
            let p1 = [x + w * 0.96, y + h * 0.48];
            let p2 = [x + w * 0.36, y + h * 0.66];
            dl.add_triangle(p0, p1, p2, outline).thickness(2.0).build();
            dl.add_triangle(p0, p1, p2, color).filled(true).build();
        }
        EspIconKind::Grenade => {
            let cx = x + w * 0.5;
            let cy = y + h * 0.58;
            let r = (w * 0.44).min(h * 0.38);
            outlined_rect(
                dl,
                [cx - r * 0.55, y + h * 0.08],
                [cx + r * 0.55, y + h * 0.28],
                color,
                outline,
            );
            dl.add_circle([cx, cy], r + 0.8, outline)
                .filled(true)
                .build();
            dl.add_circle([cx, cy], r, color).filled(true).build();
        }
        EspIconKind::Bomb => {
            outlined_rect(
                dl,
                [x + w * 0.08, y + h * 0.14],
                [x + w * 0.92, y + h * 0.86],
                color,
                outline,
            );
            dl.add_circle([x + w * 0.68, y + h * 0.38], (h * 0.14).max(1.4), outline)
                .filled(true)
                .build();
        }
        EspIconKind::DefuseKit => {
            let t = (h * 0.20).max(1.6);
            outlined_rect(
                dl,
                [x + w * 0.10, y + (h - t) * 0.5],
                [x + w * 0.90, y + (h + t) * 0.5],
                color,
                outline,
            );
            outlined_rect(
                dl,
                [x + (w - t) * 0.5, y + h * 0.10],
                [x + (w + t) * 0.5, y + h * 0.90],
                color,
                outline,
            );
        }
        EspIconKind::Item => {
            let cx = x + w * 0.5;
            let cy = y + h * 0.5;
            let r = h * 0.38;
            dl.add_circle([cx, cy], r + 0.8, outline)
                .filled(true)
                .build();
            dl.add_circle([cx, cy], r, color).filled(true).build();
        }
    }
}
