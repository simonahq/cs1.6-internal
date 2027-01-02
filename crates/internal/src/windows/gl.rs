use std::ffi::{c_int, c_void};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

use crate::system::memory::InlineDetour;

const GL_VIEWPORT: u32 = 0x0BA2;
const DLL_PROCESS_ATTACH: u32 = 1;
const DLL_PROCESS_DETACH: u32 = 0;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleA(module_name: *const std::ffi::c_char) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, proc_name: *const std::ffi::c_char) -> *mut c_void;
    fn DisableThreadLibraryCalls(module: *mut c_void) -> i32;
    fn CreateThread(
        security: *mut c_void,
        stack_size: usize,
        start: Option<unsafe extern "system" fn(*mut c_void) -> u32>,
        param: *mut c_void,
        flags: u32,
        thread_id: *mut u32,
    ) -> *mut c_void;
    fn CloseHandle(handle: *mut c_void) -> i32;
    fn Sleep(ms: u32);
}

#[link(name = "opengl32")]
unsafe extern "system" {
    fn glGetIntegerv(pname: u32, data: *mut c_int);
}

#[link(name = "user32")]
unsafe extern "system" {
    fn ClipCursor(rect: *const c_void) -> i32;
}

type WglSwapBuffersFn = unsafe extern "system" fn(hdc: *mut c_void) -> i32;
type SetCursorPosFn = unsafe extern "system" fn(x: c_int, y: c_int) -> i32;
type ClipCursorFn = unsafe extern "system" fn(rect: *const c_void) -> i32;
type SdlSetRelMouseFn = unsafe extern "C" fn(enabled: c_int) -> c_int;
type SdlGetRelMouseFn = unsafe extern "C" fn() -> c_int;
type SdlGetRelMouseStateFn = unsafe extern "C" fn(x: *mut c_int, y: *mut c_int) -> u32;
type SdlWarpMouseFn = unsafe extern "C" fn(window: *mut c_void, x: c_int, y: c_int);
type SdlShowCursorFn = unsafe extern "C" fn(toggle: c_int) -> c_int;
type SdlPollEventFn = unsafe extern "C" fn(*mut crate::core::sdl_input::SdlEvent) -> c_int;

static SET_CURSOR_DETOUR: InlineDetour = InlineDetour::new();
static CLIP_CURSOR_DETOUR: InlineDetour = InlineDetour::new();
static SDL_REL_STATE_DETOUR: InlineDetour = InlineDetour::new();
static SDL_WARP_DETOUR: InlineDetour = InlineDetour::new();
static SDL_SET_REL_DETOUR: InlineDetour = InlineDetour::new();
static SDL_SHOW_CUR_DETOUR: InlineDetour = InlineDetour::new();
static SDL_POLL_DETOUR: InlineDetour = InlineDetour::new();
static LAST_MENU_OPEN: AtomicBool = AtomicBool::new(false);
static SAVED_REL_MOUSE: AtomicI32 = AtomicI32::new(-1);
static SAVED_SHOW_CURSOR: AtomicI32 = AtomicI32::new(-1);

unsafe extern "C" fn hooked_sdl_get_rel_mouse_state(x: *mut c_int, y: *mut c_int) -> u32 {
    if HOOKS_ACTIVE.load(Ordering::Acquire) && crate::simona_cs16_is_menu_open() {
        if !x.is_null() {
            unsafe { x.write(0) };
        }
        if !y.is_null() {
            unsafe { y.write(0) };
        }
        return 0;
    }
    let tramp = SDL_REL_STATE_DETOUR.trampoline();
    if tramp != 0 {
        let orig: SdlGetRelMouseStateFn = unsafe { std::mem::transmute(tramp) };
        return unsafe { orig(x, y) };
    }
    0
}

unsafe extern "C" fn hooked_sdl_warp_mouse(window: *mut c_void, x: c_int, y: c_int) {
    if HOOKS_ACTIVE.load(Ordering::Acquire) && crate::simona_cs16_is_menu_open() {
        return;
    }
    let tramp = SDL_WARP_DETOUR.trampoline();
    if tramp != 0 {
        let orig: SdlWarpMouseFn = unsafe { std::mem::transmute(tramp) };
        unsafe { orig(window, x, y) };
    }
}

