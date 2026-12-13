#![no_std]
#![allow(unknown_lints, linker_messages)]
// =============================================================================
// OmegaSkyrimWorldBridge.dll v1.9.2 - Zero-CRT #![no_std] SKSE64 World Bridge
// + SovereignPerfSKSE Hybrid P-Core/E-Core Scheduler & BSA\0 v105 Prewarmer
// SPDX-License-Identifier: MIT OR BSD-3-Clause (Zero GPL-3.0 CommonLib code!)
// Zero external crates. Zero MSVC CRT (imports ONLY KERNEL32.dll).
// Exports:
//   - SKSEPlugin_Version (848B = 0x350 static data read by SKSE64 2.2.x+ via
//     LOAD_LIBRARY_AS_IMAGE_RESOURCE; versionIndependenceEx=1 NoStructUse,
//     versionIndependence=2 Signatures across AE 1.6.640..1.6.1179 & 1.7.104)
//   - SKSEPlugin_Load / SKSEPlugin_Query (captures MainRenderTID on P-Core 0
//     0x0001 SMT-free, spawns E-Core 0x0F00 governor + BSA\0 AVX2 prewarmer +
//     world-space telemetry worker)
//   - OmegaSkseScanRipSingleton (OmegaBraidRE v1.4.0 AOB + RIP [disp32] scanner)
//   - OmegaSkseEvaluateSheafGuardH1 (Cellular Sheaf H^1(X; F) = 0 quest guard)
//   - OmegaSkseClassifyWeatherAurora (Sovngarde / Skyrim weather -> U[14].w & U[17])
//   - OmegaSksePushWorldState (Z-up Skyrim NiMatrix3 -> Y-up DX U[13]..U[19] + U[1])
//   - OmegaSkseParsePapyrusTraceLine ("OTW|..." Creation Kit UserLog bridge)
//   - OmegaSkseGetDiagnostics / OmegaSkseGetGovernorDiagnostics
// =============================================================================

use core::ffi::c_void;
use core::ptr;
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicPtr, AtomicU32, AtomicU64, Ordering};

#[cfg(not(test))]
mod zero_crt {
    use core::ptr;

