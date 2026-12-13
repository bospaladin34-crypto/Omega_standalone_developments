// =============================================================================
// audio_winmm.rs - Milestone v2.2 Zero-Crate 48,000 Hz 16-Bit Stereo Procedural
// Audio & Adaptive 5-Biome Multi-Stem Music Synthesis Engine v2 over winmm.dll
//   - 5 Biome/Boss Multi-Stem Soundtracks (Exploration -> Skirmish -> Overdrive):
//       0. PanopticonModalChimes     (96 BPM A-Dorian/Lydian FM Bell Sanctuary)
//       1. Sector7IndustrialForge    (132 BPM D-Phrygian Piston Sub + Anvil FM)
//       2. EscherMicrotonalBrass     (126 BPM Asymmetric 7/8 Neutral-3rd Brass)
//       3. EventInfinityGlitchChoir  (140 BPM E-Phrygian Dominant Formant Choir)
//       4. NavierFallsRainNoirSynth  (134 BPM C-Minor Rain-Noir Cyber-Darksynth)
//   - Zero-Crate Studio DSP Chain (Zero Heap Allocations in `mix_stereo_block`):
//       * 2-Pole Cytomic Trapezoidal State-Variable Resonant Filters (SVF)
//       * Real-Time 0.55x SUPERHOT Chrono-Shear Tape-Pitch & SVF Time-Dilation
//       * 1-Ray 3D SDF Wall-Occlusion Lowpass (`compute_sdf_wall_occlusion`)
//       * Environment-Switched Stereo Schroeder Micro-Reverb + Urban Slapback
//       * Spatialized North Dam Waterfall, Hawking Singularity & Zipline Drones
//   - 43 Polyphonic 3D Procedural Foley & Arsenal Voices (incl. Pitch-Ascending
//     6:ASTR Ricochet Triad, 1,498 UPS Zipline Whine, 4:GAZE, 5:WARD & Hydro-EM)
// =============================================================================

use std::ffi::c_void;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::math3d::Vec3;
use crate::sdf_csg_world::{ArenaBiome, SdfCsgWorld};

pub const GAME_AUDIO_RATE: u32 = 48_000;
const WAVE_BUF_FRAMES: usize = 1024; // ~21.3 ms per block x 4 blocks
const WAVE_BUF_COUNT: usize = 4;
const MAX_VOICES: usize = 32;
const WAVE_MAPPER: u32 = 0xFFFF_FFFF;
const WHDR_DONE: u32 = 0x0000_0001;

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SoundtrackProfile {
    PanopticonModalChimes = 0,
    Sector7IndustrialForge = 1,
    EscherMicrotonalBrass = 2,
    EventInfinityGlitchChoir = 3,
    NavierFallsRainNoirSynth = 4,
}

impl SoundtrackProfile {
    pub const ALL: [SoundtrackProfile; 5] = [
        Self::PanopticonModalChimes,
        Self::Sector7IndustrialForge,
        Self::EscherMicrotonalBrass,
        Self::EventInfinityGlitchChoir,
        Self::NavierFallsRainNoirSynth,
    ];

    #[inline]
    pub fn for_biome(biome: ArenaBiome, is_hub: bool) -> Self {
        if is_hub {
            return Self::PanopticonModalChimes;
        }
        match biome {
            ArenaBiome::CyberColosseum | ArenaBiome::MoltenForgeVault => {
                Self::Sector7IndustrialForge
            }
            ArenaBiome::InfiniteDysonTrenches => Self::EscherMicrotonalBrass,
            ArenaBiome::NavierFallsCity => Self::NavierFallsRainNoirSynth,
            ArenaBiome::EventInfinityAbyss => Self::EventInfinityGlitchChoir,
        }
    }

    #[inline]
    pub fn bpm(self) -> f64 {
        match self {
            Self::PanopticonModalChimes => 96.0,
            Self::Sector7IndustrialForge => 132.0,
            Self::EscherMicrotonalBrass => 126.0,
            Self::EventInfinityGlitchChoir => 140.0,
            Self::NavierFallsRainNoirSynth => 134.0,
        }
    }

    #[inline]
    pub fn title(self) -> &'static str {
        match self {
            Self::PanopticonModalChimes => "PANOPTICON MODAL FM CHIMES (96 BPM)",
            Self::Sector7IndustrialForge => "SECTOR 7 INDUSTRIAL SUB-FORGE (132 BPM)",
            Self::EscherMicrotonalBrass => "ESCHER 7/8 MICROTONAL BRASS (126 BPM)",
            Self::EventInfinityGlitchChoir => "EVENT: INFINITY PHRYGIAN GLITCH-CHOIR (140 BPM)",
            Self::NavierFallsRainNoirSynth => "NAVIER FALLS RAIN-NOIR DARKSYNTH (134 BPM)",
        }
    }
}

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AudioMixMode {
    AdaptiveFull = 0,
    OstBoost = 1,
    CombatFocus = 2,
    Muted = 3,
}

impl AudioMixMode {
    #[inline]
    pub fn cycle(self) -> Self {
        match self {
            Self::AdaptiveFull => Self::OstBoost,
            Self::OstBoost => Self::CombatFocus,
            Self::CombatFocus => Self::Muted,
            Self::Muted => Self::AdaptiveFull,
        }
    }

    #[inline]
    pub fn bgm_enabled(self) -> bool {
        matches!(self, Self::AdaptiveFull | Self::OstBoost)
    }

    #[inline]
    pub fn menu_tag(self) -> &'static str {
        match self {
            Self::AdaptiveFull => "ADAPT-OST",
            Self::OstBoost => "OST-BOOST",
            Self::CombatFocus => "SFX-ONLY",
            Self::Muted => "MUTE-ALL",
        }
    }

    #[inline]
    pub fn banner_desc(self) -> &'static str {
        match self {
            Self::AdaptiveFull => "ADAPTIVE 3-STEM OST + SPATIAL DSP",
            Self::OstBoost => "+3DB OST SHOWCASE + SPATIAL DSP",
            Self::CombatFocus => "3D SPATIAL SFX & AMBIENCE ONLY (BGM OFF)",
            Self::Muted => "MASTER AUDIO MUTED",
        }
    }
}

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SfxKind {
    Footstep = 0,
    Jump = 1,
    Land = 2,
    Dash = 3,
    GrappleLatch = 4,
    GrappleRelease = 5,
    JumpPad = 6,
    RailgunFire = 7,
    RailgunImpact = 8,
    CsgCarveBlast = 9,
    CsgBuildBlock = 10,
    ArenaSwitch = 11,
    ShotgunFire = 12,
    GrenadeLaunch = 13,
    EnemyHit = 14,
    EnemyExplode = 15,
    PickupChime = 16,
    PlayerHurt = 17,
    TelekineticRip = 18,
    TelekineticThrow = 19,
    ChronoShearPulse = 20,
    GravityFoldShift = 21,
    PortalEventWarp = 22,
    AirlockHydraulic = 23,
    ArmorCageShatter = 24,
    AstralCoreExtract = 25,
    RecorderToggle = 26,
    StructuralCollapse = 27,
    BossPhaseRoar = 28,
    RankUpFanfare = 29,
    // Milestone v2.2 New Procedural Foley & Arsenal Voices (30..42)
    OcularGazeBeam = 30,
    PetrifyShatterNova = 31,
    WardChainLightning = 32,
    WardTurretDeploy = 33,
    AstrolabeDiscLaunch = 34,
    AstrolabeRicochet1 = 35,
    AstrolabeRicochet2 = 36,
    AstrolabeRicochet3 = 37,
    ZiplineLatch = 38,
    ZiplineSuperVault = 39,
    HydroCapacitorBlast = 40,
    SkybridgeBuckleGroan = 41,
    EscherWallStep = 42,
    // Milestone v2.3 Somatic Combo & Artifact Upgrade Forge Voices (43..45)
    SingularityWhipImplode = 43,
    AstrolabeBoomerangRecall = 44,
    ArtifactUpgradeForge = 45,
    // Milestone v2.5 Dynamic Navier Weather & Story Contract Voices (46..47)
    WeatherSquallShift = 46,
    StormThunderclap = 47,
}

impl SfxKind {
    pub const ALL_COUNT: usize = 48;

    pub fn from_index(idx: usize) -> Self {
        match idx {
            0 => Self::Footstep,
            1 => Self::Jump,
            2 => Self::Land,
            3 => Self::Dash,
            4 => Self::GrappleLatch,
            5 => Self::GrappleRelease,
            6 => Self::JumpPad,
            7 => Self::RailgunFire,
            8 => Self::RailgunImpact,
            9 => Self::CsgCarveBlast,
            10 => Self::CsgBuildBlock,
            11 => Self::ArenaSwitch,
            12 => Self::ShotgunFire,
            13 => Self::GrenadeLaunch,
            14 => Self::EnemyHit,
            15 => Self::EnemyExplode,
            16 => Self::PickupChime,
            17 => Self::PlayerHurt,
            18 => Self::TelekineticRip,
            19 => Self::TelekineticThrow,
            20 => Self::ChronoShearPulse,
            21 => Self::GravityFoldShift,
            22 => Self::PortalEventWarp,
            23 => Self::AirlockHydraulic,
            24 => Self::ArmorCageShatter,
            25 => Self::AstralCoreExtract,
            26 => Self::RecorderToggle,
            27 => Self::StructuralCollapse,
            28 => Self::BossPhaseRoar,
            29 => Self::RankUpFanfare,
            30 => Self::OcularGazeBeam,
            31 => Self::PetrifyShatterNova,
            32 => Self::WardChainLightning,
            33 => Self::WardTurretDeploy,
            34 => Self::AstrolabeDiscLaunch,
            35 => Self::AstrolabeRicochet1,
            36 => Self::AstrolabeRicochet2,
            37 => Self::AstrolabeRicochet3,
            38 => Self::ZiplineLatch,
            39 => Self::ZiplineSuperVault,
            40 => Self::HydroCapacitorBlast,
            41 => Self::SkybridgeBuckleGroan,
            42 => Self::EscherWallStep,
            43 => Self::SingularityWhipImplode,
            44 => Self::AstrolabeBoomerangRecall,
            45 => Self::ArtifactUpgradeForge,
            46 => Self::WeatherSquallShift,
            _ => Self::StormThunderclap,
        }
    }

