#![no_std]
#![allow(unknown_lints, linker_messages)]
// =============================================================================
// OmegaTriEngine.addon64 v2.3.0 - Zero-CRT #![no_std] Win64 ReShade Add-on DLL
// SPDX-License-Identifier: BSD-3-Clause OR MIT
// Zero external crates. Zero MSVC CRT (imports ONLY KERNEL32.dll).
// Verified against ReShade 6.8.0 (API v20) reshade_api.hpp & reshade_api_device.hpp:
//   - api_object [0..2], device_object [3], effect_runtime [4..79]
//   - Exact input vtable slots: [12] is_key_down, [13] is_key_pressed
//   - Exact uniform vtable slots: [19] enumerate, [22] name, [25] ann_int,
//     [27] ann_str, [33] set_uniform_value_float (delta = 0 across API v9..v20+)
//   - Standalone 512B OTRI v1.9 auto-bootstrap via CreateFileMappingW + in-game
//     conflict-free hotkeys (F10/Ins, ]/F11/PgDn, [/PgUp, \/End, ;, ', =, -)
// =============================================================================

use core::ffi::c_void;
use core::ptr;
use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicU64, Ordering};

#[cfg(not(test))]
mod zero_crt {
    use core::ptr;

    #[panic_handler]
    fn omega_panic(_info: &core::panic::PanicInfo) -> ! {
        loop {
            core::hint::spin_loop();
        }
    }

    #[no_mangle]
    pub static _fltused: i32 = 0;

    #[no_mangle]
    pub unsafe extern "C" fn __CxxFrameHandler3() -> i32 {
        0
    }

    #[no_mangle]
    pub unsafe extern "C" fn memcpy(dst: *mut u8, src: *const u8, n: usize) -> *mut u8 {
        let mut i = 0usize;
        while i < n {
            ptr::write_volatile(dst.add(i), ptr::read_volatile(src.add(i)));
            i += 1;
        }
        dst
    }

    #[no_mangle]
    pub unsafe extern "C" fn memmove(dst: *mut u8, src: *const u8, n: usize) -> *mut u8 {
        if (dst as usize) <= (src as usize) {
            let mut i = 0usize;
            while i < n {
                ptr::write_volatile(dst.add(i), ptr::read_volatile(src.add(i)));
                i += 1;
            }
        } else {
            let mut i = n;
            while i > 0 {
                i -= 1;
                ptr::write_volatile(dst.add(i), ptr::read_volatile(src.add(i)));
            }
        }
        dst
    }

    #[no_mangle]
    pub unsafe extern "C" fn memset(dst: *mut u8, val: i32, n: usize) -> *mut u8 {
        let b = val as u8;
        let mut i = 0usize;
        while i < n {
            ptr::write_volatile(dst.add(i), b);
            i += 1;
        }
        dst
    }

    #[no_mangle]
    pub unsafe extern "C" fn memcmp(a: *const u8, b: *const u8, n: usize) -> i32 {
        let mut i = 0usize;
        while i < n {
            let va = ptr::read_volatile(a.add(i)) as i32;
            let vb = ptr::read_volatile(b.add(i)) as i32;
            if va != vb {
                return va - vb;
            }
            i += 1;
        }
        0
    }

    #[no_mangle]
    pub unsafe extern "C" fn bcmp(a: *const u8, b: *const u8, n: usize) -> i32 {
        memcmp(a, b, n)
    }

    #[no_mangle]
    pub unsafe extern "C" fn strlen(s: *const u8) -> usize {
        if s.is_null() {
            return 0;
        }
        let mut len = 0usize;
        while ptr::read_volatile(s.add(len)) != 0 {
            len += 1;
        }
        len
    }
}

#[repr(transparent)]
pub struct ExportCStr(pub *const u8);
unsafe impl Sync for ExportCStr {}

#[no_mangle]
pub static OMEGA_ADDON_EXPORT_NAME: ExportCStr = ExportCStr(b"OmegaTriEngine\0".as_ptr());

#[no_mangle]
pub static OMEGA_ADDON_EXPORT_DESC: ExportCStr = ExportCStr(
    b"Zero-CRT Win64 ReShade Add-on v2.3.0 streaming 512B Local\\OmegaTriEngineUniforms (U0..U27) + live MCM Helper INI sync + optional hotkeys via API v20 EV[10/76/78] & vtable[12/13/19/22/25/27/33].\0"
        .as_ptr(),
);

#[no_mangle]
pub static OMEGA_ADDON_EXPORT_WEBSITE: ExportCStr = ExportCStr(
    b"https://github.com/bospaladin34-crypto/Omega_standalone_developments\0".as_ptr(),
);

#[no_mangle]
pub static OMEGA_ADDON_EXPORT_ISSUES: ExportCStr = ExportCStr(
    b"https://github.com/bospaladin34-crypto/Omega_standalone_developments/issues\0".as_ptr(),
);

#[no_mangle]
pub static OMEGA_ADDON_EXPORT_AUTHOR: ExportCStr =
    ExportCStr(b"ACT-Omega Unified Labs (BSD-3-Clause)\0".as_ptr());

const PAGE_READWRITE: u32 = 0x0004;
const FILE_MAP_WRITE: u32 = 0x0002;
const FILE_MAP_READ: u32 = 0x0004;
const TOTAL_MAP_BYTES: usize = 512;
const UNIFORM_BYTES: usize = 320;
const TRAILER_OFFSET: usize = 320;
const EXT_OFFSET: usize = 384;
const EXT_BYTES: usize = 128;
const MAX_U_SLOTS: usize = 28;
const MAX_FLOATS: usize = 112;
const MAGIC_OTRI: u32 = 0x4F54_5249;
const CONTRACT_V180: u32 = 0x0001_0800;
const CONTRACT_V191: u32 = 0x0001_0901;
const MASK_RESHADE_ADDON: u32 = 1 << 4;
const DLL_PROCESS_DETACH: u32 = 0;
const DLL_PROCESS_ATTACH: u32 = 1;

// Win32 Virtual-Key Codes polled via Direct Win32 GetAsyncKeyState + ReShade vtable[12..13] fallback
const VK_BACK: u32 = 0x08;    // Backspace -> Reset runtime multipliers & overrides to defaults
const VK_MENU: u32 = 0x12;
const VK_ESCAPE: u32 = 0x1B;
const VK_PRIOR: u32 = 0x21;   // PageUp -> Cycle Symmetry 0..7
const VK_NEXT: u32 = 0x22;    // PageDown -> Cycle Persona 0..3
const VK_END: u32 = 0x23;     // End -> Toggle Master Shader Bypass
const VK_HOME: u32 = 0x24;    // Home -> Toggle Master Shader Bypass
const VK_INSERT: u32 = 0x2D;  // Insert -> Toggle 28px Top HUD Strip
const VK_NUMPAD1: u32 = 0x61; // Num1 -> Cycle Persona 0..3
const VK_NUMPAD2: u32 = 0x62; // Num2 -> Cycle Symmetry 0..7
const VK_NUMPAD3: u32 = 0x63; // Num3 -> Toggle Master Shader Bypass
const VK_NUMPAD4: u32 = 0x64; // Num4 -> Toggle 28px Top HUD Strip
const VK_NUMPAD5: u32 = 0x65; // Num5 -> Fire Live Thu'um Cymatic Shockwave
const VK_NUMPAD6: u32 = 0x66; // Num6 -> Cycle Spell-School Chroma 0..5
const VK_NUMPAD7: u32 = 0x67; // Num7 -> Cycle HDR Bloom & Aurora Gain
const VK_NUMPAD8: u32 = 0x68; // Num8 -> Toggle Live Rahu-Ketu Nodal Eclipse Preview
const VK_NUMPAD0: u32 = 0x60; // Num0 -> Reset runtime multipliers & overrides to defaults
const VK_F2: u32 = 0x71;
const VK_F3: u32 = 0x72;
const VK_F4: u32 = 0x73;
const VK_F6: u32 = 0x75;
const VK_F7: u32 = 0x76;
const VK_F8: u32 = 0x77;
const VK_F10: u32 = 0x79;     // F10 -> Toggle 28px Top HUD Strip
const VK_F11: u32 = 0x7A;     // F11 -> Cycle Persona 0..3
const VK_LMENU: u32 = 0xA4;
const VK_RMENU: u32 = 0xA5;
const VK_OEM_1: u32 = 0xBA;   // ';' -> Toggle 250ms Menu Auto-Fade
const VK_OEM_PLUS: u32 = 0xBB;// '=' -> Cycle & Pulse Spell-School Chroma 0..5
const VK_OEM_MINUS: u32 = 0xBD;// '-' -> Cycle HDR Bloom & Aurora Gain
const VK_OEM_3: u32 = 0xC0;   // '~' -> Skyrim Console latch guard
const VK_OEM_4: u32 = 0xDB;   // '[' -> Cycle Symmetry 0..7
const VK_OEM_5: u32 = 0xDC;   // '\' -> Toggle Master Shader Bypass
const VK_OEM_6: u32 = 0xDD;   // ']' -> Cycle Persona 0..3
const VK_OEM_7: u32 = 0xDE;   // ''' -> Fire Live Thu'um Cymatic Shockwave

#[cfg_attr(target_os = "windows", link(name = "kernel32"))]
extern "system" {
    fn DisableThreadLibraryCalls(module: *mut c_void) -> i32;
    fn CreateFileMappingW(
        file: *mut c_void,
        attrs: *mut c_void,
        protect: u32,
        max_high: u32,
        max_low: u32,
        name: *const u16,
    ) -> *mut c_void;
    fn OpenFileMappingW(desired_access: u32, inherit_handle: i32, name: *const u16) -> *mut c_void;
    fn MapViewOfFile(
        file_mapping: *mut c_void,
        desired_access: u32,
        offset_high: u32,
        offset_low: u32,
        bytes_to_map: usize,
    ) -> *mut u8;
    fn UnmapViewOfFile(base_addr: *const c_void) -> i32;
    fn CloseHandle(handle: *mut c_void) -> i32;
    fn GetModuleHandleW(module_name: *const u16) -> *mut c_void;
    fn GetModuleFileNameW(module: *mut c_void, filename: *mut u16, size: u32) -> u32;
    fn GetProcAddress(module: *mut c_void, proc_name: *const u8) -> *mut c_void;
    fn GetEnvironmentVariableW(lp_name: *const u16, lp_buffer: *mut u16, n_size: u32) -> u32;
    fn GetTickCount64() -> u64;
    fn QueryPerformanceCounter(lp_performance_count: *mut i64) -> i32;
    fn QueryPerformanceFrequency(lp_frequency: *mut i64) -> i32;
    fn GetCurrentProcess() -> *mut c_void;
    fn GetCurrentProcessId() -> u32;
    fn LoadLibraryW(lp_lib_file_name: *const u16) -> *mut c_void;
    fn CreateFileW(
        file_name: *const u16,
        desired_access: u32,
        share_mode: u32,
        security_attrs: *mut c_void,
        creation_disp: u32,
        flags_and_attrs: u32,
        template_file: *mut c_void,
    ) -> *mut c_void;
    fn ReadFile(
        file: *mut c_void,
        buffer: *mut u8,
        bytes_to_read: u32,
        bytes_read: *mut u32,
        overlapped: *mut c_void,
    ) -> i32;
    fn GetFileTime(
        file: *mut c_void,
        creation_time: *mut u64,
        last_access_time: *mut u64,
        last_write_time: *mut u64,
    ) -> i32;
    fn GetProcessHeap() -> *mut c_void;
    fn HeapAlloc(heap: *mut c_void, flags: u32, bytes: usize) -> *mut c_void;
    fn HeapFree(heap: *mut c_void, flags: u32, mem: *mut c_void) -> i32;
    fn K32EnumProcessModules(
        process: *mut c_void,
        modules: *mut *mut c_void,
        cb: u32,
        cb_needed: *mut u32,
    ) -> i32;
}

