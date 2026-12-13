// =============================================================================
// win32_window.rs - Pure Native Zero-Crate Win32 Window, Raw WM_INPUT Mouse,
// Center-Clipped FPS Cursor Lock, F11 Borderless Fullscreen, WM_MOUSEWHEEL, &
// Full 4-Port Xbox Controller Support (Radial Dual-Zone Aim Curve + Dual-Motor
// XInputSetState Haptic Rumble + Complete Lean-Back Boomer-Shooter Controls!)
// =============================================================================

use std::ffi::c_void;
use std::ptr;
use std::sync::Mutex;

use crate::pause_and_campaign::MenuNavInput;
use crate::physics_boomer::FrameMoveIntent;

pub const VK_TAB: usize = 0x09;
pub const VK_RETURN: usize = 0x0D;
pub const VK_SHIFT: usize = 0x10;
pub const VK_CONTROL: usize = 0x11;
pub const VK_ESCAPE: usize = 0x1B;
pub const VK_SPACE: usize = 0x20;
pub const VK_LEFT: usize = 0x25;
pub const VK_UP: usize = 0x26;
pub const VK_RIGHT: usize = 0x27;
pub const VK_DOWN: usize = 0x28;
pub const VK_1: usize = 0x31;
pub const VK_2: usize = 0x32;
pub const VK_3: usize = 0x33;
pub const VK_BACK: usize = 0x08;
pub const VK_DELETE: usize = 0x2E;
pub const VK_4: usize = 0x34;
pub const VK_5: usize = 0x35;
pub const VK_6: usize = 0x36;
pub const VK_7: usize = 0x37;
pub const VK_8: usize = 0x38;
pub const VK_9: usize = 0x39;
pub const VK_0: usize = 0x30;
pub const VK_F7: usize = 0x76;
pub const VK_F8: usize = 0x77;
pub const VK_F12: usize = 0x7B;
pub const VK_K: usize = 0x4B;
pub const VK_A: usize = 0x41;
pub const VK_B: usize = 0x42;
pub const VK_C: usize = 0x43;
pub const VK_D: usize = 0x44;
pub const VK_E: usize = 0x45;
pub const VK_F: usize = 0x46;
pub const VK_G: usize = 0x47;
pub const VK_H: usize = 0x48;
pub const VK_I: usize = 0x49;
pub const VK_J: usize = 0x4A;
pub const VK_M: usize = 0x4D;
pub const VK_N: usize = 0x4E;
pub const VK_O: usize = 0x4F;
pub const VK_P: usize = 0x50;
pub const VK_Q: usize = 0x51;
pub const VK_R: usize = 0x52;
pub const VK_S: usize = 0x53;
pub const VK_T: usize = 0x54;
pub const VK_U: usize = 0x55;
pub const VK_V: usize = 0x56;
pub const VK_W: usize = 0x57;
pub const VK_X: usize = 0x58;
pub const VK_F1: usize = 0x70;
pub const VK_F2: usize = 0x71;
pub const VK_F3: usize = 0x72;
pub const VK_F4: usize = 0x73;
pub const VK_L: usize = 0x4C;
pub const VK_Y: usize = 0x59;
pub const VK_Z: usize = 0x5A;
pub const VK_F5: usize = 0x74;
pub const VK_F6: usize = 0x75;
pub const VK_F9: usize = 0x78;
pub const VK_F10: usize = 0x79;
pub const VK_F11: usize = 0x7A;
pub const VK_OEM_PLUS: usize = 0xBB;
pub const VK_OEM_MINUS: usize = 0xBD;
pub const VK_OEM_4: usize = 0xDB; // '['
pub const VK_OEM_6: usize = 0xDD; // ']'

// Standard XInput Gamepad Bitmasks (`XInput.h`)
pub const XINPUT_GAMEPAD_DPAD_UP: u16 = 0x0001;
pub const XINPUT_GAMEPAD_DPAD_DOWN: u16 = 0x0002;
pub const XINPUT_GAMEPAD_DPAD_LEFT: u16 = 0x0004;
pub const XINPUT_GAMEPAD_DPAD_RIGHT: u16 = 0x0008;
pub const XINPUT_GAMEPAD_START: u16 = 0x0010;
pub const XINPUT_GAMEPAD_BACK: u16 = 0x0020;
pub const XINPUT_GAMEPAD_LEFT_THUMB: u16 = 0x0040;
pub const XINPUT_GAMEPAD_RIGHT_THUMB: u16 = 0x0080;
pub const XINPUT_GAMEPAD_LEFT_SHOULDER: u16 = 0x0100;
pub const XINPUT_GAMEPAD_RIGHT_SHOULDER: u16 = 0x0200;
pub const XINPUT_GAMEPAD_A: u16 = 0x1000;
pub const XINPUT_GAMEPAD_B: u16 = 0x2000;
pub const XINPUT_GAMEPAD_X: u16 = 0x4000;
pub const XINPUT_GAMEPAD_Y: u16 = 0x8000;

const WM_DESTROY: u32 = 0x0002;
const WM_SIZE: u32 = 0x0005;
const WM_KILLFOCUS: u32 = 0x0008;
const WM_CLOSE: u32 = 0x0010;
const WM_QUIT: u32 = 0x0012;
const WM_INPUT: u32 = 0x00FF;
const WM_KEYDOWN: u32 = 0x0100;
const WM_KEYUP: u32 = 0x0101;
const WM_SYSKEYDOWN: u32 = 0x0104;
const WM_SYSKEYUP: u32 = 0x0105;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_RBUTTONDOWN: u32 = 0x0204;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_MBUTTONDOWN: u32 = 0x0207;
const WM_MBUTTONUP: u32 = 0x0208;
const WM_MOUSEWHEEL: u32 = 0x020A;

const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
const WS_POPUP: u32 = 0x8000_0000;
const WS_VISIBLE: u32 = 0x1000_0000;
const CS_HREDRAW: u32 = 0x0002;
const CS_VREDRAW: u32 = 0x0001;
const CS_OWNDC: u32 = 0x0020;
const SW_SHOW: i32 = 5;
const PM_REMOVE: u32 = 0x0001;
const RID_INPUT: u32 = 0x1000_0003;
const RIM_TYPEMOUSE: u32 = 0;
const GWLP_STYLE: i32 = -16;
const HWND_TOP: *mut c_void = ptr::null_mut();
const SWP_FRAMECHANGED: u32 = 0x0020;
const SWP_SHOWWINDOW: u32 = 0x0040;
const SM_CXSCREEN: i32 = 0;
const SM_CYSCREEN: i32 = 1;

