#[cfg(target_os = "linux")]
use crate::linux::input as os_input;
#[cfg(target_os = "windows")]
use crate::windows::input as os_input;

#[allow(dead_code)]
#[derive(Debug, Default, Clone, Copy)]
pub struct InputSnapshot {
    pub toggle_menu: bool,
    pub mouse_pos: Option<(f32, f32)>,
    pub mouse_left: bool,
    pub mouse_right: bool,
    pub mouse_x1: bool,
    pub mouse_x2: bool,
}

#[allow(dead_code)]
pub fn poll_input() -> InputSnapshot {
    os_input::poll_input()
}

#[allow(dead_code)]
pub fn poll_keyboard(menu_open: bool) {
    os_input::poll_keyboard(menu_open);
}