type FnReShadeRegisterAddon = unsafe extern "C" fn(*mut c_void, u32) -> bool;
type FnReShadeUnregisterAddon = unsafe extern "C" fn(*mut c_void);
type FnReShadeRegisterEvent = unsafe extern "C" fn(u32, *const c_void);
type FnReShadeUnregisterEvent = unsafe extern "C" fn(u32, *const c_void);

type FnIsKey = unsafe extern "C" fn(runtime: *const ReShadeEffectRuntime, keycode: u32) -> u8;

type FnEnumerateUniforms = unsafe extern "C" fn(
    runtime: *mut ReShadeEffectRuntime,
    effect_name: *const u8,
    callback: unsafe extern "C" fn(*mut ReShadeEffectRuntime, u64, *mut c_void),
    user_data: *mut c_void,
);
type FnGetUniformName = unsafe extern "C" fn(
    runtime: *const ReShadeEffectRuntime,
    variable: u64,
    name: *mut u8,
    name_size: *mut usize,
);
type FnGetAnnotationInt = unsafe extern "C" fn(
    runtime: *const ReShadeEffectRuntime,
    variable: u64,
    name: *const u8,
    values: *mut i32,
    count: usize,
    array_index: usize,
) -> bool;
type FnGetAnnotationString = unsafe extern "C" fn(
    runtime: *const ReShadeEffectRuntime,
    variable: u64,
    name: *const u8,
    value: *mut u8,
    value_size: *mut usize,
) -> bool;
type FnSetUniformFloat = unsafe extern "C" fn(
    runtime: *mut ReShadeEffectRuntime,
    variable: u64,
    values: *const f32,
    count: usize,
    array_index: usize,
);

#[repr(C)]
pub struct ReShadeEffectRuntime {
    pub vtable: *const *const c_void,
}

static G_REGISTERED: AtomicBool = AtomicBool::new(false);
static G_RESHADE_MOD: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static G_NEGOTIATED_API: AtomicU32 = AtomicU32::new(20);
static G_EV_DESTROY: AtomicU32 = AtomicU32::new(10);
static G_EV_BEGIN: AtomicU32 = AtomicU32::new(76);
static G_EV_RELOAD: AtomicU32 = AtomicU32::new(78);

static G_MAP_HANDLE: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static G_MAP_VIEW: AtomicPtr<u8> = AtomicPtr::new(ptr::null_mut());
static G_MAP_WRITABLE: AtomicBool = AtomicBool::new(false);

static G_CACHED_RUNTIME: AtomicPtr<ReShadeEffectRuntime> = AtomicPtr::new(ptr::null_mut());
static G_CACHE_DIRTY: AtomicBool = AtomicBool::new(true);
static G_FRAME_COUNTER: AtomicU32 = AtomicU32::new(0);
static G_EMPTY_RETRY_TICK: AtomicU32 = AtomicU32::new(0);
static G_LAST_QPC: AtomicU64 = AtomicU64::new(0);
static G_QPC_FREQ: AtomicU64 = AtomicU64::new(0);
static G_EMA_FPS_BITS: AtomicU32 = AtomicU32::new(0x4270_0000);
static G_EMA_MS_BITS: AtomicU32 = AtomicU32::new(0x4185_5555);
static G_LAST_DT_BITS: AtomicU32 = AtomicU32::new(0x3C88_8889); // ~0.01667s

static G_CONSOLE_OPEN: AtomicBool = AtomicBool::new(false);
static G_HOTKEY_EVENTS: AtomicU32 = AtomicU32::new(0);
static G_ADDON_THUUM_ACTIVE: AtomicBool = AtomicBool::new(false);
static G_ADDON_THUUM_AGE_BITS: AtomicU32 = AtomicU32::new(0);

// Win32 user32.dll hardware key polling (resolved dynamically -> keeps PE imports 100% KERNEL32.dll only!)
type FnGetAsyncKeyState = unsafe extern "system" fn(i32) -> i16;
type FnGetForegroundWindow = unsafe extern "system" fn() -> *mut c_void;
type FnGetWindowThreadProcessId = unsafe extern "system" fn(*mut c_void, *mut u32) -> u32;

static G_USER32_INIT: AtomicBool = AtomicBool::new(false);
static G_FN_ASYNC_KEY: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static G_FN_FG_WND: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static G_FN_WND_PID: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static G_PREV_KEY_MASK: AtomicU32 = AtomicU32::new(0);
static G_LAST_HOTKEY_TICK64: AtomicU64 = AtomicU64::new(0);
static G_HOTKEY_DEBOUNCE_MS: AtomicU64 = AtomicU64::new(95);
static G_ENABLE_KB_HOTKEYS: AtomicBool = AtomicBool::new(true);
static G_MCM_POLL_DIV: AtomicU32 = AtomicU32::new(0);
static G_LAST_MCM_STAMP: AtomicU64 = AtomicU64::new(0);
static G_LAST_MCM_SHOCK: AtomicU32 = AtomicU32::new(0xFFFF_FFFF);
static mut G_MCM_PATH_UTF16: [u16; 320] = [0u16; 320];
static mut G_MCM_BUF: [u8; 2048] = [0u8; 2048];

static MOD_USER32: [u16; 11] = [
    b'u' as u16, b's' as u16, b'e' as u16, b'r' as u16, b'3' as u16, b'2' as u16,
    b'.' as u16, b'd' as u16, b'l' as u16, b'l' as u16, 0,
];

macro_rules! atomic_u32_112 {
    () => {
        [
            AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
            AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
            AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
            AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
            AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
            AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
            AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
            AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
            AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
            AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
            AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
            AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
            AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
            AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
            AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
            AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
            AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
            AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
            AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
            AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
            AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
            AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
            AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
            AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
            AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
            AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
            AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
            AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0),
        ]
    };
}

static G_LAST_SNAP_BITS: [AtomicU32; MAX_FLOATS] = atomic_u32_112!();

static G_CACHED_VARS: [AtomicU64; MAX_U_SLOTS] = [
    AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0),
    AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0),
    AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0),
    AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0),
    AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0),
    AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0),
    AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0),
];

static DEFAULT_MMF_UTF16: [u16; 29] = [
    b'L' as u16, b'o' as u16, b'c' as u16, b'a' as u16, b'l' as u16, b'\\' as u16,
    b'O' as u16, b'm' as u16, b'e' as u16, b'g' as u16, b'a' as u16,
    b'T' as u16, b'r' as u16, b'i' as u16, b'E' as u16, b'n' as u16, b'g' as u16, b'i' as u16, b'n' as u16, b'e' as u16,
    b'U' as u16, b'n' as u16, b'i' as u16, b'f' as u16, b'o' as u16, b'r' as u16, b'm' as u16, b's' as u16,
    0,
];

static ENV_MMF_KEY_UTF16: [u16; 19] = [
    b'O' as u16, b'M' as u16, b'E' as u16, b'G' as u16, b'A' as u16, b'_' as u16,
    b'T' as u16, b'R' as u16, b'I' as u16, b'_' as u16, b'M' as u16, b'M' as u16,
    b'F' as u16, b'_' as u16, b'N' as u16, b'A' as u16, b'M' as u16, b'E' as u16,
    0,
];

#[inline]
unsafe fn resolve_default_or_env_mmf_utf16(scratch: *mut u16, cap: usize) -> *const u16 {
    if !scratch.is_null() && cap >= 8 {
        let n = GetEnvironmentVariableW(ENV_MMF_KEY_UTF16.as_ptr(), scratch, (cap - 1) as u32) as usize;
        if n > 0 && n < (cap - 1) {
            *scratch.add(n) = 0;
            return scratch as *const u16;
        }
    }
    DEFAULT_MMF_UTF16.as_ptr()
}

static MOD_RESHADE64: [u16; 14] = [
    b'R' as u16, b'e' as u16, b'S' as u16, b'h' as u16, b'a' as u16, b'd' as u16, b'e' as u16,
    b'6' as u16, b'4' as u16, b'.' as u16, b'd' as u16, b'l' as u16, b'l' as u16, 0,
];
static MOD_DXGI: [u16; 9] = [
    b'd' as u16, b'x' as u16, b'g' as u16, b'i' as u16, b'.' as u16, b'd' as u16, b'l' as u16, b'l' as u16, 0,
];
static MOD_D3D11: [u16; 10] = [
    b'd' as u16, b'3' as u16, b'd' as u16, b'1' as u16, b'1' as u16, b'.' as u16, b'd' as u16, b'l' as u16, b'l' as u16, 0,
];
static MOD_OPENGL32: [u16; 13] = [
    b'o' as u16, b'p' as u16, b'e' as u16, b'n' as u16, b'g' as u16, b'l' as u16, b'3' as u16, b'2' as u16,
    b'.' as u16, b'd' as u16, b'l' as u16, b'l' as u16, 0,
];

#[inline]
pub fn omega_exp_neg_f32(mut x: f32) -> f32 {
    if x <= 0.0 {
        return 1.0;
    }
    if x >= 16.0 {
        return 0.0;
    }
    let mut steps = 0u32;
    while x > 0.5 {
        x *= 0.5;
        steps += 1;
    }
    let x2 = x * x;
    let x3 = x2 * x;
    let num = 1.0 - 0.5 * x + 0.1 * x2 - (1.0 / 120.0) * x3;
    let den = 1.0 + 0.5 * x + 0.1 * x2 + (1.0 / 120.0) * x3;
    let mut e = num / den;
    while steps > 0 {
        e *= e;
        steps -= 1;
    }
    e
}

#[inline]
unsafe fn purge_cached_uniform_handles() {
    G_CACHE_DIRTY.store(true, Ordering::Release);
    G_CACHED_RUNTIME.store(ptr::null_mut(), Ordering::Release);
    let mut k = 0usize;
    while k < MAX_U_SLOTS {
        (*G_CACHED_VARS.as_ptr().add(k)).store(0, Ordering::Release);
        k += 1;
    }
}