    #[panic_handler]
    fn skse_panic(_info: &core::panic::PanicInfo) -> ! {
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

const fn make_fixed_ascii<const N: usize>(s: &[u8]) -> [u8; N] {
    let mut out = [0u8; N];
    let mut i = 0usize;
    let max_copy = if s.len() < (N - 1) { s.len() } else { N - 1 };
    while i < max_copy {
        out[i] = s[i];
        i += 1;
    }
    out
}

// Exact 848-byte (0x350) SKSEPluginVersionData layout for SKSE64 2.2.0..2.2.6+
#[repr(C)]
pub struct SksePluginVersionData {
    pub data_version: u32,             // +0x000 = 1
    pub plugin_version: u32,           // +0x004 = 0x00010700 (v1.7.0)
    pub name: [u8; 256],               // +0x008
    pub author: [u8; 256],             // +0x108
    pub support_email: [u8; 252],      // +0x208 (252 bytes in SKSE 2.2.0+ for +0x304 alignment)
    pub version_independence_ex: u32,  // +0x304 = 1 (kVersionIndependentEx_NoStructUse)
    pub version_independence: u32,     // +0x308 = 2 (kVersionIndependent_Signatures)
    pub compatible_versions: [u32; 16],// +0x30C (AE 1.7.104, 1.7.99, 1.6.1170, 1.6.1179, 1.6.1130, 1.6.640, SE 1.5.97)
    pub se_version_required: u32,      // +0x34C = 0
}

const _: [(); 0x350] = [(); core::mem::size_of::<SksePluginVersionData>()];

#[no_mangle]
pub static OMEGA_SKSE_PLUGIN_VERSION: SksePluginVersionData = SksePluginVersionData {
    data_version: 1,
    plugin_version: 0x0002_0300,
    name: make_fixed_ascii::<256>(b"OmegaSkyrimWorldBridge"),
    author: make_fixed_ascii::<256>(b"Donevin Frownfelter (@bospaladin34-crypto)"),
    support_email: make_fixed_ascii::<252>(b"https://github.com/bospaladin34-crypto/Omega_standalone_developments"),
    version_independence_ex: 1, // kVersionIndependentEx_NoStructUse
    version_independence: 2,    // kVersionIndependent_Signatures (zero Address Library lock-in!)
    compatible_versions: [
        0x0107_0680, // 1.7.104.0 (Steam Aug-2026 update)
        0x0107_0630, // 1.7.99.0
        0x0106_4920, // 1.6.1170.0 (Steam AE standard)
        0x0106_49B0, // 1.6.1179.0 (GOG AE standard)
        0x0106_46A0, // 1.6.1130.0
        0x0106_2930, // 1.6.659.0
        0x0106_2800, // 1.6.640.0
        0x0106_1610, // 1.6.353.0
        0x0106_13E0, // 1.6.318.0
        0x0105_0610, // 1.5.97.0 (SE)
        0, 0, 0, 0, 0, 0,
    ],
    se_version_required: 0,
};

#[repr(C)]
pub struct SksePluginInfo {
    pub info_version: u32,
    pub name: *const u8,
    pub version: u32,
}

#[repr(C)]
pub struct SkseInterface {
    pub skse_version: u32,
    pub runtime_version: u32,
    pub editor_version: u32,
    pub is_editor: u32,
    pub query_interface: Option<unsafe extern "C" fn(u32) -> *mut c_void>,
    pub get_plugin_handle: Option<unsafe extern "C" fn() -> u32>,
    pub get_release_index: Option<unsafe extern "C" fn() -> u32>,
    pub get_plugin_info: Option<unsafe extern "C" fn(*const u8) -> *const SksePluginInfo>,
}

#[repr(C)]
pub struct SkseMessage {
    pub sender: *const u8,
    pub msg_type: u32,
    pub data_len: u32,
    pub data: *mut c_void,
}

pub type FnSkseMessageEventCallback = unsafe extern "C" fn(*mut SkseMessage);

#[repr(C)]
pub struct SkseMessagingInterface {
    pub interface_version: u32,
    pub register_listener: Option<unsafe extern "C" fn(u32, *const u8, FnSkseMessageEventCallback) -> bool>,
    pub dispatch: Option<unsafe extern "C" fn(u32, u32, *mut c_void, u32, *const u8) -> bool>,
    pub get_event_dispatcher: Option<unsafe extern "C" fn(u32) -> *mut c_void>,
}

// SKSE64 PluginAPI.h interface IDs: 0=Invalid, 1=Scaleform, 2=Papyrus, 3=Serialization, 4=Task, 5=Messaging
const K_INTERFACE_MESSAGING: u32 = 5;
const K_MSG_POST_LOAD: u32 = 0;
const K_MSG_POST_LOAD_GAME: u32 = 3;
const K_MSG_NEW_GAME: u32 = 7;
const K_MSG_DATA_LOADED: u32 = 8;

const PAGE_READWRITE: u32 = 0x04;
const FILE_MAP_WRITE: u32 = 0x0002;
const FILE_MAP_READ: u32 = 0x0004;
const GENERIC_READ: u32 = 0x8000_0000;
const FILE_SHARE_READ: u32 = 0x0000_0001;
const FILE_SHARE_WRITE: u32 = 0x0000_0002;
const OPEN_EXISTING: u32 = 3;
const TOTAL_MAP_BYTES: usize = 512;
const UNIFORM_BYTES: usize = 320;
const TRAILER_OFFSET: usize = 320;
const EXT_OFFSET: usize = 384;
const MAGIC_OTRI: u32 = 0x4F54_5249;
const CONTRACT_VERSION: u32 = 0x0001_0901;
static G_TOPBAR_THUUM_STAMP_BITS: AtomicU32 = AtomicU32::new(0);
static G_TOPBAR_THUUM_TICK64: AtomicU64 = AtomicU64::new(0);
const MASK_OMEGA_ENGINE: u32 = 1 << 0;
const MASK_OMEGA_SYNTH: u32 = 1 << 1;
const MASK_OMEGA_PENROSE: u32 = 1 << 2;
const MASK_OMEGA_AV: u32 = 1 << 3;
const MASK_RESHADE_ADDON: u32 = 1 << 4;
const MASK_SKSE64_BRIDGE: u32 = 1 << 5;
const MASK_OMEGA_TENSOR: u32 = 1 << 6;
const MASK_PIXEL10_LIVE: u32 = 1 << 7;
const MASK_PIXEL8_LIVE: u32 = 1 << 8;

const SKYRIM_UNIT_TO_METERS: f32 = 0.014280;
#[cfg(not(test))]
const DLL_PROCESS_DETACH: u32 = 0;
#[cfg(not(test))]
const DLL_PROCESS_ATTACH: u32 = 1;

#[cfg_attr(target_os = "windows", link(name = "kernel32"))]
extern "system" {
    #[cfg(not(test))]
    fn DisableThreadLibraryCalls(module: *mut c_void) -> i32;
    fn CreateFileMappingW(
        file: *mut c_void,
        attrs: *mut c_void,
        protect: u32,
        max_high: u32,
        max_low: u32,
        name: *const u16,
    ) -> *mut c_void;
    fn MapViewOfFile(
        file_mapping: *mut c_void,
        desired_access: u32,
        offset_high: u32,
        offset_low: u32,
        bytes_to_map: usize,
    ) -> *mut u8;
    fn UnmapViewOfFile(base_addr: *const c_void) -> i32;
    fn CreateMutexW(attrs: *mut c_void, initial_owner: i32, name: *const u16) -> *mut c_void;
    fn WaitForSingleObject(handle: *mut c_void, milliseconds: u32) -> u32;
    fn ReleaseMutex(handle: *mut c_void) -> i32;
    fn CloseHandle(handle: *mut c_void) -> i32;
    fn GetTickCount64() -> u64;
    fn CreateThread(
        attrs: *mut c_void,
        stack_size: usize,
        start_routine: unsafe extern "system" fn(*mut c_void) -> u32,
        param: *mut c_void,
        flags: u32,
        thread_id: *mut u32,
    ) -> *mut c_void;
    fn Sleep(milliseconds: u32);
    fn GetEnvironmentVariableW(name: *const u16, buffer: *mut u16, size: u32) -> u32;
    fn CreateFileW(
        filename: *const u16,
        desired_access: u32,
        share_mode: u32,
        sec_attrs: *mut c_void,
        creation_disp: u32,
        flags_and_attrs: u32,
        template_file: *mut c_void,
    ) -> *mut c_void;
    fn GetFileSize(file: *mut c_void, high: *mut u32) -> u32;
    fn GetFileSizeEx(file: *mut c_void, size_out: *mut i64) -> i32;
    fn SetFilePointer(file: *mut c_void, dist_low: i32, dist_high: *mut i32, method: u32) -> u32;
    fn ReadFile(
        file: *mut c_void,
        buf: *mut u8,
        bytes_to_read: u32,
        bytes_read: *mut u32,
        overlapped: *mut c_void,
    ) -> i32;
    fn WriteFile(
        file: *mut c_void,
        buf: *const u8,
        bytes_to_write: u32,
        bytes_written: *mut u32,
        overlapped: *mut c_void,
    ) -> i32;
    fn GetCurrentProcess() -> *mut c_void;
    fn GetCurrentProcessId() -> u32;
    fn GetCurrentThread() -> *mut c_void;
    fn GetCurrentThreadId() -> u32;
    fn GetProcessAffinityMask(
        h_process: *mut c_void,
        proc_affinity_mask: *mut usize,
        sys_affinity_mask: *mut usize,
    ) -> i32;
    fn SetPriorityClass(h_process: *mut c_void, dw_priority_class: u32) -> i32;
    fn SetProcessInformation(
        h_process: *mut c_void,
        info_class: u32,
        info: *const c_void,
        size: u32,
    ) -> i32;
    fn SetThreadInformation(
        h_thread: *mut c_void,
        info_class: u32,
        info: *const c_void,
        size: u32,
    ) -> i32;
    fn SetThreadAffinityMask(h_thread: *mut c_void, mask: usize) -> usize;
    fn SetThreadPriority(h_thread: *mut c_void, priority: i32) -> i32;
    fn SetProcessWorkingSetSizeEx(
        h_process: *mut c_void,
        min_ws: usize,
        max_ws: usize,
        flags: u32,
    ) -> i32;
    fn VirtualAlloc(
        lp_address: *mut c_void,
        dw_size: usize,
        fl_allocation_type: u32,
        fl_protect: u32,
    ) -> *mut u8;
    fn VirtualFree(lp_address: *mut c_void, dw_size: usize, dw_free_type: u32) -> i32;
    fn CreateToolhelp32Snapshot(dw_flags: u32, th32_process_id: u32) -> *mut c_void;
    fn Thread32First(h_snapshot: *mut c_void, lpte: *mut ThreadEntry32) -> i32;
    fn Thread32Next(h_snapshot: *mut c_void, lpte: *mut ThreadEntry32) -> i32;
    fn OpenThread(dw_desired_access: u32, b_inherit_handle: i32, dw_thread_id: u32) -> *mut c_void;
    fn QueryThreadCycleTime(thread_handle: *mut c_void, cycle_time: *mut u64) -> i32;
    fn GetModuleFileNameW(h_module: *mut c_void, lp_filename: *mut u16, n_size: u32) -> u32;
    fn FindFirstFileW(lp_file_name: *const u16, lp_find_file_data: *mut Win32FindDataW) -> *mut c_void;
    fn FindNextFileW(h_find_file: *mut c_void, lp_find_file_data: *mut Win32FindDataW) -> i32;
    fn FindClose(h_find_file: *mut c_void) -> i32;
}

// =============================================================================
// SovereignPerfSKSE v1.9.2 Structures, Constants & Static Zero-CRT State
// =============================================================================
const GENERIC_WRITE: u32 = 0x4000_0000;
const CREATE_ALWAYS: u32 = 2;
const FILE_ATTRIBUTE_NORMAL: u32 = 0x0000_0080;
const FILE_END: u32 = 2;

const ABOVE_NORMAL_PRIORITY_CLASS: u32 = 0x0000_8000;
const THREAD_PRIORITY_ABOVE_NORMAL: i32 = 1;
const THREAD_PRIORITY_BELOW_NORMAL: i32 = -1;

const PROCESS_POWER_THROTTLING: u32 = 4;
const PROCESS_POWER_THROTTLING_CURRENT_VERSION: u32 = 1;
const PROCESS_POWER_THROTTLING_EXECUTION_SPEED: u32 = 0x1;
const PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION: u32 = 0x4;

const THREAD_MEMORY_PRIORITY: u32 = 0;
const THREAD_POWER_THROTTLING: u32 = 3;
const THREAD_POWER_THROTTLING_CURRENT_VERSION: u32 = 1;
const THREAD_POWER_THROTTLING_EXECUTION_SPEED: u32 = 0x1;
const MEMORY_PRIORITY_LOW: u32 = 2;
const MEMORY_PRIORITY_NORMAL: u32 = 5;

const TH32CS_SNAPTHREAD: u32 = 0x0000_0004;
const THREAD_ACCESS_FULL_QUERY_SET: u32 = 0x0C60;
const THREAD_ACCESS_LIMITED_QUERY_SET: u32 = 0x0C00;

const MEM_COMMIT: u32 = 0x0000_1000;
const MEM_RESERVE: u32 = 0x0000_2000;
const MEM_RELEASE: u32 = 0x0000_8000;

const QUOTA_LIMITS_HARDWS_MIN_ENABLE: u32 = 0x0000_0001;
const QUOTA_LIMITS_HARDWS_MAX_DISABLE: u32 = 0x0000_0008;

const SOV_ARENA_BYTES: usize = 64 * 1024 * 1024;
const SOV_BSA_SCRATCH_BYTES: usize = 256 * 1024;
const SOV_MIN_WORKING_SET: usize = 2_684_354_560; // 2.50 GiB pinned floor
const SOV_MAX_WORKING_SET: usize = 6_442_450_944; // 6.00 GiB soft ceiling
const SOV_SMALL_BSA_THRESHOLD: u64 = 8 * 1024 * 1024;
const SOV_MIN_LARGE_BSA_WARM: u64 = 2 * 1024 * 1024;
const SOV_MAX_LARGE_BSA_WARM: u64 = 12 * 1024 * 1024;
const SOV_HEAVY_WORKER_CYCLES: u64 = 20_000_000;
const SOV_MAX_PCORE_WORKERS: usize = 12;

#[repr(C)]
struct PowerThrottlingState {
    version: u32,
    control_mask: u32,
    state_mask: u32,
}
const _: [(); 12] = [(); core::mem::size_of::<PowerThrottlingState>()];

#[repr(C)]
struct MemoryPriorityInfo {
    memory_priority: u32,
}
const _: [(); 4] = [(); core::mem::size_of::<MemoryPriorityInfo>()];

#[repr(C)]
pub struct ThreadEntry32 {
    pub dw_size: u32,
    pub cnt_usage: u32,
    pub th32_thread_id: u32,
    pub th32_owner_process_id: u32,
    pub tp_base_pri: i32,
    pub tp_delta_pri: i32,
    pub dw_flags: u32,
}
const _: [(); 28] = [(); core::mem::size_of::<ThreadEntry32>()];

#[repr(C)]
pub struct Win32FindDataW {
    pub dw_file_attributes: u32,
    pub ft_creation_time: [u32; 2],
    pub ft_last_access_time: [u32; 2],
    pub ft_last_write_time: [u32; 2],
    pub n_file_size_high: u32,
    pub n_file_size_low: u32,
    pub dw_reserved0: u32,
    pub dw_reserved1: u32,
    pub c_file_name: [u16; 260],
    pub c_alternate_file_name: [u16; 14],
}
const _: [(); 592] = [(); core::mem::size_of::<Win32FindDataW>()];

#[derive(Copy, Clone)]
#[repr(C)]
struct ThreadTrackSlot {
    tid: u32,
    used: u32,
    last_cycles: u64,
    assigned_mask: usize,
}

#[derive(Copy, Clone)]
#[repr(C)]
struct SampledThreadSlot {
    tid: u32,
    pad: u32,
    delta_cycles: u64,
}

static G_GOV_INIT: AtomicBool = AtomicBool::new(false);
static G_GOV_LOG_LOCK: AtomicBool = AtomicBool::new(false);
static G_GOV_PID: AtomicU32 = AtomicU32::new(0);
static G_MAIN_RENDER_TID: AtomicU32 = AtomicU32::new(0);
static G_MASK_MAIN: AtomicU64 = AtomicU64::new(0x0001);
static G_MASK_PWORKERS: AtomicU64 = AtomicU64::new(0x00FC);
static G_MASK_ECORES: AtomicU64 = AtomicU64::new(0x0F00);
static G_ARENA_PTR: AtomicPtr<u8> = AtomicPtr::new(ptr::null_mut());
static G_GOV_SUP_THREAD: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static G_BSA_WARM_THREAD: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());

static G_CFG_CPU_GOV: AtomicBool = AtomicBool::new(false);
static G_CFG_BSA_WARM: AtomicBool = AtomicBool::new(false);
static G_CFG_MAX_WARM_MB: AtomicU32 = AtomicU32::new(128);

static G_STAT_SWEEPS: AtomicU32 = AtomicU32::new(0);
static G_STAT_TOTAL_THREADS: AtomicU32 = AtomicU32::new(0);
static G_STAT_PCORE_THREADS: AtomicU32 = AtomicU32::new(0);
static G_STAT_ECORE_THREADS: AtomicU32 = AtomicU32::new(0);
static G_STAT_BSA_WARMED_FILES: AtomicU32 = AtomicU32::new(0);
static G_STAT_BSA_WARMED_MB: AtomicU32 = AtomicU32::new(0);

static G_OWNED_ECORE_TIDS: [AtomicU32; 8] = [
    AtomicU32::new(0),
    AtomicU32::new(0),
    AtomicU32::new(0),
    AtomicU32::new(0),
    AtomicU32::new(0),
    AtomicU32::new(0),
    AtomicU32::new(0),
    AtomicU32::new(0),
];

static mut G_GOV_ROOT_UTF16: [u16; 320] = [0u16; 320];
static mut G_GOV_ROOT_LEN: usize = 0;
static mut G_GOV_LOG_UTF16: [u16; 320] = [0u16; 320];
static mut G_GOV_INI_UTF16: [u16; 320] = [0u16; 320];
static mut G_BSA_GLOB_UTF16: [u16; 320] = [0u16; 320];
static mut G_BSA_FILE_UTF16: [u16; 320] = [0u16; 320];
static mut G_GOV_INI_BYTES: [u8; 1024] = [0u8; 1024];
static mut G_GOV_LOG_BUF: [u8; 512] = [0u8; 512];
static mut G_BSA_FIND_DATA: Win32FindDataW = Win32FindDataW {
    dw_file_attributes: 0,
    ft_creation_time: [0; 2],
    ft_last_access_time: [0; 2],
    ft_last_write_time: [0; 2],
    n_file_size_high: 0,
    n_file_size_low: 0,
    dw_reserved0: 0,
    dw_reserved1: 0,
    c_file_name: [0; 260],
    c_alternate_file_name: [0; 14],
};
static mut G_THREAD_TRACKER: [ThreadTrackSlot; 256] = [ThreadTrackSlot {
    tid: 0,
    used: 0,
    last_cycles: 0,
    assigned_mask: 0,
}; 256];
static mut G_SAMPLED_THREADS: [SampledThreadSlot; 256] = [SampledThreadSlot {
    tid: 0,
    pad: 0,
    delta_cycles: 0,
}; 256];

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
unsafe fn resolve_default_or_env_mmf_utf16(scratch: *mut u16, cap: usize) -> (*const u16, bool) {
    if !scratch.is_null() && cap >= 8 {
        let n = GetEnvironmentVariableW(ENV_MMF_KEY_UTF16.as_ptr(), scratch, (cap - 1) as u32) as usize;
        if n > 0 && n < (cap - 1) {
            *scratch.add(n) = 0;
            return (scratch as *const u16, true);
        }
    }
    (DEFAULT_MMF_UTF16.as_ptr(), false)
}

static ENV_ONEDRIVE_UTF16: [u16; 9] = [
    b'O' as u16, b'n' as u16, b'e' as u16, b'D' as u16, b'r' as u16,
    b'i' as u16, b'v' as u16, b'e' as u16, 0,
];
static ENV_USERPROFILE_UTF16: [u16; 12] = [
    b'U' as u16, b'S' as u16, b'E' as u16, b'R' as u16, b'P' as u16, b'R' as u16,
    b'O' as u16, b'F' as u16, b'I' as u16, b'L' as u16, b'E' as u16, 0,
];
static mut G_LOG_PATH_ALT_UTF16: [u16; 320] = [0u16; 320];

// Default Cellular Sheaf Quest Edges:
// Edge 0: Stage 1 requires Stage 0 (0 | (1<<4) | (0<<8))
// Edge 1: Stage 2 requires Stage 1 (1 | (2<<4) | (0<<8))
// Edge 2: Branch 3 & Branch 4 mutually exclusive (3 | (4<<4) | (1<<8))
// Edge 3: Stage 2 <-> Spectre Seal 5 coupled (2 | (5<<4) | (2<<8))
static DEFAULT_SHEAF_EDGES: [u16; 4] = [
    0x0010,
    0x0021,
    0x0143,
    0x0252,
];

static G_RUNTIME_VERSION: AtomicU32 = AtomicU32::new(0);
static G_PLUGIN_HANDLE: AtomicU32 = AtomicU32::new(0);
static G_MSG_COUNT: AtomicU32 = AtomicU32::new(0);
static G_FRAMES_PUSHED: AtomicU32 = AtomicU32::new(0);
static G_LAST_WEATHER_ID: AtomicU32 = AtomicU32::new(0x0010_A243);
static G_LAST_H1_STATE: AtomicI32 = AtomicI32::new(1);
static G_LAST_GAME_DAYS_BITS: AtomicU32 = AtomicU32::new(0xBF80_0000); // -1.0f sentinel until Papyrus syncs
static G_ACTIVE_STONE_IDX: AtomicU32 = AtomicU32::new(0); // 0=None, 1..13=Standing Stone index
static G_HAS_LIVE_PAPYRUS: AtomicBool = AtomicBool::new(false);
static G_LIVE_SKY_X_BITS: AtomicU32 = AtomicU32::new(0);
static G_LIVE_SKY_Y_BITS: AtomicU32 = AtomicU32::new(0);
static G_LIVE_SKY_Z_BITS: AtomicU32 = AtomicU32::new(0);
static G_LIVE_YAW_BITS: AtomicU32 = AtomicU32::new(0);
static G_LIVE_PITCH_BITS: AtomicU32 = AtomicU32::new(0);
static G_LIVE_WEATHER_CLS: AtomicU32 = AtomicU32::new(0);
static G_LIVE_GAME_HOUR_BITS: AtomicU32 = AtomicU32::new(0x41B4_0000); // 22.5f
static G_LIVE_SHOUT_ID: AtomicU32 = AtomicU32::new(0);
static G_LIVE_SHOUT_TICK64: AtomicU64 = AtomicU64::new(0);
static G_LIVE_QUEST_MASK: AtomicU32 = AtomicU32::new(0x0000_0027);
static G_LIVE_SPECTRE_FLAG: AtomicU32 = AtomicU32::new(0);
static G_WORKER_RUNNING: AtomicBool = AtomicBool::new(false);
static G_WORKER_STOP: AtomicBool = AtomicBool::new(false);
static G_WORKER_THREAD: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static G_BOOT_TICK64: AtomicU64 = AtomicU64::new(0);
static G_LAST_LOG_SIZE: AtomicU32 = AtomicU32::new(0);
static G_PERSIST_MTX: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static G_PERSIST_MAP: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static G_PERSIST_VIEW: AtomicPtr<u8> = AtomicPtr::new(ptr::null_mut());

// Static scratch buffers (< 1 KB stack everywhere -> zero __chkstk!)
static mut G_LOG_PATH_UTF16: [u16; 320] = [0u16; 320];
static mut G_LOG_TAIL_BYTES: [u8; 512] = [0u8; 512];

#[inline]
pub fn omega_sqrt_f32(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut i = x.to_bits();
    i = 0x5f37_5a86u32.wrapping_sub(i >> 1);
    let mut y = f32::from_bits(i);
    y = y * (1.5 - 0.5 * x * y * y);
    y = y * (1.5 - 0.5 * x * y * y);
    y = y * (1.5 - 0.5 * x * y * y);
    x * y
}

#[inline]
pub fn omega_sin_f32(x: f32) -> f32 {
    const INV_TWO_PI: f32 = 0.159154943;
    const TWO_PI: f32 = 6.283185307;
    const PI: f32 = 3.141592654;
    const HALF_PI: f32 = 1.570796327;
    let k = (x * INV_TWO_PI) as i32;
    let mut r = x - (k as f32) * TWO_PI;
    while r > PI {
        r -= TWO_PI;
    }
    while r < -PI {
        r += TWO_PI;
    }
    if r > HALF_PI {
        r = PI - r;
    } else if r < -HALF_PI {
        r = -PI - r;
    }
    let r2 = r * r;
    r * (1.0 + r2 * (-0.16666667 + r2 * (0.0083333310 - r2 * (0.00019841270 - r2 * 0.0000027557319))))
}

#[inline]
pub fn omega_cos_f32(x: f32) -> f32 {
    omega_sin_f32(x + 1.570796327)
}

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
unsafe fn build_mutex_name_utf16(map_utf16: *const u16, dst: *mut u16, cap: usize) {
    // Prefix: "Local\OmegaTriMutex_"
    let pfx = b"Local\\OmegaTriMutex_";
    let mut w = 0usize;
    while w < pfx.len() && w + 1 < cap {
        *dst.add(w) = pfx[w] as u16;
        w += 1;
    }
    let mut r = 0usize;
    while w + 1 < cap {
        let ch = *map_utf16.add(r);
        if ch == 0 {
            break;
        }
        let clean = if ch == (b'\\' as u16) || ch == (b'/' as u16) || ch == (b':' as u16) {
            b'_' as u16
        } else {
            ch
        };
        *dst.add(w) = clean;
        w += 1;
        r += 1;
    }
    *dst.add(w) = 0;
}

#[inline]
fn is_stamp_alive(now32: u32, stamp32: u32, ttl_ms: u32) -> bool {
    if stamp32 == 0 {
        return false;
    }
    now32.wrapping_sub(stamp32) <= ttl_ms
}

// =============================================================================
// 1. OmegaBraidRE v1.4.0 Bounds-Safe AOB + RIP-Relative [disp32] Singleton Scanner
// =============================================================================
#[no_mangle]
pub unsafe extern "C" fn OmegaSkseScanRipSingleton(
    module_base: *const u8,
    module_size: usize,
    pattern: *const u8,
    mask: *const u8,
    pat_len: usize,
    disp_offset: usize,
    instr_len: usize,
) -> usize {
    if module_base.is_null()
        || pattern.is_null()
        || mask.is_null()
        || pat_len == 0
        || pat_len > 64
        || module_size < pat_len
        || disp_offset + 4 > instr_len
        || instr_len > module_size
    {
        return 0;
    }
    let limit = module_size - pat_len;
    let mut pos = 0usize;
    while pos <= limit {
        let mut ok = true;
        let mut k = 0usize;
        while k < pat_len {
            if *mask.add(k) != 0 {
                if ptr::read_volatile(module_base.add(pos + k)) != *pattern.add(k) {
                    ok = false;
                    break;
                }
            }
            k += 1;
        }
        if ok {
            if pos + instr_len > module_size {
                return 0;
            }
            let b0 = ptr::read_volatile(module_base.add(pos + disp_offset)) as u32;
            let b1 = ptr::read_volatile(module_base.add(pos + disp_offset + 1)) as u32;
            let b2 = ptr::read_volatile(module_base.add(pos + disp_offset + 2)) as u32;
            let b3 = ptr::read_volatile(module_base.add(pos + disp_offset + 3)) as u32;
            let disp32 = (b0 | (b1 << 8) | (b2 << 16) | (b3 << 24)) as i32;
            let next_ip = (module_base as usize).wrapping_add(pos + instr_len);
            let target_va = (next_ip as isize).wrapping_add(disp32 as isize) as usize;
            return target_va;
        }
        pos += 1;
    }
    0
}

// =============================================================================
// 2. Cellular Sheaf H^1(X; F) = 0 Quest Consistency Verifier
//    Returns +2 (Spectre Mode 3 Authorized), +1 (Consistent Exterior),
//    or -1 (Coboundary Defect H^1 != 0 -> Quarantine & 5D Penrose Restitch)
// =============================================================================
#[no_mangle]
pub unsafe extern "C" fn OmegaSkseEvaluateSheafGuardH1(
    stage_mask: u32,
    required_edges_packed: *const u16,
    edge_count: u32,
    in_spectre_cell: u32,
    out_coboundary_defect: *mut u32,
) -> i32 {
    let (edges_ptr, count) = if required_edges_packed.is_null() || edge_count == 0 {
        (DEFAULT_SHEAF_EDGES.as_ptr(), 4usize)
    } else {
        let clamped = if edge_count > 64 { 64usize } else { edge_count as usize };
        (required_edges_packed, clamped)
    };

    let mut defect = 0u32;
    let mut i = 0usize;
    while i < count {
        let e = *edges_ptr.add(i);
        let u = (stage_mask >> ((e & 0x0Fu16) as u32)) & 1u32;
        let w = (stage_mask >> (((e >> 4) & 0x0Fu16) as u32)) & 1u32;
        let rel = (e >> 8) & 0x0Fu16;
        if rel == 0 {
            if w == 1 && u == 0 {
                defect += 1;
            }
        } else if rel == 1 {
            if u == 1 && w == 1 {
                defect += 1;
            }
        } else if rel == 2 {
            if u != w {
                defect += 1;
            }
        }
        i += 1;
    }

    if !out_coboundary_defect.is_null() {
        *out_coboundary_defect = defect;
    }
    let state = if defect != 0 {
        -1i32
    } else if in_spectre_cell != 0 {
        2i32
    } else {
        1i32
    };
    G_LAST_H1_STATE.store(state, Ordering::Relaxed);
    state
}

// =============================================================================
// 3. Skyrim AE Weather FormID -> Sovngarde Phason Aurora & Solar Direction
// =============================================================================
#[no_mangle]
pub unsafe extern "C" fn OmegaSkseClassifyWeatherAurora(
    weather_form_id: u32,
    weather_class: u32,
    game_hour: f32,
    out_sun_xyz_w: *mut f32,
) -> f32 {
    let base_id = weather_form_id & 0x00FF_FFFF;
    let is_sovngarde = base_id == 0x0010_A243
        || base_id == 0x0010_A244
        || base_id == 0x0009_23FD
        || base_id == 0x0010_A240;
    let is_aurora_clear = base_id == 0x0010_E1F2
        || base_id == 0x0010_E1F0
        || base_id == 0x0010_A232
        || base_id == 0x0001_5E17;

    let mut hour = game_hour;
    if hour < 0.0 {
        hour = 0.0;
    } else if hour > 24.0 {
        hour = 24.0;
    }
    // Solar azimuth/elevation from 24h Tamriel clock (noon = +Y peak)
    let sun_ang = (hour - 6.0) * (3.141592654 / 12.0);
    let sx = omega_cos_f32(sun_ang) * 0.78;
    let sy = omega_sin_f32(sun_ang);
    let sz = -0.46;
    let norm = omega_sqrt_f32(sx * sx + sy * sy + sz * sz);
    let inv_n = if norm > 1e-5 { 1.0 / norm } else { 1.0 };

    let night_factor = if sy < 0.08 {
        let nf = (0.08 - sy) * 1.45;
        if nf > 1.0 { 1.0 } else { nf }
    } else {
        0.18
    };

    let aurora = if is_sovngarde {
        1.42
    } else if is_aurora_clear {
        0.62 + 0.63 * night_factor
    } else if weather_class == 3 {
        // Snow / Blizzard -> charged high-altitude aurora veil
        0.58 + 0.30 * night_factor
    } else if weather_class == 2 {
        // Rain / Storm
        0.42 + 0.22 * night_factor
    } else if weather_class == 1 {
        0.48 + 0.34 * night_factor
    } else {
        0.35 + 0.65 * night_factor
    };

    let fog_ext = if is_sovngarde {
        0.010
    } else if is_aurora_clear {
        0.011
    } else if weather_class == 3 {
        0.024
    } else if weather_class == 2 {
        0.020
    } else if weather_class == 1 {
        0.016
    } else {
        0.013
    };

    if !out_sun_xyz_w.is_null() {
        let (cx_l, cy_l, cz_l) = if is_sovngarde {
            (0.42f32, 0.78f32, -0.46f32)
        } else {
            let raw_x = sx * inv_n;
            let raw_y = sy * inv_n;
            let raw_z = sz * inv_n;
            let lift_y = if raw_y < 0.36 {
                let moon_y = 0.36 + (-raw_y) * 0.28;
                if moon_y > 0.68 { 0.68 } else { moon_y }
            } else {
                raw_y
            };
            (raw_x, lift_y, raw_z)
        };
        let l_norm = omega_sqrt_f32(cx_l * cx_l + cy_l * cy_l + cz_l * cz_l);
        let inv_ln = if l_norm > 1e-5 { 1.0 / l_norm } else { 1.0 };
        *out_sun_xyz_w.add(0) = cx_l * inv_ln;
        *out_sun_xyz_w.add(1) = cy_l * inv_ln;
        *out_sun_xyz_w.add(2) = cz_l * inv_ln;
        *out_sun_xyz_w.add(3) = fog_ext;
    }
    G_LAST_WEATHER_ID.store(weather_form_id, Ordering::Relaxed);
    aurora
}

#[inline]
fn map_shout_parameters(shout_form_id: u32) -> (f32, f32) {
    let base = shout_form_id & 0x00FF_FFFF;
    if base == 0 {
        return (0.0, 9.0);
    }
    if base == 0x0001_3E07 || base == 0x0001_3F3A || base == 0x0007_0314 {
        // Unrelenting Force (Fus Ro Dah)
        (1.65, 11.5)
    } else if base == 0x0002_F7BA || base == 0x0003_F9EA {
        // Fire Breath (Yol Toor Shul) -> 15.965 Hz resonance
        (1.48, 15.965)
    } else if base == 0x0004_4250 || base == 0x0006_029A {
        // Storm Call (Strun Bah Qo)
        (1.80, 7.83)
    } else if base == 0x0003_2921 {
        // Clear Skies (Lok Vah Koor)
        (1.28, 5.50)
    } else if (shout_form_id & 0x0000_0FFF) == 0x0829 {
        // Sidereal Astral Pulse (ESL 0xFE...829) -> 15.965 Hz Sovereign Sidereal Shockwave
        (1.90, 15.965)
    } else {
        // Generic Spell / Standing Stone Attunement / Dragon Shout impulse
        (1.32, 9.60)
    }
}

#[inline]
fn wrap_deg_360(mut deg: f32) -> f32 {
    let turns = (deg * (1.0 / 360.0)) as i32;
    deg -= (turns as f32) * 360.0;
    while deg < 0.0 {
        deg += 360.0;
    }
    while deg >= 360.0 {
        deg -= 360.0;
    }
    deg
}

#[inline]
fn shortest_arc_deg(a_deg: f32, b_deg: f32) -> f32 {
    let mut d = a_deg - b_deg;
    if d < 0.0 {
        d = -d;
    }
    let w = wrap_deg_360(d);
    if w > 180.0 {
        360.0 - w
    } else {
        w
    }
}

// =============================================================================
// 3B. Nirayana / Jyotisha Sidereal Ephemeris (Lahiri Chitrapaksha Ayanamsa -24.2 deg)
//     Writes 8 floats (U22 + U23):
//       [0] U22.x = Masser Nirayana longitude [0..360)
//       [1] U22.y = Secunda Nirayana longitude [0..360)
//       [2] U22.z = Rahu retrograde nodal longitude [0..360) (Ketu = Rahu + 180)
//       [3] U22.w = Nodal Eclipse intensity [0..1] (1 Pada = 3 deg 20' = 3.3333 deg window)
//       [4] U23.x = Rashi index [0..11] (30 deg each -> 12 Birthsign Standing Stones)
//       [5] U23.y = Nakshatra index [0..26] (13 deg 20' = 800 arcmin each)
//       [6] U23.z = Pada index [1..4] (3 deg 20' = 200 arcmin each -> 108 Padas)
//       [7] U23.w = Navagraha ruler [0..8] (Ketu,Shukra,Surya,Chandra,Mangala,Rahu,Guru,Shani,Budha)
// =============================================================================
#[no_mangle]
pub unsafe extern "C" fn OmegaSkseComputeSiderealEphemeris(
    game_days_passed: f32,
    game_hour: f32,
    out_sidereal8: *mut f32,
) {
    if out_sidereal8.is_null() {
        return;
    }
    const LAHIRI_AYANAMSA_DEG: f32 = 24.20;
    const NAKSHATRA_DEG: f32 = 360.0 / 27.0; // 13.333333 deg = 800 arcminutes
    const PADA_ECLIPSE_WINDOW_DEG: f32 = 360.0 / 108.0; // 3.333333 deg = 200 arcminutes

    let clamped_hour = if game_hour < 0.0 {
        0.0
    } else if game_hour > 24.0 {
        24.0
    } else {
        game_hour
    };
    let total_days = if game_days_passed >= 0.0 {
        game_days_passed
    } else {
        clamped_hour * (1.0 / 24.0)
    };

    // Masser: 1 Nakshatra (800') per Tamrielic day; tropical epoch 180.0 deg (Chitra/Spica) on 17 Last Seed 4E 201
    let masser_trop = 180.0 + total_days * NAKSHATRA_DEG;
    let masser_sid = wrap_deg_360(masser_trop - LAHIRI_AYANAMSA_DEG);

    // Secunda: fast inner moon at 4x harmonic (4 Nakshatras / 16 Padas per day, 6.75-day sidereal orbit)
    let secunda_trop = 60.0 + total_days * (4.0 * NAKSHATRA_DEG);
    let secunda_sid = wrap_deg_360(secunda_trop - LAHIRI_AYANAMSA_DEG);

    // Rahu & Ketu: retrograde lunar nodal axis (-5.333333 deg/day -> 67.5-day draconic cycle)
    let rahu_trop = 204.20 - total_days * (360.0 / 67.5);
    let rahu_sid = wrap_deg_360(rahu_trop - LAHIRI_AYANAMSA_DEG);
    let ketu_sid = wrap_deg_360(rahu_sid + 180.0);

    let d_m_rahu = shortest_arc_deg(masser_sid, rahu_sid);
    let d_m_ketu = shortest_arc_deg(masser_sid, ketu_sid);
    let d_masser = if d_m_rahu < d_m_ketu { d_m_rahu } else { d_m_ketu };

    let d_s_rahu = shortest_arc_deg(secunda_sid, rahu_sid);
    let d_s_ketu = shortest_arc_deg(secunda_sid, ketu_sid);
    let d_secunda = if d_s_rahu < d_s_ketu { d_s_rahu } else { d_s_ketu };

    let ecl_m = if d_masser < PADA_ECLIPSE_WINDOW_DEG {
        1.0 - (d_masser / PADA_ECLIPSE_WINDOW_DEG)
    } else {
        0.0
    };
    let ecl_s = if d_secunda < PADA_ECLIPSE_WINDOW_DEG {
        0.55 * (1.0 - (d_secunda / PADA_ECLIPSE_WINDOW_DEG))
    } else {
        0.0
    };
    let eclipse_factor = if ecl_m >= ecl_s { ecl_m } else { ecl_s };

    let masser_arcmin = masser_sid * 60.0; // [0.0 .. 21600.0)
    let mut rashi_idx = (masser_sid * (1.0 / 30.0)) as u32;
    if rashi_idx > 11 {
        rashi_idx = 11;
    }
    let mut nakshatra_idx = (masser_arcmin * (1.0 / 800.0)) as u32;
    if nakshatra_idx > 26 {
        nakshatra_idx = 26;
    }
    let pada_total = (masser_arcmin * (1.0 / 200.0)) as u32;
    let pada_idx = 1 + (pada_total % 4);
    let navagraha_ruler = nakshatra_idx % 9;

    *out_sidereal8.add(0) = masser_sid;
    *out_sidereal8.add(1) = secunda_sid;
    *out_sidereal8.add(2) = rahu_sid;
    *out_sidereal8.add(3) = eclipse_factor;
    *out_sidereal8.add(4) = rashi_idx as f32;
    *out_sidereal8.add(5) = nakshatra_idx as f32;
    *out_sidereal8.add(6) = pada_idx as f32;
    *out_sidereal8.add(7) = navagraha_ruler as f32;
}

// =============================================================================
// 4. Push Skyrim AE World-Space Camera + Weather + Thu'um + H^1=0 Guard -> MMF
// =============================================================================
#[no_mangle]
pub unsafe extern "C" fn OmegaSksePushWorldState(
    map_name_utf16: *const u16,
    cam_skyrim_xyz: *const f32,
    cam_matrix3x3: *const f32,
    weather_form_id: u32,
    weather_class: u32,
    game_hour: f32,
    shout_form_id: u32,
    shout_origin_skyrim_xyz: *const f32,
    shout_age_sec: f32,
    quest_stage_mask: u32,
    in_spectre_cell: u32,
) -> u32 {
    let mut env_mmf_buf = [0u16; 96];
    let (target_name, use_persist) = if map_name_utf16.is_null() {
        let (p, from_env) = resolve_default_or_env_mmf_utf16(env_mmf_buf.as_mut_ptr(), 96);
        (p, !from_env)
    } else {
        (map_name_utf16, false)
    };

    let (h_mtx, h_map, view) = if use_persist {
        let mut pm = G_PERSIST_MTX.load(Ordering::Acquire);
        if pm.is_null() {
            let mut mutex_name = [0u16; 96];
            build_mutex_name_utf16(target_name, mutex_name.as_mut_ptr(), 96);
            let nm = CreateMutexW(ptr::null_mut(), 0, mutex_name.as_ptr());
            if nm.is_null() {
                return 0;
            }
            if G_PERSIST_MTX
                .compare_exchange(ptr::null_mut(), nm, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
            {
                pm = nm;
            } else {
                CloseHandle(nm);
                pm = G_PERSIST_MTX.load(Ordering::Acquire);
            }
        }
        let mut pv = G_PERSIST_VIEW.load(Ordering::Acquire);
        if pv.is_null() {
            let nh = CreateFileMappingW(
                (-1isize) as *mut c_void,
                ptr::null_mut(),
                PAGE_READWRITE,
                0,
                TOTAL_MAP_BYTES as u32,
                target_name,
            );
            if nh.is_null() {
                return 0;
            }
            let nv = MapViewOfFile(nh, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, 0);
            if nv.is_null() {
                CloseHandle(nh);
                return 0;
            }
            if G_PERSIST_VIEW
                .compare_exchange(ptr::null_mut(), nv, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
            {
                G_PERSIST_MAP.store(nh, Ordering::Release);
                pv = nv;
            } else {
                UnmapViewOfFile(nv as *const c_void);
                CloseHandle(nh);
                pv = G_PERSIST_VIEW.load(Ordering::Acquire);
            }
        }
        (pm, G_PERSIST_MAP.load(Ordering::Acquire), pv)
    } else {
        let mut mutex_name = [0u16; 96];
        build_mutex_name_utf16(target_name, mutex_name.as_mut_ptr(), 96);
        let m = CreateMutexW(ptr::null_mut(), 0, mutex_name.as_ptr());
        if m.is_null() {
            return 0;
        }
        let hm = CreateFileMappingW(
            (-1isize) as *mut c_void,
            ptr::null_mut(),
            PAGE_READWRITE,
            0,
            TOTAL_MAP_BYTES as u32,
            target_name,
        );
        if hm.is_null() {
            CloseHandle(m);
            return 0;
        }
        let vw = MapViewOfFile(hm, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, 0);
        if vw.is_null() {
            CloseHandle(hm);
            CloseHandle(m);
            return 0;
        }
        (m, hm, vw)
    };

    if h_mtx.is_null() || view.is_null() {
        return 0;
    }

    let wait_rc = WaitForSingleObject(h_mtx, 12);
    if wait_rc != 0 && wait_rc != 0x0000_0080 {
        if !use_persist {
            UnmapViewOfFile(view as *const c_void);
            CloseHandle(h_map);
            CloseHandle(h_mtx);
        }
        return 0;
    }

    // Read existing 80 floats (or zero-initialize if brand new)
    let mut u80 = [0.0f32; 80];
    let magic_now = ptr::read_volatile((view.add(TRAILER_OFFSET)) as *const u32);
    if magic_now == MAGIC_OTRI {
        let src_f = view as *const f32;
        let mut k = 0usize;
        while k < 80 {
            u80[k] = ptr::read_volatile(src_f.add(k));
            k += 1;
        }
    } else {
        u80[0] = 1920.0;
        u80[1] = 1080.0;
        u80[3] = 0.6249;
        u80[27] = 1.0;
        u80[37] = 0.85;
        u80[60] = 1.0;
        u80[61] = 1.0;
        u80[62] = 0.85;
        u80[63] = 1.54;
        u80[75] = 1.12;
        u80[79] = 0.35;
        let mut z = 24usize;
        while z < 64 {
            ptr::write_volatile(view.add(TRAILER_OFFSET + z) as *mut u32, 0);
            z += 4;
        }
        ptr::write_volatile(view.add(TRAILER_OFFSET + 8) as *mut u64, 2);
        let mut ez = 0usize;
        while ez < 128 {
            ptr::write_volatile(view.add(EXT_OFFSET + ez) as *mut u32, 0);
            ez += 4;
        }
        ptr::write_volatile(view.add(EXT_OFFSET + 4) as *mut f32, 1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 8) as *mut f32, 0.14);
        ptr::write_volatile(view.add(EXT_OFFSET + 12) as *mut f32, 1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 20) as *mut f32, 1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 64) as *mut f32, 1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 68) as *mut f32, 1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 72) as *mut f32, 1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 80) as *mut f32, 60.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 84) as *mut f32, 16.67);
        ptr::write_volatile(view.add(EXT_OFFSET + 88) as *mut f32, 1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 92) as *mut f32, 1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 96) as *mut f32, -1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 100) as *mut f32, 1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 104) as *mut f32, 1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 112) as *mut f32, 180.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 116) as *mut f32, 0.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 124) as *mut f32, 1.0);
    }

    // 1. Convert Skyrim Z-up world eye (X_east, Y_north, Z_up) -> DirectX Y-up meters (X, Z, Y) * 0.01428
    let (cx, cy, cz) = if !cam_skyrim_xyz.is_null() {
        let sx = *cam_skyrim_xyz.add(0);
        let sy = *cam_skyrim_xyz.add(1);
        let sz = *cam_skyrim_xyz.add(2);
        (sx * SKYRIM_UNIT_TO_METERS, sz * SKYRIM_UNIT_TO_METERS, sy * SKYRIM_UNIT_TO_METERS)
    } else {
        (0.0, 2.35, -10.2)
    };

    // 2. Orthonormalize Skyrim 3x3 NiMatrix3 (col0=Right, col1=Forward, col2=Up in Z-up) -> DX Y-up Forward & Right
    let (mut fx, mut fy, mut fz, mut rx, mut ry, mut rz) = if !cam_matrix3x3.is_null() {
        // Row-major NiMatrix3:
        // col0 (Skyrim Right)   = (m[0], m[3], m[6]) -> DX (m[0], m[6], m[3])
        // col1 (Skyrim Forward) = (m[1], m[4], m[7]) -> DX (m[1], m[7], m[4])
        let r_dx_x = *cam_matrix3x3.add(0);
        let r_dx_y = *cam_matrix3x3.add(6);
        let r_dx_z = *cam_matrix3x3.add(3);
        let f_dx_x = *cam_matrix3x3.add(1);
        let f_dx_y = *cam_matrix3x3.add(7);
        let f_dx_z = *cam_matrix3x3.add(4);
        (f_dx_x, f_dx_y, f_dx_z, r_dx_x, r_dx_y, r_dx_z)
    } else {
        (0.0, 0.0, 1.0, 1.0, 0.0, 0.0)
    };

    let f_len = omega_sqrt_f32(fx * fx + fy * fy + fz * fz);
    if f_len > 1e-5 {
        let inv_f = 1.0 / f_len;
        fx *= inv_f;
        fy *= inv_f;
        fz *= inv_f;
    } else {
        fx = 0.0;
        fy = 0.0;
        fz = 1.0;
    }
    // Gram-Schmidt orthogonalization: r = r - <r, f> f
    let rf_dot = rx * fx + ry * fy + rz * fz;
    rx -= rf_dot * fx;
    ry -= rf_dot * fy;
    rz -= rf_dot * fz;
    let r_len = omega_sqrt_f32(rx * rx + ry * ry + rz * rz);
    if r_len > 1e-5 {
        let inv_r = 1.0 / r_len;
        rx *= inv_r;
        ry *= inv_r;
        rz *= inv_r;
    } else {
        rx = 1.0;
        ry = 0.0;
        rz = 0.0;
    }

    // 3. Weather -> Sovngarde Aurora + Celestial Sun Direction
    let mut sun4 = [0.42f32, 0.78, -0.46, 0.0];
    let weather_aurora = OmegaSkseClassifyWeatherAurora(weather_form_id, weather_class, game_hour, sun4.as_mut_ptr());

    // 4. Dragon Shout / Spell Cymatic Wavefront -> U[13]..U[14]
    let (peak_str, freq_hz) = map_shout_parameters(shout_form_id);
    let age = if shout_age_sec < 0.0 { 0.0 } else { shout_age_sec };
    let (ox, oy, oz) = if !shout_origin_skyrim_xyz.is_null() {
        (
            *shout_origin_skyrim_xyz.add(0) * SKYRIM_UNIT_TO_METERS,
            *shout_origin_skyrim_xyz.add(2) * SKYRIM_UNIT_TO_METERS,
            *shout_origin_skyrim_xyz.add(1) * SKYRIM_UNIT_TO_METERS,
        )
    } else {
        (cx + fx * 1.8, cy, cz + fz * 1.8)
    };
    let live_str = if peak_str > 0.0 && age < 8.0 {
        peak_str * omega_exp_neg_f32(age * 0.55)
    } else {
        0.0
    };
    let wave_radius = if peak_str > 0.0 && age < 8.0 {
        0.45 + age * 14.5
    } else {
        0.0
    };

    // 5. Cellular Sheaf H^1(X; F) = 0 Quest Guard -> U[16].w & Spectre Mode 3 Lock
    let mut defect = 0u32;
    let h1_state = OmegaSkseEvaluateSheafGuardH1(
        quest_stage_mask,
        ptr::null(),
        0,
        in_spectre_cell,
        &mut defect,
    );

    let tick64 = GetTickCount64();
    let now32 = (tick64 as u32) | 1u32;
    ptr::write_volatile(view.add(TRAILER_OFFSET + 60) as *mut u32, now32);

    let edge_bits = ptr::read_volatile(view.add(TRAILER_OFFSET + 24) as *const u32) & (MASK_PIXEL10_LIVE | MASK_PIXEL8_LIVE);
    let t_tn = ptr::read_volatile(view.add(TRAILER_OFFSET + 28) as *const u32);
    let t_en = ptr::read_volatile(view.add(TRAILER_OFFSET + 32) as *const u32);
    let t_sy = ptr::read_volatile(view.add(TRAILER_OFFSET + 36) as *const u32);
    let t_pn = ptr::read_volatile(view.add(TRAILER_OFFSET + 40) as *const u32);
    let t_av = ptr::read_volatile(view.add(TRAILER_OFFSET + 44) as *const u32);
    let t_rs = ptr::read_volatile(view.add(TRAILER_OFFSET + 48) as *const u32);

    let mut live_mask = MASK_SKSE64_BRIDGE;
    if is_stamp_alive(now32, t_en, 1500) { live_mask |= MASK_OMEGA_ENGINE; }
    if is_stamp_alive(now32, t_sy, 1500) { live_mask |= MASK_OMEGA_SYNTH; }
    if is_stamp_alive(now32, t_pn, 1500) { live_mask |= MASK_OMEGA_PENROSE; }
    if is_stamp_alive(now32, t_av, 1500) { live_mask |= MASK_OMEGA_AV; }
    if is_stamp_alive(now32, t_rs, 1500) { live_mask |= MASK_RESHADE_ADDON; }
    if is_stamp_alive(now32, t_tn, 4500) { live_mask |= MASK_OMEGA_TENSOR | edge_bits; }

    if (live_mask & MASK_OMEGA_ENGINE) == 0 {
        let boot0 = G_BOOT_TICK64.load(Ordering::Relaxed);
        let elapsed_s = if boot0 > 0 && tick64 >= boot0 {
            ((tick64 - boot0) as f32) * 0.001
        } else {
            u80[2] + 0.016
        };
        u80[2] = elapsed_s;
        u80[4] = cx;
        u80[5] = cy;
        u80[6] = cz;
    }

    if h1_state == 2 {
        u80[36] = 3.0; // Authorized Chiral Spectre (1,1) Dungeon!
    } else if h1_state < 0 && u80[36] == 3.0 {
        u80[36] = 0.0; // H^1 != 0 Paradox Quarantined -> Restitch to 5D Penrose P3!
    }

    u80[47] = live_mask as f32;
    // U[13] = (ImpulseOrigX, ImpulseOrigY, ImpulseOrigZ, ImpulseAgeSec)
    u80[52] = ox;
    u80[53] = oy;
    u80[54] = oz;
    u80[55] = age;
    // U[14] = (ImpulseLiveStrength, ImpulseRadius, ImpulseFreq, WeatherAurora)
    u80[56] = live_str;
    u80[57] = wave_radius;
    u80[58] = freq_hz;
    u80[59] = weather_aurora;
    // U[16].w = Cellular Sheaf H^1 Guard State (+2 Spectre, +1 Exterior, -1 Quarantined)
    u80[67] = h1_state as f32;
    // U[17] = (SunX, SunY, SunZ, FogExtinctionMetersInv)
    u80[68] = sun4[0];
    u80[69] = sun4[1];
    u80[70] = sun4[2];
    u80[71] = sun4[3];
    // U[18].xyz = World-Space Camera Forward
    u80[72] = fx;
    u80[73] = fy;
    u80[74] = fz;
    if u80[75] <= 0.05 {
        u80[75] = 1.12;
    }
    // U[19].xyz = World-Space Camera Right
    u80[76] = rx;
    u80[77] = ry;
    u80[78] = rz;

    // Commit via odd -> even Seqlock + IEEE CRC-32
    let seq_atom = view.add(TRAILER_OFFSET + 8) as *const AtomicU64;
    let mut base_seq = (*seq_atom).load(Ordering::Relaxed);
    if (base_seq & 1) != 0 {
        base_seq = base_seq.wrapping_add(1);
    }
    let odd_seq = base_seq.wrapping_add(1);
    let even_seq = base_seq.wrapping_add(2);

    (*seq_atom).store(odd_seq, Ordering::Release);

    let dst_f = view as *mut f32;
    let mut j = 0usize;
    while j < 80 {
        ptr::write_volatile(dst_f.add(j), u80[j]);
        j += 1;
    }
    let tb_sent = ptr::read_volatile(view.add(EXT_OFFSET + 112) as *const f32);
    if tb_sent > 179.5 && tb_sent < 180.5 {
        let pulse_val = ptr::read_volatile(view.add(EXT_OFFSET + 108) as *const f32);
        let pulse_bits = pulse_val.to_bits();
        let prev_bits = G_TOPBAR_THUUM_STAMP_BITS.load(Ordering::Relaxed);
        if pulse_val > 0.5 && pulse_bits != prev_bits {
            G_TOPBAR_THUUM_STAMP_BITS.store(pulse_bits, Ordering::Relaxed);
            G_TOPBAR_THUUM_TICK64.store(tick64, Ordering::Relaxed);
        }
        let trig_t0 = G_TOPBAR_THUUM_TICK64.load(Ordering::Relaxed);
        if trig_t0 > 0 && tick64 >= trig_t0 {
            let tb_age = ((tick64 - trig_t0) as f32) * 0.001;
            if tb_age < 6.0 && tb_age >= 0.0 && live_str < 0.05 {
                let tb_str = 1.40 * omega_exp_neg_f32(tb_age * 0.58);
                let tb_rad = 0.45 + tb_age * 14.5;
                ptr::write_volatile(dst_f.add(52), cx + fx * 1.8);
                ptr::write_volatile(dst_f.add(53), cy);
                ptr::write_volatile(dst_f.add(54), cz + fz * 1.8);
                ptr::write_volatile(dst_f.add(55), tb_age);
                ptr::write_volatile(dst_f.add(56), tb_str);
                ptr::write_volatile(dst_f.add(57), tb_rad);
                ptr::write_volatile(dst_f.add(58), 11.2);
            }
        }
    } else {
        ptr::write_volatile(view.add(EXT_OFFSET + 4) as *mut f32, 1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 8) as *mut f32, 0.14);
        ptr::write_volatile(view.add(EXT_OFFSET + 12) as *mut f32, 1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 20) as *mut f32, 1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 64) as *mut f32, 1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 68) as *mut f32, 1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 72) as *mut f32, 1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 88) as *mut f32, 1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 92) as *mut f32, 1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 96) as *mut f32, -1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 100) as *mut f32, 1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 104) as *mut f32, 1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 112) as *mut f32, 180.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 116) as *mut f32, 0.0);
    }
    ptr::write_volatile(view.add(EXT_OFFSET + 124) as *mut f32, 1.0);

    // Inject U22 & U23 Jyotisha Sidereal Ephemeris + Rahu/Ketu Nodal Eclipse (EXT_OFFSET + 32..63)
    let live_days = f32::from_bits(G_LAST_GAME_DAYS_BITS.load(Ordering::Relaxed));
    let effective_days = if live_days >= 0.0 {
        live_days
    } else {
        // Smooth ambient sidereal rotation on Main Menu before save load (1 Nakshatra per 45 real sec)
        let boot0 = G_BOOT_TICK64.load(Ordering::Relaxed);
        let menu_s = if boot0 > 0 && tick64 >= boot0 {
            ((tick64 - boot0) as f32) * 0.001
        } else {
            0.0
        };
        menu_s * (1.0 / 45.0)
    };
    let mut sid8 = [0.0f32; 8];
    OmegaSkseComputeSiderealEphemeris(effective_days, game_hour, sid8.as_mut_ptr());
    let mut s_idx = 0usize;
    while s_idx < 8 {
        ptr::write_volatile((view.add(EXT_OFFSET + 32 + (s_idx * 4))) as *mut f32, sid8[s_idx]);
        s_idx += 1;
    }

    let recalc_crc = crc32_ieee_ptr(dst_f as *const u8, UNIFORM_BYTES);
    ptr::write_volatile(view.add(TRAILER_OFFSET + 0) as *mut u32, MAGIC_OTRI);
    ptr::write_volatile(view.add(TRAILER_OFFSET + 4) as *mut u32, CONTRACT_VERSION);
    ptr::write_volatile(view.add(TRAILER_OFFSET + 16) as *mut u32, live_mask);
    ptr::write_volatile(view.add(TRAILER_OFFSET + 20) as *mut u32, recalc_crc);
    (*seq_atom).store(even_seq, Ordering::Release);

    ReleaseMutex(h_mtx);
    if !use_persist {
        UnmapViewOfFile(view as *const c_void);
        CloseHandle(h_map);
        CloseHandle(h_mtx);
    }

    G_FRAMES_PUSHED.fetch_add(1, Ordering::Relaxed);
    live_mask
}