#[repr(C)]
#[derive(Copy, Clone)]
pub struct WndClassExW {
    pub cb_size: u32,
    pub style: u32,
    pub lpfn_wnd_proc: unsafe extern "system" fn(*mut c_void, u32, usize, isize) -> isize,
    pub cb_cls_extra: i32,
    pub cb_wnd_extra: i32,
    pub h_instance: *mut c_void,
    pub h_icon: *mut c_void,
    pub h_cursor: *mut c_void,
    pub hbr_background: *mut c_void,
    pub lpsz_menu_name: *const u16,
    pub lpsz_class_name: *const u16,
    pub h_icon_sm: *mut c_void,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct WinMsg {
    pub hwnd: *mut c_void,
    pub message: u32,
    pub wparam: usize,
    pub lparam: isize,
    pub time: u32,
    pub pt_x: i32,
    pub pt_y: i32,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct WinRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct WinPoint {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct RawInputDevice {
    pub us_usage_page: u16,
    pub us_usage: u16,
    pub dw_flags: u32,
    pub hwnd_target: *mut c_void,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct RawInputHeader {
    pub dw_type: u32,
    pub dw_size: u32,
    pub h_device: *mut c_void,
    pub w_param: usize,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct XInputGamepad {
    pub w_buttons: u16,
    pub b_left_trigger: u8,
    pub b_right_trigger: u8,
    pub s_thumb_lx: i16,
    pub s_thumb_ly: i16,
    pub s_thumb_rx: i16,
    pub s_thumb_ry: i16,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct XInputState {
    pub dw_packet_number: u32,
    pub gamepad: XInputGamepad,
}

/// Exact 4-byte `XINPUT_VIBRATION` struct for dual-motor Xbox haptic rumble (`XInputSetState`).
#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct XInputVibration {
    pub w_left_motor_speed: u16,  // Low-frequency heavy rumble (0..65535)
    pub w_right_motor_speed: u16, // High-frequency crisp buzz (0..65535)
}

/// Circular radial deadzone + dual-zone `powf(curve_exp)` precision response + outer-ring turn boost!
/// Eliminates cardinal-axis square-deadzone snapping while allowing smooth micro-aiming AND fast 180 flicks.
#[inline]
pub fn eval_xbox_stick_radial(
    raw_x: i16,
    raw_y: i16,
    deadzone: f32,
    curve_exp: f32,
    edge_boost: f32,
) -> (f32, f32) {
    let nx = (raw_x as f32 / 32767.0).clamp(-1.0, 1.0);
    let ny = (raw_y as f32 / 32767.0).clamp(-1.0, 1.0);
    let mag = nx.hypot(ny);
    if mag <= deadzone || mag < 1e-5 {
        return (0.0, 0.0);
    }
    let norm_mag = ((mag - deadzone) / (1.0 - deadzone).max(0.05)).clamp(0.0, 1.0);
    let mut curved = norm_mag.powf(curve_exp);
    if norm_mag > 0.90 {
        let boost_t = (norm_mag - 0.90) / 0.10;
        curved += boost_t * edge_boost;
    }
    let dir_x = nx / mag;
    let dir_y = ny / mag;
    (dir_x * curved, dir_y * curved)
}

#[derive(Copy, Clone, Debug, Default)]
pub struct XboxRumbleEnvelope {
    pub low_motor: f32,
    pub high_motor: f32,
    pub timer: f32,
}

impl XboxRumbleEnvelope {
    pub fn trigger(&mut self, low: f32, high: f32, duration_sec: f32) {
        self.low_motor = self.low_motor.max(low.clamp(0.0, 1.0));
        self.high_motor = self.high_motor.max(high.clamp(0.0, 1.0));
        self.timer = self.timer.max(duration_sec.clamp(0.0, 1.5));
    }

    pub fn step(&mut self, dt: f32) -> XInputVibration {
        if self.timer <= 0.0 {
            self.low_motor = 0.0;
            self.high_motor = 0.0;
            return XInputVibration::default();
        }
        self.timer = (self.timer - dt).max(0.0);
        let fade = (self.timer * 8.0).clamp(0.0, 1.0);
        let vib = XInputVibration {
            w_left_motor_speed: ((self.low_motor * fade) * 65535.0) as u16,
            w_right_motor_speed: ((self.high_motor * fade) * 65535.0) as u16,
        };
        if self.timer <= 0.0 {
            self.low_motor = 0.0;
            self.high_motor = 0.0;
        }
        vib
    }
}

type GetModuleHandleWFn = unsafe extern "system" fn(*const u16) -> *mut c_void;
type SetProcessDpiAwareFn = unsafe extern "system" fn() -> i32;
type LoadCursorWFn = unsafe extern "system" fn(*mut c_void, *const u16) -> *mut c_void;
type RegisterClassExWFn = unsafe extern "system" fn(*const WndClassExW) -> u16;
type AdjustWindowRectFn = unsafe extern "system" fn(*mut WinRect, u32, i32) -> i32;
type CreateWindowExWFn = unsafe extern "system" fn(
    u32,
    *const u16,
    *const u16,
    u32,
    i32,
    i32,
    i32,
    i32,
    *mut c_void,
    *mut c_void,
    *mut c_void,
    *mut c_void,
) -> *mut c_void;
type ShowWindowFn = unsafe extern "system" fn(*mut c_void, i32) -> i32;
type SetForegroundWindowFn = unsafe extern "system" fn(*mut c_void) -> i32;
type DestroyWindowFn = unsafe extern "system" fn(*mut c_void) -> i32;
type DefWindowProcWFn = unsafe extern "system" fn(*mut c_void, u32, usize, isize) -> isize;
type PostQuitMessageFn = unsafe extern "system" fn(i32);
type PeekMessageWFn = unsafe extern "system" fn(*mut WinMsg, *mut c_void, u32, u32, u32) -> i32;
type TranslateMessageFn = unsafe extern "system" fn(*const WinMsg) -> i32;
type DispatchMessageWFn = unsafe extern "system" fn(*const WinMsg) -> isize;
type RegisterRawInputDevicesFn = unsafe extern "system" fn(*const RawInputDevice, u32, u32) -> i32;
type GetRawInputDataFn =
    unsafe extern "system" fn(isize, u32, *mut c_void, *mut u32, u32) -> u32;
type GetClientRectFn = unsafe extern "system" fn(*mut c_void, *mut WinRect) -> i32;
type GetWindowRectFn = unsafe extern "system" fn(*mut c_void, *mut WinRect) -> i32;
type ClientToScreenFn = unsafe extern "system" fn(*mut c_void, *mut WinPoint) -> i32;
type SetCursorPosFn = unsafe extern "system" fn(i32, i32) -> i32;
type ClipCursorFn = unsafe extern "system" fn(*const WinRect) -> i32;
type ShowCursorFn = unsafe extern "system" fn(i32) -> i32;
type SetWindowTextWFn = unsafe extern "system" fn(*mut c_void, *const u16) -> i32;
type SetWindowLongPtrWFn = unsafe extern "system" fn(*mut c_void, i32, isize) -> isize;
type SetWindowPosFn =
    unsafe extern "system" fn(*mut c_void, *mut c_void, i32, i32, i32, i32, u32) -> i32;
type GetSystemMetricsFn = unsafe extern "system" fn(i32) -> i32;
type XInputGetStateFn = unsafe extern "system" fn(u32, *mut XInputState) -> u32;
type XInputSetStateFn = unsafe extern "system" fn(u32, *mut XInputVibration) -> u32;

#[derive(Copy, Clone)]
struct Win32Api {
    get_module_handle_w: GetModuleHandleWFn,
    set_process_dpi_aware: Option<SetProcessDpiAwareFn>,
    load_cursor_w: LoadCursorWFn,
    register_class_ex_w: RegisterClassExWFn,
    adjust_window_rect: AdjustWindowRectFn,
    create_window_ex_w: CreateWindowExWFn,
    show_window: ShowWindowFn,
    set_foreground_window: SetForegroundWindowFn,
    destroy_window: DestroyWindowFn,
    def_window_proc_w: DefWindowProcWFn,
    post_quit_message: PostQuitMessageFn,
    peek_message_w: PeekMessageWFn,
    translate_message: TranslateMessageFn,
    dispatch_message_w: DispatchMessageWFn,
    register_raw_input_devices: RegisterRawInputDevicesFn,
    get_raw_input_data: GetRawInputDataFn,
    get_client_rect: GetClientRectFn,
    get_window_rect: GetWindowRectFn,
    client_to_screen: ClientToScreenFn,
    set_cursor_pos: SetCursorPosFn,
    clip_cursor: ClipCursorFn,
    show_cursor: ShowCursorFn,
    set_window_text_w: SetWindowTextWFn,
    set_window_long_ptr_w: SetWindowLongPtrWFn,
    set_window_pos: SetWindowPosFn,
    get_system_metrics: GetSystemMetricsFn,
    xinput_get_state: Option<XInputGetStateFn>,
    xinput_set_state: Option<XInputSetStateFn>,
}

#[cfg(windows)]
fn load_win32_api() -> Result<Win32Api, String> {
    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryA(name: *const u8) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, proc_name: *const u8) -> *mut c_void;
    }
    unsafe {
        let hk = LoadLibraryA(b"kernel32.dll\0".as_ptr());
        let hu = LoadLibraryA(b"user32.dll\0".as_ptr());
        if hk.is_null() || hu.is_null() {
            return Err("Failed to load kernel32.dll or user32.dll".to_string());
        }
        let req = |h: *mut c_void, name: &[u8]| -> Result<*mut c_void, String> {
            let p = GetProcAddress(h, name.as_ptr());
            if p.is_null() {
                let s = String::from_utf8_lossy(&name[..name.len().saturating_sub(1)]);
                Err(format!("Missing Win32 symbol: {}", s))
            } else {
                Ok(p)
            }
        };
        let dpi_ptr = GetProcAddress(hu, b"SetProcessDPIAware\0".as_ptr());
        let mut xinput_get = None;
        let mut xinput_set = None;
        for &xdll in &[
            b"xinput1_4.dll\0" as &[u8],
            b"xinput1_3.dll\0" as &[u8],
            b"xinput9_1_0.dll\0" as &[u8],
        ] {
            let hx = LoadLibraryA(xdll.as_ptr());
            if !hx.is_null() {
                let pg = GetProcAddress(hx, b"XInputGetState\0".as_ptr());
                let ps = GetProcAddress(hx, b"XInputSetState\0".as_ptr());
                if !pg.is_null() {
                    xinput_get = Some(std::mem::transmute::<*mut c_void, XInputGetStateFn>(pg));
                    if !ps.is_null() {
                        xinput_set = Some(std::mem::transmute::<*mut c_void, XInputSetStateFn>(ps));
                    }
                    break;
                }
            }
        }
        Ok(Win32Api {
            get_module_handle_w: std::mem::transmute(req(hk, b"GetModuleHandleW\0")?),
            set_process_dpi_aware: if dpi_ptr.is_null() {
                None
            } else {
                Some(std::mem::transmute(dpi_ptr))
            },
            load_cursor_w: std::mem::transmute(req(hu, b"LoadCursorW\0")?),
            register_class_ex_w: std::mem::transmute(req(hu, b"RegisterClassExW\0")?),
            adjust_window_rect: std::mem::transmute(req(hu, b"AdjustWindowRect\0")?),
            create_window_ex_w: std::mem::transmute(req(hu, b"CreateWindowExW\0")?),
            show_window: std::mem::transmute(req(hu, b"ShowWindow\0")?),
            set_foreground_window: std::mem::transmute(req(hu, b"SetForegroundWindow\0")?),
            destroy_window: std::mem::transmute(req(hu, b"DestroyWindow\0")?),
            def_window_proc_w: std::mem::transmute(req(hu, b"DefWindowProcW\0")?),
            post_quit_message: std::mem::transmute(req(hu, b"PostQuitMessage\0")?),
            peek_message_w: std::mem::transmute(req(hu, b"PeekMessageW\0")?),
            translate_message: std::mem::transmute(req(hu, b"TranslateMessage\0")?),
            dispatch_message_w: std::mem::transmute(req(hu, b"DispatchMessageW\0")?),
            register_raw_input_devices: std::mem::transmute(req(hu, b"RegisterRawInputDevices\0")?),
            get_raw_input_data: std::mem::transmute(req(hu, b"GetRawInputData\0")?),
            get_client_rect: std::mem::transmute(req(hu, b"GetClientRect\0")?),
            get_window_rect: std::mem::transmute(req(hu, b"GetWindowRect\0")?),
            client_to_screen: std::mem::transmute(req(hu, b"ClientToScreen\0")?),
            set_cursor_pos: std::mem::transmute(req(hu, b"SetCursorPos\0")?),
            clip_cursor: std::mem::transmute(req(hu, b"ClipCursor\0")?),
            show_cursor: std::mem::transmute(req(hu, b"ShowCursor\0")?),
            set_window_text_w: std::mem::transmute(req(hu, b"SetWindowTextW\0")?),
            set_window_long_ptr_w: std::mem::transmute(req(hu, b"SetWindowLongPtrW\0")?),
            set_window_pos: std::mem::transmute(req(hu, b"SetWindowPos\0")?),
            get_system_metrics: std::mem::transmute(req(hu, b"GetSystemMetrics\0")?),
            xinput_get_state: xinput_get,
            xinput_set_state: xinput_set,
        })
    }
}

#[cfg(not(windows))]
fn load_win32_api() -> Result<Win32Api, String> {
    Err("Native Win32 window requires Windows host".to_string())
}

struct GlobalWndState {
    api: Option<Win32Api>,
    should_quit: bool,
    width: u32,
    height: u32,
    resized: bool,
    focus_lost: bool,
    raw_mouse_seen: bool,
    mouse_dx: f32,
    mouse_dy: f32,
    wheel_steps: i32,
    last_center_x: i32,
    last_center_y: i32,
    cursor_x: i32,
    cursor_y: i32,
    cursor_moved: bool,
    keys_down: [bool; 256],
    keys_pressed: [bool; 256],
    mouse_down: [bool; 3],
    mouse_pressed: [bool; 3],
    recapture_requested: bool,
}

impl GlobalWndState {
    const fn new() -> Self {
        Self {
            api: None,
            should_quit: false,
            width: 1280,
            height: 720,
            resized: false,
            focus_lost: false,
            raw_mouse_seen: false,
            mouse_dx: 0.0,
            mouse_dy: 0.0,
            wheel_steps: 0,
            last_center_x: 640,
            last_center_y: 360,
            cursor_x: 640,
            cursor_y: 360,
            cursor_moved: false,
            keys_down: [false; 256],
            keys_pressed: [false; 256],
            mouse_down: [false; 3],
            mouse_pressed: [false; 3],
            recapture_requested: false,
        }
    }
}

static WND_STATE: Mutex<GlobalWndState> = Mutex::new(GlobalWndState::new());

unsafe extern "system" fn omega_game_wnd_proc(
    hwnd: *mut c_void,
    msg: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    let mut def_fn: Option<DefWindowProcWFn> = None;
    let mut post_quit: Option<PostQuitMessageFn> = None;
    let mut raw_fn: Option<GetRawInputDataFn> = None;

    if let Ok(mut st) = WND_STATE.lock() {
        if let Some(ref api) = st.api {
            def_fn = Some(api.def_window_proc_w);
            post_quit = Some(api.post_quit_message);
            raw_fn = Some(api.get_raw_input_data);
        }

        match msg {
            WM_CLOSE | WM_DESTROY => {
                st.should_quit = true;
                if let Some(pq) = post_quit {
                    pq(0);
                }
                return 0;
            }
            WM_KILLFOCUS => {
                st.focus_lost = true;
                st.keys_down = [false; 256];
                st.mouse_down = [false; 3];
                return 0;
            }
            WM_SIZE => {
                let nw = (lparam as u32) & 0xFFFF;
                let nh = ((lparam as u32) >> 16) & 0xFFFF;
                if nw >= 64 && nh >= 64 && (nw != st.width || nh != st.height) {
                    st.width = nw;
                    st.height = nh;
                    st.resized = true;
                }
                return 0;
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                let vk = wparam & 0xFF;
                if !st.keys_down[vk] {
                    st.keys_pressed[vk] = true;
                }
                st.keys_down[vk] = true;
                return 0;
            }
            WM_KEYUP | WM_SYSKEYUP => {
                let vk = wparam & 0xFF;
                st.keys_down[vk] = false;
                return 0;
            }
            WM_LBUTTONDOWN => {
                if !st.mouse_down[0] {
                    st.mouse_pressed[0] = true;
                }
                st.mouse_down[0] = true;
                st.recapture_requested = true;
                return 0;
            }
            WM_LBUTTONUP => {
                st.mouse_down[0] = false;
                return 0;
            }
            WM_RBUTTONDOWN => {
                if !st.mouse_down[1] {
                    st.mouse_pressed[1] = true;
                }
                st.mouse_down[1] = true;
                return 0;
            }
            WM_RBUTTONUP => {
                st.mouse_down[1] = false;
                return 0;
            }
            WM_MBUTTONDOWN => {
                if !st.mouse_down[2] {
                    st.mouse_pressed[2] = true;
                }
                st.mouse_down[2] = true;
                return 0;
            }
            WM_MBUTTONUP => {
                st.mouse_down[2] = false;
                return 0;
            }
            WM_MOUSEWHEEL => {
                let delta = ((wparam >> 16) as i16) as i32;
                if delta >= 60 {
                    st.wheel_steps += 1;
                } else if delta <= -60 {
                    st.wheel_steps -= 1;
                }
                return 0;
            }
            WM_INPUT => {
                if let Some(get_raw) = raw_fn {
                    let mut buf = [0u8; 64];
                    let mut sz = buf.len() as u32;
                    let hdr_sz = std::mem::size_of::<RawInputHeader>() as u32;
                    let copied = get_raw(
                        lparam,
                        RID_INPUT,
                        buf.as_mut_ptr() as *mut c_void,
                        &mut sz,
                        hdr_sz,
                    );
                    if copied != u32::MAX && (copied as usize) >= (hdr_sz as usize) + 20 {
                        let hdr = ptr::read_unaligned(buf.as_ptr() as *const RawInputHeader);
                        if hdr.dw_type == RIM_TYPEMOUSE {
                            let mouse_base = buf.as_ptr().add(hdr_sz as usize);
                            let us_flags = ptr::read_unaligned(mouse_base as *const u16);
                            if (us_flags & 0x01) == 0 {
                                let dx = ptr::read_unaligned(mouse_base.add(12) as *const i32);
                                let dy = ptr::read_unaligned(mouse_base.add(16) as *const i32);
                                st.mouse_dx += dx as f32;
                                st.mouse_dy += dy as f32;
                                st.raw_mouse_seen = true;
                            }
                        }
                    }
                }
                return 0;
            }
            WM_MOUSEMOVE => {
                let mx = (lparam as i16) as i32;
                let my = ((lparam >> 16) as i16) as i32;
                if mx != st.cursor_x || my != st.cursor_y {
                    st.cursor_x = mx;
                    st.cursor_y = my;
                    st.cursor_moved = true;
                }
                if !st.raw_mouse_seen {
                    let dx = mx - st.last_center_x;
                    let dy = my - st.last_center_y;
                    if dx.abs() < 400 && dy.abs() < 400 {
                        st.mouse_dx += dx as f32;
                        st.mouse_dy += dy as f32;
                    }
                }
                return 0;
            }
            _ => {}
        }
    }

    if let Some(df) = def_fn {
        df(hwnd, msg, wparam, lparam)
    } else {
        0
    }
}

fn to_wide_null(s: &str) -> Vec<u16> {
    let mut v: Vec<u16> = s.encode_utf16().collect();
    v.push(0);
    v
}

#[derive(Copy, Clone, Debug, Default)]
pub struct EditorInputEvents {
    pub toggle_editor_tab: bool,
    pub fly_vertical: f32,
    pub fly_boost: bool,
    pub select_tool: Option<usize>,
    pub cycle_tool_delta: i32,
    pub primary_pressed: bool,
    pub primary_held: bool,
    pub secondary_pressed: bool,
    pub delete_pressed: bool,
    pub swap_submode_pressed: bool,
    pub size_or_rot_wheel: i32,
    pub shift_held: bool,
    pub cycle_item_delta: isize,
    pub toggle_grid_snap_g: bool,
    pub undo_pressed: bool,
    pub redo_pressed: bool,
    pub save_level_f5: bool,
    pub load_level_f9: bool,
    pub cycle_slot_f6: bool,
}

#[derive(Clone, Debug, Default)]
pub struct InputSnapshot {
    pub quit: bool,
    pub resized: Option<(u32, u32)>,
    pub mouse_dx: f32,
    pub mouse_dy: f32,
    pub pad_look_x: f32,
    pub pad_look_y: f32,
    pub pad_connected: bool,
    pub pad_port: u32,
    pub intent: FrameMoveIntent,
    pub cast_tk_rip_pressed: bool,
    pub cast_chrono_shear_pressed: bool,
    pub cast_gravity_fold_pressed: bool,
    pub warp_hub_f7_pressed: bool,
    pub interact_f_pressed: bool,
    pub cast_astral_pull_pressed: bool,
    pub toggle_record_f8: bool,
    pub toggle_telemetry_f12: bool,
    pub launch_boss_u_pressed: bool,
    pub launch_act2_boss_y_pressed: bool,
    pub launch_navier_n_pressed: bool,
    pub skyline_testbed_j_pressed: bool,
    pub launch_gauntlet_i_pressed: bool,
    pub launch_act3_7_pressed: bool,
    pub launch_act3_boss_8_pressed: bool,
    pub cycle_weather_9_pressed: bool,
    pub story_contract_0_pressed: bool,
    pub select_weapon: Option<usize>,
    pub cycle_weapon_delta: i32,
    pub cycle_obj_template_delta: isize,
    pub toggle_peaceful_p: bool,
    pub toggle_glyph_f3: bool,
    pub toggle_fullscreen_f11: bool,
    pub toggle_vsync_v: bool,
    pub cycle_drs_ctrl_v: bool,
    pub toggle_bgm_m: bool,
    pub reset_spawn_r: bool,
    pub clear_csg_ctrl_r: bool,
    pub select_arena: Option<usize>,
    pub cycle_arena_next: bool,
    pub reset_obj_ctrl_o: bool,
    pub editor: EditorInputEvents,
    pub menu: MenuNavInput,
}

pub struct NativeWindow {
    pub hwnd: *mut c_void,
    api: Win32Api,
    pub width: u32,
    pub height: u32,
    pub cursor_locked: bool,
    cursor_hidden: bool,
    pub fullscreen: bool,
    windowed_rect: WinRect,
    pub active_pad_port: Option<u32>,
    prev_pad_buttons: u16,
    prev_pad_lt_held: bool,
    prev_pad_rt_held: bool,
    pad_menu_nav_latch: (i8, i8),
    pad_scan_cooldown: u32,
    pad_back_hold_frames: u16,
    pad_back_rec_fired: bool,
    rumble: XboxRumbleEnvelope,
    last_vib_sent: (u16, u16),
}

impl NativeWindow {
    pub fn create(title: &str, init_w: u32, init_h: u32) -> Result<Self, String> {
        let mut win = Self::create_with_visibility(title, init_w, init_h, true)?;
        win.reveal_and_lock_cursor();
        Ok(win)
    }

    /// Creates the Win32 `HWND` hidden (`WS_VISIBLE` deferred, cursor unlocked) while D3D11
    /// bakes the 16-layer PBR atlas and compiles/loads SM5.0 DXBC shaders, preventing any
    /// unpainted white GhostWindow `(Not Responding)` freeze or premature mouse-cursor trap!
    pub fn create_hidden(title: &str, init_w: u32, init_h: u32) -> Result<Self, String> {
        Self::create_with_visibility(title, init_w, init_h, false)
    }

    fn create_with_visibility(
        title: &str,
        init_w: u32,
        init_h: u32,
        show_immediately: bool,
    ) -> Result<Self, String> {
        let api = load_win32_api()?;
        unsafe {
            if let Some(dpi_fn) = api.set_process_dpi_aware {
                let _ = dpi_fn();
            }
            if let Ok(mut st) = WND_STATE.lock() {
                *st = GlobalWndState::new();
                st.width = init_w;
                st.height = init_h;
                st.api = Some(api);
            }

            let h_inst = (api.get_module_handle_w)(ptr::null());
            let cls_name = to_wide_null("OmegaGameWin32D3D11Class");
            let win_title = to_wide_null(title);
            let h_cursor = (api.load_cursor_w)(ptr::null_mut(), 32512usize as *const u16);

            let wc = WndClassExW {
                cb_size: std::mem::size_of::<WndClassExW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW | CS_OWNDC,
                lpfn_wnd_proc: omega_game_wnd_proc,
                cb_cls_extra: 0,
                cb_wnd_extra: 0,
                h_instance: h_inst,
                h_icon: ptr::null_mut(),
                h_cursor,
                hbr_background: ptr::null_mut(),
                lpsz_menu_name: ptr::null(),
                lpsz_class_name: cls_name.as_ptr(),
                h_icon_sm: ptr::null_mut(),
            };
            let _ = (api.register_class_ex_w)(&wc);

            let mut rc = WinRect {
                left: 0,
                top: 0,
                right: init_w as i32,
                bottom: init_h as i32,
            };
            let _ = (api.adjust_window_rect)(&mut rc, WS_OVERLAPPEDWINDOW, 0);
            let outer_w = (rc.right - rc.left).max(320);
            let outer_h = (rc.bottom - rc.top).max(240);
            let scr_w = (api.get_system_metrics)(SM_CXSCREEN).max(outer_w);
            let scr_h = (api.get_system_metrics)(SM_CYSCREEN).max(outer_h);
            let pos_x = ((scr_w - outer_w) / 2).max(20);
            let pos_y = ((scr_h - outer_h) / 2).max(20);

            let init_style = if show_immediately {
                WS_OVERLAPPEDWINDOW | WS_VISIBLE
            } else {
                WS_OVERLAPPEDWINDOW
            };
            let hwnd = (api.create_window_ex_w)(
                0,
                cls_name.as_ptr(),
                win_title.as_ptr(),
                init_style,
                pos_x,
                pos_y,
                outer_w,
                outer_h,
                ptr::null_mut(),
                ptr::null_mut(),
                h_inst,
                ptr::null_mut(),
            );
            if hwnd.is_null() {
                return Err("CreateWindowExW returned NULL".to_string());
            }

            let rid = RawInputDevice {
                us_usage_page: 0x01,
                us_usage: 0x02,
                dw_flags: 0,
                hwnd_target: hwnd,
            };
            let _ = (api.register_raw_input_devices)(
                &rid,
                1,
                std::mem::size_of::<RawInputDevice>() as u32,
            );

            let mut w_rect = WinRect::default();
            let _ = (api.get_window_rect)(hwnd, &mut w_rect);

            let win = Self {
                hwnd,
                api,
                width: init_w,
                height: init_h,
                cursor_locked: false,
                cursor_hidden: false,
                fullscreen: false,
                windowed_rect: w_rect,
                active_pad_port: None,
                prev_pad_buttons: 0,
                prev_pad_lt_held: false,
                prev_pad_rt_held: false,
                pad_menu_nav_latch: (0, 0),
                pad_scan_cooldown: 0,
                pad_back_hold_frames: 0,
                pad_back_rec_fired: false,
                rumble: XboxRumbleEnvelope::default(),
                last_vib_sent: (0, 0),
            };
            Ok(win)
        }
    }

    /// Pumps pending Win32 thread messages during D3D11 cold-boot shader compilation / PBR
    /// atlas baking so Windows 11 DWM never marks the process `(Not Responding)`.
    pub fn pump_boot_keepalive(&self) -> bool {
        unsafe {
            let mut msg = WinMsg {
                hwnd: ptr::null_mut(),
                message: 0,
                wparam: 0,
                lparam: 0,
                time: 0,
                pt_x: 0,
                pt_y: 0,
            };
            while (self.api.peek_message_w)(&mut msg, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    if let Ok(mut st) = WND_STATE.lock() {
                        st.should_quit = true;
                    }
                    return false;
                }
                let _ = (self.api.translate_message)(&msg);
                let _ = (self.api.dispatch_message_w)(&msg);
            }
        }
        if let Ok(st) = WND_STATE.lock() {
            !st.should_quit
        } else {
            true
        }
    }

    /// Reveals the initialized D3D11 window immediately prior to Frame 1 `Present()` and engages
    /// FPS mouse capture so the window appears already painted with live 3D HDR gameplay!
    pub fn reveal_and_lock_cursor(&mut self) {
        unsafe {
            let _ = (self.api.show_window)(self.hwnd, SW_SHOW);
            let _ = (self.api.set_foreground_window)(self.hwnd);
        }
        let _ = self.pump_boot_keepalive();
        self.set_cursor_lock(true);
    }

    pub fn set_title(&self, title: &str) {
        let w = to_wide_null(title);
        unsafe {
            let _ = (self.api.set_window_text_w)(self.hwnd, w.as_ptr());
        }
    }

    pub fn trigger_rumble(&mut self, low: f32, high: f32, duration_sec: f32) {
        self.rumble.trigger(low, high, duration_sec);
    }

    pub fn step_rumble(&mut self, dt: f32) {
        let mut vib = self.rumble.step(dt);
        let pair = (vib.w_left_motor_speed, vib.w_right_motor_speed);
        if pair != self.last_vib_sent {
            self.last_vib_sent = pair;
            if let (Some(port), Some(xset)) = (self.active_pad_port, self.api.xinput_set_state) {
                unsafe {
                    let _ = xset(port, &mut vib);
                }
            }
        }
    }

    pub fn set_cursor_lock(&mut self, lock: bool) {
        self.cursor_locked = lock;
        unsafe {
            if lock {
                if !self.cursor_hidden {
                    let _ = (self.api.show_cursor)(0);
                    self.cursor_hidden = true;
                }
                self.recenter_and_clip_cursor();
            } else {
                let _ = (self.api.clip_cursor)(ptr::null());
                if self.cursor_hidden {
                    let _ = (self.api.show_cursor)(1);
                    self.cursor_hidden = false;
                }
            }
        }
    }

    unsafe fn recenter_and_clip_cursor(&self) {
        let mut cr = WinRect::default();
        if (self.api.get_client_rect)(self.hwnd, &mut cr) == 0 {
            return;
        }
        let mut tl = WinPoint { x: cr.left, y: cr.top };
        let mut br = WinPoint { x: cr.right, y: cr.bottom };
        let _ = (self.api.client_to_screen)(self.hwnd, &mut tl);
        let _ = (self.api.client_to_screen)(self.hwnd, &mut br);
        let clip = WinRect {
            left: tl.x + 2,
            top: tl.y + 2,
            right: (br.x - 2).max(tl.x + 4),
            bottom: (br.y - 2).max(tl.y + 4),
        };
        let _ = (self.api.clip_cursor)(&clip);
        let cx = (tl.x + br.x) / 2;
        let cy = (tl.y + br.y) / 2;
        if let Ok(mut st) = WND_STATE.lock() {
            st.last_center_x = (cr.right - cr.left) / 2;
            st.last_center_y = (cr.bottom - cr.top) / 2;
        }
        let _ = (self.api.set_cursor_pos)(cx, cy);
    }

    pub fn toggle_borderless_fullscreen(&mut self) {
        unsafe {
            if !self.fullscreen {
                let _ = (self.api.get_window_rect)(self.hwnd, &mut self.windowed_rect);
                let sw = (self.api.get_system_metrics)(SM_CXSCREEN).max(640);
                let sh = (self.api.get_system_metrics)(SM_CYSCREEN).max(480);
                let _ = (self.api.set_window_long_ptr_w)(
                    self.hwnd,
                    GWLP_STYLE,
                    (WS_POPUP | WS_VISIBLE) as isize,
                );
                let _ = (self.api.set_window_pos)(
                    self.hwnd,
                    HWND_TOP,
                    0,
                    0,
                    sw,
                    sh,
                    SWP_FRAMECHANGED | SWP_SHOWWINDOW,
                );
                self.fullscreen = true;
            } else {
                let r = self.windowed_rect;
                let w = (r.right - r.left).max(640);
                let h = (r.bottom - r.top).max(480);
                let _ = (self.api.set_window_long_ptr_w)(
                    self.hwnd,
                    GWLP_STYLE,
                    (WS_OVERLAPPEDWINDOW | WS_VISIBLE) as isize,
                );
                let _ = (self.api.set_window_pos)(
                    self.hwnd,
                    HWND_TOP,
                    r.left,
                    r.top,
                    w,
                    h,
                    SWP_FRAMECHANGED | SWP_SHOWWINDOW,
                );
                self.fullscreen = false;
            }
            if self.cursor_locked {
                self.recenter_and_clip_cursor();
            }
        }
    }

    pub fn poll_events(&mut self) -> InputSnapshot {
        self.poll_events_full(false, false)
    }

    pub fn poll_events_with_mode(&mut self, editor_active: bool) -> InputSnapshot {
        self.poll_events_full(editor_active, false)
    }

    pub fn poll_events_full(&mut self, editor_active: bool, menu_open: bool) -> InputSnapshot {
        let mut snap = InputSnapshot::default();
        unsafe {
            let mut msg = WinMsg {
                hwnd: ptr::null_mut(),
                message: 0,
                wparam: 0,
                lparam: 0,
                time: 0,
                pt_x: 0,
                pt_y: 0,
            };
            while (self.api.peek_message_w)(&mut msg, ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    snap.quit = true;
                }
                let _ = (self.api.translate_message)(&msg);
                let _ = (self.api.dispatch_message_w)(&msg);
            }
        }

        let mut want_unlock = false;
        let mut want_lock = false;

        if let Ok(mut st) = WND_STATE.lock() {
            if st.should_quit {
                snap.quit = true;
            }
            if st.focus_lost {
                st.focus_lost = false;
                want_unlock = true;
                if !menu_open {
                    snap.menu.toggle_pause = true;
                }
            }
            if st.resized {
                st.resized = false;
                self.width = st.width;
                self.height = st.height;
                snap.resized = Some((st.width, st.height));
            }
            if st.keys_pressed[VK_ESCAPE] {
                snap.menu.toggle_pause = true;
            }
            if st.keys_pressed[VK_H] || st.keys_pressed[VK_F10] {
                snap.menu.open_help_direct = true;
            }
            if st.keys_pressed[VK_F12] || (!st.keys_down[VK_CONTROL] && !editor_active && st.keys_pressed[VK_L]) {
                snap.toggle_telemetry_f12 = true;
                snap.menu.open_telemetry_direct = true;
            }
            if !editor_active && st.keys_pressed[VK_F6] {
                snap.menu.open_upgrade_bench_direct = true;
            }
            if st.keys_pressed[VK_F8] {
                snap.toggle_record_f8 = true;
            }
            snap.menu.mouse_x = st.cursor_x;
            snap.menu.mouse_y = st.cursor_y;
            snap.menu.mouse_moved = st.cursor_moved;
            st.cursor_moved = false;

            if menu_open {
                snap.menu.mouse_clicked = st.mouse_pressed[0];
                st.recapture_requested = false;
            } else {
                if st.recapture_requested && !self.cursor_locked {
                    want_lock = true;
                    st.mouse_pressed[0] = false;
                    st.mouse_down[0] = false;
                }
                st.recapture_requested = false;
            }

            if self.cursor_locked {
                snap.mouse_dx = st.mouse_dx;
                snap.mouse_dy = st.mouse_dy;
            }
            st.mouse_dx = 0.0;
            st.mouse_dy = 0.0;

            let wheel = st.wheel_steps;
            st.wheel_steps = 0;
            let ctrl = st.keys_down[VK_CONTROL];

            let fwd = (if (!ctrl && st.keys_down[VK_W]) || st.keys_down[VK_UP] { 1.0 } else { 0.0 })
                - (if (!ctrl && st.keys_down[VK_S]) || st.keys_down[VK_DOWN] { 1.0 } else { 0.0 });
            let rgt = (if st.keys_down[VK_D] || st.keys_down[VK_RIGHT] { 1.0 } else { 0.0 })
                - (if st.keys_down[VK_A] || st.keys_down[VK_LEFT] { 1.0 } else { 0.0 });

            // Global Hotkeys (Play Mode + Tab 3D Level Editor Mode)
            snap.editor.toggle_editor_tab = st.keys_pressed[VK_TAB];
            snap.editor.save_level_f5 = st.keys_pressed[VK_F5] || (ctrl && st.keys_pressed[VK_S]);
            snap.editor.load_level_f9 = st.keys_pressed[VK_F9] || (ctrl && st.keys_pressed[VK_L]);
            snap.editor.cycle_slot_f6 = st.keys_pressed[VK_F6];
            snap.warp_hub_f7_pressed = st.keys_pressed[VK_F7];
            snap.launch_boss_u_pressed = !editor_active && st.keys_pressed[VK_U];
            snap.launch_act2_boss_y_pressed = !editor_active && !menu_open && st.keys_pressed[VK_Y];
            snap.launch_navier_n_pressed = !editor_active && !menu_open && st.keys_pressed[VK_N];
            snap.skyline_testbed_j_pressed = !editor_active && !menu_open && st.keys_pressed[VK_J];
            snap.launch_gauntlet_i_pressed = !editor_active && st.keys_pressed[VK_I];
            snap.launch_act3_7_pressed = !editor_active && !menu_open && st.keys_pressed[VK_7];
            snap.launch_act3_boss_8_pressed = !editor_active && !menu_open && st.keys_pressed[VK_8];
            snap.cycle_weather_9_pressed = !editor_active && !menu_open && st.keys_pressed[VK_9];
            snap.story_contract_0_pressed = !editor_active && !menu_open && st.keys_pressed[VK_0];
            snap.toggle_glyph_f3 = st.keys_pressed[VK_F3];
            snap.toggle_fullscreen_f11 = st.keys_pressed[VK_F11];
            snap.toggle_vsync_v = !ctrl && st.keys_pressed[VK_V];
            snap.cycle_drs_ctrl_v = ctrl && st.keys_pressed[VK_V];
            snap.toggle_bgm_m = st.keys_pressed[VK_M];
            if st.keys_pressed[VK_F1] {
                snap.select_arena = Some(0);
            } else if st.keys_pressed[VK_F2] {
                snap.select_arena = Some(1);
            } else if st.keys_pressed[VK_F4] {
                snap.select_arena = Some(2);
            }

            if menu_open {
                snap.menu.up_pressed = st.keys_pressed[VK_W] || st.keys_pressed[VK_UP];
                snap.menu.down_pressed = st.keys_pressed[VK_S] || st.keys_pressed[VK_DOWN];
                snap.menu.left_pressed = st.keys_pressed[VK_A] || st.keys_pressed[VK_LEFT];
                snap.menu.right_pressed = st.keys_pressed[VK_D] || st.keys_pressed[VK_RIGHT];
                snap.menu.confirm_pressed =
                    st.keys_pressed[VK_RETURN] || st.keys_pressed[VK_SPACE];
                snap.menu.back_pressed = st.keys_pressed[VK_BACK];
                snap.menu.alt_save_pressed = st.keys_pressed[VK_F5] || st.keys_pressed[VK_F8];
                snap.menu.export_snapshot_pressed = st.keys_pressed[VK_C];
                if st.keys_pressed[VK_5] {
                    snap.menu.open_telemetry_direct = true;
                }
                if st.keys_pressed[VK_1] {
                    snap.menu.select_tab_num = Some(0);
                } else if st.keys_pressed[VK_2] {
                    snap.menu.select_tab_num = Some(1);
                } else if st.keys_pressed[VK_3] {
                    snap.menu.select_tab_num = Some(2);
                } else if st.keys_pressed[VK_4] {
                    snap.menu.select_tab_num = Some(3);
                }
            } else if editor_active {
                snap.intent.move_forward = fwd;
                snap.intent.move_right = rgt;
                let fly_up = if st.keys_down[VK_SPACE] || st.keys_down[VK_E] { 1.0 } else { 0.0 };
                let fly_dn = if st.keys_down[VK_C] { 1.0 } else { 0.0 };
                snap.editor.fly_vertical = fly_up - fly_dn;
                snap.editor.fly_boost = st.keys_down[VK_SHIFT];
                snap.editor.shift_held = st.keys_down[VK_SHIFT];

                if st.keys_pressed[VK_1] {
                    snap.editor.select_tool = Some(0);
                } else if st.keys_pressed[VK_2] {
                    snap.editor.select_tool = Some(1);
                } else if st.keys_pressed[VK_3] {
                    snap.editor.select_tool = Some(2);
                } else if st.keys_pressed[VK_4] {
                    snap.editor.select_tool = Some(3);
                } else if st.keys_pressed[VK_5] {
                    snap.editor.select_tool = Some(4);
                } else if st.keys_pressed[VK_6] {
                    snap.editor.select_tool = Some(5);
                }

                snap.editor.primary_pressed = self.cursor_locked && st.mouse_pressed[0];
                snap.editor.primary_held = self.cursor_locked && st.mouse_down[0];
                snap.editor.secondary_pressed = self.cursor_locked && st.mouse_pressed[1];
                snap.editor.delete_pressed =
                    st.keys_pressed[VK_DELETE] || st.keys_pressed[VK_BACK];
                snap.editor.swap_submode_pressed =
                    st.keys_pressed[VK_Q] || st.keys_pressed[VK_R];
                snap.editor.size_or_rot_wheel = wheel
                    + (if st.keys_pressed[VK_OEM_PLUS] { 1 } else { 0 })
                    - (if st.keys_pressed[VK_OEM_MINUS] { 1 } else { 0 });
                if st.keys_pressed[VK_OEM_4] {
                    snap.editor.cycle_item_delta -= 1;
                }
                if st.keys_pressed[VK_OEM_6] {
                    snap.editor.cycle_item_delta += 1;
                }
                snap.editor.toggle_grid_snap_g = st.keys_pressed[VK_G];
                snap.editor.undo_pressed = st.keys_pressed[VK_Z];
                snap.editor.redo_pressed = st.keys_pressed[VK_Y];
                if ctrl && st.keys_pressed[VK_R] {
                    snap.clear_csg_ctrl_r = true;
                }
            } else {
                snap.cycle_weapon_delta = wheel;
                snap.intent = FrameMoveIntent {
                    move_forward: fwd,
                    move_right: rgt,
                    jump_held: st.keys_down[VK_SPACE],
                    jump_pressed: st.keys_pressed[VK_SPACE],
                    dash_pressed: st.keys_pressed[VK_SHIFT],
                    grapple_held: (self.cursor_locked && st.mouse_down[1]) || st.keys_down[VK_E],
                    grapple_pressed: (self.cursor_locked && st.mouse_pressed[1]) || st.keys_pressed[VK_E],
                    fire_rail_pressed: self.cursor_locked && (st.mouse_pressed[0] || st.mouse_down[0]),
                    carve_csg_pressed: st.keys_pressed[VK_Q]
                        || st.keys_down[VK_Q]
                        || st.keys_pressed[VK_G]
                        || (self.cursor_locked && (st.mouse_pressed[2] || st.mouse_down[2])),
                    build_csg_pressed: st.keys_pressed[VK_B],
                    spawn_obj_pressed: (!ctrl && st.keys_pressed[VK_O]) || st.keys_pressed[VK_F],
                };
                snap.cast_tk_rip_pressed = st.keys_pressed[VK_X];
                snap.cast_chrono_shear_pressed = st.keys_pressed[VK_T];
                snap.cast_gravity_fold_pressed = st.keys_pressed[VK_Z];
                snap.interact_f_pressed = st.keys_pressed[VK_F] || st.keys_pressed[VK_RETURN];
                snap.cast_astral_pull_pressed = st.keys_pressed[VK_K];

                if st.keys_pressed[VK_1] {
                    snap.select_weapon = Some(0);
                } else if st.keys_pressed[VK_2] {
                    snap.select_weapon = Some(1);
                } else if st.keys_pressed[VK_3] {
                    snap.select_weapon = Some(2);
                } else if st.keys_pressed[VK_4] {
                    snap.select_weapon = Some(3);
                } else if st.keys_pressed[VK_5] {
                    snap.select_weapon = Some(4);
                } else if st.keys_pressed[VK_6] {
                    snap.select_weapon = Some(5);
                }
                if st.keys_pressed[VK_C] {
                    snap.cycle_weapon_delta += 1;
                }
                if st.keys_pressed[VK_OEM_4] {
                    snap.cycle_obj_template_delta -= 1;
                }
                if st.keys_pressed[VK_OEM_6] {
                    snap.cycle_obj_template_delta += 1;
                }
                snap.toggle_peaceful_p = st.keys_pressed[VK_P];
                if st.keys_pressed[VK_R] {
                    if ctrl {
                        snap.clear_csg_ctrl_r = true;
                    } else {
                        snap.reset_spawn_r = true;
                    }
                }
                if ctrl && st.keys_pressed[VK_O] {
                    snap.reset_obj_ctrl_o = true;
                }
            }

            st.keys_pressed = [false; 256];
            st.mouse_pressed = [false; 3];
        }

        // =====================================================================
        // Full 4-Port Xbox Controller Polling (`xinput1_4` / `1_3` / `9_1_0`)
        // =====================================================================
        if let Some(xget) = self.api.xinput_get_state {
            // Auto-discover across XInput ports 0..3 (handles laptops with virtual HID pads on port 0!)
            if self.active_pad_port.is_none() {
                if self.pad_scan_cooldown == 0 {
                    let mut first_connected = None;
                    for port in 0..4u32 {
                        let mut xs = XInputState::default();
                        if unsafe { xget(port, &mut xs) } == 0 {
                            if first_connected.is_none() {
                                first_connected = Some(port);
                            }
                            let gp = xs.gamepad;
                            let has_input = gp.w_buttons != 0
                                || gp.b_left_trigger > 35
                                || gp.b_right_trigger > 35
                                || gp.s_thumb_lx.unsigned_abs() > 6000
                                || gp.s_thumb_ly.unsigned_abs() > 6000
                                || gp.s_thumb_rx.unsigned_abs() > 6000
                                || gp.s_thumb_ry.unsigned_abs() > 6000;
                            if has_input {
                                first_connected = Some(port);
                                break;
                            }
                        }
                    }
                    if let Some(p) = first_connected {
                        self.active_pad_port = Some(p);
                        self.prev_pad_buttons = 0;
                        self.prev_pad_lt_held = false;
                    self.prev_pad_rt_held = false;
                        self.prev_pad_rt_held = false;
                    } else {
                        self.pad_scan_cooldown = 45;
                    }
                } else {
                    self.pad_scan_cooldown -= 1;
                }
            }

            if let Some(port) = self.active_pad_port {
                let mut xs = XInputState::default();
                let err = unsafe { xget(port, &mut xs) };
                if err != 0 {
                    // Hot-unplugged! Reset cleanly so next plug-in auto-reconnects
                    self.active_pad_port = None;
                    self.prev_pad_buttons = 0;
                    self.prev_pad_lt_held = false;
                    self.pad_scan_cooldown = 15;
                } else {
                    snap.pad_connected = true;
                    snap.pad_port = port;
                    let gp = xs.gamepad;

                    // If another port receives an explicit button press while current port is idle, switch to it!
                    if gp.w_buttons == 0 && self.pad_scan_cooldown == 0 {
                        self.pad_scan_cooldown = 60;
                        for other in 0..4u32 {
                            if other == port {
                                continue;
                            }
                            let mut oxs = XInputState::default();
                            if unsafe { xget(other, &mut oxs) } == 0 && oxs.gamepad.w_buttons != 0 {
                                self.active_pad_port = Some(other);
                                break;
                            }
                        }
                    } else if self.pad_scan_cooldown > 0 {
                        self.pad_scan_cooldown -= 1;
                    }

                    let (lx, ly) = eval_xbox_stick_radial(gp.s_thumb_lx, gp.s_thumb_ly, 0.15, 1.25, 0.0);
                    let (rx, ry) = eval_xbox_stick_radial(gp.s_thumb_rx, gp.s_thumb_ry, 0.12, 1.80, 0.55);

                    if ly.abs() > 0.005 {
                        snap.intent.move_forward = (snap.intent.move_forward + ly).clamp(-1.0, 1.0);
                    }
                    if lx.abs() > 0.005 {
                        snap.intent.move_right = (snap.intent.move_right + lx).clamp(-1.0, 1.0);
                    }
                    snap.pad_look_x = rx;
                    snap.pad_look_y = ry;

                    let btns = gp.w_buttons;
                    let just = btns & !self.prev_pad_buttons;
                    self.prev_pad_buttons = btns;

                    let rt_now = gp.b_right_trigger > 85;
                    let lt_now = gp.b_left_trigger > 85;
                    let rt_just = rt_now && !self.prev_pad_rt_held;
                    let lt_just = lt_now && !self.prev_pad_lt_held;
                    self.prev_pad_rt_held = rt_now;

                    // Xbox Start (Menu) Button = Instant Toggle In-Window GPU Pause & Help Menu!
                    if (just & XINPUT_GAMEPAD_START) != 0 {
                        snap.menu.toggle_pause = true;
                    }

                    if menu_open {
                        self.prev_pad_lt_held = lt_now;
                        // Debounced Left-Stick menu navigation + D-Pad + LB/RB + A/B/X!
                        let sx_dir: i8 = if lx > 0.52 { 1 } else if lx < -0.52 { -1 } else { 0 };
                        let sy_dir: i8 = if ly > 0.52 { 1 } else if ly < -0.52 { -1 } else { 0 };
                        if sy_dir == 1 && self.pad_menu_nav_latch.1 != 1 {
                            snap.menu.up_pressed = true;
                        } else if sy_dir == -1 && self.pad_menu_nav_latch.1 != -1 {
                            snap.menu.down_pressed = true;
                        }
                        if sx_dir == -1 && self.pad_menu_nav_latch.0 != -1 {
                            snap.menu.left_pressed = true;
                        } else if sx_dir == 1 && self.pad_menu_nav_latch.0 != 1 {
                            snap.menu.right_pressed = true;
                        }
                        self.pad_menu_nav_latch = (sx_dir, sy_dir);

                        if (just & XINPUT_GAMEPAD_DPAD_UP) != 0 {
                            snap.menu.up_pressed = true;
                        }
                        if (just & XINPUT_GAMEPAD_DPAD_DOWN) != 0 {
                            snap.menu.down_pressed = true;
                        }
                        if (just & (XINPUT_GAMEPAD_DPAD_LEFT | XINPUT_GAMEPAD_LEFT_SHOULDER)) != 0 {
                            snap.menu.left_pressed = true;
                        }
                        if (just & (XINPUT_GAMEPAD_DPAD_RIGHT | XINPUT_GAMEPAD_RIGHT_SHOULDER)) != 0 {
                            snap.menu.right_pressed = true;
                        }
                        if (just & XINPUT_GAMEPAD_A) != 0 {
                            snap.menu.confirm_pressed = true;
                        }
                        if (just & XINPUT_GAMEPAD_B) != 0 {
                            snap.menu.back_pressed = true;
                        }
                        if (just & XINPUT_GAMEPAD_X) != 0 {
                            snap.menu.alt_save_pressed = true;
                        }
                        if (just & XINPUT_GAMEPAD_Y) != 0 {
                            snap.menu.export_snapshot_pressed = true;
                        }
                        // Clear stick movement/look so player doesn't drift while paused!
                        snap.intent.move_forward = 0.0;
                        snap.intent.move_right = 0.0;
                        snap.pad_look_x = 0.0;
                        snap.pad_look_y = 0.0;
                    } else if editor_active {
                        self.pad_menu_nav_latch = (0, 0);
                        if (just & XINPUT_GAMEPAD_BACK) != 0 {
                            snap.editor.toggle_editor_tab = true;
                        }
                        self.prev_pad_lt_held = lt_now;
                        // 6DoF Xbox Free-Fly: A = Fly Up, L3 = Fly Down, B = 2.4x Turbo Boost!
                        let pad_up = if (btns & XINPUT_GAMEPAD_A) != 0 { 1.0 } else { 0.0 };
                        let pad_dn = if (btns & XINPUT_GAMEPAD_LEFT_THUMB) != 0 { 1.0 } else { 0.0 };
                        snap.editor.fly_vertical = (snap.editor.fly_vertical + pad_up - pad_dn).clamp(-1.0, 1.0);
                        if (btns & XINPUT_GAMEPAD_B) != 0 {
                            snap.editor.fly_boost = true;
                        }
                        // LB / RB = Previous / Next Editor Tool (1..5)
                        if (just & XINPUT_GAMEPAD_LEFT_SHOULDER) != 0 {
                            snap.editor.cycle_tool_delta -= 1;
                        }
                        if (just & XINPUT_GAMEPAD_RIGHT_SHOULDER) != 0 {
                            snap.editor.cycle_tool_delta += 1;
                        }
                        // RT = Stamp / Gizmo Grab-Drag; LT = Alt Op / Delete / Set Spawn
                        if rt_just {
                            snap.editor.primary_pressed = true;
                        }
                        if rt_now {
                            snap.editor.primary_held = true;
                        }
                        if lt_just {
                            snap.editor.secondary_pressed = true;
                        }
                        // Y = Swap CSG Carve<->Box or Rotate +45 deg Yaw
                        if (just & XINPUT_GAMEPAD_Y) != 0 {
                            snap.editor.swap_submode_pressed = true;
                        }
                        // X = 64-Step Undo!
                        if (just & XINPUT_GAMEPAD_X) != 0 {
                            snap.editor.undo_pressed = true;
                        }
                        // R3 (Right Stick Click) = Cycle 3D Grid Snap (OFF / 0.5m / 1.0m / 2.0m)
                        if (just & XINPUT_GAMEPAD_RIGHT_THUMB) != 0 {
                            snap.editor.toggle_grid_snap_g = true;
                        }
                        // D-Pad Up / Down = Resize Brush / Rotate Yaw; D-Pad Left / Right = Cycle Mesh / AI / Slot
                        if (just & XINPUT_GAMEPAD_DPAD_UP) != 0 {
                            snap.editor.size_or_rot_wheel += 1;
                        }
                        if (just & XINPUT_GAMEPAD_DPAD_DOWN) != 0 {
                            snap.editor.size_or_rot_wheel -= 1;
                        }
                        if (just & XINPUT_GAMEPAD_DPAD_LEFT) != 0 {
                            snap.editor.cycle_item_delta -= 1;
                        }
                        if (just & XINPUT_GAMEPAD_DPAD_RIGHT) != 0 {
                            snap.editor.cycle_item_delta += 1;
                        }
                        // Start opens Pause Menu (where Slot Save/Load & Help live!)
                    } else {
                        self.pad_menu_nav_latch = (0, 0);
                        // Xbox View (Back): Quick tap (<24 frames) toggles 3D Forge Editor;
                        // Hold (>=24 frames / ~0.40s) toggles In-Game .AVI + Telemetry Recording!
                        if (btns & XINPUT_GAMEPAD_BACK) != 0 {
                            self.pad_back_hold_frames = self.pad_back_hold_frames.saturating_add(1);
                            if self.pad_back_hold_frames >= 24 && !self.pad_back_rec_fired {
                                self.pad_back_rec_fired = true;
                                snap.toggle_record_f8 = true;
                            }
                        } else {
                            if self.pad_back_hold_frames > 0 && !self.pad_back_rec_fired {
                                snap.editor.toggle_editor_tab = true;
                            }
                            self.pad_back_hold_frames = 0;
                            self.pad_back_rec_fired = false;
                        }
                        // DOOM-Eternal Boomer-Shooter Play Mode Controls
                        if (btns & XINPUT_GAMEPAD_A) != 0 {
                            snap.intent.jump_held = true;
                        }
                        if (just & XINPUT_GAMEPAD_A) != 0 {
                            snap.intent.jump_pressed = true;
                        }
                        if (just & (XINPUT_GAMEPAD_B | XINPUT_GAMEPAD_LEFT_THUMB)) != 0 {
                            snap.intent.dash_pressed = true;
                        }
                        // Xbox LT = 3D Grapple Hook; Xbox LB = Left-Hand Telekinetic CSG Rip & Throw!
                        if lt_now && !self.prev_pad_lt_held {
                            snap.intent.grapple_pressed = true;
                        }
                        if lt_now {
                            snap.intent.grapple_held = true;
                        }
                        self.prev_pad_lt_held = lt_now;

                        if (just & XINPUT_GAMEPAD_LEFT_SHOULDER) != 0 {
                            if lt_now {
                                snap.cast_astral_pull_pressed = true;
                            } else {
                                snap.cast_tk_rip_pressed = true;
                            }
                        }
                        if rt_now {
                            snap.intent.fire_rail_pressed = true;
                        }
                        if (just & XINPUT_GAMEPAD_RIGHT_SHOULDER) != 0
                            || (btns & XINPUT_GAMEPAD_RIGHT_SHOULDER) != 0
                        {
                            snap.intent.carve_csg_pressed = true;
                        }
                        if (just & XINPUT_GAMEPAD_Y) != 0 {
                            snap.cycle_weapon_delta += 1;
                        }
                        // Xbox X Button = SUPERHOT Chrono-Shear Time-Dilation Dome / Snap-Collapse!
                        if (just & XINPUT_GAMEPAD_X) != 0 {
                            snap.cast_chrono_shear_pressed = true;
                        }
                        if (just & XINPUT_GAMEPAD_RIGHT_THUMB) != 0 {
                            snap.intent.spawn_obj_pressed = true;
                            snap.interact_f_pressed = true;
                        }
                        if (just & XINPUT_GAMEPAD_DPAD_UP) != 0 {
                            snap.toggle_glyph_f3 = true;
                        }
                        if (just & XINPUT_GAMEPAD_DPAD_LEFT) != 0 {
                            snap.cast_gravity_fold_pressed = true;
                        }
                        if (just & XINPUT_GAMEPAD_DPAD_RIGHT) != 0 {
                            snap.cycle_obj_template_delta += 1;
                        }
                        if (just & XINPUT_GAMEPAD_DPAD_DOWN) != 0 {
                            snap.cycle_arena_next = true;
                        }

                    }
                }
            }
        }

        if want_unlock {
            self.set_cursor_lock(false);
        } else if want_lock {
            self.set_cursor_lock(true);
        } else if self.cursor_locked && !menu_open {
            unsafe {
                self.recenter_and_clip_cursor();
            }
        }

        snap
    }
}

impl Drop for NativeWindow {
    fn drop(&mut self) {
        if let (Some(port), Some(xset)) = (self.active_pad_port, self.api.xinput_set_state) {
            let mut zero_vib = XInputVibration::default();
            unsafe {
                let _ = xset(port, &mut zero_vib);
            }
        }
        self.set_cursor_lock(false);
        if !self.hwnd.is_null() {
            unsafe {
                let _ = (self.api.destroy_window)(self.hwnd);
            }
            self.hwnd = ptr::null_mut();
        }
    }
}