#[inline]
unsafe fn sample_qpc_fps_and_ms() -> (f32, f32, f32) {
    let mut freq = G_QPC_FREQ.load(Ordering::Relaxed);
    if freq == 0 {
        let mut fq_i64: i64 = 0;
        if QueryPerformanceFrequency(&mut fq_i64) != 0 && fq_i64 > 1000 {
            freq = fq_i64 as u64;
            G_QPC_FREQ.store(freq, Ordering::Relaxed);
        }
    }
    let mut now_i64: i64 = 0;
    if freq > 0 && QueryPerformanceCounter(&mut now_i64) != 0 && now_i64 > 0 {
        let now_u64 = now_i64 as u64;
        let prev = G_LAST_QPC.swap(now_u64, Ordering::AcqRel);
        if prev > 0 && now_u64 >= prev {
            let dt_sec = ((now_u64 - prev) as f32) / (freq as f32);
            if dt_sec >= 0.0002 && dt_sec <= 1.0 {
                let inst_fps = 1.0 / dt_sec;
                let inst_ms = dt_sec * 1000.0;
                let prev_fps = f32::from_bits(G_EMA_FPS_BITS.load(Ordering::Relaxed));
                let prev_ms = f32::from_bits(G_EMA_MS_BITS.load(Ordering::Relaxed));
                let ema_fps = prev_fps * 0.85 + inst_fps * 0.15;
                let ema_ms = prev_ms * 0.85 + inst_ms * 0.15;
                G_EMA_FPS_BITS.store(ema_fps.to_bits(), Ordering::Relaxed);
                G_EMA_MS_BITS.store(ema_ms.to_bits(), Ordering::Relaxed);
                G_LAST_DT_BITS.store(dt_sec.to_bits(), Ordering::Relaxed);
                return (ema_fps, ema_ms, dt_sec);
            }
            if dt_sec < 0.0002 {
                return (
                    f32::from_bits(G_EMA_FPS_BITS.load(Ordering::Relaxed)),
                    f32::from_bits(G_EMA_MS_BITS.load(Ordering::Relaxed)),
                    dt_sec,
                );
            }
        }
    }
    (
        f32::from_bits(G_EMA_FPS_BITS.load(Ordering::Relaxed)),
        f32::from_bits(G_EMA_MS_BITS.load(Ordering::Relaxed)),
        0.0166667,
    )
}

#[inline]
unsafe fn crc32_ieee_ptr(ptr_bytes: *const u8, len: usize) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    let mut i = 0usize;
    while i < len {
        crc ^= (*ptr_bytes.add(i)) as u32;
        let mut bit = 0;
        while bit < 8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            bit += 1;
        }
        i += 1;
    }
    !crc
}

#[inline]
pub fn map_api_version_to_destroy_event(api_ver: u32) -> u32 {
    // Hardware-verified against ReShade 6.8.0.2155 (API v20):
    // init_effect_runtime = 9, destroy_effect_runtime = 10 (was 11 in API v13..v19).
    if api_ver >= 20 {
        10
    } else {
        11
    }
}

#[inline]
pub fn map_api_version_to_events(api_ver: u32) -> (u32, u32) {
    // Hardware-verified against ReShade 6.8.0.2155 (API v20):
    // reshade_present = 75, reshade_begin_effects = 76, reshade_finish_effects = 77,
    // reshade_reloaded_effects = 78 (was 86 / 88 in API v13..v19).
    if api_ver >= 20 {
        (76, 78)
    } else if api_ver >= 13 {
        (86, 88)
    } else if api_ver == 12 {
        (83, 85)
    } else if api_ver >= 10 {
        (82, 84)
    } else {
        (74, 76)
    }
}

#[inline]
pub fn vtable_delta_for_api(_api_ver: u32) -> usize {
    0
}

#[inline]
unsafe fn cstr_eq_omega_tri_engine(buf: *const u8) -> bool {
    let target = b"omega_tri_engine\0";
    let mut k = 0usize;
    while k < 17 {
        if *buf.add(k) != *target.as_ptr().add(k) {
            return false;
        }
        k += 1;
    }
    true
}

#[inline]
unsafe fn parse_u_slot_name(buf: *const u8) -> i32 {
    let b0 = *buf;
    if b0 != b'U' && b0 != b'u' {
        return -1;
    }
    let b1 = *buf.add(1);
    let b2 = *buf.add(2);
    if b1 >= b'0' && b1 <= b'9' && b2 == 0 {
        return (b1 - b'0') as i32;
    }
    if b1 == b'1' && b2 >= b'0' && b2 <= b'9' && *buf.add(3) == 0 {
        return 10 + ((b2 - b'0') as i32);
    }
    if b1 == b'2' && b2 >= b'0' && b2 <= b'7' && *buf.add(3) == 0 {
        return 20 + ((b2 - b'0') as i32);
    }
    -1
}

unsafe fn find_reshade_module() -> *mut c_void {
    let fast_names: [*const u16; 4] = [
        MOD_RESHADE64.as_ptr(),
        MOD_DXGI.as_ptr(),
        MOD_D3D11.as_ptr(),
        MOD_OPENGL32.as_ptr(),
    ];
    let mut fi = 0usize;
    while fi < 4 {
        let hm = GetModuleHandleW(*fast_names.as_ptr().add(fi));
        if !hm.is_null() {
            let p = GetProcAddress(hm, b"ReShadeRegisterAddon\0".as_ptr());
            if !p.is_null() {
                return hm;
            }
        }
        fi += 1;
    }

    let heap = GetProcessHeap();
    if heap.is_null() {
        return ptr::null_mut();
    }
    let cap = 512usize;
    let byte_cap = cap * core::mem::size_of::<*mut c_void>();
    let mods = HeapAlloc(heap, 0x0000_0008, byte_cap) as *mut *mut c_void;
    if mods.is_null() {
        return ptr::null_mut();
    }
    let mut found: *mut c_void = ptr::null_mut();
    let mut needed: u32 = 0;
    if K32EnumProcessModules(GetCurrentProcess(), mods, byte_cap as u32, &mut needed) != 0 {
        let mut count = (needed as usize) / core::mem::size_of::<*mut c_void>();
        if count > cap {
            count = cap;
        }
        let mut i = 0usize;
        while i < count {
            let m = *mods.add(i);
            if !m.is_null() {
                let p = GetProcAddress(m, b"ReShadeRegisterAddon\0".as_ptr());
                if !p.is_null() {
                    found = m;
                    break;
                }
            }
            i += 1;
        }
    }
    HeapFree(heap, 0, mods as *mut c_void);
    found
}

unsafe fn seed_ext_v2_defaults(view: *mut u8) {
    let mut ez = 0usize;
    while ez < EXT_BYTES {
        ptr::write_volatile(view.add(EXT_OFFSET + ez) as *mut u32, 0);
        ez += 4;
    }
    // U20 = (persona=0, contrast=1.0, vignette=0.14, hdrBloomMult=1.0)
    ptr::write_volatile(view.add(EXT_OFFSET + 0) as *mut f32, 0.0);
    ptr::write_volatile(view.add(EXT_OFFSET + 4) as *mut f32, 1.0);
    ptr::write_volatile(view.add(EXT_OFFSET + 8) as *mut f32, 0.14);
    ptr::write_volatile(view.add(EXT_OFFSET + 12) as *mut f32, 1.0);
    // U21 = (waterElev=-0.14, waterRipple=1.0, spellSchool=0, spellIntensity=0.0)
    ptr::write_volatile(view.add(EXT_OFFSET + 16) as *mut f32, -0.14);
    ptr::write_volatile(view.add(EXT_OFFSET + 20) as *mut f32, 1.0);
    // U22 = (lahiriAyanamsaDeg=24.21, rashi=0, nakshatra=0, eclipse=0)
    ptr::write_volatile(view.add(EXT_OFFSET + 32) as *mut f32, 24.21);
    // U24 = (inShaderTopBar=1, shaderMaster=1, autoMenuFade=1, clickThrough=0)
    ptr::write_volatile(view.add(EXT_OFFSET + 64) as *mut f32, 1.0);
    ptr::write_volatile(view.add(EXT_OFFSET + 68) as *mut f32, 1.0);
    ptr::write_volatile(view.add(EXT_OFFSET + 72) as *mut f32, 1.0);
    // U25 = (fps=60.0, ms=16.67, menuFadeAlpha=1.0, skyRingsMult=1.0)
    ptr::write_volatile(view.add(EXT_OFFSET + 80) as *mut f32, 60.0);
    ptr::write_volatile(view.add(EXT_OFFSET + 84) as *mut f32, 16.67);
    ptr::write_volatile(view.add(EXT_OFFSET + 88) as *mut f32, 1.0);
    ptr::write_volatile(view.add(EXT_OFFSET + 92) as *mut f32, 1.0);
    // U26 = (symOverride=-1, auroraMult=1.0, causticMult=1.0, thuumTrigger=0)
    ptr::write_volatile(view.add(EXT_OFFSET + 96) as *mut f32, -1.0);
    ptr::write_volatile(view.add(EXT_OFFSET + 100) as *mut f32, 1.0);
    ptr::write_volatile(view.add(EXT_OFFSET + 104) as *mut f32, 1.0);
    // U27 = (sentinel=180.0, daytimeSkyRings=0.0, rsLive=1.0, skLive=0.0)
    ptr::write_volatile(view.add(EXT_OFFSET + 112) as *mut f32, 180.0);
    ptr::write_volatile(view.add(EXT_OFFSET + 116) as *mut f32, 0.0);
    ptr::write_volatile(view.add(EXT_OFFSET + 120) as *mut f32, 1.0);
    // Force sync_mcm_helper_ini_to_bus to immediately re-apply settings.ini + user MCM INI on this frame
    G_LAST_MCM_STAMP.store(0, Ordering::Release);
}

unsafe fn ensure_standalone_otri_initialized(view: *mut u8) {
    if view.is_null() {
        return;
    }
    let magic = ptr::read_volatile(view.add(TRAILER_OFFSET) as *const u32);
    if magic != MAGIC_OTRI {
        let dst_f = view as *mut f32;
        let mut i = 0usize;
        while i < 80 {
            ptr::write_volatile(dst_f.add(i), 0.0);
            i += 1;
        }
        ptr::write_volatile(dst_f.add(0), 1920.0);
        ptr::write_volatile(dst_f.add(1), 1080.0);
        ptr::write_volatile(dst_f.add(3), 0.6249);
        ptr::write_volatile(dst_f.add(5), 2.35);
        ptr::write_volatile(dst_f.add(6), -10.2);
        ptr::write_volatile(dst_f.add(27), 1.0);
        ptr::write_volatile(dst_f.add(37), 0.85);
        ptr::write_volatile(dst_f.add(47), MASK_RESHADE_ADDON as f32);
        ptr::write_volatile(dst_f.add(59), 0.78);
        ptr::write_volatile(dst_f.add(60), 1.0);
        ptr::write_volatile(dst_f.add(61), 1.0);
        ptr::write_volatile(dst_f.add(62), 0.85);
        ptr::write_volatile(dst_f.add(63), 1.54);
        ptr::write_volatile(dst_f.add(67), 1.0);
        ptr::write_volatile(dst_f.add(68), 0.42);
        ptr::write_volatile(dst_f.add(69), 0.78);
        ptr::write_volatile(dst_f.add(70), -0.46);
        ptr::write_volatile(dst_f.add(71), 0.013);
        ptr::write_volatile(dst_f.add(74), 1.0);
        ptr::write_volatile(dst_f.add(75), 1.12);
        ptr::write_volatile(dst_f.add(76), 1.0);
        ptr::write_volatile(dst_f.add(79), 0.35);

        let mut t = 24usize;
        while t < 64 {
            ptr::write_volatile(view.add(TRAILER_OFFSET + t) as *mut u32, 0);
            t += 4;
        }
        seed_ext_v2_defaults(view);
        let crc = crc32_ieee_ptr(view as *const u8, UNIFORM_BYTES);
        ptr::write_volatile(view.add(TRAILER_OFFSET + 0) as *mut u32, MAGIC_OTRI);
        ptr::write_volatile(view.add(TRAILER_OFFSET + 4) as *mut u32, CONTRACT_V191);
        ptr::write_volatile(view.add(TRAILER_OFFSET + 16) as *mut u32, MASK_RESHADE_ADDON);
        ptr::write_volatile(view.add(TRAILER_OFFSET + 20) as *mut u32, crc);
        let seq_atom = view.add(TRAILER_OFFSET + 8) as *const AtomicU64;
        (*seq_atom).store(2, Ordering::Release);
    }
}