// =============================================================================
// 5. Parse Creation Kit / Papyrus UserLog Line:
//    "OTW|x|y|z|yawDeg|pitchDeg|weatherDecOrHex|weatherClass|gameHour|shoutId|questMask|spectreFlag"
// =============================================================================
unsafe fn parse_f32_token(buf: *const u8, start: usize, end: usize) -> f32 {
    if start >= end {
        return 0.0;
    }
    let mut i = start;
    while i < end && *buf.add(i) == b' ' {
        i += 1;
    }
    let mut neg = false;
    if i < end && *buf.add(i) == b'-' {
        neg = true;
        i += 1;
    } else if i < end && *buf.add(i) == b'+' {
        i += 1;
    }
    let mut int_part = 0.0f32;
    while i < end {
        let c = *buf.add(i);
        if c >= b'0' && c <= b'9' {
            int_part = int_part * 10.0 + ((c - b'0') as f32);
            i += 1;
        } else {
            break;
        }
    }
    let mut frac_part = 0.0f32;
    let mut scale = 0.1f32;
    if i < end && *buf.add(i) == b'.' {
        i += 1;
        while i < end {
            let c = *buf.add(i);
            if c >= b'0' && c <= b'9' {
                frac_part += ((c - b'0') as f32) * scale;
                scale *= 0.1;
                i += 1;
            } else {
                break;
            }
        }
    }
    let val = int_part + frac_part;
    if neg { -val } else { val }
}

