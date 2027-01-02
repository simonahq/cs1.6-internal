//! Platform-independent SDL2 event decoding (identical ABI on Linux i386 and Windows x86).

use std::ffi::CStr;

use imgui::Key;

use crate::core::runtime;

use crate::core::constants::sdl;

#[repr(C)]
pub struct SdlEvent {
    pub ty: u32,
    pub padding: [u8; 52],
}

pub fn map_scancode(scancode: i32) -> Option<Key> {
    match scancode {
        4 => Some(Key::A),
        5 => Some(Key::B),
        6 => Some(Key::C),
        7 => Some(Key::D),
        8 => Some(Key::E),
        9 => Some(Key::F),
        10 => Some(Key::G),
        11 => Some(Key::H),
        12 => Some(Key::I),
        13 => Some(Key::J),
        14 => Some(Key::K),
        15 => Some(Key::L),
        16 => Some(Key::M),
        17 => Some(Key::N),
        18 => Some(Key::O),
        19 => Some(Key::P),
        20 => Some(Key::Q),
        21 => Some(Key::R),
        22 => Some(Key::S),
        23 => Some(Key::T),
        24 => Some(Key::U),
        25 => Some(Key::V),
        26 => Some(Key::W),
        27 => Some(Key::X),
        28 => Some(Key::Y),
        29 => Some(Key::Z),
        30 => Some(Key::Alpha1),
        31 => Some(Key::Alpha2),
        32 => Some(Key::Alpha3),
        33 => Some(Key::Alpha4),
        34 => Some(Key::Alpha5),
        35 => Some(Key::Alpha6),
        36 => Some(Key::Alpha7),
        37 => Some(Key::Alpha8),
        38 => Some(Key::Alpha9),
        39 => Some(Key::Alpha0),
        40 => Some(Key::Enter),
        41 => Some(Key::Escape),
        42 => Some(Key::Backspace),
        43 => Some(Key::Tab),
        44 => Some(Key::Space),
        45 => Some(Key::Minus),
        46 => Some(Key::Equal),
        47 => Some(Key::LeftBracket),
        48 => Some(Key::RightBracket),
        49 => Some(Key::Backslash),
        51 => Some(Key::Semicolon),
        52 => Some(Key::Apostrophe),
        53 => Some(Key::GraveAccent),
        54 => Some(Key::Comma),
        55 => Some(Key::Period),
        56 => Some(Key::Slash),
        58 => Some(Key::F1),
        59 => Some(Key::F2),
        60 => Some(Key::F3),
        61 => Some(Key::F4),
        62 => Some(Key::F5),
        63 => Some(Key::F6),
        64 => Some(Key::F7),
        65 => Some(Key::F8),
        66 => Some(Key::F9),
        67 => Some(Key::F10),
        68 => Some(Key::F11),
        69 => Some(Key::F12),
        73 => Some(Key::Insert),
        74 => Some(Key::Home),
        75 => Some(Key::PageUp),
        76 => Some(Key::Delete),
        77 => Some(Key::End),
        78 => Some(Key::PageDown),
        79 => Some(Key::RightArrow),
        80 => Some(Key::LeftArrow),
        81 => Some(Key::DownArrow),
        82 => Some(Key::UpArrow),
        224 => Some(Key::LeftCtrl),
        225 => Some(Key::LeftShift),
        226 => Some(Key::LeftAlt),
        228 => Some(Key::RightCtrl),
        229 => Some(Key::RightShift),
        230 => Some(Key::RightAlt),
        _ => None,
    }
}

/// Extracts `(x, y)` scroll deltas from an `sdl::SDL_MOUSEWHEEL` event, respecting flipped direction.
pub fn decode_mouse_wheel(ev: &SdlEvent) -> Option<(f32, f32)> {
    if ev.ty != sdl::SDL_MOUSEWHEEL {
        return None;
    }
    let raw = ev as *const SdlEvent as *const u8;
    let mut x = unsafe { raw.add(16).cast::<i32>().read_unaligned() } as f32;
    let mut y = unsafe { raw.add(20).cast::<i32>().read_unaligned() } as f32;
    let direction = unsafe { raw.add(24).cast::<u32>().read_unaligned() };
    if direction == sdl::SDL_MOUSEWHEEL_FLIPPED {
        x = -x;
        y = -y;
    }
    Some((x, y))
}

/// Processes an `SDL_Event` polled by the game.
/// Returns `true` if the event should be consumed by the overlay (not forwarded to CS 1.6).
#[allow(dead_code)]
pub fn handle_sdl_event(ev: &SdlEvent) -> bool {
    handle_sdl_event_with_wheel(ev, true)
}

/// Processes an `SDL_Event`, optionally skipping wheel forwarding when an event watch handles it.
pub fn handle_sdl_event_with_wheel(ev: &SdlEvent, forward_wheel: bool) -> bool {
    let raw = ev as *const SdlEvent as *const u8;
    match ev.ty {
        sdl::SDL_KEYDOWN => {
            let scancode = unsafe { raw.add(16).cast::<i32>().read_unaligned() };
            let sym = unsafe { raw.add(20).cast::<i32>().read_unaligned() };
            if scancode == sdl::SDL_SCANCODE_DELETE || sym == sdl::SDLK_DELETE {
                return true;
            }
            runtime::is_menu_open()
        }
        sdl::SDL_KEYUP => {
            // Never swallow key-up events so held game keys cannot get stuck after opening the menu.
            let scancode = unsafe { raw.add(16).cast::<i32>().read_unaligned() };
            let sym = unsafe { raw.add(20).cast::<i32>().read_unaligned() };
            scancode == sdl::SDL_SCANCODE_DELETE || sym == sdl::SDLK_DELETE
        }
        sdl::SDL_TEXTINPUT => {
            if runtime::is_menu_open() {
                // SDL_TextInputEvent.text starts at offset 12 (32-byte null-terminated UTF-8).
                let text_ptr = unsafe { raw.add(12).cast::<std::ffi::c_char>() };
                if let Ok(s) = unsafe { CStr::from_ptr(text_ptr) }.to_str() {
                    for ch in s.chars() {
                        runtime::add_input_char(ch);
                    }
                }
                return true;
            }
            false
        }
        sdl::SDL_MOUSEMOTION => runtime::is_menu_open(),
        sdl::SDL_MOUSEBUTTONDOWN => runtime::is_menu_open(),
        sdl::SDL_MOUSEBUTTONUP => false,
        sdl::SDL_MOUSEWHEEL => {
            if forward_wheel && let Some((x, y)) = decode_mouse_wheel(ev) {
                runtime::set_mouse_wheel(x, y);
            }
            runtime::is_menu_open()
        }
        _ => false,
    }
}