unsafe fn open_view_for_name(utf16_name: *const u16, create_if_missing: bool) -> (*mut c_void, *mut u8, bool) {
    let mut writable = true;
    let mut h = OpenFileMappingW(FILE_MAP_READ | FILE_MAP_WRITE, 0, utf16_name);
    if h.is_null() && create_if_missing {
        h = CreateFileMappingW(
            (-1isize) as *mut c_void,
            ptr::null_mut(),
            PAGE_READWRITE,
            0,
            TOTAL_MAP_BYTES as u32,
            utf16_name,
        );
    }
    if h.is_null() {
        writable = false;
        h = OpenFileMappingW(FILE_MAP_READ, 0, utf16_name);
    }
    if h.is_null() {
        return (ptr::null_mut(), ptr::null_mut(), false);
    }
    let access = if writable { FILE_MAP_READ | FILE_MAP_WRITE } else { FILE_MAP_READ };
    let view = MapViewOfFile(h, access, 0, 0, 0);
    if view.is_null() {
        CloseHandle(h);
        return (ptr::null_mut(), ptr::null_mut(), false);
    }
    if writable && create_if_missing {
        ensure_standalone_otri_initialized(view);
    }
    (h, view, writable)
}

#[inline]
unsafe fn init_user32_key_apis() {
    if G_USER32_INIT.load(Ordering::Acquire) {
        return;
    }
    let mut u32_mod = GetModuleHandleW(MOD_USER32.as_ptr());
    if u32_mod.is_null() {
        u32_mod = LoadLibraryW(MOD_USER32.as_ptr());
    }
    if !u32_mod.is_null() {
        let p_ak = GetProcAddress(u32_mod, b"GetAsyncKeyState\0".as_ptr());
        let p_fg = GetProcAddress(u32_mod, b"GetForegroundWindow\0".as_ptr());
        let p_wp = GetProcAddress(u32_mod, b"GetWindowThreadProcessId\0".as_ptr());
        G_FN_ASYNC_KEY.store(p_ak, Ordering::Release);
        G_FN_FG_WND.store(p_fg, Ordering::Release);
        G_FN_WND_PID.store(p_wp, Ordering::Release);
    }
    G_USER32_INIT.store(true, Ordering::Release);
}

#[inline]
unsafe fn is_host_window_foreground() -> bool {
    let p_fg = G_FN_FG_WND.load(Ordering::Acquire);
    let p_wp = G_FN_WND_PID.load(Ordering::Acquire);
    if p_fg.is_null() || p_wp.is_null() {
        return true;
    }
    let fn_fg: FnGetForegroundWindow = core::mem::transmute(p_fg);
    let fn_wp: FnGetWindowThreadProcessId = core::mem::transmute(p_wp);
    let hwnd = fn_fg();
    if hwnd.is_null() {
        return false;
    }
    let mut fg_pid: u32 = 0;
    let _ = fn_wp(hwnd, &mut fg_pid);
    fg_pid != 0 && fg_pid == GetCurrentProcessId()
}

#[inline]
unsafe fn hw_or_runtime_key_down(
    runtime: *const ReShadeEffectRuntime,
    fn_down: Option<FnIsKey>,
    fn_async: Option<FnGetAsyncKeyState>,
    fg_ok: bool,
    vk: u32,
) -> bool {
    if fg_ok {
        if let Some(f_ak) = fn_async {
            if ((f_ak(vk as i32) as u16) & 0x8000u16) != 0 {
                return true;
            }
        }
    }
    if let Some(f_dn) = fn_down {
        if (f_dn(runtime, vk) & 1u8) != 0 {
            return true;
        }
    }
    false
}

#[inline]
unsafe fn fill_mcm_path_utf16(ascii: &[u8]) -> *const u16 {
    let dst = ptr::addr_of_mut!(G_MCM_PATH_UTF16) as *mut u16;
    let mod_len = GetModuleFileNameW(ptr::null_mut(), dst, 250) as usize;
    let mut base_len = 0usize;
    if mod_len > 0 && mod_len < 250 {
        let mut scan = mod_len;
        while scan > 0 {
            scan -= 1;
            let ch = *dst.add(scan);
            if ch == (b'\\' as u16) || ch == (b'/' as u16) {
                base_len = scan + 1;
                break;
            }
        }
    }
    let mut i = 0usize;
    while i < ascii.len() && (base_len + i + 1) < 320 {
        *dst.add(base_len + i) = ascii[i] as u16;
        i += 1;
    }
    *dst.add(base_len + i) = 0;
    dst as *const u16
}

unsafe fn query_mcm_file_stamp(ascii_path: &[u8]) -> u64 {
    let h = CreateFileW(
        fill_mcm_path_utf16(ascii_path),
        0x8000_0000, // GENERIC_READ
        0x0000_0003, // FILE_SHARE_READ | FILE_SHARE_WRITE
        ptr::null_mut(),
        3,           // OPEN_EXISTING
        0,
        ptr::null_mut(),
    );
    if h.is_null() || (h as isize) == -1 {
        return 0;
    }
    let mut ft_write: u64 = 0;
    let _ = GetFileTime(h, ptr::null_mut(), ptr::null_mut(), &mut ft_write);
    CloseHandle(h);
    ft_write
}

#[inline]
fn eq_ignore_ascii_case_slice(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0usize;
    while i < a.len() {
        let mut ca = a[i];
        let mut cb = b[i];
        if ca >= b'A' && ca <= b'Z' { ca += 32; }
        if cb >= b'A' && cb <= b'Z' { cb += 32; }
        if ca != cb {
            return false;
        }
        i += 1;
    }
    true
}

fn parse_mcm_f32(val: &[u8]) -> f32 {
    let mut i = 0usize;
    while i < val.len() && (val[i] == b' ' || val[i] == b'\t') {
        i += 1;
    }
    let mut neg = false;
    if i < val.len() && val[i] == b'-' {
        neg = true;
        i += 1;
    } else if i < val.len() && val[i] == b'+' {
        i += 1;
    }
    if i < val.len() && (val[i] == b't' || val[i] == b'T') {
        return 1.0;
    }
    if i < val.len() && (val[i] == b'f' || val[i] == b'F') {
        return 0.0;
    }
    let mut acc: f32 = 0.0;
    while i < val.len() && val[i] >= b'0' && val[i] <= b'9' {
        acc = acc * 10.0 + ((val[i] - b'0') as f32);
        i += 1;
    }
    if i < val.len() && val[i] == b'.' {
        i += 1;
        let mut frac_scale: f32 = 0.1;
        while i < val.len() && val[i] >= b'0' && val[i] <= b'9' {
            acc += ((val[i] - b'0') as f32) * frac_scale;
            frac_scale *= 0.1;
            i += 1;
        }
    }
    if neg { -acc } else { acc }
}

unsafe fn apply_single_mcm_ini_file(ascii_path: &[u8], view: *mut u8, is_user_override: bool) {
    apply_single_mcm_ini_utf16(fill_mcm_path_utf16(ascii_path), view, is_user_override);
}