unsafe fn parse_u32_token(buf: *const u8, start: usize, end: usize) -> u32 {
    if start >= end {
        return 0;
    }
    let mut i = start;
    while i < end && *buf.add(i) == b' ' {
        i += 1;
    }
    if i + 2 <= end && *buf.add(i) == b'0' && (*buf.add(i + 1) == b'x' || *buf.add(i + 1) == b'X') {
        i += 2;
        let mut v = 0u32;
        while i < end {
            let c = *buf.add(i);
            let d = if c >= b'0' && c <= b'9' {
                (c - b'0') as u32
            } else if c >= b'a' && c <= b'f' {
                10 + ((c - b'a') as u32)
            } else if c >= b'A' && c <= b'F' {
                10 + ((c - b'A') as u32)
            } else {
                break;
            };
            v = (v << 4) | d;
            i += 1;
        }
        return v;
    }
    let mut v = 0u32;
    while i < end {
        let c = *buf.add(i);
        if c >= b'0' && c <= b'9' {
            v = v.wrapping_mul(10).wrapping_add((c - b'0') as u32);
            i += 1;
        } else {
            break;
        }
    }
    v
}

#[no_mangle]
pub unsafe extern "C" fn OmegaSkseParsePapyrusTraceLine(
    line_ascii: *const u8,
    line_len: usize,
    map_name_utf16: *const u16,
) -> u32 {
    if line_ascii.is_null() || line_len < 16 {
        return 0;
    }
    // Locate "OTW|" marker anywhere inside the Papyrus log line
    let mut marker = line_len;
    let mut p = 0usize;
    while p + 4 <= line_len {
        if *line_ascii.add(p) == b'O'
            && *line_ascii.add(p + 1) == b'T'
            && *line_ascii.add(p + 2) == b'W'
            && *line_ascii.add(p + 3) == b'|'
        {
            marker = p + 4;
            break;
        }
        p += 1;
    }
    if marker >= line_len {
        return 0;
    }

    let mut starts = [0usize; 14];
    let mut ends = [0usize; 14];
    let mut tok_count = 0usize;
    let mut cur = marker;
    let mut i = marker;
    while i <= line_len && tok_count < 13 {
        let is_sep = if i == line_len {
            true
        } else {
            let b = *line_ascii.add(i);
            b == b'|' || b == b'\r' || b == b'\n'
        };
        if is_sep {
            starts[tok_count] = cur;
            ends[tok_count] = i;
            tok_count += 1;
            let b = if i < line_len { *line_ascii.add(i) } else { b'\n' };
            if b == b'\r' || b == b'\n' {
                break;
            }
            cur = i + 1;
        }
        i += 1;
    }
    if tok_count < 11 {
        return 0;
    }

    let sky_x = parse_f32_token(line_ascii, starts[0], ends[0]);
    let sky_y = parse_f32_token(line_ascii, starts[1], ends[1]);
    let sky_z = parse_f32_token(line_ascii, starts[2], ends[2]);
    let yaw_deg = parse_f32_token(line_ascii, starts[3], ends[3]);
    let pitch_deg = parse_f32_token(line_ascii, starts[4], ends[4]);
    let weather_id = parse_u32_token(line_ascii, starts[5], ends[5]);
    let weather_cls = parse_u32_token(line_ascii, starts[6], ends[6]);
    let game_hour = parse_f32_token(line_ascii, starts[7], ends[7]);
    let shout_id = parse_u32_token(line_ascii, starts[8], ends[8]);
    let quest_mask = parse_u32_token(line_ascii, starts[9], ends[9]);
    let spectre_flag = parse_u32_token(line_ascii, starts[10], ends[10]);
    if tok_count >= 12 {
        let gdays = parse_f32_token(line_ascii, starts[11], ends[11]);
        if gdays >= 0.0 {
            G_LAST_GAME_DAYS_BITS.store(gdays.to_bits(), Ordering::Relaxed);
        }
    }
    if tok_count >= 13 {
        let stone_id = parse_u32_token(line_ascii, starts[12], ends[12]);
        G_ACTIVE_STONE_IDX.store(stone_id, Ordering::Relaxed);
    }

    G_LIVE_SKY_X_BITS.store(sky_x.to_bits(), Ordering::Relaxed);
    G_LIVE_SKY_Y_BITS.store(sky_y.to_bits(), Ordering::Relaxed);
    G_LIVE_SKY_Z_BITS.store(sky_z.to_bits(), Ordering::Relaxed);
    G_LIVE_YAW_BITS.store(yaw_deg.to_bits(), Ordering::Relaxed);
    G_LIVE_PITCH_BITS.store(pitch_deg.to_bits(), Ordering::Relaxed);
    G_LAST_WEATHER_ID.store(weather_id, Ordering::Relaxed);
    G_LIVE_WEATHER_CLS.store(weather_cls, Ordering::Relaxed);
    G_LIVE_GAME_HOUR_BITS.store(game_hour.to_bits(), Ordering::Relaxed);
    G_LIVE_QUEST_MASK.store(quest_mask, Ordering::Relaxed);
    G_LIVE_SPECTRE_FLAG.store(spectre_flag, Ordering::Relaxed);
    if shout_id != 0 {
        G_LIVE_SHOUT_ID.store(shout_id, Ordering::Relaxed);
        G_LIVE_SHOUT_TICK64.store(GetTickCount64(), Ordering::Relaxed);
    }
    G_HAS_LIVE_PAPYRUS.store(true, Ordering::Release);

    // Creation Engine Heading = clockwise from +Y (North); Pitch = positive down -> negate for +Up
    let yaw = yaw_deg * (3.141592654 / 180.0);
    let pitch = -pitch_deg * (3.141592654 / 180.0);
    let cy = omega_cos_f32(yaw);
    let sy = omega_sin_f32(yaw);
    let cp = omega_cos_f32(pitch);
    let sp = omega_sin_f32(pitch);

    // Construct Skyrim Z-up 3x3 NiMatrix3 (col0=Right, col1=Forward, col2=Up):
    // Forward_sky = (sy*cp, cy*cp, sp), Right_sky = (cy, -sy, 0)
    let m3x3: [f32; 9] = [
        cy,  sy * cp, 0.0,
        -sy, cy * cp, 0.0,
        0.0, sp,      1.0,
    ];
    let pos_sky: [f32; 3] = [sky_x, sky_y, sky_z];
    let active_shout_id = G_LIVE_SHOUT_ID.load(Ordering::Relaxed);
    let shout_t0 = G_LIVE_SHOUT_TICK64.load(Ordering::Relaxed);
    let now_tick = GetTickCount64();
    let shout_age = if active_shout_id != 0 && shout_t0 > 0 && now_tick >= shout_t0 {
        0.05 + ((now_tick - shout_t0) as f32) * 0.001
    } else {
        99.0
    };

    OmegaSksePushWorldState(
        map_name_utf16,
        pos_sky.as_ptr(),
        m3x3.as_ptr(),
        weather_id,
        weather_cls,
        game_hour,
        active_shout_id,
        pos_sky.as_ptr(),
        shout_age,
        quest_mask,
        spectre_flag,
    )
}

