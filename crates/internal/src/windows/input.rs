use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};

use imgui::Key;

use crate::system::input::InputSnapshot;

const VK_DELETE: i32 = 0x2E;
const VK_LBUTTON: i32 = 0x01;
const VK_RBUTTON: i32 = 0x02;
const VK_XBUTTON1: i32 = 0x05;
const VK_XBUTTON2: i32 = 0x06;

#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetAsyncKeyState(vkey: i32) -> i16;
    fn GetCursorPos(pt: *mut Point) -> i32;
    fn GetForegroundWindow() -> *mut std::ffi::c_void;
    fn ScreenToClient(hwnd: *mut std::ffi::c_void, pt: *mut Point) -> i32;
}

static DELETE_WAS_DOWN: AtomicBool = AtomicBool::new(false);

struct KeyboardState {
    was_open: bool,
    keys: [bool; 256],
}

thread_local! {
    static KB_STATE: RefCell<KeyboardState> = const {
        RefCell::new(KeyboardState {
            was_open: false,
            keys: [false; 256],
        })
    };
}

fn is_down(vkey: i32) -> bool {
    unsafe { (GetAsyncKeyState(vkey) as u16 & 0x8000) != 0 }
}

fn vk_to_key(vk: i32) -> Option<Key> {
    Some(match vk {
        0x08 => Key::Backspace,
        0x09 => Key::Tab,
        0x0D => Key::Enter,
        0x13 => Key::Pause,
        0x14 => Key::CapsLock,
        0x1B => Key::Escape,
        0x20 => Key::Space,
        0x21 => Key::PageUp,
        0x22 => Key::PageDown,
        0x23 => Key::End,
        0x24 => Key::Home,
        0x25 => Key::LeftArrow,
        0x26 => Key::UpArrow,
        0x27 => Key::RightArrow,
        0x28 => Key::DownArrow,
        0x2C => Key::PrintScreen,
        0x2D => Key::Insert,
        0x2E => Key::Delete,
        0x30..=0x39 => match vk {
            0x30 => Key::Alpha0,
            0x31 => Key::Alpha1,
            0x32 => Key::Alpha2,
            0x33 => Key::Alpha3,
            0x34 => Key::Alpha4,
            0x35 => Key::Alpha5,
            0x36 => Key::Alpha6,
            0x37 => Key::Alpha7,
            0x38 => Key::Alpha8,
            _ => Key::Alpha9,
        },
        0x41..=0x5A => match vk {
            0x41 => Key::A,
            0x42 => Key::B,
            0x43 => Key::C,
            0x44 => Key::D,
            0x45 => Key::E,
            0x46 => Key::F,
            0x47 => Key::G,
            0x48 => Key::H,
            0x49 => Key::I,
            0x4A => Key::J,
            0x4B => Key::K,
            0x4C => Key::L,
            0x4D => Key::M,
            0x4E => Key::N,
            0x4F => Key::O,
            0x50 => Key::P,
            0x51 => Key::Q,
            0x52 => Key::R,
            0x53 => Key::S,
            0x54 => Key::T,
            0x55 => Key::U,
            0x56 => Key::V,
            0x57 => Key::W,
            0x58 => Key::X,
            0x59 => Key::Y,
            _ => Key::Z,
        },
        0x5B => Key::LeftSuper,
        0x5C => Key::RightSuper,
        0x5D => Key::Menu,
        0x60 => Key::Keypad0,
        0x61 => Key::Keypad1,
        0x62 => Key::Keypad2,
        0x63 => Key::Keypad3,
        0x64 => Key::Keypad4,
        0x65 => Key::Keypad5,
        0x66 => Key::Keypad6,
        0x67 => Key::Keypad7,
        0x68 => Key::Keypad8,
        0x69 => Key::Keypad9,
        0x6A => Key::KeypadMultiply,
        0x6B => Key::KeypadAdd,
        0x6D => Key::KeypadSubtract,
        0x6E => Key::KeypadDecimal,
        0x6F => Key::KeypadDivide,
        0x90 => Key::NumLock,
        0x91 => Key::ScrollLock,
        0xA0 => Key::LeftShift,
        0xA1 => Key::RightShift,
        0xA2 => Key::LeftCtrl,
        0xA3 => Key::RightCtrl,
        0xA4 => Key::LeftAlt,
        0xA5 => Key::RightAlt,
        0xBA => Key::Semicolon,
        0xBB => Key::Equal,
        0xBC => Key::Comma,
        0xBD => Key::Minus,
        0xBE => Key::Period,
        0xBF => Key::Slash,
        0xC0 => Key::GraveAccent,
        0xDB => Key::LeftBracket,
        0xDC => Key::Backslash,
        0xDD => Key::RightBracket,
        0xDE => Key::Apostrophe,
        _ => return None,
    })
}

/// Forwards physical keyboard transitions to `simona-ui::backend::input::InputHandler`
/// every frame so both menu shortcuts and global keybinds work regardless of menu state.
pub fn poll_keyboard(_menu_open: bool) {
    use simona_ui::backend::input::{KeyInputEvent, Modifiers, PhysicalKey};

    KB_STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        if !state.was_open {
            state.was_open = true;
            for (vk, key_down) in state.keys.iter_mut().enumerate() {
                *key_down = is_down(vk as i32);
            }
            return;
        }
        let modifiers = Modifiers {
            ctrl: is_down(0x11) || is_down(0xA2) || is_down(0xA3),
            shift: is_down(0x10) || is_down(0xA0) || is_down(0xA1),
            alt: is_down(0x12) || is_down(0xA4) || is_down(0xA5),
            super_key: is_down(0x5B) || is_down(0x5C),
        };
        for (vk, key_down) in state.keys.iter_mut().enumerate() {
            let down = is_down(vk as i32);
            if down != *key_down {
                if let Some(phys) = PhysicalKey::from_win32_vk(vk as u32) {
                    crate::core::runtime::handle_key_event(KeyInputEvent {
                        key: Some(phys),
                        pressed: down,
                        repeat: false,
                        modifiers,
                        text: None,
                    });
                } else if let Some(key) = vk_to_key(vk as i32) {
                    crate::simona_cs16_set_key(key, down);
                }
                *key_down = down;
            }
        }
    });
}

pub fn poll_input() -> InputSnapshot {
    let delete_down = unsafe { (GetAsyncKeyState(VK_DELETE) as u16 & 0x8000) != 0 };
    let prev = DELETE_WAS_DOWN.swap(delete_down, Ordering::Relaxed);
    let toggle_menu = delete_down && !prev;

    let mouse_left = unsafe { (GetAsyncKeyState(VK_LBUTTON) as u16 & 0x8000) != 0 };
    let mouse_right = unsafe { (GetAsyncKeyState(VK_RBUTTON) as u16 & 0x8000) != 0 };
    let mouse_x1 = unsafe { (GetAsyncKeyState(VK_XBUTTON1) as u16 & 0x8000) != 0 };
    let mouse_x2 = unsafe { (GetAsyncKeyState(VK_XBUTTON2) as u16 & 0x8000) != 0 };

    let mut pt = Point { x: 0, y: 0 };
    let mouse_pos = unsafe {
        let hwnd = GetForegroundWindow();
        if GetCursorPos(&mut pt) != 0 && !hwnd.is_null() && ScreenToClient(hwnd, &mut pt) != 0 {
            Some((pt.x as f32, pt.y as f32))
        } else {
            None
        }
    };

    InputSnapshot {
        toggle_menu,
        mouse_pos,
        mouse_left,
        mouse_right,
        mouse_x1,
        mouse_x2,
    }
}