unsafe fn apply_single_mcm_ini_utf16(path_utf16: *const u16, view: *mut u8, is_user_override: bool) {
    if path_utf16.is_null() || view.is_null() {
        return;
    }
    let h = CreateFileW(
        path_utf16,
        0x8000_0000,
        0x0000_0003,
        ptr::null_mut(),
        3,
        0,
        ptr::null_mut(),
    );
    if h.is_null() || (h as isize) == -1 {
        return;
    }
    let buf_ptr = ptr::addr_of_mut!(G_MCM_BUF) as *mut u8;
    let mut n_read: u32 = 0;
    let ok = ReadFile(h, buf_ptr, 2047, &mut n_read, ptr::null_mut());
    CloseHandle(h);
    if ok == 0 || n_read == 0 {
        return;
    }
    let len = (n_read as usize).min(2047);
    let bytes = core::slice::from_raw_parts(buf_ptr, len);
    let mut pos = 0usize;
    while pos < len {
        let line_start = pos;
        while pos < len && bytes[pos] != b'\n' && bytes[pos] != b'\r' {
            pos += 1;
        }
        let line = &bytes[line_start..pos];
        while pos < len && (bytes[pos] == b'\n' || bytes[pos] == b'\r') {
            pos += 1;
        }
        let mut s = 0usize;
        while s < line.len() && (line[s] == b' ' || line[s] == b'\t') {
            s += 1;
        }
        if s >= line.len() || line[s] == b';' || line[s] == b'#' || line[s] == b'[' {
            continue;
        }
        let mut eq_idx = s;
        while eq_idx < line.len() && line[eq_idx] != b'=' {
            eq_idx += 1;
        }
        if eq_idx >= line.len() {
            continue;
        }
        let mut k_end = eq_idx;
        while k_end > s && (line[k_end - 1] == b' ' || line[k_end - 1] == b'\t') {
            k_end -= 1;
        }
        let key = &line[s..k_end];
        let val = &line[(eq_idx + 1)..];
        let vf = parse_mcm_f32(val);

        if eq_ignore_ascii_case_slice(key, b"bMasterShaderEnabled") {
            ptr::write_volatile(view.add(EXT_OFFSET + 68) as *mut f32, if vf >= 0.5 { 1.0 } else { 0.0 });
        } else if eq_ignore_ascii_case_slice(key, b"bShowTopDiagBar") {
            ptr::write_volatile(view.add(EXT_OFFSET + 64) as *mut f32, if vf >= 0.5 { 1.0 } else { 0.0 });
        } else if eq_ignore_ascii_case_slice(key, b"bAutoMenuFade") {
            let on = if vf >= 0.5 { 1.0f32 } else { 0.0f32 };
            ptr::write_volatile(view.add(EXT_OFFSET + 72) as *mut f32, on);
            if on < 0.5 {
                ptr::write_volatile(view.add(EXT_OFFSET + 88) as *mut f32, 1.0);
            }
        } else if eq_ignore_ascii_case_slice(key, b"iAestheticPersona") {
            let p_idx = (vf + 0.5) as i32;
            let clamped = if p_idx < 0 { 0 } else if p_idx > 3 { 3 } else { p_idx };
            let contrast = if clamped == 1 { 1.18f32 } else if clamped == 2 { 0.94f32 } else if clamped == 3 { 1.24f32 } else { 1.00f32 };
            ptr::write_volatile(view.add(EXT_OFFSET + 0) as *mut f32, clamped as f32);
            ptr::write_volatile(view.add(EXT_OFFSET + 4) as *mut f32, contrast);
        } else if eq_ignore_ascii_case_slice(key, b"iSymmetryMode") {
            let s_idx = (vf + 0.5) as i32;
            let clamped = if s_idx < 0 { 0 } else if s_idx > 7 { 7 } else { s_idx };
            ptr::write_volatile(view.add(EXT_OFFSET + 96) as *mut f32, clamped as f32);
        } else if eq_ignore_ascii_case_slice(key, b"iSpellChroma") {
            let c_idx = (vf + 0.5) as i32;
            let clamped = if c_idx < 0 { 0 } else if c_idx > 5 { 5 } else { c_idx };
            let c_str = if clamped == 0 { 0.0f32 } else { 0.85f32 };
            ptr::write_volatile(view.add(EXT_OFFSET + 24) as *mut f32, clamped as f32);
            ptr::write_volatile(view.add(EXT_OFFSET + 28) as *mut f32, c_str);
        } else if eq_ignore_ascii_case_slice(key, b"fAuroraAndRingsMult") {
            let c = if vf < 0.0 { 0.0 } else if vf > 3.0 { 3.0 } else { vf };
            ptr::write_volatile(view.add(EXT_OFFSET + 100) as *mut f32, c);
            ptr::write_volatile(view.add(EXT_OFFSET + 92) as *mut f32, c);
        } else if eq_ignore_ascii_case_slice(key, b"fAuroraMult") {
            let c = if vf < 0.0 { 0.0 } else if vf > 3.0 { 3.0 } else { vf };
            ptr::write_volatile(view.add(EXT_OFFSET + 100) as *mut f32, c);
        } else if eq_ignore_ascii_case_slice(key, b"fSkyRingsMult") {
            let c = if vf < 0.0 { 0.0 } else if vf > 3.0 { 3.0 } else { vf };
            ptr::write_volatile(view.add(EXT_OFFSET + 92) as *mut f32, c);
        } else if eq_ignore_ascii_case_slice(key, b"bDaytimeSkyRings") {
            ptr::write_volatile(view.add(EXT_OFFSET + 116) as *mut f32, if vf >= 0.5 { 1.0 } else { 0.0 });
        } else if eq_ignore_ascii_case_slice(key, b"fCausticMult") {
            let c = if vf < 0.0 { 0.0 } else if vf > 3.0 { 3.0 } else { vf };
            ptr::write_volatile(view.add(EXT_OFFSET + 104) as *mut f32, c);
        } else if eq_ignore_ascii_case_slice(key, b"fHdrBloomMult") {
            let c = if vf < 0.1 { 0.1 } else if vf > 3.0 { 3.0 } else { vf };
            ptr::write_volatile(view.add(EXT_OFFSET + 12) as *mut f32, c);
        } else if eq_ignore_ascii_case_slice(key, b"fVignetteStrength") {
            let c = if vf < 0.0 { 0.0 } else if vf > 0.65 { 0.65 } else { vf };
            ptr::write_volatile(view.add(EXT_OFFSET + 8) as *mut f32, c);
        } else if eq_ignore_ascii_case_slice(key, b"bPreviewNodalEclipse") {
            ptr::write_volatile(view.add(EXT_OFFSET + 76) as *mut f32, if vf >= 0.5 { 1.0 } else { 0.0 });
        } else if eq_ignore_ascii_case_slice(key, b"bTriggerShockwave") {
            let bit = if vf >= 0.5 { 1u32 } else { 0u32 };
            let prev = G_LAST_MCM_SHOCK.swap(bit, Ordering::AcqRel);
            if is_user_override && prev != 0xFFFF_FFFF && prev != bit {
                let cur_trig = ptr::read_volatile(view.add(EXT_OFFSET + 108) as *const f32);
                let next_trig = if cur_trig >= 1.0 && cur_trig < 10000.0 { cur_trig + 1.0 } else { 1.0 };
                ptr::write_volatile(view.add(EXT_OFFSET + 108) as *mut f32, next_trig);
                G_ADDON_THUUM_AGE_BITS.store(0.02f32.to_bits(), Ordering::Release);
                G_ADDON_THUUM_ACTIVE.store(true, Ordering::Release);
            }
        } else if eq_ignore_ascii_case_slice(key, b"bEnableKeyboardHotkeys") {
            G_ENABLE_KB_HOTKEYS.store(vf >= 0.5, Ordering::Release);
        }
    }
}

unsafe fn sync_mcm_helper_ini_to_bus(view: *mut u8) {
    let div = G_MCM_POLL_DIV.fetch_add(1, Ordering::Relaxed);
    if (div % 10) != 0 && G_LAST_MCM_STAMP.load(Ordering::Relaxed) != 0 {
        return;
    }
    let def_path = b"Data\\MCM\\Config\\OmegaTriEngine_WorldBridge\\settings.ini";
    let usr_path = b"Data\\MCM\\Settings\\OmegaTriEngine_WorldBridge.ini";
    let s_def = query_mcm_file_stamp(def_path);
    let s_usr = query_mcm_file_stamp(usr_path);
    if s_def == 0 && s_usr == 0 {
        return;
    }
    let combined = (s_usr ^ s_def.rotate_left(17)) | 1u64;
    if G_LAST_MCM_STAMP.swap(combined, Ordering::AcqRel) != combined {
        if s_def != 0 {
            apply_single_mcm_ini_file(def_path, view, false);
        }
        if s_usr != 0 {
            apply_single_mcm_ini_file(usr_path, view, true);
        }
    }
}