unsafe fn build_env_userlog_candidate(env_name: *const u16, dst: *mut u16) -> bool {
    let n = GetEnvironmentVariableW(env_name, dst, 200) as usize;
    if n == 0 || n >= 200 {
        *dst = 0;
        return false;
    }
    let suffix = b"\\Documents\\My Games\\Skyrim Special Edition\\Logs\\Script\\User\\OmegaTriEngine_WorldBridge.0.log";
    let mut i = 0usize;
    while i < suffix.len() && (n + i + 1) < 320 {
        *dst.add(n + i) = suffix[i] as u16;
        i += 1;
    }
    *dst.add(n + i) = 0;
    true
}

unsafe fn init_userlog_path() -> bool {
    let p_primary = ptr::addr_of_mut!(G_LOG_PATH_UTF16) as *mut u16;
    let p_alt = ptr::addr_of_mut!(G_LOG_PATH_ALT_UTF16) as *mut u16;
    let has_od = build_env_userlog_candidate(ENV_ONEDRIVE_UTF16.as_ptr(), p_primary);
    let has_up = build_env_userlog_candidate(ENV_USERPROFILE_UTF16.as_ptr(), if has_od { p_alt } else { p_primary });
    has_od || has_up
}

unsafe fn poll_papyrus_userlog_once() -> bool {
    let path_ptr = ptr::addr_of!(G_LOG_PATH_UTF16) as *const u16;
    if *path_ptr == 0 && !init_userlog_path() {
        return false;
    }
    let mut hf = CreateFileW(
        path_ptr,
        GENERIC_READ,
        FILE_SHARE_READ | FILE_SHARE_WRITE,
        ptr::null_mut(),
        OPEN_EXISTING,
        0,
        ptr::null_mut(),
    );
    if hf.is_null() || (hf as isize) == -1 {
        let alt_ptr = ptr::addr_of!(G_LOG_PATH_ALT_UTF16) as *const u16;
        if *alt_ptr != 0 {
            hf = CreateFileW(
                alt_ptr,
                GENERIC_READ,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                ptr::null_mut(),
                OPEN_EXISTING,
                0,
                ptr::null_mut(),
            );
        }
    }
    if hf.is_null() || (hf as isize) == -1 {
        return false;
    }
    let fsize = GetFileSize(hf, ptr::null_mut());
    if fsize == 0xFFFF_FFFF || fsize < 16 {
        CloseHandle(hf);
        return false;
    }
    let prev_size = G_LAST_LOG_SIZE.swap(fsize, Ordering::Relaxed);
    if fsize == prev_size {
        CloseHandle(hf);
        return false;
    }
    let tail_len = if fsize > 480 { 480u32 } else { fsize };
    let seek_off = (fsize - tail_len) as i32;
    SetFilePointer(hf, seek_off, ptr::null_mut(), 0);
    let buf_ptr = ptr::addr_of_mut!(G_LOG_TAIL_BYTES) as *mut u8;
    let mut got = 0u32;
    let ok_r = ReadFile(hf, buf_ptr, tail_len, &mut got, ptr::null_mut());
    CloseHandle(hf);
    if ok_r == 0 || got < 16 {
        return false;
    }

    // Find the latest "OTW|" line from the tail end
    let n = got as usize;
    let mut pos = n - 4;
    loop {
        if *buf_ptr.add(pos) == b'O'
            && *buf_ptr.add(pos + 1) == b'T'
            && *buf_ptr.add(pos + 2) == b'W'
            && *buf_ptr.add(pos + 3) == b'|'
        {
            let mask = OmegaSkseParsePapyrusTraceLine(buf_ptr.add(pos), n - pos, ptr::null());
            return mask != 0;
        }
        if pos == 0 {
            break;
        }
        pos -= 1;
    }
    false
}

// =============================================================================
// 6. SovereignPerfSKSE v1.9.2 Zero-CRT Hybrid CPU Governor & BSA\0 Prewarmer
// =============================================================================
pub fn compute_hybrid_topology_masks(sys_mask: usize) -> (usize, usize, usize) {
    if sys_mask == 0 {
        return (1, 1, 1);
    }
    // Exact Intel Core i5-12450HX (4 Golden Cove P-Cores = CPUs 0..7 + 4 Gracemont E-Cores = CPUs 8..11)
    // Leaves CPU 1 (0x0002, P-Core 0 SMT sibling) completely idle for Skyrim's Main Render Thread!
    if sys_mask == 0x0FFF {
        return (0x0001, 0x00FC, 0x0F00);
    }
    let total_bits = sys_mask.count_ones() as usize;
    if total_bits <= 2 {
        return (sys_mask, sys_mask, sys_mask);
    }
    let lowest_tz = sys_mask.trailing_zeros() as usize;
    let main_mask = 1usize << lowest_tz;
    // Skip SMT sibling bit (lowest_tz + 1) when >= 6 logical CPUs exist
    let worker_start_bit = if total_bits >= 6 { lowest_tz + 2 } else { lowest_tz + 1 };
    let ecore_count = if total_bits >= 8 { total_bits / 3 } else { 1 };
    let mut ecore_mask = 0usize;
    let mut found_e = 0usize;
    let mut bit = usize::BITS as usize;
    while bit > worker_start_bit && found_e < ecore_count {
        bit -= 1;
        let m = 1usize << bit;
        if (sys_mask & m) != 0 {
            ecore_mask |= m;
            found_e += 1;
        }
    }
    if ecore_mask == 0 {
        ecore_mask = sys_mask & !main_mask;
    }
    let mut pworker_mask = 0usize;
    let mut b = worker_start_bit;
    while b < (usize::BITS as usize) {
        let m = 1usize << b;
        if (sys_mask & m) != 0 && (ecore_mask & m) == 0 {
            pworker_mask |= m;
        }
        b += 1;
    }
    if pworker_mask == 0 {
        pworker_mask = ecore_mask;
    }
    (main_mask, pworker_mask, ecore_mask)
}

pub fn compute_bsa_exact_index_bytes(hdr36: &[u8; 36]) -> u64 {
    let magic = u32::from_le_bytes([hdr36[0], hdr36[1], hdr36[2], hdr36[3]]);
    if magic != 0x0041_5342 {
        // Not "BSA\0" -> return conservative 2 MiB fallback
        return SOV_MIN_LARGE_BSA_WARM;
    }
    let version = u32::from_le_bytes([hdr36[4], hdr36[5], hdr36[6], hdr36[7]]);
    let header_off = u32::from_le_bytes([hdr36[8], hdr36[9], hdr36[10], hdr36[11]]) as u64;
    let archive_flags = u32::from_le_bytes([hdr36[12], hdr36[13], hdr36[14], hdr36[15]]);
    let folder_count = u32::from_le_bytes([hdr36[16], hdr36[17], hdr36[18], hdr36[19]]) as u64;
    let file_count = u32::from_le_bytes([hdr36[20], hdr36[21], hdr36[22], hdr36[23]]) as u64;
    let total_folder_names = u32::from_le_bytes([hdr36[24], hdr36[25], hdr36[26], hdr36[27]]) as u64;
    let total_file_names = u32::from_le_bytes([hdr36[28], hdr36[29], hdr36[30], hdr36[31]]) as u64;

    let folder_rec_size = if version >= 105 { 24u64 } else { 16u64 };
    let dir_name_bytes = if (archive_flags & 0x1) != 0 {
        total_folder_names.saturating_add(folder_count)
    } else {
        0
    };
    let file_name_bytes = if (archive_flags & 0x2) != 0 {
        total_file_names
    } else {
        0
    };

    header_off
        .saturating_add(folder_count.saturating_mul(folder_rec_size))
        .saturating_add(dir_name_bytes)
        .saturating_add(file_count.saturating_mul(16))
        .saturating_add(file_name_bytes)
}

#[inline]
unsafe fn enable_ftz_daz_mxcsr() -> u32 {
    #[cfg(target_arch = "x86_64")]
    {
        let mut mxcsr: u32 = 0;
        let p = &mut mxcsr as *mut u32;
        core::arch::asm!(
            "stmxcsr [{p}]",
            "or dword ptr [{p}], 0x8040",
            "ldmxcsr [{p}]",
            p = in(reg) p,
            options(nostack)
        );
        mxcsr
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        0
    }
}