unsafe extern "C" fn hooked_sdl_set_rel_mouse_mode(enabled: c_int) -> c_int {
    if HOOKS_ACTIVE.load(Ordering::Acquire) && crate::simona_cs16_is_menu_open() {
        SAVED_REL_MOUSE.store(enabled, Ordering::Relaxed);
        return 0;
    }
    let tramp = SDL_SET_REL_DETOUR.trampoline();
    if tramp != 0 {
        let orig: SdlSetRelMouseFn = unsafe { std::mem::transmute(tramp) };
        let res = unsafe { orig(enabled) };
        SAVED_REL_MOUSE.store(enabled, Ordering::Relaxed);
        return res;
    }
    0
}

unsafe extern "C" fn hooked_sdl_poll_event(
    event: *mut crate::core::sdl_input::SdlEvent,
) -> c_int {
    let tramp = SDL_POLL_DETOUR.trampoline();
    if tramp == 0 {
        return 0;
    }
    let orig: SdlPollEventFn = unsafe { std::mem::transmute(tramp) };
    loop {
        let res = unsafe { orig(event) };
        if res == 0 || event.is_null() || !HOOKS_ACTIVE.load(Ordering::Acquire) {
            return res;
        }
        let consumed = crate::core::sdl_input::handle_sdl_event_with_wheel(unsafe { &*event }, true);
        if !consumed {
            return res;
        }
    }
}

unsafe extern "C" fn hooked_sdl_show_cursor(toggle: c_int) -> c_int {
    if HOOKS_ACTIVE.load(Ordering::Acquire) && crate::simona_cs16_is_menu_open() {
        if toggle == 0 || toggle == 1 {
            SAVED_SHOW_CURSOR.store(toggle, Ordering::Relaxed);
        }
        return 1;
    }
    let tramp = SDL_SHOW_CUR_DETOUR.trampoline();
    if tramp != 0 {
        let orig: SdlShowCursorFn = unsafe { std::mem::transmute(tramp) };
        let res = unsafe { orig(toggle) };
        if toggle == 0 || toggle == 1 {
            SAVED_SHOW_CURSOR.store(toggle, Ordering::Relaxed);
        }
        return res;
    }
    0
}

unsafe extern "system" fn hooked_set_cursor_pos(x: c_int, y: c_int) -> i32 {
    if HOOKS_ACTIVE.load(Ordering::Acquire) && crate::simona_cs16_is_menu_open() {
        return 1;
    }
    let tramp = SET_CURSOR_DETOUR.trampoline();
    if tramp != 0 {
        let orig: SetCursorPosFn = unsafe { std::mem::transmute(tramp) };
        return unsafe { orig(x, y) };
    }
    1
}

unsafe extern "system" fn hooked_clip_cursor(rect: *const c_void) -> i32 {
    let arg = if HOOKS_ACTIVE.load(Ordering::Acquire) && crate::simona_cs16_is_menu_open() {
        std::ptr::null()
    } else {
        rect
    };
    let tramp = CLIP_CURSOR_DETOUR.trampoline();
    if tramp != 0 {
        let orig: ClipCursorFn = unsafe { std::mem::transmute(tramp) };
        return unsafe { orig(arg) };
    }
    1
}