unsafe fn poll_runtime_hotkeys_on_bus(
    runtime: *mut ReShadeEffectRuntime,
    view: *mut u8,
    writable: bool,
    dt_sec: f32,
) {
    if !writable || view.is_null() {
        return;
    }

    // Ensure 512B V2 extended contract is active before applying MCM / hotkey state
    let ver_now = ptr::read_volatile(view.add(TRAILER_OFFSET + 4) as *const u32);
    let sent_now = ptr::read_volatile(view.add(EXT_OFFSET + 112) as *const f32);
    if ver_now < CONTRACT_V180 || !(sent_now > 179.5 && sent_now < 180.5) {
        seed_ext_v2_defaults(view);
        ptr::write_volatile(view.add(TRAILER_OFFSET + 4) as *mut u32, CONTRACT_V191);
    }

    // Poll MCM Helper settings INI live (~166ms interval, zero cost when unchanged!)
    sync_mcm_helper_ini_to_bus(view);

    // Unless optional keyboard hotkeys are explicitly enabled in MCM, stay 100% pure MCM-driven!
    if !G_ENABLE_KB_HOTKEYS.load(Ordering::Relaxed) {
        let cur_sp_f = ptr::read_volatile(view.add(EXT_OFFSET + 24) as *const f32);
        let cur_str = ptr::read_volatile(view.add(EXT_OFFSET + 28) as *const f32);
        if cur_sp_f >= 0.5 && cur_str > 0.86 {
            let step_dt = if dt_sec >= 0.0 && dt_sec <= 0.10 { dt_sec } else { 0.016 };
            let decayed = 0.85 + (cur_str - 0.85) * omega_exp_neg_f32(step_dt * 1.40);
            ptr::write_volatile(view.add(EXT_OFFSET + 28) as *mut f32, decayed);
        }
        return;
    }

    init_user32_key_apis();
    let p_ak = G_FN_ASYNC_KEY.load(Ordering::Acquire);
    let fn_async: Option<FnGetAsyncKeyState> = if !p_ak.is_null() {
        Some(core::mem::transmute(p_ak))
    } else {
        None
    };
    let (fn_down, fn_pressed): (Option<FnIsKey>, Option<FnIsKey>) =
        if !runtime.is_null() && !(*runtime).vtable.is_null() {
            let p_down = *((*runtime).vtable).add(12);
            let p_pres = *((*runtime).vtable).add(13);
            (
                if !p_down.is_null() { Some(core::mem::transmute(p_down)) } else { None },
                if !p_pres.is_null() { Some(core::mem::transmute(p_pres)) } else { None },
            )
        } else {
            (None, None)
        };
    let fg_ok = is_host_window_foreground();
    let debounce_ms = G_HOTKEY_DEBOUNCE_MS.load(Ordering::Relaxed);

    let alt_down = hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_MENU)
        || hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_LMENU)
        || hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_RMENU);

    // Build 12-action logical key-down mask via Win32 GetAsyncKeyState (100% Xbox-controller immune!)
    let mut cur_mask: u32 = 0;
    let mut vtbl_edge_mask: u32 = 0;
    let check_edge = |vk: u32| -> bool {
        if debounce_ms == 0 {
            if let Some(f_pr) = fn_pressed {
                return (f_pr(runtime, vk) & 1u8) != 0;
            }
        }
        false
    };

    if hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_OEM_3) {
        cur_mask |= 1 << 0; // '~' Console toggle
        if check_edge(VK_OEM_3) { vtbl_edge_mask |= 1 << 0; }
    }
    if hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_ESCAPE) {
        cur_mask |= 1 << 1; // Esc closes console
        if check_edge(VK_ESCAPE) { vtbl_edge_mask |= 1 << 1; }
    }

    let allow_punct = !G_CONSOLE_OPEN.load(Ordering::Relaxed) && !alt_down;

    // Bit 2: Toggle 28px HUD Bar (F10 | Insert | Num4 | Alt+F2)
    if hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_F10)
        || hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_INSERT)
        || (allow_punct && hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_NUMPAD4))
        || (alt_down && hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_F2))
    {
        cur_mask |= 1 << 2;
        if check_edge(VK_F10) || check_edge(VK_INSERT)
            || (allow_punct && check_edge(VK_NUMPAD4))
            || (alt_down && check_edge(VK_F2))
        {
            vtbl_edge_mask |= 1 << 2;
        }
    }

    // Bit 3: Cycle Aesthetic Persona 0..3 (']' | F11 | PageDown | Num1 | Alt+F8)
    if (allow_punct && hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_OEM_6))
        || (!alt_down && hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_F11))
        || hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_NEXT)
        || (allow_punct && hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_NUMPAD1))
        || (alt_down && hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_F8))
    {
        cur_mask |= 1 << 3;
        if (allow_punct && check_edge(VK_OEM_6))
            || (!alt_down && check_edge(VK_F11))
            || check_edge(VK_NEXT)
            || (allow_punct && check_edge(VK_NUMPAD1))
            || (alt_down && check_edge(VK_F8))
        {
            vtbl_edge_mask |= 1 << 3;
        }
    }

    // Bit 4: Cycle 8-Mode Symmetry 0..7 ('[' | PageUp | Num2 | Alt+F3)
    if (allow_punct && hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_OEM_4))
        || hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_PRIOR)
        || (allow_punct && hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_NUMPAD2))
        || (alt_down && hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_F3))
    {
        cur_mask |= 1 << 4;
        if (allow_punct && check_edge(VK_OEM_4))
            || check_edge(VK_PRIOR)
            || (allow_punct && check_edge(VK_NUMPAD2))
            || (alt_down && check_edge(VK_F3))
        {
            vtbl_edge_mask |= 1 << 4;
        }
    }

    // Bit 5: Toggle Master Omega Shader Bypass ('\' | End | Home | Num3 | Alt+F4)
    if (allow_punct && hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_OEM_5))
        || hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_END)
        || hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_HOME)
        || (allow_punct && hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_NUMPAD3))
        || (alt_down && hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_F4))
    {
        cur_mask |= 1 << 5;
        if (allow_punct && check_edge(VK_OEM_5))
            || check_edge(VK_END)
            || check_edge(VK_HOME)
            || (allow_punct && check_edge(VK_NUMPAD3))
            || (alt_down && check_edge(VK_F4))
        {
            vtbl_edge_mask |= 1 << 5;
        }
    }

    // Bit 6: Toggle 250ms Skyrim Menu Auto-Fade (';' | Alt+F6)
    if (allow_punct && hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_OEM_1))
        || (alt_down && hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_F6))
    {
        cur_mask |= 1 << 6;
        if (allow_punct && check_edge(VK_OEM_1)) || (alt_down && check_edge(VK_F6)) {
            vtbl_edge_mask |= 1 << 6;
        }
    }

    // Bit 7: Fire Live Thu'um Cymatic Shockwave (''' | Num5 | Alt+F7)
    if (allow_punct && hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_OEM_7))
        || (allow_punct && hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_NUMPAD5))
        || (alt_down && hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_F7))
    {
        cur_mask |= 1 << 7;
        if (allow_punct && check_edge(VK_OEM_7))
            || (allow_punct && check_edge(VK_NUMPAD5))
            || (alt_down && check_edge(VK_F7))
        {
            vtbl_edge_mask |= 1 << 7;
        }
    }

    // Bit 8: Cycle Spell-School Chromatic Tint 0..5 ('=' | Num6)
    if (allow_punct && hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_OEM_PLUS))
        || (allow_punct && hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_NUMPAD6))
    {
        cur_mask |= 1 << 8;
        if (allow_punct && check_edge(VK_OEM_PLUS)) || (allow_punct && check_edge(VK_NUMPAD6)) {
            vtbl_edge_mask |= 1 << 8;
        }
    }

    // Bit 9: Cycle HDR Bloom & Aurora Gain ('-' | Num7)
    if (allow_punct && hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_OEM_MINUS))
        || (allow_punct && hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_NUMPAD7))
    {
        cur_mask |= 1 << 9;
        if (allow_punct && check_edge(VK_OEM_MINUS)) || (allow_punct && check_edge(VK_NUMPAD7)) {
            vtbl_edge_mask |= 1 << 9;
        }
    }

    // Bit 10: Toggle Live Rahu-Ketu Nodal Eclipse Preview (Num8 | Alt+F11) -> U24.w
    if (allow_punct && hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_NUMPAD8))
        || (alt_down && hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_F11))
    {
        cur_mask |= 1 << 10;
        if (allow_punct && check_edge(VK_NUMPAD8)) || (alt_down && check_edge(VK_F11)) {
            vtbl_edge_mask |= 1 << 10;
        }
    }

    // Bit 11: Reset All Runtime Multipliers & Modes to Defaults (Num0 | Alt+Backspace)
    if (allow_punct && hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_NUMPAD0))
        || (alt_down && hw_or_runtime_key_down(runtime, fn_down, fn_async, fg_ok, VK_BACK))
    {
        cur_mask |= 1 << 11;
        if (allow_punct && check_edge(VK_NUMPAD0)) || (alt_down && check_edge(VK_BACK)) {
            vtbl_edge_mask |= 1 << 11;
        }
    }

    let prev_mask = G_PREV_KEY_MASK.swap(cur_mask, Ordering::AcqRel);
    let rising_raw = (cur_mask & !prev_mask) | vtbl_edge_mask;

    if (rising_raw & (1 << 0)) != 0 {
        let prev_c = G_CONSOLE_OPEN.load(Ordering::Relaxed);
        G_CONSOLE_OPEN.store(!prev_c, Ordering::Relaxed);
    }
    if (rising_raw & (1 << 1)) != 0 {
        G_CONSOLE_OPEN.store(false, Ordering::Relaxed);
    }

    let action_rising = rising_raw & 0x0FFC;
    let now_ms = GetTickCount64();
    let prev_ms = G_LAST_HOTKEY_TICK64.load(Ordering::Relaxed);
    let debounce_ok = debounce_ms == 0 || prev_ms == 0 || now_ms >= prev_ms.wrapping_add(debounce_ms);
    let fired = if action_rising != 0 && debounce_ok {
        G_LAST_HOTKEY_TICK64.store(now_ms, Ordering::Release);
        action_rising
    } else {
        0
    };

    let mut mutated = false;

    // 1. Toggle 28px Top Diagnostics HUD Strip -> U24.x
    if (fired & (1 << 2)) != 0 {
        let cur = ptr::read_volatile(view.add(EXT_OFFSET + 64) as *const f32);
        let next = if cur >= 0.5 { 0.0f32 } else { 1.0f32 };
        ptr::write_volatile(view.add(EXT_OFFSET + 64) as *mut f32, next);
        mutated = true;
    }

    // 2. Cycle Aesthetic Persona 0..3 -> U20.xyz
    if (fired & (1 << 3)) != 0 {
        let cur_f = ptr::read_volatile(view.add(EXT_OFFSET + 0) as *const f32);
        let cur_i = if cur_f < 0.0 { 0i32 } else { (cur_f + 0.5) as i32 };
        let next_i = (cur_i + 1) & 3;
        let (contrast, vig) = if next_i == 0 {
            (1.00f32, 0.14f32)
        } else if next_i == 1 {
            (1.18f32, 0.30f32)
        } else if next_i == 2 {
            (0.94f32, 0.22f32)
        } else {
            (1.24f32, 0.28f32)
        };
        ptr::write_volatile(view.add(EXT_OFFSET + 0) as *mut f32, next_i as f32);
        ptr::write_volatile(view.add(EXT_OFFSET + 4) as *mut f32, contrast);
        ptr::write_volatile(view.add(EXT_OFFSET + 8) as *mut f32, vig);
        mutated = true;
    }

    // 3. Cycle 8-Mode Symmetry 0..7 -> U26.x
    if (fired & (1 << 4)) != 0 {
        let ov_f = ptr::read_volatile(view.add(EXT_OFFSET + 96) as *const f32);
        let base_f = if ov_f >= -0.25 {
            ov_f
        } else {
            ptr::read_volatile((view as *const f32).add(36))
        };
        let cur_s = if base_f < 0.0 { 0i32 } else { ((base_f + 0.5) as i32) & 7 };
        let next_s = (cur_s + 1) & 7;
        ptr::write_volatile(view.add(EXT_OFFSET + 96) as *mut f32, next_s as f32);
        mutated = true;
    }

    // 4. Toggle Master Omega Shader Bypass -> U24.y
    if (fired & (1 << 5)) != 0 {
        let cur = ptr::read_volatile(view.add(EXT_OFFSET + 68) as *const f32);
        let next = if cur >= 0.5 { 0.0f32 } else { 1.0f32 };
        ptr::write_volatile(view.add(EXT_OFFSET + 68) as *mut f32, next);
        mutated = true;
    }

    // 5. Toggle 250ms Skyrim Menu Auto-Fade -> U24.z
    if (fired & (1 << 6)) != 0 {
        let cur = ptr::read_volatile(view.add(EXT_OFFSET + 72) as *const f32);
        let next = if cur >= 0.5 { 0.0f32 } else { 1.0f32 };
        ptr::write_volatile(view.add(EXT_OFFSET + 72) as *mut f32, next);
        if next < 0.5 {
            ptr::write_volatile(view.add(EXT_OFFSET + 88) as *mut f32, 1.0);
        }
        mutated = true;
    }

    // 6. Fire Live Thu'um Cymatic Shockwave -> U26.w + standalone wavefront
    if (fired & (1 << 7)) != 0 {
        let cur_trig = ptr::read_volatile(view.add(EXT_OFFSET + 108) as *const f32);
        let next_trig = if cur_trig >= 1.0 && cur_trig < 10000.0 { cur_trig + 1.0 } else { 1.0 };
        ptr::write_volatile(view.add(EXT_OFFSET + 108) as *mut f32, next_trig);
        G_ADDON_THUUM_AGE_BITS.store(0.02f32.to_bits(), Ordering::Release);
        G_ADDON_THUUM_ACTIVE.store(true, Ordering::Release);
        mutated = true;
    }

    // 7. Cycle & Pulse Spell-School Chromatic Tint 0..5 -> U21.zw
    if (fired & (1 << 8)) != 0 {
        let cur_sp_f = ptr::read_volatile(view.add(EXT_OFFSET + 24) as *const f32);
        let cur_sp = if cur_sp_f < 0.0 { 0u32 } else { (cur_sp_f + 0.5) as u32 };
        let next_sp = (cur_sp + 1) % 6;
        let next_str = if next_sp == 0 { 0.0f32 } else { 1.25f32 };
        ptr::write_volatile(view.add(EXT_OFFSET + 24) as *mut f32, next_sp as f32);
        ptr::write_volatile(view.add(EXT_OFFSET + 28) as *mut f32, next_str);
        mutated = true;
    } else {
        // Smooth flash-to-ambient decay on spell chroma intensity (1.25 -> 0.42 steady aura)
        let cur_sp_f = ptr::read_volatile(view.add(EXT_OFFSET + 24) as *const f32);
        let cur_str = ptr::read_volatile(view.add(EXT_OFFSET + 28) as *const f32);
        if cur_sp_f >= 0.5 && cur_str > 0.43 {
            let step_dt = if dt_sec >= 0.0 && dt_sec <= 0.10 { dt_sec } else { 0.016 };
            let decayed = 0.42 + (cur_str - 0.42) * omega_exp_neg_f32(step_dt * 1.40);
            ptr::write_volatile(view.add(EXT_OFFSET + 28) as *mut f32, decayed);
        }
    }

    // 8. Cycle HDR Dual-Kawase Bloom & Aurora Gain -> U20.w & U26.y
    if (fired & (1 << 9)) != 0 {
        let cur_hdr = ptr::read_volatile(view.add(EXT_OFFSET + 12) as *const f32);
        let next_hdr = if cur_hdr < 0.80 {
            1.00f32
        } else if cur_hdr < 1.25 {
            1.45f32
        } else {
            0.60f32
        };
        ptr::write_volatile(view.add(EXT_OFFSET + 12) as *mut f32, next_hdr);
        ptr::write_volatile(view.add(EXT_OFFSET + 100) as *mut f32, next_hdr);
        mutated = true;
    }

    // 9. Toggle Live Rahu-Ketu Nodal Eclipse Preview (Num8 | Alt+F11) -> U24.w
    if (fired & (1 << 10)) != 0 {
        let cur_ec = ptr::read_volatile(view.add(EXT_OFFSET + 76) as *const f32);
        let next_ec = if cur_ec >= 0.5 { 0.0f32 } else { 1.0f32 };
        ptr::write_volatile(view.add(EXT_OFFSET + 76) as *mut f32, next_ec);
        mutated = true;
    }

    // 10. Reset All Runtime Multipliers & Modes to Defaults (Num0 | Alt+Backspace)
    if (fired & (1 << 11)) != 0 {
        seed_ext_v2_defaults(view);
        mutated = true;
    }

    if mutated {
        G_HOTKEY_EVENTS.fetch_add(1, Ordering::AcqRel);
    }
}