#[inline]
fn has_avx2_cpuid() -> bool {
    #[cfg(target_arch = "x86_64")]
    #[allow(unused_unsafe)]
    unsafe {
        let leaf0 = core::arch::x86_64::__cpuid(0);
        if leaf0.eax < 7 {
            return false;
        }
        let leaf7 = core::arch::x86_64::__cpuid_count(7, 0);
        (leaf7.ebx & (1 << 5)) != 0
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        false
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn avx2_xor_fold_raw(ptr: *const u8, len: usize) -> u64 {
    use core::arch::x86_64::{__m256i, _mm256_loadu_si256, _mm256_storeu_si256, _mm256_xor_si256};
    let mut acc: __m256i = core::mem::zeroed();
    let mut i = 0usize;
    while i + 32 <= len {
        let v = _mm256_loadu_si256(ptr.add(i) as *const __m256i);
        acc = _mm256_xor_si256(acc, v);
        i += 32;
    }
    let mut lanes = [0u64; 4];
    _mm256_storeu_si256(lanes.as_mut_ptr() as *mut __m256i, acc);
    let mut tail = lanes[0] ^ lanes[1] ^ lanes[2] ^ lanes[3];
    while i < len {
        tail ^= (*ptr.add(i) as u64) << (((i & 7) * 8) as u32);
        i += 1;
    }
    tail
}

unsafe fn xor_fold_chunk_fast(ptr: *const u8, len: usize, use_avx2: bool) -> u64 {
    if ptr.is_null() || len == 0 {
        return 0;
    }
    #[cfg(target_arch = "x86_64")]
    {
        if use_avx2 {
            return avx2_xor_fold_raw(ptr, len);
        }
    }
    let mut acc = 0u64;
    let mut i = 0usize;
    while i + 8 <= len {
        let mut b = [0u8; 8];
        let mut k = 0usize;
        while k < 8 {
            b[k] = *ptr.add(i + k);
            k += 1;
        }
        acc ^= u64::from_le_bytes(b);
        i += 8;
    }
    while i < len {
        acc ^= (*ptr.add(i) as u64) << (((i & 7) * 8) as u32);
        i += 1;
    }
    acc
}

fn register_owned_ecore_tid(tid: u32) {
    let mut i = 0usize;
    while i < G_OWNED_ECORE_TIDS.len() {
        if G_OWNED_ECORE_TIDS[i]
            .compare_exchange(0, tid, Ordering::AcqRel, Ordering::Relaxed)
            .is_ok()
        {
            break;
        }
        i += 1;
    }
}

fn is_owned_ecore_tid(tid: u32) -> bool {
    let mut i = 0usize;
    while i < G_OWNED_ECORE_TIDS.len() {
        if G_OWNED_ECORE_TIDS[i].load(Ordering::Relaxed) == tid {
            return true;
        }
        i += 1;
    }
    false
}

struct FmtWriter {
    ptr: *mut u8,
    cap: usize,
    len: usize,
}

impl FmtWriter {
    unsafe fn new(ptr: *mut u8, cap: usize) -> Self {
        Self { ptr, cap, len: 0 }
    }
    unsafe fn push_bytes(&mut self, s: &[u8]) {
        let mut i = 0usize;
        while i < s.len() && self.len < self.cap {
            *self.ptr.add(self.len) = s[i];
            self.len += 1;
            i += 1;
        }
    }
    unsafe fn push_u64(&mut self, mut val: u64) {
        let mut tmp = [0u8; 20];
        let mut n = 0usize;
        if val == 0 {
            self.push_bytes(b"0");
            return;
        }
        while val > 0 && n < 20 {
            tmp[n] = b'0' + ((val % 10) as u8);
            val /= 10;
            n += 1;
        }
        while n > 0 {
            n -= 1;
            if self.len < self.cap {
                *self.ptr.add(self.len) = tmp[n];
                self.len += 1;
            }
        }
    }
    unsafe fn push_hex(&mut self, val: u64, digits: usize) {
        self.push_bytes(b"0x");
        let hex = b"0123456789ABCDEF";
        let mut d = digits;
        while d > 0 {
            d -= 1;
            let nib = ((val >> (d * 4)) & 0xF) as usize;
            if self.len < self.cap {
                *self.ptr.add(self.len) = hex[nib];
                self.len += 1;
            }
        }
    }
    unsafe fn push_mb_tenths(&mut self, bytes_total: u64) {
        let tenths = (bytes_total.saturating_mul(10)) / (1024 * 1024);
        self.push_u64(tenths / 10);
        self.push_bytes(b".");
        self.push_u64(tenths % 10);
    }
}

unsafe fn acquire_gov_log_lock() {
    while G_GOV_LOG_LOCK
        .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        core::hint::spin_loop();
    }
}

unsafe fn release_gov_log_lock() {
    G_GOV_LOG_LOCK.store(false, Ordering::Release);
}

unsafe fn write_gov_log_bytes(create_fresh: bool, data: *const u8, len: usize) {
    let log_path = ptr::addr_of!(G_GOV_LOG_UTF16) as *const u16;
    if *log_path == 0 || len == 0 {
        return;
    }
    let disp = if create_fresh { CREATE_ALWAYS } else { OPEN_EXISTING };
    let mut hf = CreateFileW(
        log_path,
        GENERIC_WRITE,
        FILE_SHARE_READ | FILE_SHARE_WRITE,
        ptr::null_mut(),
        disp,
        FILE_ATTRIBUTE_NORMAL,
        ptr::null_mut(),
    );
    if (hf.is_null() || (hf as isize) == -1) && !create_fresh {
        hf = CreateFileW(
            log_path,
            GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            ptr::null_mut(),
            CREATE_ALWAYS,
            FILE_ATTRIBUTE_NORMAL,
            ptr::null_mut(),
        );
    }
    if hf.is_null() || (hf as isize) == -1 {
        return;
    }
    if !create_fresh {
        SetFilePointer(hf, 0, ptr::null_mut(), FILE_END);
    }
    let mut written = 0u32;
    let _ = WriteFile(hf, data, len as u32, &mut written, ptr::null_mut());
    CloseHandle(hf);
}

unsafe fn append_ascii_to_utf16(base: *const u16, base_len: usize, suffix: &[u8], dst: *mut u16, cap: usize) {
    let mut w = 0usize;
    while w < base_len && w + 1 < cap {
        *dst.add(w) = *base.add(w);
        w += 1;
    }
    let mut s = 0usize;
    while s < suffix.len() && w + 1 < cap {
        *dst.add(w) = suffix[s] as u16;
        w += 1;
        s += 1;
    }
    *dst.add(w) = 0;
}

unsafe fn init_gov_paths_and_ini() -> bool {
    let root_ptr = ptr::addr_of_mut!(G_GOV_ROOT_UTF16) as *mut u16;
    let n = GetModuleFileNameW(ptr::null_mut(), root_ptr, 300) as usize;
    if n == 0 || n >= 300 {
        return false;
    }
    let mut slash = n;
    while slash > 0 {
        slash -= 1;
        let ch = *root_ptr.add(slash);
        if ch == (b'\\' as u16) || ch == (b'/' as u16) {
            break;
        }
    }
    if slash == 0 {
        return false;
    }
    *root_ptr.add(slash) = 0;
    G_GOV_ROOT_LEN = slash;

    append_ascii_to_utf16(
        root_ptr,
        slash,
        b"\\Data\\SKSE\\Plugins\\SovereignPerfSKSE.log",
        ptr::addr_of_mut!(G_GOV_LOG_UTF16) as *mut u16,
        320,
    );
    append_ascii_to_utf16(
        root_ptr,
        slash,
        b"\\Data\\SKSE\\Plugins\\OmegaSkyrimWorldBridge.ini",
        ptr::addr_of_mut!(G_GOV_INI_UTF16) as *mut u16,
        320,
    );
    append_ascii_to_utf16(
        root_ptr,
        slash,
        b"\\Data\\*.bsa",
        ptr::addr_of_mut!(G_BSA_GLOB_UTF16) as *mut u16,
        320,
    );

    // Parse optional [Governor] keys from OmegaSkyrimWorldBridge.ini
    let hf = CreateFileW(
        ptr::addr_of!(G_GOV_INI_UTF16) as *const u16,
        GENERIC_READ,
        FILE_SHARE_READ | FILE_SHARE_WRITE,
        ptr::null_mut(),
        OPEN_EXISTING,
        0,
        ptr::null_mut(),
    );
    if !hf.is_null() && (hf as isize) != -1 {
        let ini_buf = ptr::addr_of_mut!(G_GOV_INI_BYTES) as *mut u8;
        let mut got = 0u32;
        let ok = ReadFile(hf, ini_buf, 1020, &mut got, ptr::null_mut());
        CloseHandle(hf);
        if ok != 0 && got > 0 {
            parse_governor_ini_bytes(ini_buf, got as usize);
        }
    }
    true
}

unsafe fn match_ascii_ci_at(buf: *const u8, len: usize, pos: usize, needle_lower: &[u8]) -> bool {
    if pos + needle_lower.len() > len {
        return false;
    }
    let mut k = 0usize;
    while k < needle_lower.len() {
        let mut c = *buf.add(pos + k);
        if c >= b'A' && c <= b'Z' {
            c += 32;
        }
        if c != needle_lower[k] {
            return false;
        }
        k += 1;
    }
    true
}

unsafe fn parse_governor_ini_bytes(buf: *const u8, len: usize) {
    let mut i = 0usize;
    while i < len {
        // Skip leading whitespace
        while i < len && (*buf.add(i) == b' ' || *buf.add(i) == b'\t') {
            i += 1;
        }
        let mut line_end = i;
        while line_end < len && *buf.add(line_end) != b'\r' && *buf.add(line_end) != b'\n' {
            line_end += 1;
        }
        if i < line_end && *buf.add(i) != b';' && *buf.add(i) != b'#' {
            if match_ascii_ci_at(buf, line_end, i, b"enablecpugovernor=") {
                let val_pos = i + 18;
                let is_false = match_ascii_ci_at(buf, line_end, val_pos, b"false")
                    || match_ascii_ci_at(buf, line_end, val_pos, b"0");
                G_CFG_CPU_GOV.store(!is_false, Ordering::Relaxed);
            } else if match_ascii_ci_at(buf, line_end, i, b"enablebsaprewarmer=") {
                let val_pos = i + 19;
                let is_false = match_ascii_ci_at(buf, line_end, val_pos, b"false")
                    || match_ascii_ci_at(buf, line_end, val_pos, b"0");
                G_CFG_BSA_WARM.store(!is_false, Ordering::Relaxed);
            } else if match_ascii_ci_at(buf, line_end, i, b"maxbsawarmmegabytes=") {
                let mb = parse_u32_token(buf, i + 20, line_end);
                let clamped = if mb < 64 {
                    64
                } else if mb > 2048 {
                    2048
                } else {
                    mb
                };
                G_CFG_MAX_WARM_MB.store(clamped, Ordering::Relaxed);
            }
        }
        i = line_end + 1;
    }
}

unsafe fn apply_game_thread_qos(h_thread: *mut c_void, mask: usize, boost_above_normal: bool) {
    let _ = SetThreadAffinityMask(h_thread, mask);
    let qos = PowerThrottlingState {
        version: THREAD_POWER_THROTTLING_CURRENT_VERSION,
        control_mask: THREAD_POWER_THROTTLING_EXECUTION_SPEED,
        state_mask: 0,
    };
    let _ = SetThreadInformation(
        h_thread,
        THREAD_POWER_THROTTLING,
        &qos as *const _ as *const c_void,
        core::mem::size_of::<PowerThrottlingState>() as u32,
    );
    let mem_pri = MemoryPriorityInfo {
        memory_priority: MEMORY_PRIORITY_NORMAL,
    };
    let _ = SetThreadInformation(
        h_thread,
        THREAD_MEMORY_PRIORITY,
        &mem_pri as *const _ as *const c_void,
        core::mem::size_of::<MemoryPriorityInfo>() as u32,
    );
    if boost_above_normal {
        let _ = SetThreadPriority(h_thread, THREAD_PRIORITY_ABOVE_NORMAL);
    }
}

unsafe fn pin_internal_worker_to_ecores(h_thread: *mut c_void, low_mem_pri: bool) {
    let ecore_mask = G_MASK_ECORES.load(Ordering::Relaxed) as usize;
    if ecore_mask != 0 {
        let _ = SetThreadAffinityMask(h_thread, ecore_mask);
    }
    let qos = PowerThrottlingState {
        version: THREAD_POWER_THROTTLING_CURRENT_VERSION,
        control_mask: THREAD_POWER_THROTTLING_EXECUTION_SPEED,
        state_mask: THREAD_POWER_THROTTLING_EXECUTION_SPEED,
    };
    let _ = SetThreadInformation(
        h_thread,
        THREAD_POWER_THROTTLING,
        &qos as *const _ as *const c_void,
        core::mem::size_of::<PowerThrottlingState>() as u32,
    );
    if low_mem_pri {
        let mem_pri = MemoryPriorityInfo {
            memory_priority: MEMORY_PRIORITY_LOW,
        };
        let _ = SetThreadInformation(
            h_thread,
            THREAD_MEMORY_PRIORITY,
            &mem_pri as *const _ as *const c_void,
            core::mem::size_of::<MemoryPriorityInfo>() as u32,
        );
    }
    let _ = SetThreadPriority(h_thread, THREAD_PRIORITY_BELOW_NORMAL);
}

unsafe fn cooperative_sleep_ms(mut total_ms: u32) -> bool {
    while total_ms > 0 {
        if G_WORKER_STOP.load(Ordering::Acquire) {
            return false;
        }
        let step = if total_ms > 50 { 50 } else { total_ms };
        Sleep(step);
        total_ms -= step;
    }
    !G_WORKER_STOP.load(Ordering::Acquire)
}

unsafe fn warm_single_bsa_file(
    file_utf16: *const u16,
    full_file: bool,
    scratch_ptr: *mut u8,
    use_avx2: bool,
    out_valid_bsa_hdr: *mut bool,
) -> (u64, u64) {
    let hf = CreateFileW(
        file_utf16,
        GENERIC_READ,
        FILE_SHARE_READ | FILE_SHARE_WRITE,
        ptr::null_mut(),
        OPEN_EXISTING,
        0,
        ptr::null_mut(),
    );
    if hf.is_null() || (hf as isize) == -1 {
        return (0, 0);
    }
    let mut fsize_i64 = 0i64;
    if GetFileSizeEx(hf, &mut fsize_i64) == 0 || fsize_i64 <= 0 {
        CloseHandle(hf);
        return (0, 0);
    }
    let file_len = fsize_i64 as u64;

    let mut hdr = [0u8; 36];
    let mut hdr_got = 0u32;
    let mut target_bytes = file_len;
    if file_len >= 36 {
        let ok_h = ReadFile(hf, hdr.as_mut_ptr(), 36, &mut hdr_got, ptr::null_mut());
        if ok_h != 0 && hdr_got == 36 {
            let magic = u32::from_le_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]);
            if magic == 0x0041_5342 && !out_valid_bsa_hdr.is_null() {
                *out_valid_bsa_hdr = true;
            }
            if !full_file {
                let exact_idx = compute_bsa_exact_index_bytes(&hdr);
                let mut warm_span = if exact_idx > SOV_MIN_LARGE_BSA_WARM {
                    exact_idx
                } else {
                    SOV_MIN_LARGE_BSA_WARM
                };
                if warm_span > SOV_MAX_LARGE_BSA_WARM {
                    warm_span = SOV_MAX_LARGE_BSA_WARM;
                }
                if warm_span < file_len {
                    target_bytes = warm_span;
                }
            }
        }
        SetFilePointer(hf, 0, ptr::null_mut(), 0);
    }

    let mut total_read = 0u64;
    let mut xor_sig = 0u64;
    while total_read < target_bytes && !G_WORKER_STOP.load(Ordering::Acquire) {
        let rem = target_bytes - total_read;
        let ask = if rem > (SOV_BSA_SCRATCH_BYTES as u64) {
            SOV_BSA_SCRATCH_BYTES as u32
        } else {
            rem as u32
        };
        let mut got = 0u32;
        let ok_r = ReadFile(hf, scratch_ptr, ask, &mut got, ptr::null_mut());
        if ok_r == 0 || got == 0 {
            break;
        }
        xor_sig ^= xor_fold_chunk_fast(scratch_ptr, got as usize, use_avx2);
        total_read += got as u64;
    }
    CloseHandle(hf);
    (total_read, xor_sig)
}

unsafe fn build_bsa_full_path(c_file_name: *const u16) -> *const u16 {
    let root_ptr = ptr::addr_of!(G_GOV_ROOT_UTF16) as *const u16;
    let root_len = G_GOV_ROOT_LEN;
    let dst = ptr::addr_of_mut!(G_BSA_FILE_UTF16) as *mut u16;
    append_ascii_to_utf16(root_ptr, root_len, b"\\Data\\", dst, 320);
    let mut w = 0usize;
    while w < 319 && *dst.add(w) != 0 {
        w += 1;
    }
    let mut r = 0usize;
    while r < 260 && w + 1 < 320 {
        let ch = *c_file_name.add(r);
        if ch == 0 {
            break;
        }
        *dst.add(w) = ch;
        w += 1;
        r += 1;
    }
    *dst.add(w) = 0;
    dst
}

unsafe extern "system" fn sov_bsa_prewarmer_proc(_param: *mut c_void) -> u32 {
    let tid = GetCurrentThreadId();
    register_owned_ecore_tid(tid);
    pin_internal_worker_to_ecores(GetCurrentThread(), true);
    let _ = enable_ftz_daz_mxcsr();

    let scratch_ptr = G_ARENA_PTR.load(Ordering::Acquire);
    if scratch_ptr.is_null() || G_GOV_ROOT_LEN == 0 {
        return 0;
    }
    let use_avx2 = has_avx2_cpuid();
    let max_warm_bytes = (G_CFG_MAX_WARM_MB.load(Ordering::Relaxed) as u64) * 1024 * 1024;
    let t0 = GetTickCount64();

    let mut total_bsas = 0u32;
    let mut valid_bsa_hdrs = 0u32;
    let mut small_warmed = 0u32;
    let mut large_tables_warmed = 0u32;
    let mut bytes_warmed = 0u64;
    let mut xor_acc = 0u64;

    let find_ptr = ptr::addr_of_mut!(G_BSA_FIND_DATA);
    let glob_ptr = ptr::addr_of!(G_BSA_GLOB_UTF16) as *const u16;

    // Pass 1: Warm 100% of small/UI/mod BSAs (<= 8 MiB: SkyUI_SE.bsa, MCMHelper.bsa, etc.) immediately
    let h_find1 = FindFirstFileW(glob_ptr, find_ptr);
    if !h_find1.is_null() && (h_find1 as isize) != -1 {
        loop {
            if G_WORKER_STOP.load(Ordering::Acquire) {
                break;
            }
            let attrs = (*find_ptr).dw_file_attributes;
            if (attrs & 0x10) == 0 {
                let sz = (((*find_ptr).n_file_size_high as u64) << 32) | ((*find_ptr).n_file_size_low as u64);
                if sz > 0 {
                    total_bsas += 1;
                    if sz <= SOV_SMALL_BSA_THRESHOLD && bytes_warmed < max_warm_bytes {
                        let fpath = build_bsa_full_path((*find_ptr).c_file_name.as_ptr());
                        let mut valid_hdr = false;
                        let (n, sig) = warm_single_bsa_file(fpath, true, scratch_ptr, use_avx2, &mut valid_hdr);
                        if n > 0 {
                            bytes_warmed += n;
                            small_warmed += 1;
                            if valid_hdr {
                                valid_bsa_hdrs += 1;
                            }
                            xor_acc ^= sig;
                        }
                    }
                }
            }
            if FindNextFileW(h_find1, find_ptr) == 0 {
                break;
            }
        }
        FindClose(h_find1);
    }

    // Yield 1.5s so Skyrim's main-menu startup finishes uncontested before warming large BSA directory tables
    if !cooperative_sleep_ms(1500) {
        return 0;
    }

    // Pass 2: Parse exact BSA\0 v104/v105 headers & warm directory/hash/filename tables on large BSAs (> 8 MiB)
    let h_find2 = FindFirstFileW(glob_ptr, find_ptr);
    if !h_find2.is_null() && (h_find2 as isize) != -1 {
        loop {
            if G_WORKER_STOP.load(Ordering::Acquire) || bytes_warmed >= max_warm_bytes {
                break;
            }
            let attrs = (*find_ptr).dw_file_attributes;
            if (attrs & 0x10) == 0 {
                let sz = (((*find_ptr).n_file_size_high as u64) << 32) | ((*find_ptr).n_file_size_low as u64);
                if sz > SOV_SMALL_BSA_THRESHOLD {
                    let fpath = build_bsa_full_path((*find_ptr).c_file_name.as_ptr());
                    let mut valid_hdr = false;
                    let (n, sig) = warm_single_bsa_file(fpath, false, scratch_ptr, use_avx2, &mut valid_hdr);
                    if n > 0 {
                        bytes_warmed += n;
                        large_tables_warmed += 1;
                        if valid_hdr {
                            valid_bsa_hdrs += 1;
                        }
                        xor_acc ^= sig;
                    }
                    Sleep(1);
                }
            }
            if FindNextFileW(h_find2, find_ptr) == 0 {
                break;
            }
        }
        FindClose(h_find2);
    }

    G_STAT_BSA_WARMED_FILES.store(small_warmed + large_tables_warmed, Ordering::Relaxed);
    G_STAT_BSA_WARMED_MB.store((bytes_warmed / (1024 * 1024)) as u32, Ordering::Relaxed);
    let elapsed_ms = GetTickCount64().wrapping_sub(t0);

    acquire_gov_log_lock();
    let buf_ptr = ptr::addr_of_mut!(G_GOV_LOG_BUF) as *mut u8;
    let mut w = FmtWriter::new(buf_ptr, 512);
    w.push_bytes(b"[BSA-WARM v1.9.2] E-Core TID=");
    w.push_u64(tid as u64);
    w.push_bytes(b" | TotalBSAs=");
    w.push_u64(total_bsas as u64);
    w.push_bytes(b" | ValidBSAHdrs=");
    w.push_u64(valid_bsa_hdrs as u64);
    w.push_bytes(b" | SmallModBSAsFull=");
    w.push_u64(small_warmed as u64);
    w.push_bytes(b" | LargeBsaTables=");
    w.push_u64(large_tables_warmed as u64);
    w.push_bytes(b" | WarmedMB=");
    w.push_mb_tenths(bytes_warmed);
    w.push_bytes(b" | AVX2Sig=");
    w.push_hex(xor_acc, 16);
    w.push_bytes(b" | ElapsedMs=");
    w.push_u64(elapsed_ms);
    w.push_bytes(b"\r\n");
    write_gov_log_bytes(false, buf_ptr, w.len);
    release_gov_log_lock();
    0
}

unsafe fn find_or_insert_tracker_slot(tid: u32, cur_cycles: u64) -> *mut ThreadTrackSlot {
    let base = ptr::addr_of_mut!(G_THREAD_TRACKER) as *mut ThreadTrackSlot;
    let start = ((tid.wrapping_mul(2654435761)) as usize) & 255;
    let mut probe = 0usize;
    while probe < 256 {
        let idx = (start + probe) & 255;
        let slot = base.add(idx);
        if (*slot).used != 0 && (*slot).tid == tid {
            return slot;
        }
        if (*slot).used == 0 {
            (*slot).tid = tid;
            (*slot).used = 1;
            (*slot).last_cycles = cur_cycles;
            (*slot).assigned_mask = 0;
            return slot;
        }
        probe += 1;
    }
    base.add(start)
}