fn sync_windows_cursor_lock(menu_open: bool) {
    let was_open = LAST_MENU_OPEN.swap(menu_open, Ordering::AcqRel);
    if menu_open == was_open {
        return;
    }
    unsafe {
        let sdl = GetModuleHandleA(c"SDL2.dll".as_ptr());
        let get_rel = if !sdl.is_null() {
            GetProcAddress(sdl, c"SDL_GetRelativeMouseMode".as_ptr())
        } else {
            std::ptr::null_mut()
        };
        // Call the unhooked trampolines when detours are installed so our hooks don't intercept our own calls.
        let set_rel_addr = SDL_SET_REL_DETOUR.trampoline();
        let set_rel = if set_rel_addr != 0 {
            set_rel_addr as *mut c_void
        } else if !sdl.is_null() {
            GetProcAddress(sdl, c"SDL_SetRelativeMouseMode".as_ptr())
        } else {
            std::ptr::null_mut()
        };
        let show_cur_addr = SDL_SHOW_CUR_DETOUR.trampoline();
        let show_cur = if show_cur_addr != 0 {
            show_cur_addr as *mut c_void
        } else if !sdl.is_null() {
            GetProcAddress(sdl, c"SDL_ShowCursor".as_ptr())
        } else {
            std::ptr::null_mut()
        };

        if menu_open {
            if !get_rel.is_null() {
                let f: SdlGetRelMouseFn = std::mem::transmute(get_rel);
                SAVED_REL_MOUSE.store(f(), Ordering::Relaxed);
            }
            if !show_cur.is_null() {
                let f: SdlShowCursorFn = std::mem::transmute(show_cur);
                SAVED_SHOW_CURSOR.store(f(-1), Ordering::Relaxed);
                let _ = f(1);
            }
            if !set_rel.is_null() {
                let f: SdlSetRelMouseFn = std::mem::transmute(set_rel);
                let _ = f(0);
            }
            let _ = ClipCursor(std::ptr::null());
        } else {
            let prev_rel = SAVED_REL_MOUSE.swap(-1, Ordering::Relaxed);
            if prev_rel >= 0 && !set_rel.is_null() {
                let f: SdlSetRelMouseFn = std::mem::transmute(set_rel);
                let _ = f(prev_rel);
            }
            let prev_show = SAVED_SHOW_CURSOR.swap(-1, Ordering::Relaxed);
            if prev_show >= 0 && !show_cur.is_null() {
                let f: SdlShowCursorFn = std::mem::transmute(show_cur);
                let _ = f(prev_show);
            }
        }
    }
}

static HOOKS_ACTIVE: AtomicBool = AtomicBool::new(false);
static RUNTIME_INITIALIZED: AtomicBool = AtomicBool::new(false);
static SHUTDOWN_PENDING: AtomicBool = AtomicBool::new(false);
static INIT_RETRY_RUNNING: AtomicBool = AtomicBool::new(false);
static SWAP_DETOUR: InlineDetour = InlineDetour::new();

fn current_viewport() -> (f32, f32) {
    let mut vp = [0 as c_int; 4];
    unsafe { glGetIntegerv(GL_VIEWPORT, vp.as_mut_ptr()) };
    (vp[2].max(0) as f32, vp[3].max(0) as f32)
}

unsafe extern "system" fn hooked_wgl_swap_buffers(hdc: *mut c_void) -> i32 {
    if HOOKS_ACTIVE.load(Ordering::Acquire) {
        if !RUNTIME_INITIALIZED.swap(true, Ordering::AcqRel) {
            let _ = crate::core::runtime::init();
        }
        let input = crate::system::input::poll_input();
        if input.toggle_menu {
            crate::simona_cs16_toggle_menu();
        }
        let menu_open = crate::simona_cs16_is_menu_open();
        sync_windows_cursor_lock(menu_open);
        if let Some((x, y)) = input.mouse_pos {
            crate::simona_cs16_set_mouse_pos(x, y);
        }
        crate::simona_cs16_set_mouse_button(0, input.mouse_left);
        crate::simona_cs16_set_mouse_button(1, input.mouse_right);
        crate::simona_cs16_set_mouse_button(3, input.mouse_x1);
        crate::simona_cs16_set_mouse_button(4, input.mouse_x2);
        crate::system::input::poll_keyboard(menu_open);

        let (w, h) = current_viewport();
        if w > 0.0 && h > 0.0 {
            crate::render_overlay_frame(w, h, crate::system::gl::next_frame_dt());
        }
    }

    let tramp = SWAP_DETOUR.trampoline();
    if tramp != 0 {
        let orig: WglSwapBuffersFn = unsafe { std::mem::transmute(tramp) };
        return unsafe { orig(hdc) };
    }
    0
}

