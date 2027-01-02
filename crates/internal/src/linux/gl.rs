use std::cell::RefCell;
use std::ffi::{c_char, c_int, c_void};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

use crate::core::sdl_input::{SdlEvent, decode_mouse_wheel, handle_sdl_event_with_wheel};
use crate::linux::elf_patch::{SymbolHook, patch_all_modules, restore_all_patches};

const RTLD_LAZY: c_int = 0x1;
const RTLD_NOLOAD: c_int = 0x4;
const GL_VIEWPORT: u32 = 0x0BA2;

type SdlGlSwapWindowFn = unsafe extern "C" fn(window: *mut c_void);
type SdlPollEventFn = unsafe extern "C" fn(event: *mut SdlEvent) -> c_int;
type SdlWaitEventTimeoutFn = unsafe extern "C" fn(event: *mut SdlEvent, timeout: c_int) -> c_int;
type SdlEventFilterFn = unsafe extern "C" fn(userdata: *mut c_void, event: *mut SdlEvent) -> c_int;
type SdlAddEventWatchFn = unsafe extern "C" fn(filter: SdlEventFilterFn, userdata: *mut c_void);
type SdlDelEventWatchFn = unsafe extern "C" fn(filter: SdlEventFilterFn, userdata: *mut c_void);
type SdlGetMouseStateFn = unsafe extern "C" fn(x: *mut c_int, y: *mut c_int) -> u32;
type SdlGetKeyboardStateFn = unsafe extern "C" fn(numkeys: *mut c_int) -> *const u8;
type SdlShowCursorFn = unsafe extern "C" fn(toggle: c_int) -> c_int;
type SdlSetRelativeMouseModeFn = unsafe extern "C" fn(enabled: c_int) -> c_int;
type SdlGetRelativeMouseModeFn = unsafe extern "C" fn() -> c_int;
type SdlWarpMouseInWindowFn = unsafe extern "C" fn(window: *mut c_void, x: c_int, y: c_int);
type SdlGetWindowSizeFn = unsafe extern "C" fn(window: *mut c_void, w: *mut c_int, h: *mut c_int);

static HOOKS_ACTIVE: AtomicBool = AtomicBool::new(false);
static EVENT_WATCH_ACTIVE: AtomicBool = AtomicBool::new(false);
static DELETE_WAS_DOWN: AtomicBool = AtomicBool::new(false);
static MENU_WAS_OPEN: AtomicBool = AtomicBool::new(false);

static PENDING_WHEEL_X: AtomicI32 = AtomicI32::new(0);
static PENDING_WHEEL_Y: AtomicI32 = AtomicI32::new(0);
static GAME_WANTS_CURSOR: AtomicI32 = AtomicI32::new(-1);
static GAME_WANTS_REL_MOUSE: AtomicI32 = AtomicI32::new(-1);

static REAL_SDL_SWAP: Mutex<usize> = Mutex::new(0);
static REAL_SDL_POLL: Mutex<usize> = Mutex::new(0);
static REAL_SDL_WAIT_EVENT_TIMEOUT: Mutex<usize> = Mutex::new(0);
static REAL_SDL_ADD_EVENT_WATCH: Mutex<usize> = Mutex::new(0);
static REAL_SDL_DEL_EVENT_WATCH: Mutex<usize> = Mutex::new(0);
static REAL_SDL_GET_MOUSE: Mutex<usize> = Mutex::new(0);
static REAL_SDL_GET_REL_MOUSE: Mutex<usize> = Mutex::new(0);
static REAL_SDL_GET_KB: Mutex<usize> = Mutex::new(0);
static REAL_SDL_SHOW_CURSOR: Mutex<usize> = Mutex::new(0);
static REAL_SDL_SET_REL_MOUSE: Mutex<usize> = Mutex::new(0);
static REAL_SDL_GET_REL_MODE: Mutex<usize> = Mutex::new(0);
static REAL_SDL_WARP_MOUSE: Mutex<usize> = Mutex::new(0);
static REAL_SDL_GET_WIN_SIZE: Mutex<usize> = Mutex::new(0);