unsafe fn sweep_skyrim_threads_once(
    pid: u32,
    main_tid: u32,
    main_mask: usize,
    pworker_mask: usize,
    ecore_mask: usize,
    sweep_num: u32,
) {
    let snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
    if snap.is_null() || (snap as isize) == -1 {
        return;
    }
    let mut entry = ThreadEntry32 {
        dw_size: core::mem::size_of::<ThreadEntry32>() as u32,
        cnt_usage: 0,
        th32_thread_id: 0,
        th32_owner_process_id: 0,
        tp_base_pri: 0,
        tp_delta_pri: 0,
        dw_flags: 0,
    };

    let sampled_base = ptr::addr_of_mut!(G_SAMPLED_THREADS) as *mut SampledThreadSlot;
    let mut sampled_len = 0usize;
    let mut main_delta = 0u64;

    let mut ok = Thread32First(snap, &mut entry);
    while ok != 0 {
        if entry.th32_owner_process_id == pid {
            let tid = entry.th32_thread_id;
            if !is_owned_ecore_tid(tid) {
                let mut ht = OpenThread(THREAD_ACCESS_FULL_QUERY_SET, 0, tid);
                if ht.is_null() {
                    ht = OpenThread(THREAD_ACCESS_LIMITED_QUERY_SET, 0, tid);
                }
                if !ht.is_null() {
                    let mut cyc = 0u64;
                    let _ = QueryThreadCycleTime(ht, &mut cyc);
                    let slot = find_or_insert_tracker_slot(tid, cyc);
                    let delta = cyc.saturating_sub((*slot).last_cycles);
                    (*slot).last_cycles = cyc;

                    if tid == main_tid {
                        main_delta = delta;
                        if (*slot).assigned_mask != main_mask {
                            apply_game_thread_qos(ht, main_mask, true);
                            (*slot).assigned_mask = main_mask;
                        }
                    } else if sampled_len < 256 {
                        (*sampled_base.add(sampled_len)).tid = tid;
                        (*sampled_base.add(sampled_len)).delta_cycles = delta;
                        sampled_len += 1;
                    }
                    CloseHandle(ht);
                }
            }
        }
        entry.dw_size = core::mem::size_of::<ThreadEntry32>() as u32;
        ok = Thread32Next(snap, &mut entry);
    }
    CloseHandle(snap);

    // Zero-alloc descending insertion sort by delta_cycles
    let mut i = 1usize;
    while i < sampled_len {
        let key = *sampled_base.add(i);
        let mut j = i;
        while j > 0 && (*sampled_base.add(j - 1)).delta_cycles < key.delta_cycles {
            *sampled_base.add(j) = *sampled_base.add(j - 1);
            j -= 1;
        }
        *sampled_base.add(j) = key;
        i += 1;
    }

    let mut pcore_workers = 0usize;
    let mut ecore_routed = 0usize;
    let mut r = 0usize;
    while r < sampled_len {
        let item = *sampled_base.add(r);
        let target_mask = if r < SOV_MAX_PCORE_WORKERS && item.delta_cycles >= SOV_HEAVY_WORKER_CYCLES {
            pcore_workers += 1;
            pworker_mask
        } else {
            ecore_routed += 1;
            ecore_mask
        };
        let slot = find_or_insert_tracker_slot(item.tid, 0);
        if (*slot).assigned_mask != target_mask {
            let mut ht = OpenThread(THREAD_ACCESS_FULL_QUERY_SET, 0, item.tid);
            if ht.is_null() {
                ht = OpenThread(THREAD_ACCESS_LIMITED_QUERY_SET, 0, item.tid);
            }
            if !ht.is_null() {
                apply_game_thread_qos(ht, target_mask, false);
                CloseHandle(ht);
                (*slot).assigned_mask = target_mask;
            }
        }
        r += 1;
    }

    let total_threads = (1 + sampled_len) as u32;
    let total_pcore = (1 + pcore_workers) as u32;
    G_STAT_SWEEPS.store(sweep_num, Ordering::Relaxed);
    G_STAT_TOTAL_THREADS.store(total_threads, Ordering::Relaxed);
    G_STAT_PCORE_THREADS.store(total_pcore, Ordering::Relaxed);
    G_STAT_ECORE_THREADS.store(ecore_routed as u32, Ordering::Relaxed);

    if sweep_num <= 5 || (sweep_num & 15) == 0 {
        acquire_gov_log_lock();
        let buf_ptr = ptr::addr_of_mut!(G_GOV_LOG_BUF) as *mut u8;
        let mut w = FmtWriter::new(buf_ptr, 512);
        w.push_bytes(b"[SWEEP #");
        w.push_u64(sweep_num as u64);
        w.push_bytes(b"] GameThreads=");
        w.push_u64(total_threads as u64);
        w.push_bytes(b" | MainCore0+PWorkers=");
        w.push_u64(total_pcore as u64);
        w.push_bytes(b" | ECoreRouted=");
        w.push_u64(ecore_routed as u64);
        w.push_bytes(b" | Top4=[TID ");
        w.push_u64(main_tid as u64);
        w.push_bytes(b":");
        w.push_u64(main_delta / 1_000_000);
        w.push_bytes(b"Mcyc");
        let top_extra = if sampled_len > 3 { 3 } else { sampled_len };
        let mut t = 0usize;
        while t < top_extra {
            let st = *sampled_base.add(t);
            w.push_bytes(b", TID ");
            w.push_u64(st.tid as u64);
            w.push_bytes(b":");
            w.push_u64(st.delta_cycles / 1_000_000);
            w.push_bytes(b"Mcyc");
            t += 1;
        }
        w.push_bytes(b"]\r\n");
        write_gov_log_bytes(false, buf_ptr, w.len);
        release_gov_log_lock();
    }
}

unsafe extern "system" fn sov_governor_supervisor_proc(_param: *mut c_void) -> u32 {
    let tid = GetCurrentThreadId();
    register_owned_ecore_tid(tid);
    pin_internal_worker_to_ecores(GetCurrentThread(), true);
    let _ = enable_ftz_daz_mxcsr();
    let use_avx2 = has_avx2_cpuid();

    let pid = G_GOV_PID.load(Ordering::Relaxed);
    let main_tid = G_MAIN_RENDER_TID.load(Ordering::Relaxed);
    let main_mask = G_MASK_MAIN.load(Ordering::Relaxed) as usize;
    let pworker_mask = G_MASK_PWORKERS.load(Ordering::Relaxed) as usize;
    let ecore_mask = G_MASK_ECORES.load(Ordering::Relaxed) as usize;

    let mut pulse = 0u64;
    let mut sweep_num = 0u32;
    while !G_WORKER_STOP.load(Ordering::Acquire) {
        // Touch one 64 KiB stride of the 64 MiB arena per 62 ms pulse to keep TLB hot
        let arena_ptr = G_ARENA_PTR.load(Ordering::Acquire);
        if !arena_ptr.is_null() {
            let off = (((pulse as usize) & 1023) * 65_536).max(SOV_BSA_SCRATCH_BYTES);
            if off + 65_536 <= SOV_ARENA_BYTES {
                let _ = xor_fold_chunk_fast(arena_ptr.add(off), 4096, use_avx2);
            }
        }
        if pulse == 16 || pulse == 48 || (pulse > 48 && (pulse % 61) == 0) {
            sweep_num = sweep_num.wrapping_add(1);
            sweep_skyrim_threads_once(pid, main_tid, main_mask, pworker_mask, ecore_mask, sweep_num);
        }
        pulse = pulse.wrapping_add(1);
        if !cooperative_sleep_ms(62) {
            break;
        }
    }
    0
}

unsafe fn init_sovereign_perf_skse_on_main_thread(runtime_ver: u32) {
    if G_GOV_INIT
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }

    let pid = GetCurrentProcessId();
    let main_tid = GetCurrentThreadId();
    G_GOV_PID.store(pid, Ordering::Relaxed);
    G_MAIN_RENDER_TID.store(main_tid, Ordering::Relaxed);

    let h_proc = GetCurrentProcess();
    let mut proc_mask = 0usize;
    let mut sys_mask = 0usize;
    let sys_effective = if GetProcessAffinityMask(h_proc, &mut proc_mask, &mut sys_mask) != 0 && sys_mask != 0 {
        sys_mask
    } else {
        0x0FFF
    };
    let (main_mask, pworker_mask, ecore_mask) = compute_hybrid_topology_masks(sys_effective);
    G_MASK_MAIN.store(main_mask as u64, Ordering::Relaxed);
    G_MASK_PWORKERS.store(pworker_mask as u64, Ordering::Relaxed);
    G_MASK_ECORES.store(ecore_mask as u64, Ordering::Relaxed);

    let paths_ok = init_gov_paths_and_ini();
    let cpu_gov_on = G_CFG_CPU_GOV.load(Ordering::Relaxed);
    let bsa_warm_on = G_CFG_BSA_WARM.load(Ordering::Relaxed);

    let mut mxcsr = 0u32;
    let mut ws_ok = false;
    if cpu_gov_on {
        mxcsr = enable_ftz_daz_mxcsr();
        let _ = SetPriorityClass(h_proc, ABOVE_NORMAL_PRIORITY_CLASS);
        let p_qos = PowerThrottlingState {
            version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            control_mask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED | PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
            state_mask: 0,
        };
        let _ = SetProcessInformation(
            h_proc,
            PROCESS_POWER_THROTTLING,
            &p_qos as *const _ as *const c_void,
            core::mem::size_of::<PowerThrottlingState>() as u32,
        );
        ws_ok = SetProcessWorkingSetSizeEx(
            h_proc,
            SOV_MIN_WORKING_SET,
            SOV_MAX_WORKING_SET,
            QUOTA_LIMITS_HARDWS_MIN_ENABLE | QUOTA_LIMITS_HARDWS_MAX_DISABLE,
        ) != 0;
        apply_game_thread_qos(GetCurrentThread(), main_mask, true);
    }

    let mut arena = ptr::null_mut();
    if cpu_gov_on || bsa_warm_on {
        arena = VirtualAlloc(
            ptr::null_mut(),
            SOV_ARENA_BYTES,
            MEM_RESERVE | MEM_COMMIT,
            PAGE_READWRITE,
        );
        if !arena.is_null() {
            G_ARENA_PTR.store(arena, Ordering::Release);
        }
    }

    if paths_ok {
        acquire_gov_log_lock();
        let buf_ptr = ptr::addr_of_mut!(G_GOV_LOG_BUF) as *mut u8;
        let mut w = FmtWriter::new(buf_ptr, 512);
        w.push_bytes(b"=== SovereignPerfSKSE v1.9.2 Online (Zero-CRT #![no_std] KERNEL32-Only Governor) | PID=");
        w.push_u64(pid as u64);
        w.push_bytes(b" | MainRenderTID=");
        w.push_u64(main_tid as u64);
        w.push_bytes(b" | Runtime=");
        w.push_hex(runtime_ver as u64, 8);
        w.push_bytes(b" ===\r\n[BOOT] SysMask=");
        w.push_hex(sys_effective as u64, 4);
        w.push_bytes(b" | MainMask=");
        w.push_hex(main_mask as u64, 4);
        w.push_bytes(b"(SMT-Free) | PWorkerMask=");
        w.push_hex(pworker_mask as u64, 4);
        w.push_bytes(b" | ECoreMask=");
        w.push_hex(ecore_mask as u64, 4);
        w.push_bytes(b" | CpuGov=");
        w.push_u64(if cpu_gov_on { 1 } else { 0 });
        w.push_bytes(b" | BsaWarm=");
        w.push_u64(if bsa_warm_on { 1 } else { 0 });
        w.push_bytes(b" | WS2.5G=");
        w.push_u64(if ws_ok { 1 } else { 0 });
        w.push_bytes(b" | MXCSR=");
        w.push_hex(mxcsr as u64, 4);
        w.push_bytes(b" | Arena64MB=");
        w.push_hex(arena as usize as u64, 12);
        w.push_bytes(b"\r\n");
        write_gov_log_bytes(true, buf_ptr, w.len);
        release_gov_log_lock();
    }

    if cpu_gov_on {
        let mut sup_tid = 0u32;
        let h_sup = CreateThread(ptr::null_mut(), 0, sov_governor_supervisor_proc, ptr::null_mut(), 0, &mut sup_tid);
        if !h_sup.is_null() {
            G_GOV_SUP_THREAD.store(h_sup, Ordering::Release);
        }
    }
    if bsa_warm_on && paths_ok && !arena.is_null() {
        let mut bsa_tid = 0u32;
        let h_bsa = CreateThread(ptr::null_mut(), 0, sov_bsa_prewarmer_proc, ptr::null_mut(), 0, &mut bsa_tid);
        if !h_bsa.is_null() {
            G_BSA_WARM_THREAD.store(h_bsa, Ordering::Release);
        }
    }
}

unsafe extern "system" fn skse_bridge_worker_proc(_param: *mut c_void) -> u32 {
    let tid = GetCurrentThreadId();
    register_owned_ecore_tid(tid);
    if G_CFG_CPU_GOV.load(Ordering::Relaxed) {
        pin_internal_worker_to_ecores(GetCurrentThread(), false);
    }
    let _ = enable_ftz_daz_mxcsr();

    let boot = GetTickCount64();
    G_BOOT_TICK64.store(boot, Ordering::Relaxed);
    let mut tick_idx = 0u32;
    while !G_WORKER_STOP.load(Ordering::Acquire) {
        let mut pushed_from_log = false;
        if (tick_idx & 3) == 0 {
            pushed_from_log = poll_papyrus_userlog_once();
        }
        if !pushed_from_log {
            let now = GetTickCount64();
            let wid = G_LAST_WEATHER_ID.load(Ordering::Relaxed);
            if G_HAS_LIVE_PAPYRUS.load(Ordering::Acquire) {
                let sky_x = f32::from_bits(G_LIVE_SKY_X_BITS.load(Ordering::Relaxed));
                let sky_y = f32::from_bits(G_LIVE_SKY_Y_BITS.load(Ordering::Relaxed));
                let sky_z = f32::from_bits(G_LIVE_SKY_Z_BITS.load(Ordering::Relaxed));
                let yaw_deg = f32::from_bits(G_LIVE_YAW_BITS.load(Ordering::Relaxed));
                let pitch_deg = f32::from_bits(G_LIVE_PITCH_BITS.load(Ordering::Relaxed));
                let yaw = yaw_deg * (3.141592654 / 180.0);
                let pitch = -pitch_deg * (3.141592654 / 180.0);
                let cy = omega_cos_f32(yaw);
                let sy = omega_sin_f32(yaw);
                let cp = omega_cos_f32(pitch);
                let sp = omega_sin_f32(pitch);
                let m3x3 = [
                    cy,  sy * cp, 0.0,
                    -sy, cy * cp, 0.0,
                    0.0, sp,      1.0,
                ];
                let pos_sky = [sky_x, sky_y, sky_z];
                let wcls = G_LIVE_WEATHER_CLS.load(Ordering::Relaxed);
                let ghr = f32::from_bits(G_LIVE_GAME_HOUR_BITS.load(Ordering::Relaxed));
                let sh_id = G_LIVE_SHOUT_ID.load(Ordering::Relaxed);
                let sh_t0 = G_LIVE_SHOUT_TICK64.load(Ordering::Relaxed);
                let sh_age = if sh_id != 0 && sh_t0 > 0 && now >= sh_t0 {
                    0.05 + ((now - sh_t0) as f32) * 0.001
                } else {
                    99.0
                };
                let qm = G_LIVE_QUEST_MASK.load(Ordering::Relaxed);
                let sp_f = G_LIVE_SPECTRE_FLAG.load(Ordering::Relaxed);
                let _ = OmegaSksePushWorldState(
                    ptr::null(),
                    pos_sky.as_ptr(),
                    m3x3.as_ptr(),
                    wid,
                    wcls,
                    ghr,
                    sh_id,
                    pos_sky.as_ptr(),
                    sh_age,
                    qm,
                    sp_f,
                );
            } else {
                // Keep SKSE64 heartbeat & gentle Sovngarde ambient camera pose alive while on Main Menu before save load
                let t = ((now.wrapping_sub(boot)) as f32) * 0.001;
                let yaw = t * 0.12;
                let cy = omega_cos_f32(yaw);
                let sy = omega_sin_f32(yaw);
                let pos_sky = [sy * 680.0, -cy * 680.0, 185.0];
                let m3x3 = [
                    cy,  sy,  0.0,
                    -sy, cy,  0.0,
                    0.0, 0.0, 1.0,
                ];
                let _ = OmegaSksePushWorldState(
                    ptr::null(),
                    pos_sky.as_ptr(),
                    m3x3.as_ptr(),
                    wid,
                    0,
                    22.5,
                    0,
                    ptr::null(),
                    99.0,
                    0x0000_0027,
                    0,
                );
            }
        }
        tick_idx = tick_idx.wrapping_add(1);
        Sleep(33);
    }
    G_WORKER_RUNNING.store(false, Ordering::Release);
    0
}

unsafe fn start_worker_if_needed() {
    if G_WORKER_RUNNING
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_ok()
    {
        G_WORKER_STOP.store(false, Ordering::Release);
        let mut tid = 0u32;
        let th = CreateThread(ptr::null_mut(), 0, skse_bridge_worker_proc, ptr::null_mut(), 0, &mut tid);
        if !th.is_null() {
            G_WORKER_THREAD.store(th, Ordering::Release);
        } else {
            G_WORKER_RUNNING.store(false, Ordering::Release);
        }
    }
}