pub fn install_hooks() -> bool {
    if HOOKS_ACTIVE.load(Ordering::Acquire) {
        return true;
    }

    unsafe {
        let gl_mod = GetModuleHandleA(c"opengl32.dll".as_ptr());
        if gl_mod.is_null() {
            return false;
        }
        let swap_target = GetProcAddress(gl_mod, c"wglSwapBuffers".as_ptr()) as *mut u8;
        if !SWAP_DETOUR.install(swap_target, hooked_wgl_swap_buffers as *const () as usize) {
            return false;
        }

        let user32 = GetModuleHandleA(c"user32.dll".as_ptr());
        if !user32.is_null() {
            let set_pos = GetProcAddress(user32, c"SetCursorPos".as_ptr()) as *mut u8;
            let _ = SET_CURSOR_DETOUR.install(set_pos, hooked_set_cursor_pos as *const () as usize);
            let clip = GetProcAddress(user32, c"ClipCursor".as_ptr()) as *mut u8;
            let _ = CLIP_CURSOR_DETOUR.install(clip, hooked_clip_cursor as *const () as usize);
        }

        let sdl = GetModuleHandleA(c"SDL2.dll".as_ptr());
        if !sdl.is_null() {
            let rel_state = GetProcAddress(sdl, c"SDL_GetRelativeMouseState".as_ptr()) as *mut u8;
            let _ = SDL_REL_STATE_DETOUR
                .install(rel_state, hooked_sdl_get_rel_mouse_state as *const () as usize);
            let warp = GetProcAddress(sdl, c"SDL_WarpMouseInWindow".as_ptr()) as *mut u8;
            let _ = SDL_WARP_DETOUR.install(warp, hooked_sdl_warp_mouse as *const () as usize);
            let set_rel = GetProcAddress(sdl, c"SDL_SetRelativeMouseMode".as_ptr()) as *mut u8;
            let _ = SDL_SET_REL_DETOUR
                .install(set_rel, hooked_sdl_set_rel_mouse_mode as *const () as usize);
            let show_cur = GetProcAddress(sdl, c"SDL_ShowCursor".as_ptr()) as *mut u8;
            let _ = SDL_SHOW_CUR_DETOUR
                .install(show_cur, hooked_sdl_show_cursor as *const () as usize);
            let poll = GetProcAddress(sdl, c"SDL_PollEvent".as_ptr()) as *mut u8;
            let _ = SDL_POLL_DETOUR.install(poll, hooked_sdl_poll_event as *const () as usize);
        }

        HOOKS_ACTIVE.store(true, Ordering::Release);
    }

    true
}

pub fn uninstall_hooks() {
    if !HOOKS_ACTIVE.swap(false, Ordering::AcqRel) {
        return;
    }
    sync_windows_cursor_lock(false);
    RUNTIME_INITIALIZED.store(false, Ordering::Release);
    unsafe {
        SDL_POLL_DETOUR.uninstall();
        SDL_SHOW_CUR_DETOUR.uninstall();
        SDL_SET_REL_DETOUR.uninstall();
        SDL_WARP_DETOUR.uninstall();
        SDL_REL_STATE_DETOUR.uninstall();
        CLIP_CURSOR_DETOUR.uninstall();
        SET_CURSOR_DETOUR.uninstall();
        SWAP_DETOUR.uninstall();
    }
}

unsafe extern "system" fn init_retry_thread(_param: *mut c_void) -> u32 {
    while !SHUTDOWN_PENDING.load(Ordering::Acquire) {
        if install_hooks() {
            break;
        }
        unsafe { Sleep(50) };
    }
    INIT_RETRY_RUNNING.store(false, Ordering::Release);
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllMain(
    h_module: *mut c_void,
    reason: u32,
    reserved: *mut c_void,
) -> i32 {
    match reason {
        DLL_PROCESS_ATTACH => {
            unsafe { DisableThreadLibraryCalls(h_module) };
            SHUTDOWN_PENDING.store(false, Ordering::Release);
            // Spawn a worker thread so module scanning never runs under the loader lock.
            if !INIT_RETRY_RUNNING.swap(true, Ordering::AcqRel) {
                let thread = unsafe {
                    CreateThread(
                        std::ptr::null_mut(),
                        0,
                        Some(init_retry_thread),
                        std::ptr::null_mut(),
                        0,
                        std::ptr::null_mut(),
                    )
                };
                if thread.is_null() {
                    INIT_RETRY_RUNNING.store(false, Ordering::Release);
                } else {
                    unsafe { CloseHandle(thread) };
                }
            }
        }
        DLL_PROCESS_DETACH => {
            SHUTDOWN_PENDING.store(true, Ordering::Release);
            // Skip engine/GL/SDL teardown during process termination under the loader lock.
            if reserved.is_null() {
                crate::simona_cs16_shutdown();
            }
        }
        _ => {}
    }
    1
}