unsafe extern "C" {
    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn glGetIntegerv(pname: u32, data: *mut c_int);
}

thread_local! {
    static IN_SWAP: RefCell<bool> = const { RefCell::new(false) };
    static PREV_KB_STATE: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn current_viewport() -> (f32, f32) {
    let mut vp = [0 as c_int; 4];
    unsafe { glGetIntegerv(GL_VIEWPORT, vp.as_mut_ptr()) };
    (vp[2].max(0) as f32, vp[3].max(0) as f32)
}

fn apply_cursor_state(show: c_int, rel: c_int) {
    let rel_addr = REAL_SDL_SET_REL_MOUSE.lock().map(|g| *g).unwrap_or(0);
    if rel_addr != 0 && rel >= 0 {
        let set_rel: SdlSetRelativeMouseModeFn = unsafe { std::mem::transmute(rel_addr) };
        unsafe { set_rel(rel) };
    }
    let cur_addr = REAL_SDL_SHOW_CURSOR.lock().map(|g| *g).unwrap_or(0);
    if cur_addr != 0 && show >= 0 {
        let show_cur: SdlShowCursorFn = unsafe { std::mem::transmute(cur_addr) };
        unsafe { show_cur(show) };
    }
}

fn capture_game_cursor_state() {
    let rel_q = REAL_SDL_GET_REL_MODE.lock().map(|g| *g).unwrap_or(0);
    if rel_q != 0 {
        let get_rel: SdlGetRelativeMouseModeFn = unsafe { std::mem::transmute(rel_q) };
        let val = unsafe { get_rel() };
        GAME_WANTS_REL_MOUSE.store(val, Ordering::Relaxed);
    }
    let cur_q = REAL_SDL_SHOW_CURSOR.lock().map(|g| *g).unwrap_or(0);
    if cur_q != 0 {
        let show_cur: SdlShowCursorFn = unsafe { std::mem::transmute(cur_q) };
        let val = unsafe { show_cur(-1) };
        GAME_WANTS_CURSOR.store(val, Ordering::Relaxed);
    }
}

fn sync_input_and_cursor(window: *mut c_void, vp_w: f32, vp_h: f32) {
    let kb_addr = REAL_SDL_GET_KB.lock().map(|g| *g).unwrap_or(0);
    if kb_addr != 0 {
        let get_kb: SdlGetKeyboardStateFn = unsafe { std::mem::transmute(kb_addr) };
        let mut numkeys: c_int = 0;
        let ptr = unsafe { get_kb(&mut numkeys) };
        if !ptr.is_null() && numkeys > 76 {
            let delete_down = unsafe { *ptr.add(76) } != 0;
            let prev = DELETE_WAS_DOWN.swap(delete_down, Ordering::Relaxed);
            if delete_down && !prev {
                crate::core::runtime::toggle_menu();
            }
        }
    }

    let menu_open = crate::core::runtime::is_menu_open();
    let was_open = MENU_WAS_OPEN.swap(menu_open, Ordering::Relaxed);

    if menu_open && !was_open {
        capture_game_cursor_state();
        apply_cursor_state(0, 0);
        if kb_addr != 0 {
            let get_kb: SdlGetKeyboardStateFn = unsafe { std::mem::transmute(kb_addr) };
            let mut numkeys: c_int = 0;
            let state_ptr = unsafe { get_kb(&mut numkeys) };
            if !state_ptr.is_null() && numkeys > 0 {
                let len = (numkeys as usize).min(512);
                let cur = unsafe { std::slice::from_raw_parts(state_ptr, len) };
                PREV_KB_STATE.with(|prev| {
                    prev.borrow_mut().clear();
                    prev.borrow_mut().extend_from_slice(cur);
                });
            }
        }
    } else if !menu_open && was_open {
        let restore_cur = GAME_WANTS_CURSOR.load(Ordering::Relaxed);
        let restore_rel = GAME_WANTS_REL_MOUSE.load(Ordering::Relaxed);
        apply_cursor_state(restore_cur, restore_rel);
        for btn in 0..=2 {
            crate::core::runtime::set_mouse_button(btn, false);
        }
        PENDING_WHEEL_X.store(0, Ordering::Relaxed);
        PENDING_WHEEL_Y.store(0, Ordering::Relaxed);
    }

    let mouse_addr = REAL_SDL_GET_MOUSE.lock().map(|g| *g).unwrap_or(0);
    if mouse_addr != 0 {
        let get_mouse: SdlGetMouseStateFn = unsafe { std::mem::transmute(mouse_addr) };
        let mut mx: c_int = 0;
        let mut my: c_int = 0;
        let buttons = unsafe { get_mouse(&mut mx, &mut my) };

        crate::core::runtime::set_mouse_button(3, (buttons & 8) != 0);
        crate::core::runtime::set_mouse_button(4, (buttons & 16) != 0);

        if menu_open {
            let wx = PENDING_WHEEL_X.swap(0, Ordering::AcqRel);
            let wy = PENDING_WHEEL_Y.swap(0, Ordering::AcqRel);
            if wx != 0 || wy != 0 {
                crate::core::runtime::set_mouse_wheel(wx as f32 / 1000.0, wy as f32 / 1000.0);
            }

            let (mut sx, mut sy) = (1.0_f32, 1.0_f32);
            let ws_addr = REAL_SDL_GET_WIN_SIZE.lock().map(|g| *g).unwrap_or(0);
            if ws_addr != 0 && !window.is_null() {
                let get_ws: SdlGetWindowSizeFn = unsafe { std::mem::transmute(ws_addr) };
                let mut ww: c_int = 0;
                let mut wh: c_int = 0;
                unsafe { get_ws(window, &mut ww, &mut wh) };
                if ww > 0 && wh > 0 && vp_w > 0.0 && vp_h > 0.0 {
                    sx = vp_w / (ww as f32);
                    sy = vp_h / (wh as f32);
                }
            }

            crate::core::runtime::set_mouse_pos((mx as f32) * sx, (my as f32) * sy);
            crate::core::runtime::set_mouse_button(0, (buttons & 1) != 0);
            crate::core::runtime::set_mouse_button(2, (buttons & 2) != 0);
            crate::core::runtime::set_mouse_button(1, (buttons & 4) != 0);
        }
    }

    let kb_addr = REAL_SDL_GET_KB.lock().map(|g| *g).unwrap_or(0);
    if kb_addr != 0 {
        let get_kb: SdlGetKeyboardStateFn = unsafe { std::mem::transmute(kb_addr) };
        let mut numkeys: c_int = 0;
        let state_ptr = unsafe { get_kb(&mut numkeys) };
        if !state_ptr.is_null() && numkeys > 0 {
            let len = (numkeys as usize).min(512);
            let cur = unsafe { std::slice::from_raw_parts(state_ptr, len) };
            PREV_KB_STATE.with(|prev| {
                let mut buf = prev.borrow_mut();
                if buf.len() != len {
                    buf.clear();
                    buf.extend_from_slice(cur);
                    return;
                }
                for (scancode, (&now, prev_b)) in cur.iter().zip(buf.iter_mut()).enumerate() {
                    if scancode == 76 {
                        *prev_b = now;
                        continue;
                    }
                    if (now != 0) != (*prev_b != 0) {
                        if let Some(key) = crate::core::sdl_input::map_scancode(scancode as i32) {
                            crate::core::runtime::set_key(key, now != 0);
                        }
                        *prev_b = now;
                    }
                }
            });
        }
    }
}

unsafe extern "C" fn hooked_sdl_gl_swap_window(window: *mut c_void) {
    if HOOKS_ACTIVE.load(Ordering::Acquire) {
        let already = IN_SWAP.with(|c| {
            let v = *c.borrow();
            *c.borrow_mut() = true;
            v
        });
        if !already {
            let (w, h) = current_viewport();
            sync_input_and_cursor(window, w, h);
            if w > 0.0 && h > 0.0 {
                crate::render_overlay_frame(w, h, crate::system::gl::next_frame_dt());
            }
            IN_SWAP.with(|c| *c.borrow_mut() = false);
        }
    }

    let addr = REAL_SDL_SWAP.lock().map(|g| *g).unwrap_or(0);
    if addr != 0 {
        let real: SdlGlSwapWindowFn = unsafe { std::mem::transmute(addr) };
        unsafe { real(window) };
    }
}

unsafe extern "C" fn sdl_event_watch_cb(_userdata: *mut c_void, event: *mut SdlEvent) -> c_int {
    if !HOOKS_ACTIVE.load(Ordering::Acquire)
        || event.is_null()
        || !crate::core::runtime::is_menu_open()
    {
        return 1;
    }
    if let Some((x, y)) = decode_mouse_wheel(unsafe { &*event }) {
        PENDING_WHEEL_X.fetch_add((x * 1000.0) as i32, Ordering::Relaxed);
        PENDING_WHEEL_Y.fetch_add((y * 1000.0) as i32, Ordering::Relaxed);
    }
    1
}

unsafe extern "C" fn hooked_sdl_poll_event(event: *mut SdlEvent) -> c_int {
    let addr = REAL_SDL_POLL.lock().map(|g| *g).unwrap_or(0);
    if addr == 0 {
        return 0;
    }
    let real: SdlPollEventFn = unsafe { std::mem::transmute(addr) };
    let forward_wheel = !EVENT_WATCH_ACTIVE.load(Ordering::Acquire);

    loop {
        let res = unsafe { real(event) };
        if res == 0 || event.is_null() || !HOOKS_ACTIVE.load(Ordering::Acquire) {
            return res;
        }
        let consumed = handle_sdl_event_with_wheel(unsafe { &*event }, forward_wheel);
        if !consumed {
            return res;
        }
    }
}

unsafe extern "C" fn hooked_sdl_wait_event_timeout(event: *mut SdlEvent, timeout: c_int) -> c_int {
    let addr = REAL_SDL_WAIT_EVENT_TIMEOUT.lock().map(|g| *g).unwrap_or(0);
    if addr == 0 {
        return 0;
    }
    let real: SdlWaitEventTimeoutFn = unsafe { std::mem::transmute(addr) };
    let forward_wheel = !EVENT_WATCH_ACTIVE.load(Ordering::Acquire);
    loop {
        let res = unsafe { real(event, timeout) };
        if res == 0 || event.is_null() || !HOOKS_ACTIVE.load(Ordering::Acquire) {
            return res;
        }
        if !handle_sdl_event_with_wheel(unsafe { &*event }, forward_wheel) {
            return res;
        }
        if timeout > 0 {
            return 0;
        }
    }
}

unsafe extern "C" fn hooked_sdl_get_mouse_state(x: *mut c_int, y: *mut c_int) -> u32 {
    let addr = REAL_SDL_GET_MOUSE.lock().map(|g| *g).unwrap_or(0);
    if addr == 0 {
        return 0;
    }
    let real: SdlGetMouseStateFn = unsafe { std::mem::transmute(addr) };
    let buttons = unsafe { real(x, y) };
    if HOOKS_ACTIVE.load(Ordering::Acquire) && crate::core::runtime::is_menu_open() {
        return 0;
    }
    buttons
}

unsafe extern "C" fn hooked_sdl_get_rel_mouse_state(x: *mut c_int, y: *mut c_int) -> u32 {
    let addr = REAL_SDL_GET_REL_MOUSE.lock().map(|g| *g).unwrap_or(0);
    if addr == 0 {
        return 0;
    }
    let real: SdlGetMouseStateFn = unsafe { std::mem::transmute(addr) };
    let buttons = unsafe { real(x, y) };
    if HOOKS_ACTIVE.load(Ordering::Acquire) && crate::core::runtime::is_menu_open() {
        if !x.is_null() {
            unsafe { *x = 0 };
        }
        if !y.is_null() {
            unsafe { *y = 0 };
        }
        return 0;
    }
    buttons
}

unsafe extern "C" fn hooked_sdl_warp_mouse_in_window(window: *mut c_void, x: c_int, y: c_int) {
    if HOOKS_ACTIVE.load(Ordering::Acquire) && crate::core::runtime::is_menu_open() {
        return;
    }
    let addr = REAL_SDL_WARP_MOUSE.lock().map(|g| *g).unwrap_or(0);
    if addr != 0 {
        let real: SdlWarpMouseInWindowFn = unsafe { std::mem::transmute(addr) };
        unsafe { real(window, x, y) };
    }
}

unsafe extern "C" fn hooked_sdl_show_cursor(toggle: c_int) -> c_int {
    if HOOKS_ACTIVE.load(Ordering::Acquire) && crate::core::runtime::is_menu_open() {
        if toggle == 0 || toggle == 1 {
            GAME_WANTS_CURSOR.store(toggle, Ordering::Relaxed);
        }
        return GAME_WANTS_CURSOR.load(Ordering::Relaxed);
    }
    let addr = REAL_SDL_SHOW_CURSOR.lock().map(|g| *g).unwrap_or(0);
    if addr == 0 {
        return 0;
    }
    let real: SdlShowCursorFn = unsafe { std::mem::transmute(addr) };
    let res = unsafe { real(toggle) };
    if toggle == 0 || toggle == 1 {
        GAME_WANTS_CURSOR.store(toggle, Ordering::Relaxed);
    }
    res
}

unsafe extern "C" fn hooked_sdl_set_rel_mouse_mode(enabled: c_int) -> c_int {
    if HOOKS_ACTIVE.load(Ordering::Acquire) && crate::core::runtime::is_menu_open() {
        GAME_WANTS_REL_MOUSE.store(enabled, Ordering::Relaxed);
        return 0;
    }
    let addr = REAL_SDL_SET_REL_MOUSE.lock().map(|g| *g).unwrap_or(0);
    if addr == 0 {
        return 0;
    }
    let real: SdlSetRelativeMouseModeFn = unsafe { std::mem::transmute(addr) };
    let res = unsafe { real(enabled) };
    GAME_WANTS_REL_MOUSE.store(enabled, Ordering::Relaxed);
    res
}

fn resolve_real_symbols() {
    unsafe {
        let sdl_handle = dlopen(c"libSDL2-2.0.so.0".as_ptr(), RTLD_NOLOAD | RTLD_LAZY);
        if !sdl_handle.is_null() {
            let pairs: [(&std::ffi::CStr, &Mutex<usize>); 13] = [
                (c"SDL_GL_SwapWindow", &REAL_SDL_SWAP),
                (c"SDL_PollEvent", &REAL_SDL_POLL),
                (c"SDL_WaitEventTimeout", &REAL_SDL_WAIT_EVENT_TIMEOUT),
                (c"SDL_AddEventWatch", &REAL_SDL_ADD_EVENT_WATCH),
                (c"SDL_DelEventWatch", &REAL_SDL_DEL_EVENT_WATCH),
                (c"SDL_GetMouseState", &REAL_SDL_GET_MOUSE),
                (c"SDL_GetRelativeMouseState", &REAL_SDL_GET_REL_MOUSE),
                (c"SDL_GetKeyboardState", &REAL_SDL_GET_KB),
                (c"SDL_ShowCursor", &REAL_SDL_SHOW_CURSOR),
                (c"SDL_SetRelativeMouseMode", &REAL_SDL_SET_REL_MOUSE),
                (c"SDL_GetRelativeMouseMode", &REAL_SDL_GET_REL_MODE),
                (c"SDL_WarpMouseInWindow", &REAL_SDL_WARP_MOUSE),
                (c"SDL_GetWindowSize", &REAL_SDL_GET_WIN_SIZE),
            ];
            for (name, slot) in pairs {
                let sym = dlsym(sdl_handle, name.as_ptr());
                if !sym.is_null()
                    && let Ok(mut g) = slot.lock()
                {
                    *g = sym as usize;
                }
            }
        }
    }
}

pub fn install_hooks() -> bool {
    if HOOKS_ACTIVE.load(Ordering::Acquire) {
        return true;
    }

    resolve_real_symbols();
    capture_game_cursor_state();
    let hooks = [
        SymbolHook {
            name: b"SDL_GL_SwapWindow",
            target: hooked_sdl_gl_swap_window as *const () as usize,
        },
        SymbolHook {
            name: b"SDL_PollEvent",
            target: hooked_sdl_poll_event as *const () as usize,
        },
        SymbolHook {
            name: b"SDL_WaitEventTimeout",
            target: hooked_sdl_wait_event_timeout as *const () as usize,
        },
        SymbolHook {
            name: b"SDL_GetMouseState",
            target: hooked_sdl_get_mouse_state as *const () as usize,
        },
        SymbolHook {
            name: b"SDL_GetRelativeMouseState",
            target: hooked_sdl_get_rel_mouse_state as *const () as usize,
        },
        SymbolHook {
            name: b"SDL_WarpMouseInWindow",
            target: hooked_sdl_warp_mouse_in_window as *const () as usize,
        },
        SymbolHook {
            name: b"SDL_ShowCursor",
            target: hooked_sdl_show_cursor as *const () as usize,
        },
        SymbolHook {
            name: b"SDL_SetRelativeMouseMode",
            target: hooked_sdl_set_rel_mouse_mode as *const () as usize,
        },
    ];
    patch_all_modules(&hooks);
    HOOKS_ACTIVE.store(true, Ordering::Release);
    let add_watch = REAL_SDL_ADD_EVENT_WATCH.lock().map(|g| *g).unwrap_or(0);
    if add_watch != 0 {
        let add_fn: SdlAddEventWatchFn = unsafe { std::mem::transmute(add_watch) };
        unsafe { add_fn(sdl_event_watch_cb, std::ptr::null_mut()) };
        EVENT_WATCH_ACTIVE.store(true, Ordering::Release);
    }
    true
}

pub fn uninstall_hooks() {
    if !HOOKS_ACTIVE.swap(false, Ordering::AcqRel) {
        return;
    }

    if EVENT_WATCH_ACTIVE.swap(false, Ordering::AcqRel) {
        let del_watch = REAL_SDL_DEL_EVENT_WATCH.lock().map(|g| *g).unwrap_or(0);
        if del_watch != 0 {
            let del_fn: SdlDelEventWatchFn = unsafe { std::mem::transmute(del_watch) };
            unsafe { del_fn(sdl_event_watch_cb, std::ptr::null_mut()) };
        }
    }

    let restore_cur = GAME_WANTS_CURSOR.load(Ordering::Relaxed);
    let restore_rel = GAME_WANTS_REL_MOUSE.load(Ordering::Relaxed);
    apply_cursor_state(restore_cur, restore_rel);
    MENU_WAS_OPEN.store(false, Ordering::Relaxed);

    restore_all_patches();
}

extern "C" fn on_library_load() {
    let _ = crate::core::runtime::init();
}

extern "C" fn on_library_unload() {
    uninstall_hooks();
    crate::core::runtime::shutdown();
}

#[used]
#[unsafe(link_section = ".init_array")]
static INIT_ARRAY: extern "C" fn() = on_library_load;

#[used]
#[unsafe(link_section = ".fini_array")]
static FINI_ARRAY: extern "C" fn() = on_library_unload;