unsafe extern "C" fn on_skse_message(msg: *mut SkseMessage) {
    if msg.is_null() {
        return;
    }
    G_MSG_COUNT.fetch_add(1, Ordering::Relaxed);
    let mt = (*msg).msg_type;
    if mt == K_MSG_POST_LOAD || mt == K_MSG_DATA_LOADED || mt == K_MSG_POST_LOAD_GAME || mt == K_MSG_NEW_GAME {
        start_worker_if_needed();
    }
}

#[no_mangle]
pub unsafe extern "C" fn SKSEPlugin_Query(skse: *const SkseInterface, info: *mut SksePluginInfo) -> bool {
    if !info.is_null() {
        (*info).info_version = 1;
        (*info).name = OMEGA_SKSE_PLUGIN_VERSION.name.as_ptr();
        (*info).version = OMEGA_SKSE_PLUGIN_VERSION.plugin_version;
    }
    if skse.is_null() || (*skse).is_editor != 0 {
        return false;
    }
    true
}

#[no_mangle]
pub unsafe extern "C" fn SKSEPlugin_Load(skse: *const SkseInterface) -> bool {
    if skse.is_null() {
        return false;
    }
    if (*skse).is_editor != 0 {
        return false;
    }
    let rt_ver = (*skse).runtime_version;
    G_RUNTIME_VERSION.store(rt_ver, Ordering::Relaxed);

    // Immediately lock Main Render Thread onto P-Core 0 (0x0001 SMT-Free) & launch E-Core Governor + BSA\0 Prewarmer
    init_sovereign_perf_skse_on_main_thread(rt_ver);

    let mut handle = 0u32;
    if let Some(get_h) = (*skse).get_plugin_handle {
        handle = get_h();
        G_PLUGIN_HANDLE.store(handle, Ordering::Relaxed);
    }

    let mut registered_msg = false;
    if let Some(query_fn) = (*skse).query_interface {
        let msg_ptr = query_fn(K_INTERFACE_MESSAGING) as *const SkseMessagingInterface;
        if !msg_ptr.is_null() {
            if let Some(reg_fn) = (*msg_ptr).register_listener {
                registered_msg = reg_fn(handle, b"SKSE\0".as_ptr(), on_skse_message);
            }
        }
    }

    // Start lightweight 30 Hz world-bridge worker immediately (idempotent on_skse_message also ensures running)
    let _ = registered_msg;
    start_worker_if_needed();
    true
}

unsafe fn stop_all_background_threads_and_arena(wait_ms: u32) {
    G_WORKER_STOP.store(true, Ordering::Release);
    let th = G_WORKER_THREAD.swap(ptr::null_mut(), Ordering::AcqRel);
    if !th.is_null() {
        WaitForSingleObject(th, wait_ms);
        CloseHandle(th);
    }
    let h_sup = G_GOV_SUP_THREAD.swap(ptr::null_mut(), Ordering::AcqRel);
    if !h_sup.is_null() {
        WaitForSingleObject(h_sup, wait_ms);
        CloseHandle(h_sup);
    }
    let h_bsa = G_BSA_WARM_THREAD.swap(ptr::null_mut(), Ordering::AcqRel);
    if !h_bsa.is_null() {
        WaitForSingleObject(h_bsa, wait_ms);
        CloseHandle(h_bsa);
    }
    let arena = G_ARENA_PTR.swap(ptr::null_mut(), Ordering::AcqRel);
    if !arena.is_null() {
        let _ = VirtualFree(arena as *mut c_void, 0, MEM_RELEASE);
    }
    G_WORKER_RUNNING.store(false, Ordering::Release);
    release_persist_bus_handles();
}

unsafe fn release_persist_bus_handles() {
    let pv = G_PERSIST_VIEW.swap(ptr::null_mut(), Ordering::AcqRel);
    if !pv.is_null() {
        UnmapViewOfFile(pv as *const c_void);
    }
    let pm = G_PERSIST_MAP.swap(ptr::null_mut(), Ordering::AcqRel);
    if !pm.is_null() {
        CloseHandle(pm);
    }
    let mx = G_PERSIST_MTX.swap(ptr::null_mut(), Ordering::AcqRel);
    if !mx.is_null() {
        CloseHandle(mx);
    }
}

#[no_mangle]
pub unsafe extern "C" fn OmegaSkseStopWorker() {
    stop_all_background_threads_and_arena(250);
}

#[no_mangle]
pub unsafe extern "C" fn OmegaSksePushWaterAndSpellState(
    water_z_skyrim_units: f32,
    spell_school_id: u32,
    spell_strength: f32,
    map_name_utf16: *const u16,
) -> u32 {
    let mut env_mmf_buf = [0u16; 96];
    let (target_name, use_persist) = if map_name_utf16.is_null() {
        let (p, from_env) = resolve_default_or_env_mmf_utf16(env_mmf_buf.as_mut_ptr(), 96);
        (p, !from_env)
    } else {
        (map_name_utf16, false)
    };

    let (h_mtx, h_map, view) = if use_persist {
        let mut pm = G_PERSIST_MTX.load(Ordering::Acquire);
        if pm.is_null() {
            let mut mutex_name = [0u16; 96];
            build_mutex_name_utf16(target_name, mutex_name.as_mut_ptr(), 96);
            let nm = CreateMutexW(ptr::null_mut(), 0, mutex_name.as_ptr());
            if nm.is_null() {
                return 0;
            }
            if G_PERSIST_MTX
                .compare_exchange(ptr::null_mut(), nm, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
            {
                pm = nm;
            } else {
                CloseHandle(nm);
                pm = G_PERSIST_MTX.load(Ordering::Acquire);
            }
        }
        let mut pv = G_PERSIST_VIEW.load(Ordering::Acquire);
        if pv.is_null() {
            let nh = CreateFileMappingW(
                (-1isize) as *mut c_void,
                ptr::null_mut(),
                PAGE_READWRITE,
                0,
                TOTAL_MAP_BYTES as u32,
                target_name,
            );
            if nh.is_null() {
                return 0;
            }
            let nv = MapViewOfFile(nh, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, 0);
            if nv.is_null() {
                CloseHandle(nh);
                return 0;
            }
            if G_PERSIST_VIEW
                .compare_exchange(ptr::null_mut(), nv, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
            {
                G_PERSIST_MAP.store(nh, Ordering::Release);
                pv = nv;
            } else {
                UnmapViewOfFile(nv as *const c_void);
                CloseHandle(nh);
                pv = G_PERSIST_VIEW.load(Ordering::Acquire);
            }
        }
        (pm, G_PERSIST_MAP.load(Ordering::Acquire), pv)
    } else {
        let mut mutex_name = [0u16; 96];
        build_mutex_name_utf16(target_name, mutex_name.as_mut_ptr(), 96);
        let m = CreateMutexW(ptr::null_mut(), 0, mutex_name.as_ptr());
        if m.is_null() {
            return 0;
        }
        let hm = CreateFileMappingW(
            (-1isize) as *mut c_void,
            ptr::null_mut(),
            PAGE_READWRITE,
            0,
            TOTAL_MAP_BYTES as u32,
            target_name,
        );
        if hm.is_null() {
            CloseHandle(m);
            return 0;
        }
        let vw = MapViewOfFile(hm, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, 0);
        if vw.is_null() {
            CloseHandle(hm);
            CloseHandle(m);
            return 0;
        }
        (m, hm, vw)
    };

    if h_mtx.is_null() || view.is_null() {
        return 0;
    }

    let wait_rc = WaitForSingleObject(h_mtx, 12);
    if wait_rc != 0 && wait_rc != 0x0000_0080 {
        if !use_persist {
            UnmapViewOfFile(view as *const c_void);
            CloseHandle(h_map);
            CloseHandle(h_mtx);
        }
        return 0;
    }

    let water_m = water_z_skyrim_units * SKYRIM_UNIT_TO_METERS;
    let sp_clamped = if spell_school_id > 5 { 5 } else { spell_school_id };
    let str_clamped = if spell_strength < 0.0 {
        0.0
    } else if spell_strength > 2.5 {
        2.5
    } else {
        spell_strength
    };

    let sent = ptr::read_volatile(view.add(EXT_OFFSET + 112) as *const f32);
    if !(sent > 179.5 && sent < 180.5) {
        ptr::write_volatile(view.add(EXT_OFFSET + 4) as *mut f32, 1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 8) as *mut f32, 0.14);
        ptr::write_volatile(view.add(EXT_OFFSET + 12) as *mut f32, 1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 20) as *mut f32, 1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 64) as *mut f32, 1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 68) as *mut f32, 1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 72) as *mut f32, 1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 88) as *mut f32, 1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 92) as *mut f32, 1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 96) as *mut f32, -1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 100) as *mut f32, 1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 104) as *mut f32, 1.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 112) as *mut f32, 180.0);
        ptr::write_volatile(view.add(EXT_OFFSET + 116) as *mut f32, 0.0);
    }
    ptr::write_volatile(view.add(EXT_OFFSET + 16) as *mut f32, water_m);
    ptr::write_volatile(view.add(EXT_OFFSET + 20) as *mut f32, 1.15);
    ptr::write_volatile(view.add(EXT_OFFSET + 24) as *mut f32, sp_clamped as f32);
    ptr::write_volatile(view.add(EXT_OFFSET + 28) as *mut f32, str_clamped);
    ptr::write_volatile(view.add(TRAILER_OFFSET + 4) as *mut u32, CONTRACT_VERSION);

    ReleaseMutex(h_mtx);
    if !use_persist {
        UnmapViewOfFile(view as *const c_void);
        CloseHandle(h_map);
        CloseHandle(h_mtx);
    }
    1
}

#[no_mangle]
pub unsafe extern "C" fn OmegaSkseGetDiagnostics(out_stats6: *mut u32) {
    if out_stats6.is_null() {
        return;
    }
    *out_stats6.add(0) = G_RUNTIME_VERSION.load(Ordering::Relaxed);
    *out_stats6.add(1) = G_PLUGIN_HANDLE.load(Ordering::Relaxed);
    *out_stats6.add(2) = G_MSG_COUNT.load(Ordering::Relaxed);
    *out_stats6.add(3) = G_FRAMES_PUSHED.load(Ordering::Relaxed);
    *out_stats6.add(4) = G_LAST_WEATHER_ID.load(Ordering::Relaxed);
    *out_stats6.add(5) = G_LAST_H1_STATE.load(Ordering::Relaxed) as u32;
}

#[no_mangle]
pub unsafe extern "C" fn OmegaSkseGetGovernorDiagnostics(out_gov8: *mut u32) {
    if out_gov8.is_null() {
        return;
    }
    *out_gov8.add(0) = if G_GOV_INIT.load(Ordering::Relaxed) { 1 } else { 0 };
    *out_gov8.add(1) = G_MAIN_RENDER_TID.load(Ordering::Relaxed);
    *out_gov8.add(2) = G_STAT_SWEEPS.load(Ordering::Relaxed);
    *out_gov8.add(3) = G_STAT_TOTAL_THREADS.load(Ordering::Relaxed);
    *out_gov8.add(4) = G_STAT_PCORE_THREADS.load(Ordering::Relaxed);
    *out_gov8.add(5) = G_STAT_ECORE_THREADS.load(Ordering::Relaxed);
    *out_gov8.add(6) = G_STAT_BSA_WARMED_FILES.load(Ordering::Relaxed);
    *out_gov8.add(7) = G_STAT_BSA_WARMED_MB.load(Ordering::Relaxed);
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
        G_WORKER_STOP.store(true, Ordering::Release);
        if lpv_reserved.is_null() {
            stop_all_background_threads_and_arena(100);
        }
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_i5_12450hx_smt_isolated_topology() {
        let (main, pwork, ecore) = compute_hybrid_topology_masks(0x0FFF);
        assert_eq!(main, 0x0001);
        assert_eq!(pwork, 0x00FC);
        assert_eq!(ecore, 0x0F00);
        // SMT sibling CPU 1 (0x0002) must remain completely excluded from all masks!
        assert_eq!((main | pwork | ecore) & 0x0002, 0);
    }

    #[test]
    fn test_generic_cpu_topology_fallbacks() {
        for sys in [0x00FFusize, 0xFFFFusize, 0x00FF_FFFFusize] {
            let (m, pw, ec) = compute_hybrid_topology_masks(sys);
            assert_ne!(m, 0);
            assert_ne!(pw, 0);
            assert_ne!(ec, 0);
            assert_eq!((m | pw | ec) & !sys, 0);
            assert_eq!(m & pw, 0);
            assert_eq!(m & ec, 0);
        }
    }

    #[test]
    fn test_bsa_v105_exact_directory_table_math() {
        let mut hdr = [0u8; 36];
        hdr[0..4].copy_from_slice(b"BSA\0");
        hdr[4..8].copy_from_slice(&105u32.to_le_bytes()); // SSE/AE v105
        hdr[8..12].copy_from_slice(&36u32.to_le_bytes()); // header offset
        hdr[12..16].copy_from_slice(&0x03u32.to_le_bytes()); // IncludeDirectoryNames | IncludeFileNames
        hdr[16..20].copy_from_slice(&100u32.to_le_bytes()); // 100 folders
        hdr[20..24].copy_from_slice(&2500u32.to_le_bytes()); // 2500 files
        hdr[24..28].copy_from_slice(&1800u32.to_le_bytes()); // folder names bytes
        hdr[28..32].copy_from_slice(&42000u32.to_le_bytes()); // file names bytes

        // Expected = 36 + 100*24 + (1800 + 100) + 2500*16 + 42000 = 86,336 B
        assert_eq!(compute_bsa_exact_index_bytes(&hdr), 86_336);
    }

    #[test]
    fn test_avx2_and_scalar_xor_fold_parity() {
        let mut sample = [0u8; 300];
        let mut i = 0usize;
        while i < sample.len() {
            sample[i] = ((i * 37 + 13) & 0xFF) as u8;
            i += 1;
        }
        unsafe {
            let sig_scalar = xor_fold_chunk_fast(sample.as_ptr(), sample.len(), false);
            let sig_avx2 = xor_fold_chunk_fast(sample.as_ptr(), sample.len(), has_avx2_cpuid());
            assert_ne!(sig_scalar, 0);
            assert_eq!(sig_scalar, sig_avx2);
        }
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn test_live_skyrim_bsa_headers_if_present() {
        let candidates = [
            "F:\\SteamLibrary\\steamapps\\common\\Skyrim Special Edition\\Data\\Skyrim - Meshes0.bsa\0",
            "F:\\SteamLibrary\\steamapps\\common\\Skyrim Special Edition\\Data\\SkyUI_SE.bsa\0",
        ];
        for path_ascii in candidates {
            let mut wpath = [0u16; 300];
            let bytes = path_ascii.as_bytes();
            let mut i = 0usize;
            while i < bytes.len() && i < 299 {
                wpath[i] = bytes[i] as u16;
                i += 1;
            }
            unsafe {
                let hf = CreateFileW(
                    wpath.as_ptr(),
                    GENERIC_READ,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    ptr::null_mut(),
                    OPEN_EXISTING,
                    0,
                    ptr::null_mut(),
                );
                if !hf.is_null() && (hf as isize) != -1 {
                    let mut hdr = [0u8; 36];
                    let mut got = 0u32;
                    let ok = ReadFile(hf, hdr.as_mut_ptr(), 36, &mut got, ptr::null_mut());
                    CloseHandle(hf);
                    assert_ne!(ok, 0);
                    assert_eq!(got, 36);
                    assert_eq!(&hdr[0..4], b"BSA\0");
                    let idx_bytes = compute_bsa_exact_index_bytes(&hdr);
                    assert!(idx_bytes > 36);
                }
            }
        }
    }

    #[test]
    fn test_jyotisha_sidereal_ephemeris_and_nodal_eclipse() {
        let mut sid = [0.0f32; 8];
        unsafe {
            // At day = 1.815 (180 + 24.2 = 204.2 trop -> 180.0 deg Nirayana = exact Chitra/Spica!)
            OmegaSkseComputeSiderealEphemeris(1.815, 0.0, sid.as_mut_ptr());
            assert!((sid[0] - 180.0).abs() < 0.05);
            assert_eq!(sid[4] as u32, 6);  // Rashi 6 (Tula / 180 deg)
            assert_eq!(sid[5] as u32, 13); // Nakshatra 13 (Chitra spans 173d20'..186d40', Pada 3 at 180d)
            assert_eq!(sid[6] as u32, 3);  // Pada 3
            assert_eq!(sid[7] as u32, 4);  // 13 % 9 = 4 (Mangala / Mars rules Chitra!)

            // At day = 0.0: Masser_sid = 155.8 deg, Rahu_sid = 180.0 deg; they meet at delta = 24.2 / (13.3333 + 5.3333) = 1.2964285 days!
            OmegaSkseComputeSiderealEphemeris(1.2964285, 0.0, sid.as_mut_ptr());
            assert!(sid[3] > 0.98, "Expected Rahu/Masser total nodal eclipse > 0.98, got {}", sid[3]);
        }
    }
}