unsafe fn read_seqlock_from_view(
    runtime_for_keys: *mut ReShadeEffectRuntime,
    poll_keys: bool,
    view: *mut u8,
    writable: bool,
    out_floats112: *mut f32,
) -> bool {
    if view.is_null() || out_floats112.is_null() {
        return false;
    }
    let (ema_fps, ema_ms, dt_sec) = sample_qpc_fps_and_ms();
    if poll_keys {
        poll_runtime_hotkeys_on_bus(runtime_for_keys, view, writable, dt_sec);
    }

    let seq_ptr = view.add(328) as *const AtomicU64;
    let magic_ptr = view.add(320) as *const u32;
    let ver_ptr = view.add(324) as *const u32;
    let crc_ptr = view.add(340) as *const u32;
    let dst_bytes = out_floats112 as *mut u8;

    let mut attempt = 0usize;
    while attempt < 16 {
        let s1 = (*seq_ptr).load(Ordering::Acquire);
        if (s1 & 1) != 0 || s1 == 0 {
            core::hint::spin_loop();
            attempt += 1;
            continue;
        }
        let mut b = 0usize;
        while b < UNIFORM_BYTES {
            *dst_bytes.add(b) = ptr::read_volatile(view.add(b));
            b += 1;
        }
        let magic = ptr::read_volatile(magic_ptr);
        let contract_ver = ptr::read_volatile(ver_ptr);
        let expected_crc = ptr::read_volatile(crc_ptr);
        if contract_ver >= CONTRACT_V180 {
            let mut eb = 0usize;
            while eb < EXT_BYTES {
                *dst_bytes.add(UNIFORM_BYTES + eb) = ptr::read_volatile(view.add(EXT_OFFSET + eb));
                eb += 1;
            }
        } else {
            let mut z = 80usize;
            while z < MAX_FLOATS {
                *out_floats112.add(z) = 0.0;
                z += 1;
            }
        }
        let s2 = (*seq_ptr).load(Ordering::Acquire);
        if s1 == s2 && magic == MAGIC_OTRI {
            if crc32_ieee_ptr(dst_bytes as *const u8, UNIFORM_BYTES) == expected_crc {
                if contract_ver >= CONTRACT_V180 {
                    *out_floats112.add(100) = ema_fps;
                    *out_floats112.add(101) = ema_ms;
                    *out_floats112.add(108) = 180.0;
                    *out_floats112.add(110) = 1.0;
                }

                // Overlay standalone in-game Thu'um shockwave envelope if fired via ''' or Alt+F7
                if G_ADDON_THUUM_ACTIVE.load(Ordering::Acquire) {
                    let cur_age = f32::from_bits(G_ADDON_THUUM_AGE_BITS.load(Ordering::Relaxed));
                    if cur_age >= 0.0 && cur_age < 6.0 {
                        let live_str = 1.45 * omega_exp_neg_f32(cur_age * 0.58);
                        let wave_rad = 0.45 + cur_age * 14.5;
                        if *out_floats112.add(56) < live_str {
                            let cx = *out_floats112.add(4);
                            let cy = *out_floats112.add(5);
                            let cz = *out_floats112.add(6);
                            let fx = *out_floats112.add(72);
                            let fy = *out_floats112.add(73);
                            let fz = *out_floats112.add(74);
                            let f_abs = if fx * fx + fy * fy + fz * fz > 0.05 { 1.8 } else { 0.0 };
                            *out_floats112.add(52) = cx + fx * f_abs;
                            *out_floats112.add(53) = cy + fy * f_abs;
                            *out_floats112.add(54) = cz + (if f_abs > 0.0 { fz * f_abs } else { 1.8 });
                            *out_floats112.add(55) = cur_age;
                            *out_floats112.add(56) = live_str;
                            *out_floats112.add(57) = wave_rad;
                            *out_floats112.add(58) = 11.2;
                        }
                        let step = if dt_sec >= 0.0 && dt_sec <= 0.10 { dt_sec } else { 0.016 };
                        G_ADDON_THUUM_AGE_BITS.store((cur_age + step).to_bits(), Ordering::Release);
                    } else {
                        G_ADDON_THUUM_ACTIVE.store(false, Ordering::Release);
                    }
                }

                let mut k = 0usize;
                while k < MAX_FLOATS {
                    let bits = (*out_floats112.add(k)).to_bits();
                    (*G_LAST_SNAP_BITS.as_ptr().add(k)).store(bits, Ordering::Relaxed);
                    k += 1;
                }
                let _local_frm = G_FRAME_COUNTER.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
                if writable {
                    let tick32 = (GetTickCount64() as u32) | 1u32;
                    let addon_tick = view.add(368) as *const AtomicU32;
                    let addon_frm = view.add(372) as *const AtomicU32;
                    let addon_api = view.add(376) as *const AtomicU32;
                    let api_v = G_NEGOTIATED_API.load(Ordering::Relaxed);
                    if api_v != 0 {
                        (*addon_api).store(api_v, Ordering::Release);
                    }
                    (*addon_frm).fetch_add(1, Ordering::AcqRel);
                    (*addon_tick).store(tick32, Ordering::Release);
                    if contract_ver >= CONTRACT_V180 {
                        let fps_atom = view.add(EXT_OFFSET + 80) as *const AtomicU32;
                        let ms_atom = view.add(EXT_OFFSET + 84) as *const AtomicU32;
                        let rsl_atom = view.add(EXT_OFFSET + 120) as *const AtomicU32;
                        (*fps_atom).store(ema_fps.to_bits(), Ordering::Release);
                        (*ms_atom).store(ema_ms.to_bits(), Ordering::Release);
                        (*rsl_atom).store(1.0f32.to_bits(), Ordering::Release);
                    }
                }
                return true;
            }
        }
        attempt += 1;
    }
    false
}

unsafe extern "C" fn enum_uniform_cb(
    runtime: *mut ReShadeEffectRuntime,
    variable: u64,
    _user_data: *mut c_void,
) {
    if runtime.is_null() || (*runtime).vtable.is_null() || variable == 0 {
        return;
    }
    let delta = vtable_delta_for_api(G_NEGOTIATED_API.load(Ordering::Relaxed));
    let vtbl = (*runtime).vtable;
    let get_str: FnGetAnnotationString = core::mem::transmute(*vtbl.add(27 + delta));
    let get_int: FnGetAnnotationInt = core::mem::transmute(*vtbl.add(25 + delta));

    let mut src_buf = [0u8; 32];
    let mut src_len: usize = 32;
    if get_str(
        runtime,
        variable,
        b"source\0".as_ptr(),
        src_buf.as_mut_ptr(),
        &mut src_len,
    ) {
        if cstr_eq_omega_tri_engine(src_buf.as_ptr()) {
            let mut idx: i32 = -1;
            if get_int(runtime, variable, b"index\0".as_ptr(), &mut idx, 1, 0) {
                if idx >= 0 && (idx as usize) < MAX_U_SLOTS {
                    (*G_CACHED_VARS.as_ptr().add(idx as usize)).store(variable, Ordering::Release);
                    return;
                }
            }
        }
    }

    let get_name: FnGetUniformName = core::mem::transmute(*vtbl.add(22 + delta));
    let mut name_buf = [0u8; 16];
    let mut name_len: usize = 16;
    get_name(runtime, variable, name_buf.as_mut_ptr(), &mut name_len);
    let slot = parse_u_slot_name(name_buf.as_ptr());
    if slot >= 0 && (slot as usize) < MAX_U_SLOTS {
        let cell = &*G_CACHED_VARS.as_ptr().add(slot as usize);
        let _ = cell.compare_exchange(0, variable, Ordering::AcqRel, Ordering::Relaxed);
    }
}

unsafe fn inject_uniforms_into_runtime(runtime: *mut ReShadeEffectRuntime, floats112: *const f32) -> u32 {
    if runtime.is_null() || (*runtime).vtable.is_null() || floats112.is_null() {
        return 0;
    }
    let delta = vtable_delta_for_api(G_NEGOTIATED_API.load(Ordering::Relaxed));
    let vtbl = (*runtime).vtable;
    let prev_rt = G_CACHED_RUNTIME.load(Ordering::Acquire);
    let need_refresh = prev_rt != runtime || G_CACHE_DIRTY.load(Ordering::Acquire);

    if need_refresh {
        let mut k = 0usize;
        while k < MAX_U_SLOTS {
            (*G_CACHED_VARS.as_ptr().add(k)).store(0, Ordering::Relaxed);
            k += 1;
        }
        let enum_fn: FnEnumerateUniforms = core::mem::transmute(*vtbl.add(19 + delta));
        enum_fn(runtime, ptr::null(), enum_uniform_cb, ptr::null_mut());
        G_CACHED_RUNTIME.store(runtime, Ordering::Release);
        G_CACHE_DIRTY.store(false, Ordering::Release);
    }

    let set_float: FnSetUniformFloat = core::mem::transmute(*vtbl.add(33 + delta));
    let mut pushed = 0u32;
    let mut i = 0usize;
    while i < MAX_U_SLOTS {
        let var_h = (*G_CACHED_VARS.as_ptr().add(i)).load(Ordering::Acquire);
        if var_h != 0 {
            set_float(runtime, var_h, floats112.add(i * 4), 4, 0);
            pushed += 1;
        }
        i += 1;
    }
    if pushed == 0 && !need_refresh {
        let retry = G_EMPTY_RETRY_TICK.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
        if (retry & 127) == 0 {
            G_CACHE_DIRTY.store(true, Ordering::Release);
        }
    }
    pushed
}