    pub fn duration_sec(self) -> f32 {
        match self {
            Self::Footstep => 0.085,
            Self::Jump => 0.16,
            Self::Land => 0.15,
            Self::Dash => 0.24,
            Self::GrappleLatch => 0.22,
            Self::GrappleRelease => 0.12,
            Self::JumpPad => 0.42,
            Self::RailgunFire => 0.36,
            Self::RailgunImpact => 0.28,
            Self::CsgCarveBlast => 0.46,
            Self::CsgBuildBlock => 0.18,
            Self::ArenaSwitch => 0.32,
            Self::ShotgunFire => 0.32,
            Self::GrenadeLaunch => 0.24,
            Self::EnemyHit => 0.11,
            Self::EnemyExplode => 0.44,
            Self::PickupChime => 0.26,
            Self::PlayerHurt => 0.22,
            Self::TelekineticRip => 0.38,
            Self::TelekineticThrow => 0.30,
            Self::ChronoShearPulse => 0.52,
            Self::GravityFoldShift => 0.46,
            Self::PortalEventWarp => 0.42,
            Self::AirlockHydraulic => 0.38,
            Self::ArmorCageShatter => 0.38,
            Self::AstralCoreExtract => 0.50,
            Self::RecorderToggle => 0.20,
            Self::StructuralCollapse => 0.68,
            Self::BossPhaseRoar => 0.78,
            Self::RankUpFanfare => 0.56,
            Self::OcularGazeBeam => 0.15,
            Self::PetrifyShatterNova => 0.46,
            Self::WardChainLightning => 0.34,
            Self::WardTurretDeploy => 0.40,
            Self::AstrolabeDiscLaunch => 0.26,
            Self::AstrolabeRicochet1 => 0.24,
            Self::AstrolabeRicochet2 => 0.27,
            Self::AstrolabeRicochet3 => 0.34,
            Self::ZiplineLatch => 0.28,
            Self::ZiplineSuperVault => 0.38,
            Self::HydroCapacitorBlast => 0.62,
            Self::SkybridgeBuckleGroan => 0.58,
            Self::EscherWallStep => 0.11,
            Self::SingularityWhipImplode => 0.52,
            Self::AstrolabeBoomerangRecall => 0.36,
            Self::ArtifactUpgradeForge => 0.54,
            Self::WeatherSquallShift => 0.68,
            Self::StormThunderclap => 0.92,
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct SfxEvent {
    pub kind: SfxKind,
    pub world_pos: Option<Vec3>,
    pub occlusion: f32,
}

impl SfxEvent {
    #[inline]
    pub fn local(kind: SfxKind) -> Self {
        Self {
            kind,
            world_pos: None,
            occlusion: 0.0,
        }
    }

    #[inline]
    pub fn at(kind: SfxKind, pos: Vec3) -> Self {
        Self {
            kind,
            world_pos: Some(pos),
            occlusion: 0.0,
        }
    }

    #[inline]
    pub fn at_occluded(kind: SfxKind, pos: Vec3, occlusion: f32) -> Self {
        Self {
            kind,
            world_pos: Some(pos),
            occlusion: occlusion.clamp(0.0, 1.0),
        }
    }
}

/// Fast 4-tap 1-Ray 3D SDF Line-of-Sight Wall-Occlusion Estimator (`0.0` = clear open air,
/// up to `1.0` = solid brutalist concrete / Escher monolith / urban tower blocking direct path).
#[inline]
pub fn compute_sdf_wall_occlusion(world: &SdfCsgWorld, listener_pos: Vec3, src_pos: Vec3) -> f32 {
    let seg = src_pos - listener_pos;
    let dist = seg.len();
    if dist < 1.85 {
        return 0.0;
    }
    let mut blocked = 0.0f32;
    for &frac in &[0.22f32, 0.42, 0.62, 0.82] {
        let p = listener_pos + seg * frac;
        let d = world.eval_sdf(p);
        if d < -0.05 {
            let depth_w = ((-d - 0.05) * 1.15).clamp(0.12, 0.34);
            blocked += depth_w;
        }
    }
    blocked.clamp(0.0, 1.0)
}

// =============================================================================
// Zero-Crate 2-Pole Cytomic Trapezoidal State-Variable Resonant Filter (SVF)
// =============================================================================
#[derive(Copy, Clone, Default)]
pub struct Svf2Pole {
    ic1eq: f32,
    ic2eq: f32,
}

impl Svf2Pole {
    #[inline]
    pub fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    /// Processes one sample and returns `(lowpass, bandpass, highpass)`.
    /// Unconditionally stable under rapid cutoff/resonance sweeps (`Chrono-Shear` + speed!).
    #[inline]
    pub fn process(&mut self, v0: f32, g: f32, k: f32) -> (f32, f32, f32) {
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = v0 - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;
        self.ic1eq = 2.0 * v1 - self.ic1eq;
        self.ic2eq = 2.0 * v2 - self.ic2eq;
        let lp = v2;
        let bp = v1;
        let hp = v0 - k * v1 - v2;
        (lp, bp, hp)
    }

    #[inline]
    pub fn coeffs(cutoff_hz: f32, q: f32) -> (f32, f32) {
        let fc = cutoff_hz.clamp(35.0, 18_500.0);
        let g = (std::f32::consts::PI * fc / (GAME_AUDIO_RATE as f32)).tan();
        let k = 1.0 / q.clamp(0.5, 8.0);
        (g, k)
    }
}

// =============================================================================
// Zero-Alloc Environment-Switched Stereo Schroeder Micro-Reverb & Urban Slapback
// =============================================================================
const COMB_L0_LEN: usize = 1481;
const COMB_L1_LEN: usize = 1999;
const COMB_R0_LEN: usize = 1553;
const COMB_R1_LEN: usize = 2081;
const AP_L_LEN: usize = 347;
const AP_R_LEN: usize = 389;
const SLAP_L_LEN: usize = 5321; // ~110.8 ms Navier urban skyscraper canyon echo L
const SLAP_R_LEN: usize = 6197; // ~129.1 ms Navier urban skyscraper canyon echo R

#[derive(Copy, Clone)]
struct EnvAcousticParams {
    reverb_wet: f32,
    comb_fb: f32,
    damp: f32,
    slap_wet: f32,
    slap_fb: f32,
}

impl EnvAcousticParams {
    #[inline]
    fn for_profile(profile: SoundtrackProfile) -> Self {
        match profile {
            SoundtrackProfile::PanopticonModalChimes => Self {
                reverb_wet: 0.22,
                comb_fb: 0.76,
                damp: 0.28,
                slap_wet: 0.04,
                slap_fb: 0.16,
            },
            SoundtrackProfile::Sector7IndustrialForge => Self {
                reverb_wet: 0.15,
                comb_fb: 0.66,
                damp: 0.36,
                slap_wet: 0.06,
                slap_fb: 0.20,
            },
            SoundtrackProfile::EscherMicrotonalBrass => Self {
                reverb_wet: 0.23,
                comb_fb: 0.77,
                damp: 0.30,
                slap_wet: 0.10,
                slap_fb: 0.26,
            },
            SoundtrackProfile::EventInfinityGlitchChoir => Self {
                reverb_wet: 0.25,
                comb_fb: 0.80,
                damp: 0.22,
                slap_wet: 0.08,
                slap_fb: 0.24,
            },
            SoundtrackProfile::NavierFallsRainNoirSynth => Self {
                reverb_wet: 0.13,
                comb_fb: 0.58,
                damp: 0.40,
                slap_wet: 0.21,
                slap_fb: 0.34,
            },
        }
    }
}

struct StereoEnvReverb {
    comb_l0: [f32; COMB_L0_LEN],
    comb_l1: [f32; COMB_L1_LEN],
    comb_r0: [f32; COMB_R0_LEN],
    comb_r1: [f32; COMB_R1_LEN],
    ap_l: [f32; AP_L_LEN],
    ap_r: [f32; AP_R_LEN],
    slap_l: [f32; SLAP_L_LEN],
    slap_r: [f32; SLAP_R_LEN],
    idx_cl0: usize,
    idx_cl1: usize,
    idx_cr0: usize,
    idx_cr1: usize,
    idx_apl: usize,
    idx_apr: usize,
    idx_sl: usize,
    idx_sr: usize,
    flt_cl0: f32,
    flt_cl1: f32,
    flt_cr0: f32,
    flt_cr1: f32,
    flt_sl: f32,
    flt_sr: f32,
}

impl StereoEnvReverb {
    fn new() -> Self {
        Self {
            comb_l0: [0.0; COMB_L0_LEN],
            comb_l1: [0.0; COMB_L1_LEN],
            comb_r0: [0.0; COMB_R0_LEN],
            comb_r1: [0.0; COMB_R1_LEN],
            ap_l: [0.0; AP_L_LEN],
            ap_r: [0.0; AP_R_LEN],
            slap_l: [0.0; SLAP_L_LEN],
            slap_r: [0.0; SLAP_R_LEN],
            idx_cl0: 0,
            idx_cl1: 0,
            idx_cr0: 0,
            idx_cr1: 0,
            idx_apl: 0,
            idx_apr: 0,
            idx_sl: 0,
            idx_sr: 0,
            flt_cl0: 0.0,
            flt_cl1: 0.0,
            flt_cr0: 0.0,
            flt_cr1: 0.0,
            flt_sl: 0.0,
            flt_sr: 0.0,
        }
    }

    #[inline]
    fn process_stereo(&mut self, in_l: f32, in_r: f32, p: EnvAcousticParams) -> (f32, f32) {
        let send_l = (in_l * 0.85 + in_r * 0.15).clamp(-1.5, 1.5);
        let send_r = (in_r * 0.85 + in_l * 0.15).clamp(-1.5, 1.5);

        // 1. Damped Parallel Comb Filters
        let d_l0 = self.comb_l0[self.idx_cl0];
        self.flt_cl0 = d_l0 * (1.0 - p.damp) + self.flt_cl0 * p.damp;
        self.comb_l0[self.idx_cl0] = send_l + self.flt_cl0 * p.comb_fb;
        self.idx_cl0 = (self.idx_cl0 + 1) % COMB_L0_LEN;

        let d_l1 = self.comb_l1[self.idx_cl1];
        self.flt_cl1 = d_l1 * (1.0 - p.damp) + self.flt_cl1 * p.damp;
        self.comb_l1[self.idx_cl1] = send_l + self.flt_cl1 * p.comb_fb;
        self.idx_cl1 = (self.idx_cl1 + 1) % COMB_L1_LEN;

        let d_r0 = self.comb_r0[self.idx_cr0];
        self.flt_cr0 = d_r0 * (1.0 - p.damp) + self.flt_cr0 * p.damp;
        self.comb_r0[self.idx_cr0] = send_r + self.flt_cr0 * p.comb_fb;
        self.idx_cr0 = (self.idx_cr0 + 1) % COMB_R0_LEN;

        let d_r1 = self.comb_r1[self.idx_cr1];
        self.flt_cr1 = d_r1 * (1.0 - p.damp) + self.flt_cr1 * p.damp;
        self.comb_r1[self.idx_cr1] = send_r + self.flt_cr1 * p.comb_fb;
        self.idx_cr1 = (self.idx_cr1 + 1) % COMB_R1_LEN;

        let comb_sum_l = (d_l0 + d_l1) * 0.5;
        let comb_sum_r = (d_r0 + d_r1) * 0.5;

        // 2. Series Schroeder Allpass Diffusers
        let buf_apl = self.ap_l[self.idx_apl];
        let rev_l = -comb_sum_l * 0.5 + buf_apl;
        self.ap_l[self.idx_apl] = comb_sum_l + buf_apl * 0.5;
        self.idx_apl = (self.idx_apl + 1) % AP_L_LEN;

        let buf_apr = self.ap_r[self.idx_apr];
        let rev_r = -comb_sum_r * 0.5 + buf_apr;
        self.ap_r[self.idx_apr] = comb_sum_r + buf_apr * 0.5;
        self.idx_apr = (self.idx_apr + 1) % AP_R_LEN;

        // 3. Cross-coupled Stereo Urban Canyon Slapback Delay
        let sl_out = self.slap_l[self.idx_sl];
        let sr_out = self.slap_r[self.idx_sr];
        self.flt_sl = sl_out * 0.62 + self.flt_sl * 0.38;
        self.flt_sr = sr_out * 0.62 + self.flt_sr * 0.38;
        self.slap_l[self.idx_sl] = send_l + self.flt_sr * p.slap_fb;
        self.slap_r[self.idx_sr] = send_r + self.flt_sl * p.slap_fb;
        self.idx_sl = (self.idx_sl + 1) % SLAP_L_LEN;
        self.idx_sr = (self.idx_sr + 1) % SLAP_R_LEN;

        (
            rev_l * p.reverb_wet + sl_out * p.slap_wet,
            rev_r * p.reverb_wet + sr_out * p.slap_wet,
        )
    }
}

#[derive(Copy, Clone, Debug)]
pub struct AudioEnvironmentState {
    pub profile: SoundtrackProfile,
    pub active_enemies: u32,
    pub boss_active: bool,
    pub chrono_shear_active: bool,
    pub zipline_active: bool,
    pub zipline_speed_ups: f32,
    pub gravity_folded: bool,
}

impl Default for AudioEnvironmentState {
    fn default() -> Self {
        Self {
            profile: SoundtrackProfile::Sector7IndustrialForge,
            active_enemies: 0,
            boss_active: false,
            chrono_shear_active: false,
            zipline_active: false,
            zipline_speed_ups: 0.0,
            gravity_folded: false,
        }
    }
}

#[derive(Copy, Clone)]
struct ActiveVoice {
    active: bool,
    kind: SfxKind,
    world_pos: Option<Vec3>,
    occlusion: f32,
    lpf_state: f32,
    age_phase: f32,
    total_samples: f32,
    seed: u32,
}

impl Default for ActiveVoice {
    fn default() -> Self {
        Self {
            active: false,
            kind: SfxKind::Footstep,
            world_pos: None,
            occlusion: 0.0,
            lpf_state: 0.0,
            age_phase: 0.0,
            total_samples: 1.0,
            seed: 1,
        }
    }
}

pub struct SpatialAudioMixer {
    voices: [ActiveVoice; MAX_VOICES],
    next_slot: usize,
    pub listener_pos: Vec3,
    pub listener_right: Vec3,
    pub player_speed_ups: f32,
    pub style_intensity: f32,
    pub bgm_enabled: bool,
    pub mix_mode: AudioMixMode,
    pub grapple_hum_active: bool,
    pub env: AudioEnvironmentState,
    // Smooth DSP & multi-stem state
    sample_clock: u64,
    bgm_beat_phase: f64,
    dilated_time_sec: f64,
    active_profile: SoundtrackProfile,
    pending_profile: SoundtrackProfile,
    profile_duck_gain: f32,
    pub stem_skirmish_env: f32,
    pub stem_overdrive_env: f32,
    pub chrono_env: f32,
    zipline_env: f32,
    wallrun_env: f32,
    amb_noise_seed: u32,
    amb_pink_l: f32,
    amb_pink_r: f32,
    bgm_svf_l: Svf2Pole,
    bgm_svf_r: Svf2Pole,
    reverb: Box<StereoEnvReverb>,
    dc_prev_in: [f32; 2],
    dc_prev_out: [f32; 2],
}

impl Default for SpatialAudioMixer {
    fn default() -> Self {
        Self::new()
    }
}

impl SpatialAudioMixer {
    pub fn new() -> Self {
        Self {
            voices: [ActiveVoice::default(); MAX_VOICES],
            next_slot: 0,
            listener_pos: Vec3::ZERO,
            listener_right: Vec3::new(1.0, 0.0, 0.0),
            player_speed_ups: 0.0,
            style_intensity: 0.0,
            bgm_enabled: true,
            mix_mode: AudioMixMode::AdaptiveFull,
            grapple_hum_active: false,
            env: AudioEnvironmentState::default(),
            sample_clock: 0,
            bgm_beat_phase: 0.0,
            dilated_time_sec: 0.0,
            active_profile: SoundtrackProfile::Sector7IndustrialForge,
            pending_profile: SoundtrackProfile::Sector7IndustrialForge,
            profile_duck_gain: 1.0,
            stem_skirmish_env: 0.0,
            stem_overdrive_env: 0.0,
            chrono_env: 0.0,
            zipline_env: 0.0,
            wallrun_env: 0.0,
            amb_noise_seed: 0x517C_C1B7,
            amb_pink_l: 0.0,
            amb_pink_r: 0.0,
            bgm_svf_l: Svf2Pole::default(),
            bgm_svf_r: Svf2Pole::default(),
            reverb: Box::new(StereoEnvReverb::new()),
            dc_prev_in: [0.0; 2],
            dc_prev_out: [0.0; 2],
        }
    }

    pub fn set_mix_mode(&mut self, mode: AudioMixMode) {
        self.mix_mode = mode;
        self.bgm_enabled = mode.bgm_enabled();
    }

    pub fn cycle_mix_mode(&mut self) -> AudioMixMode {
        let next = self.mix_mode.cycle();
        self.set_mix_mode(next);
        next
    }

    pub fn update_listener(&mut self, pos: Vec3, right: Vec3, speed_ups: f32, grappling: bool) {
        self.listener_pos = pos;
        self.listener_right = right.normalized_or(Vec3::new(1.0, 0.0, 0.0));
        self.player_speed_ups = speed_ups;
        self.grapple_hum_active = grappling;
    }

    pub fn update_listener_with_style(
        &mut self,
        pos: Vec3,
        right: Vec3,
        speed_ups: f32,
        grappling: bool,
        style_intensity: f32,
    ) {
        self.update_listener(pos, right, speed_ups, grappling);
        self.style_intensity = style_intensity.clamp(0.0, 1.0);
    }

    pub fn update_full_context(
        &mut self,
        pos: Vec3,
        right: Vec3,
        speed_ups: f32,
        grappling: bool,
        style_intensity: f32,
        env: AudioEnvironmentState,
    ) {
        self.update_listener_with_style(pos, right, speed_ups, grappling, style_intensity);
        self.pending_profile = env.profile;
        self.env = env;
    }

    pub fn trigger(&mut self, ev: SfxEvent) {
        let dur_samps = (ev.kind.duration_sec() * (GAME_AUDIO_RATE as f32)).max(64.0);
        let slot = self.next_slot % MAX_VOICES;
        self.voices[slot] = ActiveVoice {
            active: true,
            kind: ev.kind,
            world_pos: ev.world_pos,
            occlusion: ev.occlusion.clamp(0.0, 1.0),
            lpf_state: 0.0,
            age_phase: 0.0,
            total_samples: dur_samps,
            seed: (self.sample_clock as u32)
                .wrapping_mul(0x9E37_79B9)
                .wrapping_add((slot as u32) * 7919 + 17),
        };
        self.next_slot = self.next_slot.wrapping_add(1);
    }

    /// Triggers an event and automatically computes 1-ray 3D SDF wall-occlusion lowpass if `world_pos` is set!
    pub fn trigger_in_world(&mut self, world: &SdfCsgWorld, mut ev: SfxEvent) {
        if let Some(wpos) = ev.world_pos {
            if ev.occlusion <= 0.0 {
                ev.occlusion = compute_sdf_wall_occlusion(world, self.listener_pos, wpos);
            }
        }
        self.trigger(ev);
    }

    #[inline]
    fn spatial_pan_gains(&self, wpos: Vec3, base_falloff: f32) -> (f32, f32) {
        let rel = wpos - self.listener_pos;
        let dist = rel.len();
        let atten = 1.0 / (1.0 + base_falloff * dist);
        let pan = if dist > 0.15 {
            (rel * (1.0 / dist)).dot(self.listener_right).clamp(-0.95, 0.95)
        } else {
            0.0
        };
        let ang = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
        (ang.cos() * atten, ang.sin() * atten)
    }

    /// Mixes `frames` stereo interleaved 16-bit PCM samples (`frames * 2` `i16` values) with zero allocations.
    pub fn mix_stereo_block(&mut self, out_i16: &mut [i16]) {
        let frames = out_i16.len() / 2;
        if self.mix_mode == AudioMixMode::Muted {
            for s in out_i16.iter_mut() {
                *s = 0;
            }
            self.sample_clock = self.sample_clock.wrapping_add(frames as u64);
            return;
        }

        let inv_sr = 1.0 / (GAME_AUDIO_RATE as f32);
        let inv_sr_f64 = 1.0 / (GAME_AUDIO_RATE as f64);
        let speed_norm = ((self.player_speed_ups - 180.0).max(0.0) / 850.0).clamp(0.0, 1.0);
        let ost_gain = match self.mix_mode {
            AudioMixMode::OstBoost => 1.36,
            AudioMixMode::AdaptiveFull => 1.0,
            AudioMixMode::CombatFocus | AudioMixMode::Muted => 0.0,
        };
        let bgm_active = self.bgm_enabled && ost_gain > 0.0;

        // Dynamic target stem weights (Exploration -> Skirmish -> Boss / S-OMEGA Overdrive)
        let sty = self.style_intensity.clamp(0.0, 1.0);
        let skirmish_target = if self.env.boss_active {
            1.0
        } else if self.env.active_enemies > 0 {
            (0.45 + 0.14 * (self.env.active_enemies.min(4) as f32) + 0.25 * sty).clamp(0.0, 1.0)
        } else {
            (sty * 0.65).clamp(0.0, 0.72)
        };
        let overdrive_target = if self.env.boss_active {
            (0.62 + 0.38 * sty).clamp(0.62, 1.0)
        } else {
            ((sty - 0.35) / 0.65).clamp(0.0, 1.0)
        };
        let chrono_target = if self.env.chrono_shear_active { 1.0 } else { 0.0 };
        let zip_target = if self.env.zipline_active { 1.0 } else { 0.0 };
        let wall_target = if self.env.gravity_folded && self.player_speed_ups > 120.0 {
            1.0
        } else {
            0.0
        };

        // Precompute per-block 3D equal-power stereo gains + 1-pole wall-occlusion LPF coefficients
        let mut v_gains = [(0.0f32, 0.0f32); MAX_VOICES];
        let mut v_occ_alpha = [1.0f32; MAX_VOICES];
        for (i, v) in self.voices.iter().enumerate() {
            if !v.active {
                continue;
            }
            let occ_atten = 1.0 - 0.34 * v.occlusion;
            if let Some(wpos) = v.world_pos {
                let (gl, gr) = self.spatial_pan_gains(wpos, 0.068);
                v_gains[i] = (gl * occ_atten, gr * occ_atten);
            } else {
                v_gains[i] = (0.72 * occ_atten, 0.72 * occ_atten);
            }
            // Clear LOS (`occ=0`) -> alpha = 1.0 (bypass); thick wall (`occ=1`) -> ~620 Hz 1-pole lowpass!
            if v.occlusion > 0.01 {
                let fc = 14_000.0 * (0.044f32).powf(v.occlusion);
                let rc = 1.0 / (std::f32::consts::TAU * fc);
                v_occ_alpha[i] = (inv_sr / (rc + inv_sr)).clamp(0.04, 1.0);
            }
        }

        // Spatialized continuous world ambience pan weights (computed once per 21 ms block!)
        let (wf_gl, wf_gr) = self.spatial_pan_gains(Vec3::new(0.0, 12.0, 42.0), 0.032);
        let gorge_z = self.listener_pos.z.clamp(-68.0, 40.0);
        let (grg_gl, grg_gr) = self.spatial_pan_gains(Vec3::new(0.0, -3.0, gorge_z), 0.055);
        let (abyss_gl, abyss_gr) = self.spatial_pan_gains(Vec3::new(0.0, -4.2, 0.0), 0.042);
        let (hub_gl, hub_gr) = self.spatial_pan_gains(Vec3::new(0.0, 2.2, 0.0), 0.065);

        let env_acoustics = EnvAcousticParams::for_profile(self.active_profile);

        for f in 0..frames {
            // Smooth per-sample parameter slewing (zero zipper clicks!)
            self.stem_skirmish_env += (skirmish_target - self.stem_skirmish_env) * 0.00022;
            self.stem_overdrive_env += (overdrive_target - self.stem_overdrive_env) * 0.00020;
            self.chrono_env += (chrono_target - self.chrono_env) * 0.00085;
            self.zipline_env += (zip_target - self.zipline_env) * 0.00065;
            self.wallrun_env += (wall_target - self.wallrun_env) * 0.00050;

            // Smooth crossfade ducking when transitioning between biome soundtracks!
            if self.active_profile != self.pending_profile {
                self.profile_duck_gain = (self.profile_duck_gain - 0.00065).max(0.0);
                if self.profile_duck_gain <= 0.001 {
                    self.active_profile = self.pending_profile;
                    self.bgm_svf_l.reset();
                    self.bgm_svf_r.reset();
                }
            } else if self.profile_duck_gain < 1.0 {
                self.profile_duck_gain = (self.profile_duck_gain + 0.00045).min(1.0);
            }

            // Real-time 0.55x SUPERHOT Chrono-Shear Time-Dilation scale!
            let time_scale = 1.0 - 0.45 * self.chrono_env;
            let sfx_time_scale = 1.0 - 0.24 * self.chrono_env;
            let bpm = self.active_profile.bpm();
            self.bgm_beat_phase += (bpm / 60.0) * (time_scale as f64) * inv_sr_f64;
            self.dilated_time_sec += (time_scale as f64) * inv_sr_f64;

            let td = self.dilated_time_sec as f32;
            let beat = self.bgm_beat_phase as f32;

            let mut dry_l = 0.0f32;
            let mut dry_r = 0.0f32;
            let mut rev_send_l = 0.0f32;
            let mut rev_send_r = 0.0f32;

            // 1. 5-Biome Adaptive 3-Stem Procedural Soundtrack + 2-Pole Cytomic SVF
            if bgm_active {
                let (raw_bgm_l, raw_bgm_r) = synth_adaptive_biome_ost(
                    self.active_profile,
                    td,
                    beat,
                    speed_norm,
                    self.stem_skirmish_env,
                    self.stem_overdrive_env,
                );
                // Dynamic SVF cutoff: opens with bhop/zipline speed & overdrive, plunges to 430 Hz resonant crystal LPF in Chrono-Shear!
                let base_fc = 1650.0 + 3800.0 * speed_norm + 3400.0 * self.stem_overdrive_env;
                let fc = base_fc * (1.0 - self.chrono_env).powi(2) + 280.0 * self.chrono_env;
                let q = 0.82 + 0.30 * self.stem_overdrive_env + 0.65 * self.chrono_env;
                let (svf_g, svf_k) = Svf2Pole::coeffs(fc, q);
                let (lp_l, _, _) = self.bgm_svf_l.process(raw_bgm_l, svf_g, svf_k);
                let (lp_r, _, _) = self.bgm_svf_r.process(raw_bgm_r, svf_g, svf_k);
                let bgm_l = lp_l * self.profile_duck_gain * ost_gain;
                let bgm_r = lp_r * self.profile_duck_gain * ost_gain;
                dry_l += bgm_l;
                dry_r += bgm_r;
                rev_send_l += bgm_l * 0.36;
                rev_send_r += bgm_r * 0.36;
            }

            // 2. Continuous Spatialized World Drones, Zipline Doppler Whine & Escher Wall-Run Hum
            self.amb_noise_seed = self.amb_noise_seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let wn_l = ((self.amb_noise_seed >> 9) as f32) * (2.0 / 8_388_608.0) - 1.0;
            self.amb_noise_seed = self.amb_noise_seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let wn_r = ((self.amb_noise_seed >> 9) as f32) * (2.0 / 8_388_608.0) - 1.0;
            self.amb_pink_l = self.amb_pink_l * 0.93 + wn_l * 0.07;
            self.amb_pink_r = self.amb_pink_r * 0.93 + wn_r * 0.07;

            match self.active_profile {
                SoundtrackProfile::NavierFallsRainNoirSynth => {
                    // Spatialized North Dam Waterfall Cascade + Hydro-Canal Gorge + High-Skyline Wind
                    let cascade_l = self.amb_pink_l * 0.24 * (wf_gl + 0.45 * grg_gl);
                    let cascade_r = self.amb_pink_r * 0.24 * (wf_gr + 0.45 * grg_gr);
                    let alt_wind = ((self.listener_pos.y - 11.0) / 22.0).clamp(0.0, 1.0)
                        * (0.025 + 0.045 * speed_norm);
                    let chr_amb = 1.0 - 0.72 * self.chrono_env;
                    dry_l += (cascade_l + wn_l * 0.14 * alt_wind) * chr_amb;
                    dry_r += (cascade_r + wn_r * 0.14 * alt_wind) * chr_amb;
                }
                SoundtrackProfile::EventInfinityGlitchChoir => {
                    // Spatialized Hawking Singularity Reactor Sub-Vortex (41.2 Hz / 42.6 Hz beating drone)
                    let tau = std::f32::consts::TAU;
                    let sing = ((td * 41.2 * tau).sin() * 0.55 + (td * 82.9 * tau).sin() * 0.30) * 0.12;
                    dry_l += sing * abyss_gl;
                    dry_r += sing * abyss_gr;
                }
                SoundtrackProfile::PanopticonModalChimes => {
                    let tau = std::f32::consts::TAU;
                    let aura = ((td * 110.0 * tau).sin() * 0.5 + (td * 165.0 * tau).sin() * 0.35) * 0.055;
                    dry_l += aura * hub_gl;
                    dry_r += aura * hub_gr;
                }
                SoundtrackProfile::EscherMicrotonalBrass => {
                    let tau = std::f32::consts::TAU;
                    let mono = (td * 55.0 * tau + (td * 0.7 * tau).sin() * 0.8).sin() * 0.038;
                    dry_l += mono;
                    dry_r += mono;
                }
                SoundtrackProfile::Sector7IndustrialForge => {
                    let vent = self.amb_pink_l * 0.032;
                    dry_l += vent;
                    dry_r += vent;
                }
            }

            // Continuous Electric Grapple-Tether Hum
            if self.grapple_hum_active {
                let hum = (td * 148.0 * std::f32::consts::TAU + (td * 19.0).sin() * 1.4).sin() * 0.085;
                dry_l += hum;
                dry_r += hum;
            }

            // 1,360 - 1,498 UPS Motorized Skyline Zipline Doppler Turbine Whine!
            if self.zipline_env > 0.002 {
                let tau = std::f32::consts::TAU;
                let z_spd = self.env.zipline_speed_ups.max(self.player_speed_ups);
                let z_norm = (z_spd / 1450.0).clamp(0.15, 1.15);
                let f_motor = 220.0 + 440.0 * z_norm;
                let motor = (td * f_motor * tau).sin() * 0.48
                    + (td * f_motor * 1.502 * tau).sin() * 0.30
                    + wn_l * 0.16 * z_norm;
                let z_sig = motor * 0.115 * self.zipline_env;
                dry_l += z_sig * 0.96;
                dry_r += z_sig * 1.04;
                rev_send_l += z_sig * 0.30;
                rev_send_r += z_sig * 0.30;
            }

            // 90/180-Deg Escher Skyscraper Wall-Run Magnetic Ley-Hum!
            if self.wallrun_env > 0.002 {
                let tau = std::f32::consts::TAU;
                let wr = ((td * 110.0 * tau).sin() * 0.55 + (td * 164.81 * tau).sin() * 0.35)
                    * (0.065 * self.wallrun_env * (0.4 + 0.6 * speed_norm));
                dry_l += wr;
                dry_r += wr;
            }

            // 3. Active 3D Polyphonic SFX Voices (with Chrono-Shear Pitch Dilation & SDF Wall-Occlusion LPF!)
            for (vi, v) in self.voices.iter_mut().enumerate() {
                if !v.active {
                    continue;
                }
                if v.age_phase >= v.total_samples {
                    v.active = false;
                    continue;
                }
                let prog = (v.age_phase / v.total_samples).clamp(0.0, 1.0);
                let vt = v.age_phase * inv_sr;
                v.seed = v.seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let noise = ((v.seed >> 9) as f32) * (2.0 / 8_388_608.0) - 1.0;

                let raw_sig = synth_sfx_sample(v.kind, vt, prog, noise);
                let alpha = v_occ_alpha[vi];
                let sig = if alpha < 0.995 {
                    v.lpf_state += alpha * (raw_sig - v.lpf_state);
                    v.lpf_state
                } else {
                    raw_sig
                };
                let (gl, gr) = v_gains[vi];
                let out_l = sig * gl;
                let out_r = sig * gr;
                dry_l += out_l;
                dry_r += out_r;
                rev_send_l += out_l * 0.42;
                rev_send_r += out_r * 0.42;
                v.age_phase += sfx_time_scale;
            }

            // 4. Stereo Schroeder Environment Reverb + Navier Urban Canyon Slapback
            let (wet_l, wet_r) = self.reverb.process_stereo(rev_send_l, rev_send_r, env_acoustics);
            let mix_l = dry_l + wet_l;
            let mix_r = dry_r + wet_r;

            // 5. First-order DC blocker + transparent soft-clip mastering limiter -> i16 PCM
            for (ch, raw) in [mix_l, mix_r].into_iter().enumerate() {
                let dc = raw - self.dc_prev_in[ch] + 0.995 * self.dc_prev_out[ch];
                self.dc_prev_in[ch] = raw;
                self.dc_prev_out[ch] = dc;
                let soft = dc / (1.0 + dc.abs() * 0.55);
                let pcm = (soft * 28_500.0).clamp(-32_760.0, 32_760.0) as i16;
                out_i16[f * 2 + ch] = pcm;
            }
        }
        self.sample_clock = self.sample_clock.wrapping_add(frames as u64);
    }
}

// =============================================================================
// 5-Biome Multi-Stem Procedural Soundtrack Synthesizer
//   Stem 0 (Base)      : Exploration harmonic bed, modal sub/chimes, pulse
//   Stem 1 (`skirm`)   : Skirmish percussion, gated rhythmic drive & arpeggios
//   Stem 2 (`overdrv`) : Boss / S-OMEGA Overdrive soaring leads, choirs & brass
// =============================================================================
#[inline]
fn synth_adaptive_biome_ost(
    profile: SoundtrackProfile,
    td: f32,
    beat: f32,
    speed_norm: f32,
    skirm: f32,
    overdrv: f32,
) -> (f32, f32) {
    let tau = std::f32::consts::TAU;
    match profile {
        SoundtrackProfile::PanopticonModalChimes => {
            // 96 BPM A-Dorian / Lydian Astral Sanctuary FM Chimes & Clockwork Pad
            let step8 = (beat * 2.0) as usize;
            let frac8 = (beat * 2.0).fract();
            let chime_notes = [440.0f32, 523.25, 659.25, 739.99, 880.0, 739.99, 659.25, 587.33];
            let fc = chime_notes[step8 & 7];
            let env_c = (-frac8 * 3.8).exp();
            let fm_mod = (td * fc * 2.003 * tau).sin() * (0.9 * env_c);
            let bell = (td * fc * tau + fm_mod).sin() * env_c * 0.10;
            let pad_root = if (step8 / 8) % 2 == 0 { 110.0 } else { 123.47 };
            let pad = ((td * pad_root * tau).sin() * 0.50
                + (td * pad_root * 1.498 * tau).sin() * 0.35
                + (td * pad_root * 2.0 * tau).sin() * 0.20)
                * 0.11;
            let pulse = (td * 880.0 * tau).sin() * (-(beat * 4.0).fract() * 14.0).exp() * (0.025 + 0.04 * skirm);
            (pad + bell * 0.85 + pulse, pad + bell * 1.15 + pulse * 0.8)
        }
        SoundtrackProfile::Sector7IndustrialForge => {
            // 132 BPM D-Phrygian Industrial Sub-Forge (D1 -> Eb1 -> F1 -> C1)
            let step16 = (beat * 4.0) as usize;
            let frac16 = (beat * 4.0).fract();
            let bass_hz = match (step16 / 16) % 4 {
                0 => 36.71, // D1
                1 => 38.89, // Eb1
                2 => 43.65, // F1
                _ => 32.70, // C1
            };
            let env16 = (1.0 - frac16).powi(2);
            let saw_a = (td * bass_hz).fract() * 2.0 - 1.0;
            let saw_b = (td * bass_hz * 2.005).fract() * 2.0 - 1.0;
            let bass = (saw_a * 0.50 + saw_b * 0.25 + (td * bass_hz * tau).sin() * 0.45)
                * env16
                * (0.14 + 0.06 * skirm + 0.05 * speed_norm);

            // Heavy piston kick + metallic anvil FM clang on backbeats (Skirmish stem!)
            let kick_f = beat.fract();
            let kick_hz = 44.0 + 118.0 * (-kick_f * 30.0).exp();
            let kick = (td * kick_hz * tau).sin() * (-kick_f * 9.8).exp() * (0.14 + 0.10 * skirm);

            let snare_f = ((beat + 0.5).fract() * 2.0).min(1.0);
            let anvil = if (step16 % 8) == 4 {
                let m = (td * 612.0 * tau).sin() * 2.2;
                (td * 284.0 * tau + m).sin() * (-snare_f * 11.0).exp() * (0.12 * skirm)
            } else {
                0.0
            };

            // Overdrive Stem: Polyhedral Ossuary Distortion Brass + Phrygian Lead!
            let lead_notes = [293.66f32, 311.13, 349.23, 440.0, 466.16, 440.0, 349.23, 311.13];
            let l_hz = lead_notes[step16 & 7];
            let brass_raw = (td * l_hz * tau).sin() * 0.6 + ((td * l_hz * 0.5).fract() * 2.0 - 1.0) * 0.5;
            let brass = (brass_raw * 1.6).tanh() * (-frac16 * 3.5).exp() * (0.13 * overdrv);

            (
                bass + kick + anvil * 0.90 + brass * 1.10,
                bass + kick + anvil * 1.10 + brass * 0.90,
            )
        }
        SoundtrackProfile::EscherMicrotonalBrass => {
            // 126 BPM Asymmetric 7/8 Meter (`14` sixteenth-pairs / `7` eighth-pulses: 2 + 2 + 3!)
            let pulse8_f = beat * 2.0;
            let step_in_7 = (pulse8_f as usize) % 7;
            let frac8 = pulse8_f.fract();
            let bar7 = (pulse8_f as usize) / 7;
            let root_hz = match bar7 & 3 {
                0 => 55.00, // A1
                1 => 58.27, // Bb1
                2 => 67.33, // Microtonal quarter-tone C+1!
                _ => 51.91, // Ab1
            };

            // 2+2+3 Asymmetric Accent Pattern (`step_in_7 == 0, 2, 4`)
            let accent = matches!(step_in_7, 0 | 2 | 4);
            let kick = if accent {
                let khz = 48.0 + 96.0 * (-frac8 * 24.0).exp();
                (td * khz * tau).sin() * (-frac8 * 8.5).exp() * (0.13 + 0.09 * skirm)
            } else {
                0.0
            };

            // Inverted Shepard-Escher Staircase Arpeggio (climbs forever while folding octaves!)
            let stair_ratios = [1.0f32, 1.122, 1.297, 1.375, 1.498, 1.682, 1.834];
            let s_hz = root_hz * 4.0 * stair_ratios[step_in_7];
            let stair = ((td * s_hz * tau).sin() * 0.65 + (td * s_hz * 0.5 * tau).sin() * 0.35)
                * (-frac8 * 4.8).exp()
                * (0.07 + 0.07 * skirm + 0.05 * speed_norm);

            // Microtonal Neutral-Third (11/8 = 1.375) Monolith Horn Chord!
            let horn_env = 0.08 + 0.11 * overdrv + 0.04 * skirm;
            let vib = 1.0 + 0.0045 * (td * 5.2 * tau).sin();
            let horn_l = ((td * root_hz * 2.0 * vib * tau).sin() * 0.48
                + (td * root_hz * 2.75 * vib * tau).sin() * 0.36) // 11th-harmonic neutral third!
                * horn_env;
            let horn_r = ((td * root_hz * 2.0 * vib * tau).sin() * 0.44
                + (td * root_hz * 2.996 * vib * tau).sin() * 0.40)
                * horn_env;

            (kick + stair * 1.12 + horn_l, kick + stair * 0.88 + horn_r)
        }
        SoundtrackProfile::EventInfinityGlitchChoir => {
            // 140 BPM Act III E-Phrygian Dominant (E - F - G# - A - B - C - D) + Formant Glitch-Choir!
            let step16 = (beat * 4.0) as usize;
            let frac16 = (beat * 4.0).fract();
            let bass_hz = match (step16 / 16) % 4 {
                0 => 41.20, // E1
                1 => 43.65, // F1
                2 => 51.91, // G#1
                _ => 49.00, // G1/F1 tension
            };
            let env16 = (1.0 - frac16).powi(2);
            let sub = ((td * bass_hz * tau).sin() * 0.55 + ((td * bass_hz * 2.0).fract() * 2.0 - 1.0) * 0.45)
                * env16
                * (0.15 + 0.07 * skirm);

            let kick_f = beat.fract();
            let kick = (td * (45.0 + 125.0 * (-kick_f * 32.0).exp()) * tau).sin()
                * (-kick_f * 10.0).exp()
                * (0.14 + 0.09 * skirm);

            // 16th-note Reality-Bleed GlitchArp
            let phryg_dom = [329.63f32, 349.23, 415.30, 440.0, 493.88, 523.25, 493.88, 415.30];
            let g_hz = phryg_dom[(step16.wrapping_mul(3)) & 7];
            let stutter_gate = if (step16 & 3) == 3 && overdrv > 0.25 {
                if frac16 < 0.45 || (frac16 > 0.55 && frac16 < 0.85) { 1.0 } else { 0.15 }
            } else {
                1.0
            };
            let glitch_arp = (td * g_hz * tau + (td * g_hz * 3.0 * tau).sin() * 0.7).sin()
                * (-frac16 * 5.2).exp()
                * stutter_gate
                * (0.06 + 0.08 * skirm + 0.05 * speed_norm);

            // 3-Formant Iridescent Singularity Choir (`Ah/Oh` formants around 520 Hz & 1,160 Hz)
            let c_root = bass_hz * 4.0;
            let vib = 1.0 + 0.005 * (td * 6.1 * tau).sin();
            let f1 = (td * (c_root * 3.0 * vib) * tau).sin() * 0.45;
            let f2 = (td * (c_root * 7.0 * vib) * tau).sin() * 0.28;
            let f3 = (td * (c_root * 4.0 * 1.2599 * vib) * tau).sin() * 0.34; // Major 3rd Phrygian Dominant!
            let choir = (f1 + f2 + f3) * stutter_gate * (0.05 + 0.13 * overdrv);

            (
                sub + kick + glitch_arp * 0.84 + choir * 1.10,
                sub + kick + glitch_arp * 1.16 + choir * 0.90,
            )
        }
        SoundtrackProfile::NavierFallsRainNoirSynth => {
            // 134 BPM Navier Falls C-Minor / Dorian Rain-Noir Cyber-Darksynth (Cm -> Abmaj7 -> Fm7 -> G7sus4)
            let step16 = (beat * 4.0) as usize;
            let frac16 = (beat * 4.0).fract();
            let bar = (step16 / 16) & 3;
            let bass_hz = match bar {
                0 => 65.41, // C2
                1 => 51.91, // Ab1
                2 => 43.65, // F1
                _ => 49.00, // G1
            };

            // Dual-Detuned Reese Cyber-Bassline with 16th sidechain pump
            let sidechain = 0.32 + 0.68 * (1.0 - (-beat.fract() * 5.5).exp());
            let env16 = (1.0 - frac16 * 0.75).max(0.15);
            let saw1 = (td * bass_hz * 0.996).fract() * 2.0 - 1.0;
            let saw2 = (td * bass_hz * 1.004).fract() * 2.0 - 1.0;
            let reese_l = (saw1 * 0.55 + (td * bass_hz * tau).sin() * 0.45)
                * env16
                * sidechain
                * (0.14 + 0.05 * skirm + 0.05 * speed_norm);
            let reese_r = (saw2 * 0.55 + (td * bass_hz * tau).sin() * 0.45)
                * env16
                * sidechain
                * (0.14 + 0.05 * skirm + 0.05 * speed_norm);

            // Punchy 134-BPM Synthwave Kick + Offbeat Cyber-Hat/Snare (Skirmish Stem)
            let kick_f = beat.fract();
            let kick = (td * (46.0 + 112.0 * (-kick_f * 28.0).exp()) * tau).sin()
                * (-kick_f * 9.4).exp()
                * (0.13 + 0.09 * skirm);

            let snare = if (step16 & 7) == 4 {
                let sf = ((beat + 0.5).fract() * 2.0).min(1.0);
                ((td * 195.0 * tau).sin() * 0.6 + ((td * 1730.0 * tau).sin()) * 0.35)
                    * (-sf * 12.0).exp()
                    * (0.11 * skirm)
            } else {
                0.0
            };

            // Velocity-Coupled Rain-Noir Skyline Arpeggio (`C4 - Eb4 - G4 - Bb4 - D5 - G5`)
            let noir_arp = [261.63f32, 311.13, 392.00, 466.16, 587.33, 783.99, 587.33, 392.00];
            let arp_hz = noir_arp[step16 & 7];
            let arp = ((td * arp_hz * tau).sin() * 0.7 + (td * arp_hz * 2.0 * tau).sin() * 0.3)
                * (-frac16 * 5.6).exp()
                * (0.045 + 0.095 * speed_norm + 0.04 * skirm);

            // Overdrive Stem: Soaring Blade-Runner / Neo-Noir Fifth Brass Pad!
            let pad_root = bass_hz * 4.0;
            let vib = 1.0 + 0.0038 * (td * 5.4 * tau).sin();
            let noir_brass = ((td * pad_root * vib * tau).sin() * 0.46
                + (td * pad_root * 1.498 * vib * tau).sin() * 0.36
                + (td * pad_root * 1.8877 * tau).sin() * 0.22) // Minor 7th lush noir voicing!
                * sidechain
                * (0.03 + 0.12 * overdrv);

            (
                reese_l + kick + snare + arp * 0.84 + noir_brass * 1.08,
                reese_r + kick + snare + arp * 1.16 + noir_brass * 0.92,
            )
        }
    }
}

// =============================================================================
// 43-Voice Procedural Foley, Arsenal & Reality-Warper SFX Synthesizer
// =============================================================================
#[inline]
fn synth_sfx_sample(kind: SfxKind, vt: f32, prog: f32, noise: f32) -> f32 {
    let tau = std::f32::consts::TAU;
    let env = (1.0 - prog).max(0.0);
    // Click-free 2ms attack ramp
    let atk = (vt * 500.0).min(1.0);
    let e = env * env * atk;
    match kind {
        SfxKind::Footstep => (noise * 0.45 + (vt * 115.0 * tau).sin() * 0.55) * e * 0.35,
        SfxKind::Jump => {
            let f = 140.0 + 320.0 * prog;
            (vt * f * tau).sin() * e * 0.48
        }
        SfxKind::Land => ((vt * (95.0 - 55.0 * prog) * tau).sin() * 0.75 + noise * 0.35) * e * 0.55,
        SfxKind::Dash => {
            let whoosh = noise * (1.0 - (prog - 0.35).abs() * 1.5).max(0.0);
            let sub = (vt * (240.0 - 160.0 * prog) * tau).sin();
            (whoosh * 0.55 + sub * 0.55) * e * 0.68
        }
        SfxKind::GrappleLatch => {
            let clang = (vt * 1420.0 * tau).sin() * (-vt * 28.0).exp()
                + (vt * 2190.0 * tau).sin() * (-vt * 42.0).exp();
            let zip = (vt * (380.0 + 650.0 * prog) * tau).sin() * 0.35;
            (clang * 0.7 + zip) * e * 0.65
        }
        SfxKind::GrappleRelease => (vt * (520.0 - 280.0 * prog) * tau).sin() * e * 0.35,
        SfxKind::JumpPad => {
            let f = 130.0 + 780.0 * prog * prog;
            ((vt * f * tau).sin() + 0.5 * (vt * f * 1.5 * tau).sin()) * e * 0.62
        }
        SfxKind::RailgunFire => {
            let crack = noise * (-vt * 22.0).exp() * 0.85;
            let beam = (vt * (880.0 - 720.0 * prog.sqrt()) * tau).sin() * 0.75;
            let sub = (vt * 68.0 * tau).sin() * 0.65;
            (crack + beam + sub) * e * 0.88
        }
        SfxKind::RailgunImpact => {
            (noise * 0.55 + (vt * 420.0 * tau).sin() * (-vt * 16.0).exp() * 0.65) * e * 0.72
        }
        SfxKind::CsgCarveBlast => {
            let boom = (vt * (110.0 - 82.0 * prog.sqrt()) * tau).sin() * 0.85;
            let rumble = noise * (-vt * 7.5).exp() * 0.75;
            (boom + rumble) * e * 0.92
        }
        SfxKind::CsgBuildBlock => {
            ((vt * 523.25 * tau).sin() + (vt * 783.99 * tau).sin()) * e * 0.42
        }
        SfxKind::ArenaSwitch => {
            ((vt * 330.0 * tau).sin() + (vt * 660.0 * tau).sin() * prog) * e * 0.45
        }
        SfxKind::ShotgunFire => {
            let burst = noise * (-vt * 14.0).exp() * 0.95;
            let punch = (vt * (155.0 - 110.0 * prog.sqrt()) * tau).sin() * 0.85;
            (burst + punch) * e * 0.92
        }
        SfxKind::GrenadeLaunch => {
            let thump = (vt * (190.0 - 125.0 * prog) * tau).sin() * 0.85;
            let pop = noise * (-vt * 26.0).exp() * 0.45;
            (thump + pop) * e * 0.78
        }
        SfxKind::EnemyHit => {
            let tick = (vt * 1850.0 * tau).sin() * (-vt * 36.0).exp()
                + (vt * 2750.0 * tau).sin() * (-vt * 48.0).exp();
            tick * e * 0.68
        }
        SfxKind::EnemyExplode => {
            let sub = (vt * (92.0 - 65.0 * prog) * tau).sin() * 0.80;
            let crunch = noise * (-vt * 8.5).exp() * 0.75;
            let spark = (vt * (640.0 - 420.0 * prog) * tau).sin() * 0.30;
            (sub + crunch + spark) * e * 0.90
        }
        SfxKind::PickupChime => {
            let f = if prog < 0.45 { 587.33 } else { 880.0 };
            ((vt * f * tau).sin() + 0.4 * (vt * f * 2.0 * tau).sin()) * e * 0.48
        }
        SfxKind::PlayerHurt => {
            let crunch = (vt * (145.0 - 70.0 * prog) * tau).sin() * 0.75 + noise * 0.45;
            crunch * e * 0.75
        }
        SfxKind::TelekineticRip => {
            let sweep = (vt * (64.0 + 175.0 * prog.sqrt()) * tau).sin() * 0.78;
            let tear = noise * (1.0 - (prog - 0.25).abs() * 1.4).max(0.0) * 0.65;
            let chime = (vt * 740.0 * tau).sin() * (-vt * 9.0).exp() * 0.35;
            (sweep + tear + chime) * e * 0.86
        }
        SfxKind::TelekineticThrow => {
            let crack = noise * (-vt * 24.0).exp() * 0.80;
            let boom = (vt * (230.0 - 168.0 * prog.sqrt()) * tau).sin() * 0.85;
            (crack + boom) * e * 0.90
        }
        SfxKind::ChronoShearPulse => {
            let bend = 1.0 - 0.18 * prog;
            let bell = (vt * 440.0 * bend * tau).sin() * 0.50
                + (vt * 659.25 * bend * tau).sin() * 0.35
                + (vt * 987.77 * bend * tau).sin() * 0.25;
            let sub = (vt * (98.0 - 46.0 * prog) * tau).sin() * 0.55;
            (bell * (-vt * 4.5).exp() + sub) * e * 0.85
        }
        SfxKind::GravityFoldShift => {
            let f0 = 78.0 + 142.0 * prog;
            let brass = (vt * f0 * tau).sin() * 0.55
                + (vt * f0 * 1.498 * tau).sin() * 0.38
                + (vt * f0 * 2.0 * tau).sin() * 0.22;
            let shimmer = noise * (-vt * 11.0).exp() * 0.32;
            (brass + shimmer) * e * 0.86
        }
        SfxKind::PortalEventWarp => {
            let fold = 620.0 - 440.0 * (prog - 0.35).abs();
            let ring = (vt * fold * tau).sin() * 0.58 + (vt * (fold * 1.618) * tau).sin() * 0.36;
            let rush = noise * (1.0 - (prog - 0.30).abs() * 1.8).max(0.0) * 0.52;
            (ring + rush) * e * 0.88
        }
        SfxKind::AirlockHydraulic => {
            let clunk = (vt * 165.0 * tau).sin() * (-vt * 22.0).exp() * 0.78;
            let hiss = noise * (-vt * 6.5).exp() * 0.58;
            let servo = (vt * (210.0 + 95.0 * prog) * tau).sin() * 0.38;
            (clunk + hiss + servo) * e * 0.84
        }
        SfxKind::ArmorCageShatter => {
            let plate_snap = noise * (-vt * 16.0).exp() * 0.82;
            let shard1 = (vt * (920.0 - 280.0 * prog) * tau).sin() * 0.44;
            let shard2 = (vt * (1480.0 - 410.0 * prog) * tau).sin() * 0.34;
            let punch = (vt * 135.0 * tau).sin() * (-vt * 19.0).exp() * 0.65;
            (plate_snap + shard1 + shard2 + punch) * e * 0.90
        }
        SfxKind::AstralCoreExtract => {
            let f_rise = 260.0 + 480.0 * prog * prog;
            let chord = (vt * f_rise * tau).sin() * 0.48
                + (vt * (f_rise * 1.5) * tau).sin() * 0.36
                + (vt * (f_rise * 2.0) * tau).sin() * 0.24;
            let crush = if prog > 0.52 {
                let cp = (prog - 0.52) / 0.48;
                (vt * (118.0 - 64.0 * cp) * tau).sin() * 0.65 + noise * (1.0 - cp) * 0.42
            } else {
                0.0
            };
            (chord + crush) * e * 0.90
        }
        SfxKind::RecorderToggle => {
            let f = if prog < 0.48 { 784.0 } else { 1174.66 };
            let tone = (vt * f * tau).sin() * 0.62 + (vt * f * 2.0 * tau).sin() * 0.24;
            tone * e * 0.72
        }
        SfxKind::StructuralCollapse => {
            let sub = (vt * (82.0 - 54.0 * prog.sqrt()) * tau).sin() * 0.86;
            let rubble = noise * (0.45 + 0.55 * (-vt * 4.2).exp()) * 0.72;
            let girder = (vt * (168.0 - 62.0 * prog) * tau).sin() * 0.36;
            (sub + rubble + girder) * e * 0.94
        }
        SfxKind::BossPhaseRoar => {
            let f0 = 68.0 - 18.0 * prog;
            let horn = (vt * f0 * tau).sin() * 0.58
                + (vt * (f0 * 1.414) * tau).sin() * 0.44
                + (vt * (f0 * 2.02) * tau).sin() * 0.32;
            let grit = noise * (-vt * 5.0).exp() * 0.42;
            (horn + grit) * e * 0.92
        }
        SfxKind::RankUpFanfare => {
            let f_step = if prog < 0.25 {
                440.0
            } else if prog < 0.50 {
                554.37
            } else if prog < 0.72 {
                659.25
            } else {
                880.0
            };
            let chime = (vt * f_step * tau).sin() * 0.56
                + (vt * (f_step * 2.0) * tau).sin() * 0.30
                + (vt * (f_step * 1.5) * tau).sin() * 0.22;
            chime * e * 0.84
        }
        // --- Milestone v2.2 New Procedural Arsenal, Traversals & Destruction Foley ---
        SfxKind::OcularGazeBeam => {
            // Slot 4 (`4:GAZE`) Sentient Amber Monolith Petrification Beam: eerie throat-formant FM hum!
            let mod_s = (vt * 183.0 * tau).sin() * 1.35;
            let beam = (vt * 366.0 * tau + mod_s).sin() * 0.52
                + (vt * 549.0 * tau).sin() * 0.28
                + noise * 0.14;
            beam * env * atk * 0.62
        }
        SfxKind::PetrifyShatterNova => {
            // Slot 4 3-Stack Brittle Limestone Calcification Shatter Nova!
            let crack = noise * (-vt * 13.0).exp() * 0.88;
            let stone_sub = (vt * (128.0 - 72.0 * prog) * tau).sin() * 0.72;
            let crystal = (vt * 1320.0 * tau).sin() * (-vt * 18.0).exp() * 0.46
                + (vt * 1980.0 * tau).sin() * (-vt * 24.0).exp() * 0.32;
            (crack + stone_sub + crystal) * e * 0.92
        }
        SfxKind::WardChainLightning => {
            // Slot 5 (`5:WARD`) Geodesic Chain-Lightning Arc: multi-jump high-voltage plasma whip!
            let arc_mod = (vt * 92.0 * tau).sin() * 3.4;
            let zap = (vt * (1480.0 - 760.0 * prog) * tau + arc_mod).sin() * 0.58;
            let snap = noise * (-vt * 21.0).exp() * 0.85;
            let rejump = if prog > 0.34 && prog < 0.62 {
                (vt * 2140.0 * tau).sin() * 0.34
            } else {
                0.0
            };
            (zap + snap + rejump) * e * 0.84
        }
        SfxKind::WardTurretDeploy => {
            // 20-Face Geodesic Ward Turret magnetic levitation lock + fifth chime!
            let f = if prog < 0.42 { 523.25 } else { 783.99 };
            let bell = (vt * f * tau + (vt * f * 2.0 * tau).sin() * 0.6).sin() * 0.58;
            let servo = (vt * (180.0 + 220.0 * prog) * tau).sin() * 0.30;
            (bell + servo) * e * 0.74
        }
        SfxKind::AstrolabeDiscLaunch => {
            // Slot 6 (`6:ASTR`) Brass-and-Iridescent Razor Chakram Ring gyroscopic launch whirr!
            let f_spin = 660.0 + 520.0 * prog.sqrt();
            let ring = (vt * f_spin * tau).sin() * 0.52
                + (vt * (f_spin * 2.41) * tau).sin() * (-vt * 14.0).exp() * 0.38;
            let air_slice = noise * (-vt * 20.0).exp() * 0.48;
            (ring + air_slice) * e * 0.80
        }
        SfxKind::AstrolabeRicochet1 => {
            // 6:ASTR Bounce #1 (+30% Bank): Crisp A5 (880 Hz) Brass-Crystal Ricochet Ping!
            let f = 880.0;
            let fm = (vt * (f * 2.76) * tau).sin() * (-vt * 22.0).exp() * 1.4;
            let ping = (vt * f * tau + fm).sin() * 0.66 + (vt * (f * 2.0) * tau).sin() * 0.28;
            (ping + noise * (-vt * 38.0).exp() * 0.35) * e * 0.82
        }
        SfxKind::AstrolabeRicochet2 => {
            // 6:ASTR Bounce #2 (+69% Bank): Ascending C#6 (1,108.73 Hz) Harmonic Ricochet Ping!
            let f = 1108.73;
            let fm = (vt * (f * 2.76) * tau).sin() * (-vt * 20.0).exp() * 1.5;
            let ping = (vt * f * tau + fm).sin() * 0.66 + (vt * (f * 1.5) * tau).sin() * 0.32;
            (ping + noise * (-vt * 38.0).exp() * 0.35) * e * 0.86
        }
        SfxKind::AstrolabeRicochet3 => {
            // 6:ASTR Bounce #3 (+120% S-OMEGA Bank): Soaring E6 (1,318.5 Hz) + A6 (1,760 Hz) Razor Triad Chime!
            let f1 = 1318.51;
            let f2 = 1760.00;
            let fm = (vt * (f1 * 2.0) * tau).sin() * (-vt * 16.0).exp() * 1.2;
            let chime = (vt * f1 * tau + fm).sin() * 0.54
                + (vt * f2 * tau).sin() * 0.42
                + (vt * 880.0 * tau).sin() * 0.24;
            (chime + noise * (-vt * 36.0).exp() * 0.32) * e * 0.90
        }
        SfxKind::ZiplineLatch => {
            // Heavy motorized skyline winch clamp + taut steel ley-cable twang!
            let clamp = (vt * 310.0 * tau).sin() * (-vt * 26.0).exp() * 0.72
                + noise * (-vt * 30.0).exp() * 0.55;
            let twang = (vt * (240.0 + 480.0 * prog) * tau).sin() * 0.48;
            (clamp + twang) * e * 0.84
        }
        SfxKind::ZiplineSuperVault => {
            // 1,498 UPS Zipline Super-Vault: capacitor discharge + supersonic wind-shear boost!
            let f = 190.0 + 880.0 * prog * prog;
            let boost = (vt * f * tau).sin() * 0.56 + (vt * (f * 1.498) * tau).sin() * 0.34;
            let rush = noise * (1.0 - (prog - 0.28).abs() * 1.6).max(0.0) * 0.48;
            (boost + rush) * e * 0.86
        }
        SfxKind::HydroCapacitorBlast => {
            // Navier Hydro-Capacitor Transformer Overload: 3.1m arc-flash + 60/180 Hz EM hum wave!
            let arc_crack = noise * (-vt * 12.0).exp() * 0.90;
            let em_hum = ((vt * 60.0 * tau).sin() * 0.65 + (vt * 180.0 * tau).sin() * 0.45).tanh() * 0.68;
            let sweep = (vt * (960.0 - 780.0 * prog.sqrt()) * tau).sin() * 0.44;
            (arc_crack + em_hum + sweep) * e * 0.94
        }
        SfxKind::SkybridgeBuckleGroan => {
            // Tier-4 Multi-Story Steel-Truss Skybridge Rivet Shear & Torsional Girder Groan!
            let rivet = noise * (-vt * 24.0).exp() * 0.75;
            let groan_f = 142.0 - 48.0 * prog + (vt * 17.0).sin() * 6.0;
            let girder = ((vt * groan_f * tau).sin() * 0.65
                + (vt * (groan_f * 2.03) * tau).sin() * 0.40)
                .tanh()
                * 0.78;
            (rivet + girder) * e * 0.88
        }
        SfxKind::EscherWallStep => {
            // Magnetized 90/180-Deg Escher Facade Wall-Run Footstep!
            let stone = (vt * 165.0 * tau).sin() * (-vt * 28.0).exp() * 0.55;
            let ley_click = (vt * 660.0 * tau).sin() * (-vt * 36.0).exp() * 0.35 + noise * 0.28;
            (stone + ley_click) * e * 0.46
        }
        SfxKind::SingularityWhipImplode => {
            // Milestone v2.3 Astrolabe Singularity Whip: supersonic tether crack + vacuum sub-drop + Hawking choir!
            let crack = noise * (-vt * 44.0).exp() * 0.85;
            let vacuum_f = 240.0 * (1.0 - 0.72 * prog) + 46.0;
            let sub_drop = (vt * vacuum_f * tau).sin() * 0.68;
            let choir_f = 528.0 + 440.0 * prog * prog;
            let choir = ((vt * choir_f * tau).sin() + 0.5 * (vt * choir_f * 1.498 * tau).sin()) * (prog * 1.4).min(1.0) * 0.42;
            (crack + sub_drop + choir).tanh() * e * 0.90
        }
        SfxKind::AstrolabeBoomerangRecall => {
            // Milestone v2.3 Magnetized 6:ASTR Boomerang Disc Recall: Doppler gyro-shimmer + magnetic catch!
            let doppler_f = 420.0 + 620.0 * prog;
            let gyro = (vt * doppler_f * tau + (vt * 34.0 * tau).sin() * 1.8).sin() * 0.58;
            let chime = (vt * 1318.5 * tau).sin() * (prog * 1.5).min(1.0) * 0.34;
            (gyro + chime + noise * 0.14 * (1.0 - prog)) * e * 0.76
        }
        SfxKind::ArtifactUpgradeForge => {
            // Milestone v2.3 Panopticon Artifact Upgrade Forge: crystalline anvil strike + ascending Lydian triad!
            let anvil = ((vt * 880.0 * tau + (vt * 1320.0 * tau).sin() * 2.2).sin()) * (-vt * 16.0).exp() * 0.62;
            let c1 = (vt * 587.33 * tau).sin() * 0.32;
            let c2 = if prog > 0.18 { (vt * 739.99 * tau).sin() * 0.30 } else { 0.0 };
            let c3 = if prog > 0.36 { (vt * 880.00 * tau).sin() * 0.34 } else { 0.0 };
            let c4 = if prog > 0.52 { (vt * 1174.66 * tau).sin() * 0.28 } else { 0.0 };
            (anvil + c1 + c2 + c3 + c4) * e * 0.84
        }
        SfxKind::WeatherSquallShift => {
            // Milestone v2.5 Neon Rain-Squall Transition: sweeping rain-curtain gust + glass droplet harmonics!
            let sweep_env = (prog * std::f32::consts::PI).sin();
            let gust = noise * (0.35 + 0.65 * sweep_env) * 0.54;
            let drop1 = (vt * 1046.5 * tau).sin() * (-vt * 9.0).exp() * 0.28;
            let drop2 = if prog > 0.26 {
                (vt * 1318.5 * tau).sin() * (-(vt - 0.18).max(0.0) * 11.0).exp() * 0.26
            } else {
                0.0
            };
            let pad = (vt * 261.63 * tau).sin() * sweep_env * 0.24;
            (gust + drop1 + drop2 + pad) * e * 0.82
        }
        SfxKind::StormThunderclap => {
            // Milestone v2.5 Hydro-Electrical Storm Thunderclap: high-voltage plasma crack + 44..68 Hz canyon roll!
            let bolt_snap = noise * (-vt * 28.0).exp() * 0.92;
            let rumble_mod = 0.62 + 0.38 * (vt * 7.5 * tau).sin();
            let sub1 = (vt * (58.0 - 18.0 * prog) * tau + (vt * 19.0 * tau).sin() * 1.4).sin() * 0.68;
            let sub2 = (vt * (87.0 - 24.0 * prog) * tau).sin() * 0.36;
            let after_echo = noise * (1.0 - prog) * 0.26;
            ((bolt_snap + (sub1 + sub2) * rumble_mod + after_echo) * 1.15).tanh() * e * 0.94
        }
    }
}

// =============================================================================
// Zero-Crate 48,000 Hz 16-Bit Stereo RIFF `.WAV` Soundtrack & Foley Showcase Baker
// =============================================================================
pub fn write_pcm16_stereo_wav(path: &Path, sample_rate: u32, pcm_i16: &[i16]) -> Result<usize, String> {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let f = File::create(path).map_err(|e| format!("Failed to create WAV {:?}: {}", path, e))?;
    let mut w = BufWriter::new(f);
    let data_bytes = (pcm_i16.len() * 2) as u32;
    let riff_size = 36u32.saturating_add(data_bytes);
    let channels = 2u16;
    let bits = 16u16;
    let block_align = channels * (bits / 8);
    let byte_rate = sample_rate * (block_align as u32);

    w.write_all(b"RIFF").map_err(|e| e.to_string())?;
    w.write_all(&riff_size.to_le_bytes()).map_err(|e| e.to_string())?;
    w.write_all(b"WAVEfmt ").map_err(|e| e.to_string())?;
    w.write_all(&16u32.to_le_bytes()).map_err(|e| e.to_string())?;
    w.write_all(&1u16.to_le_bytes()).map_err(|e| e.to_string())?; // PCM
    w.write_all(&channels.to_le_bytes()).map_err(|e| e.to_string())?;
    w.write_all(&sample_rate.to_le_bytes()).map_err(|e| e.to_string())?;
    w.write_all(&byte_rate.to_le_bytes()).map_err(|e| e.to_string())?;
    w.write_all(&block_align.to_le_bytes()).map_err(|e| e.to_string())?;
    w.write_all(&bits.to_le_bytes()).map_err(|e| e.to_string())?;
    w.write_all(b"data").map_err(|e| e.to_string())?;
    w.write_all(&data_bytes.to_le_bytes()).map_err(|e| e.to_string())?;
    for &s in pcm_i16 {
        w.write_all(&s.to_le_bytes()).map_err(|e| e.to_string())?;
    }
    w.flush().map_err(|e| e.to_string())?;
    Ok(44 + data_bytes as usize)
}

/// Renders a 15.0-second (`720,000` stereo frames, 48 kHz 16-bit PCM `.WAV`) multi-biome showcase
/// crossfading Navier Falls Rain-Noir Darksynth (`1,498 UPS` Zipline + `6:ASTR` 3-Bounce Ricochet Triad),
/// Act II 7/8 Escher Microtonal Brass (`0.55x` Chrono-Shear Time-Dilation SVF Sweep), and
/// Act III Event: Infinity Phrygian Glitch-Choir (`S-OMEGA` Overdrive)!
pub fn export_v220_adaptive_ost_medley_wav(path: &Path) -> Result<usize, String> {
    let mut mixer = SpatialAudioMixer::new();
    mixer.set_mix_mode(AudioMixMode::OstBoost);
    let total_frames = (GAME_AUDIO_RATE as usize) * 15;
    let block_frames = 1024usize;
    let mut pcm_all: Vec<i16> = Vec::with_capacity(total_frames * 2);
    let mut blk = [0i16; 1024 * 2];

    let mut rendered = 0usize;
    let mut fired_cues = [false; 10];
    while rendered < total_frames {
        let t_sec = (rendered as f32) / (GAME_AUDIO_RATE as f32);
        let (prof, speed, style, enemies, boss, chrono, zip) = if t_sec < 5.2 {
            // Segment 1 (0..5.2s): Navier Falls 134-BPM Rain-Noir Cyber-Darksynth + Zipline + 6:ASTR 3-Bounce Triad!
            let z_on = (1.6..3.4).contains(&t_sec);
            (
                SoundtrackProfile::NavierFallsRainNoirSynth,
                if z_on { 1420.0 } else { 760.0 },
                0.88,
                3,
                false,
                false,
                z_on,
            )
        } else if t_sec < 10.2 {
            // Segment 2 (5.2..10.2s): Act II 126-BPM 7/8 Escher Microtonal Brass + SUPERHOT 0.55x Chrono-Shear!
            let ch_on = (7.2..8.9).contains(&t_sec);
            (
                SoundtrackProfile::EscherMicrotonalBrass,
                640.0,
                0.82,
                4,
                true,
                ch_on,
                false,
            )
        } else {
            // Segment 3 (10.2..15.0s): Act III 140-BPM Event: Infinity Phrygian Glitch-Choir S-OMEGA Finale!
            (
                SoundtrackProfile::EventInfinityGlitchChoir,
                920.0,
                1.0,
                5,
                true,
                false,
                false,
            )
        };

        mixer.update_full_context(
            Vec3::new(0.0, 14.0, 6.0),
            Vec3::new(1.0, 0.0, 0.0),
            speed,
            false,
            style,
            AudioEnvironmentState {
                profile: prof,
                active_enemies: enemies,
                boss_active: boss,
                chrono_shear_active: chrono,
                zipline_active: zip,
                zipline_speed_ups: if zip { 1420.0 } else { 0.0 },
                gravity_folded: (5.6..7.0).contains(&t_sec),
            },
        );

        // Trigger signature Milestone v2.2 foley cues across the medley!
        if t_sec >= 0.45 && !fired_cues[0] {
            fired_cues[0] = true;
            mixer.trigger(SfxEvent::local(SfxKind::AstrolabeDiscLaunch));
        }
        if t_sec >= 0.72 && !fired_cues[1] {
            fired_cues[1] = true;
            mixer.trigger(SfxEvent::at(SfxKind::AstrolabeRicochet1, Vec3::new(-4.5, 14.0, 12.0)));
        }
        if t_sec >= 0.96 && !fired_cues[2] {
            fired_cues[2] = true;
            mixer.trigger(SfxEvent::at(SfxKind::AstrolabeRicochet2, Vec3::new(5.0, 14.5, 15.0)));
        }
        if t_sec >= 1.20 && !fired_cues[3] {
            fired_cues[3] = true;
            mixer.trigger(SfxEvent::at(SfxKind::AstrolabeRicochet3, Vec3::new(-1.5, 15.0, 18.0)));
        }
        if t_sec >= 1.60 && !fired_cues[4] {
            fired_cues[4] = true;
            mixer.trigger(SfxEvent::local(SfxKind::ZiplineLatch));
        }
        if t_sec >= 3.38 && !fired_cues[5] {
            fired_cues[5] = true;
            mixer.trigger(SfxEvent::local(SfxKind::ZiplineSuperVault));
        }
        if t_sec >= 4.10 && !fired_cues[6] {
            fired_cues[6] = true;
            mixer.trigger(SfxEvent::at(SfxKind::HydroCapacitorBlast, Vec3::new(6.0, 10.0, 14.0)));
        }
        if t_sec >= 7.20 && !fired_cues[7] {
            fired_cues[7] = true;
            mixer.trigger(SfxEvent::local(SfxKind::ChronoShearPulse));
        }
        if t_sec >= 11.40 && !fired_cues[8] {
            fired_cues[8] = true;
            mixer.trigger(SfxEvent::local(SfxKind::WardChainLightning));
        }
        if t_sec >= 13.60 && !fired_cues[9] {
            fired_cues[9] = true;
            mixer.trigger(SfxEvent::local(SfxKind::RankUpFanfare));
        }

        let n = (total_frames - rendered).min(block_frames);
        mixer.mix_stereo_block(&mut blk[..n * 2]);
        // Smooth 80ms fade-out tail at end of 15s WAV
        for i in 0..n {
            let gf = rendered + i;
            let rem = total_frames.saturating_sub(gf);
            let fade = if rem < 3840 {
                (rem as f32) / 3840.0
            } else {
                1.0
            };
            let l = ((blk[i * 2] as f32) * fade) as i16;
            let r = ((blk[i * 2 + 1] as f32) * fade) as i16;
            pcm_all.push(l);
            pcm_all.push(r);
        }
        rendered += n;
    }

    write_pcm16_stereo_wav(path, GAME_AUDIO_RATE, &pcm_all)
}

// =============================================================================
// Win32 winmm.dll Dynamic Double-Buffered waveOut Backend (Always Typechecked!)
// =============================================================================
#[repr(C, packed)]
#[derive(Copy, Clone)]
pub struct WaveFormatEx {
    pub w_format_tag: u16,
    pub n_channels: u16,
    pub n_samples_per_sec: u32,
    pub n_avg_bytes_per_sec: u32,
    pub n_block_align: u16,
    pub w_bits_per_sample: u16,
    pub cb_size: u16,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct WaveHdr {
    pub lp_data: *mut u8,
    pub dw_buffer_length: u32,
    pub dw_bytes_recorded: u32,
    pub dw_user: usize,
    pub dw_flags: u32,
    pub dw_loops: u32,
    pub lp_next: *mut WaveHdr,
    pub reserved: usize,
}

type WaveOutOpenFn = unsafe extern "system" fn(
    *mut *mut c_void,
    u32,
    *const WaveFormatEx,
    usize,
    usize,
    u32,
) -> i32;
type WaveOutHdrFn = unsafe extern "system" fn(*mut c_void, *mut WaveHdr, u32) -> i32;
type WaveOutSimpleFn = unsafe extern "system" fn(*mut c_void) -> i32;

#[derive(Copy, Clone)]
struct WinMmFns {
    open: WaveOutOpenFn,
    prepare: WaveOutHdrFn,
    unprepare: WaveOutHdrFn,
    write: WaveOutHdrFn,
    reset: WaveOutSimpleFn,
    close: WaveOutSimpleFn,
}

#[cfg(windows)]
fn load_winmm_fns() -> Option<WinMmFns> {
    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryA(name: *const u8) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, proc_name: *const u8) -> *mut c_void;
    }
    unsafe {
        let h = LoadLibraryA(b"winmm.dll\0".as_ptr());
        if h.is_null() {
            return None;
        }
        let sym = |s: &[u8]| -> *mut c_void { GetProcAddress(h, s.as_ptr()) };
        let p_open = sym(b"waveOutOpen\0");
        let p_prep = sym(b"waveOutPrepareHeader\0");
        let p_unpr = sym(b"waveOutUnprepareHeader\0");
        let p_writ = sym(b"waveOutWrite\0");
        let p_rset = sym(b"waveOutReset\0");
        let p_clos = sym(b"waveOutClose\0");
        if p_open.is_null()
            || p_prep.is_null()
            || p_unpr.is_null()
            || p_writ.is_null()
            || p_rset.is_null()
            || p_clos.is_null()
        {
            return None;
        }
        Some(WinMmFns {
            open: std::mem::transmute(p_open),
            prepare: std::mem::transmute(p_prep),
            unprepare: std::mem::transmute(p_unpr),
            write: std::mem::transmute(p_writ),
            reset: std::mem::transmute(p_rset),
            close: std::mem::transmute(p_clos),
        })
    }
}

#[cfg(not(windows))]
fn load_winmm_fns() -> Option<WinMmFns> {
    None
}

pub struct LiveAudioEngine {
    pub mixer: Arc<Mutex<SpatialAudioMixer>>,
    stop_flag: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    pub hardware_active: bool,
}

impl LiveAudioEngine {
    pub fn start() -> Self {
        let mixer = Arc::new(Mutex::new(SpatialAudioMixer::new()));
        let stop_flag = Arc::new(AtomicBool::new(false));
        let fns = match load_winmm_fns() {
            Some(f) => f,
            None => {
                return Self {
                    mixer,
                    stop_flag,
                    worker: None,
                    hardware_active: false,
                };
            }
        };

        let mix_clone = Arc::clone(&mixer);
        let stop_clone = Arc::clone(&stop_flag);
        let ready_pair = Arc::new((Mutex::new(None::<bool>), std::sync::Condvar::new()));
        let ready_clone = Arc::clone(&ready_pair);

        let handle = thread::spawn(move || unsafe {
            let wfx = WaveFormatEx {
                w_format_tag: 1, // WAVE_FORMAT_PCM
                n_channels: 2,
                n_samples_per_sec: GAME_AUDIO_RATE,
                n_avg_bytes_per_sec: GAME_AUDIO_RATE * 4,
                n_block_align: 4,
                w_bits_per_sample: 16,
                cb_size: 0,
            };
            let mut hwo: *mut c_void = ptr::null_mut();
            let rc = (fns.open)(&mut hwo, WAVE_MAPPER, &wfx, 0, 0, 0);
            if rc != 0 || hwo.is_null() {
                let (lk, cv) = &*ready_clone;
                if let Ok(mut g) = lk.lock() {
                    *g = Some(false);
                    cv.notify_all();
                }
                return;
            }

            let hdr_sz = std::mem::size_of::<WaveHdr>() as u32;
            let mut pcm_blocks: Vec<Box<[i16; WAVE_BUF_FRAMES * 2]>> = (0..WAVE_BUF_COUNT)
                .map(|_| Box::new([0i16; WAVE_BUF_FRAMES * 2]))
                .collect();
            let mut hdrs: Vec<Box<WaveHdr>> = (0..WAVE_BUF_COUNT)
                .map(|i| {
                    Box::new(WaveHdr {
                        lp_data: pcm_blocks[i].as_mut_ptr() as *mut u8,
                        dw_buffer_length: (WAVE_BUF_FRAMES * 4) as u32,
                        dw_bytes_recorded: 0,
                        dw_user: 0,
                        dw_flags: 0,
                        dw_loops: 0,
                        lp_next: ptr::null_mut(),
                        reserved: 0,
                    })
                })
                .collect();

            for i in 0..WAVE_BUF_COUNT {
                if let Ok(mut m) = mix_clone.lock() {
                    m.mix_stereo_block(&mut *pcm_blocks[i]);
                }
                let h_ptr: *mut WaveHdr = &mut *hdrs[i];
                let _ = (fns.prepare)(hwo, h_ptr, hdr_sz);
                let _ = (fns.write)(hwo, h_ptr, hdr_sz);
            }

            {
                let (lk, cv) = &*ready_clone;
                if let Ok(mut g) = lk.lock() {
                    *g = Some(true);
                    cv.notify_all();
                }
            }

            while !stop_clone.load(Ordering::Relaxed) {
                let mut refilled = false;
                for i in 0..WAVE_BUF_COUNT {
                    let flg = ptr::read_volatile(&hdrs[i].dw_flags);
                    if (flg & WHDR_DONE) != 0 {
                        if let Ok(mut m) = mix_clone.lock() {
                            m.mix_stereo_block(&mut *pcm_blocks[i]);
                        }
                        let h_ptr: *mut WaveHdr = &mut *hdrs[i];
                        let _ = (fns.write)(hwo, h_ptr, hdr_sz);
                        refilled = true;
                    }
                }
                if !refilled {
                    thread::sleep(Duration::from_millis(4));
                }
            }

            let _ = (fns.reset)(hwo);
            for i in 0..WAVE_BUF_COUNT {
                let h_ptr: *mut WaveHdr = &mut *hdrs[i];
                let _ = (fns.unprepare)(hwo, h_ptr, hdr_sz);
            }
            let _ = (fns.close)(hwo);
        });

        let hw_ok = {
            let (lk, cv) = &*ready_pair;
            let mut g = lk.lock().unwrap_or_else(|e| e.into_inner());
            while g.is_none() {
                let (ng, timeout) = cv
                    .wait_timeout(g, Duration::from_millis(800))
                    .unwrap_or_else(|e| e.into_inner());
                g = ng;
                if timeout.timed_out() {
                    break;
                }
            }
            g.unwrap_or(false)
        };

        Self {
            mixer,
            stop_flag,
            worker: Some(handle),
            hardware_active: hw_ok,
        }
    }

    pub fn push_events(&self, pos: Vec3, right: Vec3, speed_ups: f32, grappling: bool, events: &[SfxEvent]) {
        self.push_events_with_style(pos, right, speed_ups, grappling, 0.0, events);
    }

    pub fn push_events_with_style(
        &self,
        pos: Vec3,
        right: Vec3,
        speed_ups: f32,
        grappling: bool,
        style_intensity: f32,
        events: &[SfxEvent],
    ) {
        if let Ok(mut m) = self.mixer.lock() {
            m.update_listener_with_style(pos, right, speed_ups, grappling, style_intensity);
            for &ev in events {
                m.trigger(ev);
            }
        }
    }

    pub fn push_events_v2(
        &self,
        world: &SdfCsgWorld,
        pos: Vec3,
        right: Vec3,
        speed_ups: f32,
        grappling: bool,
        style_intensity: f32,
        env: AudioEnvironmentState,
        events: &[SfxEvent],
    ) {
        // Compute 1-ray 3D SDF wall occlusion outside the audio mutex so the WinMM worker never contends!
        let mut occ_events = [SfxEvent::local(SfxKind::Footstep); MAX_VOICES];
        let take_n = events.len().min(MAX_VOICES);
        let start_idx = events.len() - take_n;
        for (dst_i, &ev) in events[start_idx..].iter().enumerate() {
            let mut e = ev;
            if let Some(wpos) = e.world_pos {
                if e.occlusion <= 0.0 {
                    e.occlusion = compute_sdf_wall_occlusion(world, pos, wpos);
                }
            }
            occ_events[dst_i] = e;
        }
        if let Ok(mut m) = self.mixer.lock() {
            m.update_full_context(pos, right, speed_ups, grappling, style_intensity, env);
            for &ev in &occ_events[..take_n] {
                m.trigger(ev);
            }
        }
    }

    pub fn set_mix_mode(&self, mode: AudioMixMode) {
        if let Ok(mut m) = self.mixer.lock() {
            m.set_mix_mode(mode);
        }
    }

    pub fn cycle_mix_mode(&self) -> AudioMixMode {
        if let Ok(mut m) = self.mixer.lock() {
            m.cycle_mix_mode()
        } else {
            AudioMixMode::AdaptiveFull
        }
    }

    pub fn toggle_bgm(&self) -> bool {
        if let Ok(mut m) = self.mixer.lock() {
            m.bgm_enabled = !m.bgm_enabled;
            m.mix_mode = if m.bgm_enabled {
                AudioMixMode::AdaptiveFull
            } else {
                AudioMixMode::CombatFocus
            };
            m.bgm_enabled
        } else {
            false
        }
    }
}

impl Drop for LiveAudioEngine {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
    }
}