unsafe extern "C" fn on_reshade_begin_effects(
    runtime: *mut ReShadeEffectRuntime,
    _cmd_list: *mut c_void,
    _rtv: u64,
    _rtv_srgb: u64,
) {
    let mut view = G_MAP_VIEW.load(Ordering::Acquire);
    if view.is_null() {
        let mut env_mmf_buf = [0u16; 96];
        let mmf_ptr = resolve_default_or_env_mmf_utf16(env_mmf_buf.as_mut_ptr(), 96);
        let (h, v, w) = open_view_for_name(mmf_ptr, true);
        if !v.is_null() {
            if G_MAP_VIEW
                .compare_exchange(ptr::null_mut(), v, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
            {
                G_MAP_HANDLE.store(h, Ordering::Release);
                G_MAP_WRITABLE.store(w, Ordering::Release);
                view = v;
            } else {
                UnmapViewOfFile(v as *const c_void);
                CloseHandle(h);
                view = G_MAP_VIEW.load(Ordering::Acquire);
            }
        }
    }
    if view.is_null() {
        return;
    }
    let mut snap = [0.0f32; MAX_FLOATS];
    if read_seqlock_from_view(
        runtime,
        true,
        view,
        G_MAP_WRITABLE.load(Ordering::Relaxed),
        snap.as_mut_ptr(),
    ) {
        let _ = inject_uniforms_into_runtime(runtime, snap.as_ptr());
    }
}

unsafe extern "C" fn on_reshade_reloaded_effects(_runtime: *mut ReShadeEffectRuntime) {
    purge_cached_uniform_handles();
}

unsafe extern "C" fn on_destroy_effect_runtime(_runtime: *mut ReShadeEffectRuntime) {
    purge_cached_uniform_handles();
}

unsafe fn release_mmf_handles() {
    let view = G_MAP_VIEW.swap(ptr::null_mut(), Ordering::AcqRel);
    if !view.is_null() {
        UnmapViewOfFile(view as *const c_void);
    }
    let h = G_MAP_HANDLE.swap(ptr::null_mut(), Ordering::AcqRel);
    if !h.is_null() {
        CloseHandle(h);
    }
}

#[cfg(not(test))]
#[no_mangle]
unsafe extern "system" fn DllMain(
    hinst_dll: *mut c_void,
    fdw_reason: u32,
    lpv_reserved: *mut c_void,
) -> i32 {
    if fdw_reason == DLL_PROCESS_ATTACH {
        if !hinst_dll.is_null() {
            DisableThreadLibraryCalls(hinst_dll);
        }
    } else if fdw_reason == DLL_PROCESS_DETACH {
        if lpv_reserved.is_null() {
            release_mmf_handles();
        }
    }
    1
}

#[no_mangle]
pub unsafe extern "system" fn AddonInit(addon_module: *mut c_void, reshade_module: *mut c_void) -> bool {
    if G_REGISTERED.load(Ordering::Acquire) {
        return true;
    }
    let host = if !reshade_module.is_null() {
        reshade_module
    } else {
        find_reshade_module()
    };
    if host.is_null() {
        return false;
    }
    let p_reg = GetProcAddress(host, b"ReShadeRegisterAddon\0".as_ptr());
    let p_ev = GetProcAddress(host, b"ReShadeRegisterEvent\0".as_ptr());
    if p_reg.is_null() || p_ev.is_null() {
        return false;
    }
    let reg_addon: FnReShadeRegisterAddon = core::mem::transmute(p_reg);
    let reg_event: FnReShadeRegisterEvent = core::mem::transmute(p_ev);

    let mut chosen_api: u32 = 0;
    let mut ver: u32 = 24;
    while ver >= 8 {
        if reg_addon(addon_module, ver) {
            chosen_api = ver;
            break;
        }
        ver -= 1;
    }
    if chosen_api == 0 {
        return false;
    }

    let ev_destroy = map_api_version_to_destroy_event(chosen_api);
    let (ev_begin, ev_reload) = map_api_version_to_events(chosen_api);
    G_RESHADE_MOD.store(host, Ordering::Release);
    G_NEGOTIATED_API.store(chosen_api, Ordering::Release);
    G_EV_DESTROY.store(ev_destroy, Ordering::Release);
    G_EV_BEGIN.store(ev_begin, Ordering::Release);
    G_EV_RELOAD.store(ev_reload, Ordering::Release);
    purge_cached_uniform_handles();

    reg_event(ev_destroy, on_destroy_effect_runtime as *const c_void);
    reg_event(ev_begin, on_reshade_begin_effects as *const c_void);
    reg_event(ev_reload, on_reshade_reloaded_effects as *const c_void);
    G_REGISTERED.store(true, Ordering::Release);
    true
}

#[no_mangle]
pub unsafe extern "system" fn AddonUninit(addon_module: *mut c_void, reshade_module: *mut c_void) {
    release_mmf_handles();
    if G_REGISTERED.swap(false, Ordering::AcqRel) {
        let host = if !reshade_module.is_null() {
            reshade_module
        } else {
            G_RESHADE_MOD.load(Ordering::Acquire)
        };
        if !host.is_null() {
            let p_un_ev = GetProcAddress(host, b"ReShadeUnregisterEvent\0".as_ptr());
            if !p_un_ev.is_null() {
                let un_ev: FnReShadeUnregisterEvent = core::mem::transmute(p_un_ev);
                un_ev(G_EV_DESTROY.load(Ordering::Relaxed), on_destroy_effect_runtime as *const c_void);
                un_ev(G_EV_BEGIN.load(Ordering::Relaxed), on_reshade_begin_effects as *const c_void);
                un_ev(G_EV_RELOAD.load(Ordering::Relaxed), on_reshade_reloaded_effects as *const c_void);
            }
            let p_un = GetProcAddress(host, b"ReShadeUnregisterAddon\0".as_ptr());
            if !p_un.is_null() {
                let un_addon: FnReShadeUnregisterAddon = core::mem::transmute(p_un);
                un_addon(addon_module);
            }
        }
    }
    purge_cached_uniform_handles();
}

#[no_mangle]
pub unsafe extern "C" fn OmegaAddonInjectRuntime(
    runtime: *mut ReShadeEffectRuntime,
    custom_map_utf16: *const u16,
) -> u32 {
    let mut env_mmf_buf = [0u16; 96];
    let name_ptr = if custom_map_utf16.is_null() {
        resolve_default_or_env_mmf_utf16(env_mmf_buf.as_mut_ptr(), 96)
    } else {
        custom_map_utf16
    };
    let (h, v, w) = open_view_for_name(name_ptr, false);
    if v.is_null() {
        return 0;
    }
    if G_NEGOTIATED_API.load(Ordering::Relaxed) == 0 {
        G_NEGOTIATED_API.store(20, Ordering::Relaxed);
    }
    let mut snap = [0.0f32; MAX_FLOATS];
    let mut count = 0u32;
    if read_seqlock_from_view(runtime, false, v, w, snap.as_mut_ptr()) {
        count = inject_uniforms_into_runtime(runtime, snap.as_ptr());
    }
    UnmapViewOfFile(v as *const c_void);
    CloseHandle(h);
    count
}

#[no_mangle]
pub unsafe extern "C" fn OmegaAddonPollAndInjectRuntime(
    runtime: *mut ReShadeEffectRuntime,
    custom_map_utf16: *const u16,
) -> u32 {
    let mut env_mmf_buf = [0u16; 96];
    let name_ptr = if custom_map_utf16.is_null() {
        resolve_default_or_env_mmf_utf16(env_mmf_buf.as_mut_ptr(), 96)
    } else {
        custom_map_utf16
    };
    let (h, v, w) = open_view_for_name(name_ptr, true);
    if v.is_null() {
        return 0;
    }
    if G_NEGOTIATED_API.load(Ordering::Relaxed) == 0 {
        G_NEGOTIATED_API.store(20, Ordering::Relaxed);
    }
    let mut snap = [0.0f32; MAX_FLOATS];
    let mut count = 0u32;
    if read_seqlock_from_view(runtime, true, v, w, snap.as_mut_ptr()) {
        count = inject_uniforms_into_runtime(runtime, snap.as_ptr());
    }
    UnmapViewOfFile(v as *const c_void);
    CloseHandle(h);
    count
}

#[no_mangle]
pub unsafe extern "C" fn OmegaAddonGetHotkeyEventCount() -> u32 {
    G_HOTKEY_EVENTS.load(Ordering::Acquire)
}

#[no_mangle]
pub unsafe extern "C" fn OmegaAddonReadLastSnapshot80(out_floats80: *mut f32) -> u32 {
    if !out_floats80.is_null() {
        let mut i = 0usize;
        while i < 80 {
            let bits = (*G_LAST_SNAP_BITS.as_ptr().add(i)).load(Ordering::Relaxed);
            *out_floats80.add(i) = f32::from_bits(bits);
            i += 1;
        }
    }
    G_FRAME_COUNTER.load(Ordering::Relaxed)
}

#[no_mangle]
pub unsafe extern "C" fn OmegaAddonReadLastSnapshot112(out_floats112: *mut f32) -> u32 {
    if !out_floats112.is_null() {
        let mut i = 0usize;
        while i < MAX_FLOATS {
            let bits = (*G_LAST_SNAP_BITS.as_ptr().add(i)).load(Ordering::Relaxed);
            *out_floats112.add(i) = f32::from_bits(bits);
            i += 1;
        }
    }
    G_FRAME_COUNTER.load(Ordering::Relaxed)
}

#[no_mangle]
pub unsafe extern "C" fn OmegaAddonConfigureHotkeys(enable: u32, debounce_ms: u32) {
    G_ENABLE_KB_HOTKEYS.store(enable != 0, Ordering::Release);
    G_HOTKEY_DEBOUNCE_MS.store(debounce_ms as u64, Ordering::Release);
    G_PREV_KEY_MASK.store(0, Ordering::Release);
    G_LAST_HOTKEY_TICK64.store(0, Ordering::Release);
}

#[no_mangle]
pub unsafe extern "C" fn OmegaAddonApplyMcmIniUtf16(
    ini_path_utf16: *const u16,
    custom_map_utf16: *const u16,
    is_user_override: u32,
) -> u32 {
    if ini_path_utf16.is_null() {
        return 0;
    }
    let mut env_mmf_buf = [0u16; 96];
    let name_ptr = if custom_map_utf16.is_null() {
        resolve_default_or_env_mmf_utf16(env_mmf_buf.as_mut_ptr(), 96)
    } else {
        custom_map_utf16
    };
    let (h, v, w) = open_view_for_name(name_ptr, true);
    if v.is_null() {
        return 0;
    }
    if w {
        apply_single_mcm_ini_utf16(ini_path_utf16, v, is_user_override != 0);
    }
    UnmapViewOfFile(v as *const c_void);
    CloseHandle(h);
    if w { 1 } else { 0 }
}

#[no_mangle]
pub unsafe extern "C" fn OmegaAddonResetCache() {
    release_mmf_handles();
    purge_cached_uniform_handles();
    G_LAST_QPC.store(0, Ordering::Release);
    G_LAST_DT_BITS.store(0.0166667f32.to_bits(), Ordering::Release);
    G_CONSOLE_OPEN.store(false, Ordering::Release);
    G_ADDON_THUUM_ACTIVE.store(false, Ordering::Release);
    G_PREV_KEY_MASK.store(0, Ordering::Release);
    G_LAST_HOTKEY_TICK64.store(0, Ordering::Release);
    G_HOTKEY_DEBOUNCE_MS.store(95, Ordering::Release);
    G_ENABLE_KB_HOTKEYS.store(true, Ordering::Release);
    G_LAST_MCM_STAMP.store(0, Ordering::Release);
    G_MCM_POLL_DIV.store(0, Ordering::Release);
    G_LAST_MCM_SHOCK.store(0xFFFF_FFFF, Ordering::Release);
    G_NEGOTIATED_API.store(20, Ordering::Release);
}
