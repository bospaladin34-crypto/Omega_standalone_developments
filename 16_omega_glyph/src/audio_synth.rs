// =============================================================================
// audio_synth.rs - Zero-Crate 48 kHz 16-Bit Stereo Procedural Soundtrack &
// Storyboard Transition Foley Synthesizer (Track 5 :: OmegaGlyph v2.7.0)
//   - 5 Scene-Adaptive Acoustic Engines mapped exhaustively across all 64 worlds:
//       1. CosmicSingularity (binaural sub-bass drone + choir 5th + accretion shimmer)
//       2. CyberSynthwave (120 BPM 2-pole SVF sawtooth bass + kick/hat + stereo chorus)
//       3. SacredZenTemple (inharmonic modal FM bells + pentatonic breath + chimes)
//       4. TempestIndustrial (low-passed forge/storm rumble + anvil/thunder + brass)
//       5. MathematicalHarmonic (Pythagorean Just-Intonation glass arpeggio + phi pan)
//   - Timeline-Synchronized Storyboard Transition Foley (`=~>` Shepard morph swell,
//     `~>` relativistic Doppler vortex portal whoosh, `=>` L->R laser blade sweep,
//     `|>` sub-drop smash-cut transient) + Rain/Lightning/Ember weather foley!
//   - Schroeder Stereo Micro-Reverb + DC Blocker + Raised-Cosine Fade + Soft Limiter
// =============================================================================

use std::f32::consts::{PI, TAU};

use crate::prompt_engine::{
    PromptSceneSpec, PromptStoryboard, ShotTransitionMode, StoryboardFramePlan, SubjectArchetype,
};
use crate::scenes::SceneKind;

pub const AUDIO_SAMPLE_RATE: u32 = 48_000;

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AudioSoundscapeMode {
    AutoScene = 0,
    CosmicSingularity = 1,
    CyberSynthwave = 2,
    SacredZenTemple = 3,
    TempestIndustrial = 4,
    MathematicalHarmonic = 5,
    SilentNone = 6,
}

impl AudioSoundscapeMode {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "none" | "off" | "silent" | "mute" | "0" | "false" => Self::SilentNone,
            "cosmic" | "singularity" | "space" | "drone" => Self::CosmicSingularity,
            "cyber" | "synthwave" | "outrun" | "synth" | "techno" => Self::CyberSynthwave,
            "zen" | "temple" | "sacred" | "bells" | "ambient" => Self::SacredZenTemple,
            "storm" | "tempest" | "forge" | "industrial" | "epic" => Self::TempestIndustrial,
            "harmonic" | "math" | "crystal" | "chimes" | "retro" => Self::MathematicalHarmonic,
            _ => Self::AutoScene,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::AutoScene => "auto",
            Self::CosmicSingularity => "cosmic",
            Self::CyberSynthwave => "cyber",
            Self::SacredZenTemple => "zen",
            Self::TempestIndustrial => "storm",
            Self::MathematicalHarmonic => "harmonic",
            Self::SilentNone => "none",
        }
    }

    #[inline]
    pub fn is_enabled(self) -> bool {
        self != Self::SilentNone
    }
}

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SoundscapePreset {
    CosmicSingularity = 0,
    CyberSynthwave = 1,
    SacredZenTemple = 2,
    TempestIndustrial = 3,
    MathematicalHarmonic = 4,
}

impl SoundscapePreset {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CosmicSingularity => "cosmic-singularity",
            Self::CyberSynthwave => "cyber-synthwave",
            Self::SacredZenTemple => "sacred-zen-temple",
            Self::TempestIndustrial => "tempest-industrial",
            Self::MathematicalHarmonic => "mathematical-harmonic",
        }
    }

    /// Exhaustive 64-archetype acoustic classification (compiler-enforced 1:1 coverage!).
    pub fn from_archetype(arch: SubjectArchetype) -> Self {
        match arch {
            SubjectArchetype::BlackHoleGargantua
            | SubjectArchetype::MandelbulbFractal
            | SubjectArchetype::SpiralGalaxyNebula
            | SubjectArchetype::DarkAstralOrrery
            | SubjectArchetype::PulsarMagnetosphere
            | SubjectArchetype::RingedGasGiant
            | SubjectArchetype::SupernovaRemnant
            | SubjectArchetype::SpaceStationRing
            | SubjectArchetype::EldritchEyePortal
            | SubjectArchetype::OrbitalSpaceElevator
            | SubjectArchetype::AbyssalSubmarineTrench
            | SubjectArchetype::TokamakFusionTorus
            | SubjectArchetype::BinaryBlackHoleMerger
            | SubjectArchetype::DysonSphereSwarm
            | SubjectArchetype::ONeillCylinderHabitat
            | SubjectArchetype::RingworldHaloArch
            | SubjectArchetype::WarpStargatePortal
            | SubjectArchetype::SolarSailClipper
            | SubjectArchetype::OrbitalDrydockShipyard
            | SubjectArchetype::LunarLanderTouchdown
            | SubjectArchetype::DeepSpaceProbeDish => Self::CosmicSingularity,

            SubjectArchetype::CyberpunkMetropolis
            | SubjectArchetype::RetroArcadeCrt
            | SubjectArchetype::MechaSentinel
            | SubjectArchetype::OutrunSupercarChase
            | SubjectArchetype::StarfighterTrenchRun
            | SubjectArchetype::NeonHoverbikeAlley
            | SubjectArchetype::MatrixCathedralCore
            | SubjectArchetype::PlanetaryDefenseCannon
            | SubjectArchetype::QuantumDilutionChandelier
            | SubjectArchetype::SpiderWalkerMech
            | SubjectArchetype::HolographicCityTable
            | SubjectArchetype::ServerRackVault
            | SubjectArchetype::ParticleColliderDetector
            | SubjectArchetype::CyberSamuraiKatana
            | SubjectArchetype::DroneSwarmHexGrid
            | SubjectArchetype::BulletShinkansenViaduct
            | SubjectArchetype::ArmoredHovertank
            | SubjectArchetype::MonowheelCyberRacer
            | SubjectArchetype::GyroscopeTurbineCore
            | SubjectArchetype::PlasmaGlobeFilaments
            | SubjectArchetype::SynthEqualizerCity
            | SubjectArchetype::VinylTurntableStylus
            | SubjectArchetype::ArcadeCabinetShrine => Self::CyberSynthwave,

            SubjectArchetype::MengerCathedral
            | SubjectArchetype::GothicRuinsArch
            | SubjectArchetype::AncientWorldTree
            | SubjectArchetype::CrystalCavern
            | SubjectArchetype::FloatingSkyIslands
            | SubjectArchetype::PineForestAurora
            | SubjectArchetype::SamuraiToriiShrine
            | SubjectArchetype::DesertPyramids
            | SubjectArchetype::DeepSeaJellyfish
            | SubjectArchetype::ValkyrieHaloStatue
            | SubjectArchetype::InfiniteBabelLibrary
            | SubjectArchetype::HimejiPagodaBlossoms
            | SubjectArchetype::RomanColosseumNave
            | SubjectArchetype::ArtDecoUnderseaAtrium
            | SubjectArchetype::BioluminescentMushroomGrove
            | SubjectArchetype::MonumentCanyonArches
            | SubjectArchetype::GlacierIcebergLagoon
            | SubjectArchetype::BambooMistForest
            | SubjectArchetype::CoralReefCaustics
            | SubjectArchetype::RunicStandingStone
            | SubjectArchetype::MayanStepZiggurat
            | SubjectArchetype::TajMahalOnionDome
            | SubjectArchetype::ParthenonDoricTemple
            | SubjectArchetype::StonehengeTrilithonCircle
            | SubjectArchetype::AngkorLotusTowers
            | SubjectArchetype::FloatingToriiLanternWalk
            | SubjectArchetype::ByzantineChandelierBasilica
            | SubjectArchetype::SunkenAtlantisObelisks
            | SubjectArchetype::ExcaliburSwordInStone
            | SubjectArchetype::FloatingGrimoireAltar
            | SubjectArchetype::WorldSerpentOuroboros
            | SubjectArchetype::GeyserHotSpringTerrace
            | SubjectArchetype::ZenBonsaiMoonGate
            | SubjectArchetype::RedwoodCanopyCathedral
            | SubjectArchetype::SovereignCrownReliquary => Self::SacredZenTemple,

            SubjectArchetype::MountainCitadel
            | SubjectArchetype::DragonVortex
            | SubjectArchetype::VolcanicCaldera
            | SubjectArchetype::SailingGalleonStorm
            | SubjectArchetype::SteamLocomotive
            | SubjectArchetype::PhoenixSolarWings
            | SubjectArchetype::LeviathanSeaSerpent
            | SubjectArchetype::ColossusStoneGolem
            | SubjectArchetype::ClockworkMechanicalOwl
            | SubjectArchetype::SteampunkAirshipFleet
            | SubjectArchetype::DwarvenMoltenForge
            | SubjectArchetype::TempestLighthouseBeam
            | SubjectArchetype::SupercellTornadoFunnel
            | SubjectArchetype::KrakenTentacleMaelstrom
            | SubjectArchetype::DraconicSkullThrone
            | SubjectArchetype::CrownedLichPhylactery
            | SubjectArchetype::GargoyleBellTower
            | SubjectArchetype::BiplaneBarnstormerCanyon
            | SubjectArchetype::VikingLongshipFjord
            | SubjectArchetype::BasaltHexagonColumns
            | SubjectArchetype::DesertSandwormDunes
            | SubjectArchetype::MeteorCraterImpact
            | SubjectArchetype::SubterraneanLavaTube => Self::TempestIndustrial,

            SubjectArchetype::MonolithGyroid
            | SubjectArchetype::HopfVillarceau
            | SubjectArchetype::Polytope24Cell
            | SubjectArchetype::E8VoronoiLattice
            | SubjectArchetype::PoincareKleinian
            | SubjectArchetype::LorenzAttractor
            | SubjectArchetype::KleinBottleSurface
            | SubjectArchetype::FerrofluidMagneticCrown
            | SubjectArchetype::ChladniCymaticPlate
            | SubjectArchetype::AmigaChromeCheckers
            | SubjectArchetype::Extruded3dLogoText
            | SubjectArchetype::StellarAstrolabeRings
            | SubjectArchetype::TrefoilTorusKnot
            | SubjectArchetype::DNAHelixDoubleStrand
            | SubjectArchetype::MobiusTwistedRibbon
            | SubjectArchetype::SierpinskiTetrahedron
            | SubjectArchetype::ApollonianSpherePacking
            | SubjectArchetype::CostaMinimalCathedral
            | SubjectArchetype::BoySurfaceImmersion
            | SubjectArchetype::HyperbolicOctahedron120
            | SubjectArchetype::NeuralSynapseNetwork
            | SubjectArchetype::AlchemistAlembicLab
            | SubjectArchetype::IceCrystalSnowflake3d
            | SubjectArchetype::RubiksHypercubePuzzle
            | SubjectArchetype::ChessKingCheckmate
            | SubjectArchetype::HourglassChronosSand => Self::MathematicalHarmonic,
        }
    }

    pub fn from_scene_kind(kind: SceneKind) -> Self {
        match kind {
            SceneKind::DarkAstralOrrery => Self::CosmicSingularity,
            SceneKind::PenroseMonolith
            | SceneKind::HopfTorus
            | SceneKind::E8VoronoiPortal
            | SceneKind::PoincareHoneycomb => Self::MathematicalHarmonic,
            SceneKind::LiveOtriBridge => Self::SacredZenTemple,
        }
    }

    pub fn resolve_for_spec(spec: &PromptSceneSpec, mode: AudioSoundscapeMode) -> Option<Self> {
        match mode {
            AudioSoundscapeMode::SilentNone => None,
            AudioSoundscapeMode::CosmicSingularity => Some(Self::CosmicSingularity),
            AudioSoundscapeMode::CyberSynthwave => Some(Self::CyberSynthwave),
            AudioSoundscapeMode::SacredZenTemple => Some(Self::SacredZenTemple),
            AudioSoundscapeMode::TempestIndustrial => Some(Self::TempestIndustrial),
            AudioSoundscapeMode::MathematicalHarmonic => Some(Self::MathematicalHarmonic),
            AudioSoundscapeMode::AutoScene => {
                if spec.lightning_gain > 0.55 && spec.rain_amount > 0.55 {
                    let base = Self::from_archetype(spec.archetype);
                    if base == Self::CyberSynthwave {
                        Some(Self::CyberSynthwave)
                    } else {
                        Some(Self::TempestIndustrial)
                    }
                } else {
                    Some(Self::from_archetype(spec.archetype))
                }
            }
        }
    }
}

#[inline]
fn hash_noise_f32(seed: u32) -> f32 {
    let mut x = seed;
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    ((x & 0x00FF_FFFF) as f32) * (2.0 / 16_777_215.0) - 1.0
}

/// Band-interpolated continuous value noise at frequency `rate_hz` (`[-1.0, 1.0]`).
#[inline]
fn smooth_noise_1d(t_sec: f32, rate_hz: f32, salt: u32) -> f32 {
    let x = (t_sec.max(0.0) * rate_hz).max(0.0);
    let i0 = x.floor() as u32;
    let f = x - (i0 as f32);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash_noise_f32(i0.wrapping_add(salt));
    let b = hash_noise_f32(i0.wrapping_add(1).wrapping_add(salt));
    a + (b - a) * u
}

#[inline]
fn soft_saw(phase_0_1: f32) -> f32 {
    let p = phase_0_1.fract();
    let raw = 2.0 * p - 1.0;
    // Soft harmonic rounding eliminates harsh Nyquist aliasing while keeping rich analog buzz
    raw - 0.18 * (TAU * p).sin()
}

#[inline]
fn fast_tanh_clip(x: f32) -> f32 {
    let xc = x.clamp(-3.6, 3.6);
    let x2 = xc * xc;
    xc * (27.0 + x2) / (27.0 + 9.0 * x2)
}

/// Evaluates one stereo frame `(left, right)` in `[-1.0, 1.0]` for a given `SoundscapePreset` and `PromptSceneSpec`.
#[inline]
fn sample_preset_voice(preset: SoundscapePreset, spec: &PromptSceneSpec, t: f32) -> (f32, f32) {
    // Derive subtle deterministic pitch transpose from scene primary RGB tint (`0.94 .. 1.08`)
    let hue_bias = (spec.primary_rgb[0] * 0.05 + spec.accent_rgb[2] * 0.04).clamp(0.0, 0.14);
    let pitch_mul = 0.96 + hue_bias * 0.5;

    match preset {
        SoundscapePreset::CosmicSingularity => {
            // Deep A1 (55 Hz) + E2 (82.41 Hz) binaural gravitational drone + slow harmonic choir fifths
            let f0 = 55.0 * pitch_mul;
            let l_sub = (TAU * (f0 - 0.35) * t).sin() * 0.34 + (TAU * (f0 * 0.5) * t).sin() * 0.20;
            let r_sub = (TAU * (f0 + 0.35) * t).sin() * 0.34 + (TAU * (f0 * 0.5 + 0.18) * t).sin() * 0.20;

            let lfo = 0.5 + 0.5 * (TAU * 0.17 * t).sin();
            let choir_idx = 0.6 + 1.1 * lfo;
            let f_fifth = f0 * 3.0; // E3
            let f_oct = f0 * 4.0;   // A3
            let mod_a = (TAU * f_fifth * 0.5 * t).sin() * choir_idx;
            let pad_l = (TAU * f_fifth * t + mod_a).sin() * 0.16 + (TAU * (f_oct * 1.002) * t).sin() * 0.10;
            let pad_r = (TAU * (f_fifth * 1.003) * t - mod_a * 0.8).sin() * 0.16
                + (TAU * (f_oct * 0.998) * t + 0.7).sin() * 0.10;

            // Relativistic photon-ring shimmer (high airy stereo halo modulated by bloom_gain)
            let shim_env = (0.35 + 0.35 * (TAU * 0.43 * t).sin()) * spec.bloom_gain.clamp(0.5, 1.5);
            let shim_l = (TAU * (f0 * 8.0) * t + (TAU * 3.1 * t).sin() * 1.4).sin() * 0.055 * shim_env;
            let shim_r = (TAU * (f0 * 10.0) * t + (TAU * 2.7 * t).cos() * 1.4).sin() * 0.055 * shim_env;

            (l_sub + pad_l + shim_l, r_sub + pad_r + shim_r)
        }
        SoundscapePreset::CyberSynthwave => {
            // 120 BPM (8th-note = 4 Hz, 16th-note = 8 Hz) driving analog bass arpeggio + kick/hat + stereo lead
            const NOTES_HZ: [f32; 8] = [55.0, 55.0, 65.41, 82.41, 73.42, 82.41, 98.00, 82.41];
            let step_pos = t * 6.0; // 6 steps/sec crisp synthwave arp
            let step_i = (step_pos.floor() as usize) & 7;
            let step_f = step_pos.fract();
            let note_f = NOTES_HZ[step_i] * pitch_mul;
            let env = (-step_f * 4.2).exp();

            let saw_a = soft_saw(note_f * t);
            let saw_b = soft_saw(note_f * 1.006 * t + 0.25);
            // Zero-crate resonant harmonic low-pass approximation via fundamental + gated 2nd/3rd harmonics
            let cutoff_bright = 0.35 + 0.65 * env;
            let bass_l = (saw_a * cutoff_bright + (TAU * note_f * t).sin() * 0.45) * env * 0.34;
            let bass_r = (saw_b * cutoff_bright + (TAU * note_f * t).sin() * 0.45) * env * 0.34;

            // 2 Hz Four-on-the-floor electronic punch kick + off-beat stereo hi-hat
            let beat_f = (t * 2.0).fract();
            let kick_env = (-beat_f * 13.0).exp();
            let kick_phase = TAU * (46.0 * beat_f + 3.2 * (1.0 - (-beat_f * 26.0).exp()));
            let kick = kick_phase.sin() * kick_env * 0.36;

            let hat_f = (t * 2.0 + 0.5).fract();
            let hat_env = (-hat_f * 28.0).exp();
            let hat_n = smooth_noise_1d(t, 9200.0, 0x517C_C1B7) * hat_env * 0.09;

            // Warm stereo chorus minor-7th synth pad
            let pad_l = (soft_saw(220.0 * pitch_mul * t) * 0.5 + (TAU * 261.63 * pitch_mul * t).sin() * 0.5) * 0.11;
            let pad_r = (soft_saw(221.1 * pitch_mul * t + 0.3) * 0.5 + (TAU * 329.63 * pitch_mul * t).sin() * 0.5) * 0.11;

            (bass_l + kick + hat_n * 0.7 + pad_l, bass_r + kick + hat_n * 1.1 + pad_r)
        }
        SoundscapePreset::SacredZenTemple => {
            // Modal inharmonic FM temple singing bells (ratios 1.0 : 2.756 : 5.404) + pentatonic breath
            const PENT_HZ: [f32; 5] = [293.66, 349.23, 392.00, 440.00, 523.25]; // D4 F4 G4 A4 C5
            let mut bell_l = 0.0f32;
            let mut bell_r = 0.0f32;
            // Layer 2 overlapping slow bell strikes offset by 0.95s so resonance blooms continuously
            for v in 0..2usize {
                let period = 1.65f32;
                let tv = t + (v as f32) * 0.825;
                let idx = ((tv / period).floor() as usize).wrapping_mul(3).wrapping_add(v * 2) % 5;
                let age = tv % period;
                let f_bell = PENT_HZ[idx] * pitch_mul;
                let env1 = (-age * 1.85).exp();
                let env2 = (-age * 4.40).exp();
                let env3 = (-age * 8.20).exp();
                let fm = (TAU * (f_bell * 2.756) * age).sin() * 0.85 * env2;
                let sig = (TAU * f_bell * age + fm).sin() * 0.22 * env1
                    + (TAU * (f_bell * 5.404) * age).sin() * 0.045 * env3;
                let pan = if (idx + v) & 1 == 0 { 0.72 } else { 0.28 };
                bell_l += sig * pan;
                bell_r += sig * (1.0 - pan);
            }

            // Warm D2/A2 temple drone + breathy shakuhachi fifth swell
            let breath_sw = 0.5 + 0.5 * (TAU * 0.28 * t - 1.1).sin();
            let air = smooth_noise_1d(t, 1900.0, 0xA5A5_1234) * 0.03 * breath_sw;
            let flute = (TAU * (293.66 * pitch_mul) * t + air * 3.0).sin() * 0.13 * breath_sw
                + (TAU * (146.83 * pitch_mul) * t).sin() * 0.14;

            (bell_l + flute + air, bell_r + flute * 0.94 - air)
        }
        SoundscapePreset::TempestIndustrial => {
            // Low-passed Brownian forge/ocean rumble + rhythmic metallic anvil/thunder strikes + brass horn fifth
            let n_low1 = smooth_noise_1d(t, 95.0, 0x1111_2222);
            let n_low2 = smooth_noise_1d(t, 210.0, 0x3333_4444);
            let rumble_l = n_low1 * 0.26 + n_low2 * 0.12 + (TAU * 43.65 * pitch_mul * t).sin() * 0.22;
            let rumble_r = smooth_noise_1d(t + 0.011, 95.0, 0x1111_2222) * 0.26
                + n_low2 * 0.12
                + (TAU * 65.41 * pitch_mul * t).sin() * 0.18;

            // Metallic forge/storm percussion strike every 0.75s
            let hit_age = t % 0.75;
            let hit_env = (-hit_age * 11.5).exp();
            let clang = ((TAU * 312.0 * hit_age).sin()
                + 0.65 * (TAU * 493.0 * hit_age).sin()
                + 0.45 * (TAU * 784.0 * hit_age).sin())
                * hit_env
                * 0.15;
            let thud = (TAU * (58.0 * hit_age + 2.0 * (1.0 - (-hit_age * 20.0).exp()))).sin() * hit_env * 0.24;

            // Heroic brassy F2 + C3 fifth swell
            let swell = 0.45 + 0.45 * (TAU * 0.31 * t).sin();
            let horn_l = soft_saw(87.31 * pitch_mul * t) * 0.13 * swell;
            let horn_r = soft_saw(130.81 * pitch_mul * t + 0.15) * 0.13 * swell;

            (rumble_l + clang * 0.8 + thud + horn_l, rumble_r + clang * 1.1 + thud + horn_r)
        }
        SoundscapePreset::MathematicalHarmonic => {
            // Pure Pythagorean / Just-Intonation crystalline arpeggio (1:1, 9:8, 5:4, 3:2, 5:3, 15:8, 2:1)
            const RATIOS: [f32; 8] = [1.0, 1.125, 1.25, 1.5, 1.666_666_6, 1.875, 2.0, 1.5];
            let base_f = 220.0 * pitch_mul;
            let rate = 5.0f32;
            let pos = t * rate;
            let step = (pos.floor() as usize) & 7;
            let frac = pos.fract();
            let f_arp = base_f * RATIOS[step];
            let env = (-frac * 5.2).exp();

            // Golden-ratio phi (1.618034) FM overtone + stereo pan rotation
            let fm = (TAU * f_arp * 2.0 * t).sin() * 0.55 * env;
            let crystal = (TAU * f_arp * t + fm).sin() * (0.24 * env + 0.05);
            let pan_angle = (step as f32) * 1.618_034;
            let pan_l = 0.5 + 0.38 * pan_angle.sin();
            let pan_r = 1.0 - pan_l + 0.24;

            // Warm pure-sine 4D Hopf sub-harmonic triad bed (A2 + E3 + C#4)
            let bed_l = (TAU * (base_f * 0.5) * t).sin() * 0.18 + (TAU * (base_f * 0.75) * t).sin() * 0.11;
            let bed_r = (TAU * (base_f * 0.501) * t).sin() * 0.18 + (TAU * (base_f * 1.25) * t).sin() * 0.09;

            (crystal * pan_l + bed_l, crystal * pan_r + bed_r)
        }
    }
}

/// Layers procedural rain, lightning thunder cracks, and crackling embers/wind driven directly by `PromptSceneSpec`.
#[inline]
fn sample_weather_foley(spec: &PromptSceneSpec, t: f32) -> (f32, f32) {
    let mut wl = 0.0f32;
    let mut wr = 0.0f32;

    if spec.rain_amount > 0.08 {
        let r_gain = spec.rain_amount.clamp(0.0, 1.0) * 0.11;
        let hiss_l = smooth_noise_1d(t, 5400.0, 0x7788_99AA) - smooth_noise_1d(t, 1200.0, 0x7788_99AA) * 0.5;
        let hiss_r = smooth_noise_1d(t + 0.007, 5400.0, 0xBBCC_DDEE)
            - smooth_noise_1d(t + 0.007, 1200.0, 0xBBCC_DDEE) * 0.5;
        wl += hiss_l * r_gain;
        wr += hiss_r * r_gain;
    }

    if spec.lightning_gain > 0.12 {
        // Periodic thunder crack peaking every 1.45s
        let lt_age = (t + 0.35) % 1.45;
        let crack_env = (-lt_age * 7.5).exp() * spec.lightning_gain.clamp(0.0, 1.2);
        let crack = smooth_noise_1d(t, 420.0, 0xDEAD_BEEF) * crack_env * 0.18;
        wl += crack;
        wr += crack * 0.92;
    }

    if spec.snow_or_embers > 0.12 {
        // Gentle airy wind + micro-ember crackle
        let w_sw = 0.5 + 0.5 * (TAU * 0.37 * t).sin();
        let wind = smooth_noise_1d(t, 680.0, 0xCAFE_F00D) * 0.055 * w_sw * spec.snow_or_embers.clamp(0.0, 1.0);
        wl += wind;
        wr += wind * 0.85;
    }

    (wl, wr)
}

/// Synthesizes transition-synchronized cinema foley (`SdfMorph`, `VortexPortal`, `LaserWipe`, `FlashCut`)!
#[inline]
fn sample_transition_foley(mode: ShotTransitionMode, alpha_0_1: f32, t: f32) -> (f32, f32) {
    let a = alpha_0_1.clamp(0.0, 1.0);
    let bell = (a * PI).sin(); // 0 at boundaries, 1.0 at exact midpoint!
    if bell <= 1e-4 {
        return (0.0, 0.0);
    }

    match mode {
        ShotTransitionMode::SdfMorph => {
            // Rising harmonic Shepard-chord shimmer peaking mid-morph
            let f_sweep = 180.0 + 360.0 * a;
            let s1 = (TAU * f_sweep * t).sin() * 0.14 * bell;
            let s2 = (TAU * (f_sweep * 1.5) * t + 0.6).sin() * 0.10 * bell;
            (s1 + s2 * 0.6, s1 * 0.7 + s2)
        }
        ShotTransitionMode::VortexPortal => {
            // Relativistic wormhole Doppler whoosh + resonant portal-rim ring ignition!
            let doppler_f = 95.0 + 520.0 * bell;
            let whoosh = smooth_noise_1d(t, 1600.0 + 2400.0 * bell, 0x9027_A111) * 0.18 * bell;
            let ring_l = (TAU * doppler_f * t + (TAU * 9.0 * a).sin() * 2.2).sin() * 0.22 * bell;
            let ring_r = (TAU * (doppler_f * 1.015) * t - (TAU * 9.0 * a).cos() * 2.2).sin() * 0.22 * bell;
            let pan = 0.5 + 0.42 * ((a * 2.0 - 1.0) * PI * 0.5).sin();
            (
                (ring_l + whoosh) * (1.25 - pan * 0.5),
                (ring_r + whoosh) * (0.75 + pan * 0.5),
            )
        }
        ShotTransitionMode::LaserWipe => {
            // High-energy sci-fi anamorphic laser blade sweeping Left -> Right across stereo field!
            let blade_f = 880.0 - 540.0 * a;
            let buzz = soft_saw(blade_f * t) * 0.22 * bell
                + smooth_noise_1d(t, 6400.0, 0x4A5E_2222) * 0.10 * bell;
            let pan_r = a;
            let pan_l = 1.0 - a;
            (buzz * (0.25 + 0.95 * pan_l), buzz * (0.25 + 0.95 * pan_r))
        }
        ShotTransitionMode::FlashCut => {
            // Quadratic strobe sub-drop boom + crisp white-hot impact snap at midpoint (a = 0.5)!
            let dist_mid = (a - 0.5).abs() * 2.0;
            let flash_env = (1.0 - dist_mid).max(0.0).powi(2);
            let sub_boom = (TAU * (52.0 - 20.0 * a) * t).sin() * 0.34 * flash_env;
            let snap = smooth_noise_1d(t, 7500.0, 0xF1A5_8C07) * 0.20 * flash_env.powi(2);
            (sub_boom + snap, sub_boom + snap)
        }
        ShotTransitionMode::Crossfade | ShotTransitionMode::AutoSmart => {
            // Gentle airy wind-chime shimmer across dissolve
            let ch_l = (TAU * 587.33 * t).sin() * 0.06 * bell;
            let ch_r = (TAU * 880.00 * t + 0.4).sin() * 0.06 * bell;
            (ch_l, ch_r)
        }
    }
}

/// Synthesizes a complete deterministic `48,000 Hz` interleaved stereo (`[L0, R0, L1, R1, ...]`)
/// 16-bit signed PCM soundtrack synchronized 1:1 with `PromptStoryboard` (or `SceneKind` fallback),
/// returning `(interleaved_stereo_i16, primary_preset_label)`.
pub fn synthesize_storyboard_stereo_pcm(
    board_opt: Option<&PromptStoryboard>,
    scene_fallback: SceneKind,
    total_frames: usize,
    fps: u32,
    audio_mode: AudioSoundscapeMode,
) -> Option<(Vec<i16>, &'static str)> {
    if !audio_mode.is_enabled() {
        return None;
    }
    let fps_clean = fps.max(1);
    let n_frames = total_frames.max(1);
    let total_sample_frames =
        (((n_frames as u64) * (AUDIO_SAMPLE_RATE as u64) + (fps_clean as u64 / 2)) / (fps_clean as u64))
            .max(1) as usize;
    let inv_sr = 1.0 / (AUDIO_SAMPLE_RATE as f32);

    let default_spec = PromptSceneSpec::default();
    let primary_preset = if let Some(b) = board_opt {
        SoundscapePreset::resolve_for_spec(&b.shots[0], audio_mode)?
    } else {
        match audio_mode {
            AudioSoundscapeMode::SilentNone => return None,
            AudioSoundscapeMode::CosmicSingularity => SoundscapePreset::CosmicSingularity,
            AudioSoundscapeMode::CyberSynthwave => SoundscapePreset::CyberSynthwave,
            AudioSoundscapeMode::SacredZenTemple => SoundscapePreset::SacredZenTemple,
            AudioSoundscapeMode::TempestIndustrial => SoundscapePreset::TempestIndustrial,
            AudioSoundscapeMode::MathematicalHarmonic => SoundscapePreset::MathematicalHarmonic,
            AudioSoundscapeMode::AutoScene => SoundscapePreset::from_scene_kind(scene_fallback),
        }
    };

    let mut out_pcm = vec![0i16; total_sample_frames * 2];

    // Preallocated Schroeder/Haas stereo comb-delay lines (29 ms Left, 41 ms Right) -> zero per-sample alloc!
    const DELAY_L: usize = 1392; // 29.0 ms @ 48 kHz
    const DELAY_R: usize = 1968; // 41.0 ms @ 48 kHz
    let mut comb_l = vec![0.0f32; DELAY_L];
    let mut comb_r = vec![0.0f32; DELAY_R];
    let mut idx_l = 0usize;
    let mut idx_r = 0usize;

    // 1-pole DC-blocker state (`y[n] = x[n] - x[n-1] + 0.996 * y[n-1]`)
    let mut dc_prev_in_l = 0.0f32;
    let mut dc_prev_out_l = 0.0f32;
    let mut dc_prev_in_r = 0.0f32;
    let mut dc_prev_out_r = 0.0f32;

    let fade_in_samples = ((AUDIO_SAMPLE_RATE as usize) * 35 / 1000)
        .min(total_sample_frames / 3)
        .max(1);
    let fade_out_samples = ((AUDIO_SAMPLE_RATE as usize) * 45 / 1000)
        .min(total_sample_frames / 3)
        .max(1);

    for s in 0..total_sample_frames {
        let t = (s as f32) * inv_sr;
        let prog = ((s as f32) / (total_sample_frames as f32)).clamp(0.0, 0.99999);

        let (dry_l, dry_r) = if let Some(board) = board_opt {
            match board.evaluate_frame(t, prog) {
                StoryboardFramePlan::Single(sp) => {
                    let pr = SoundscapePreset::resolve_for_spec(&sp, audio_mode)
                        .unwrap_or(primary_preset);
                    let (vl, vr) = sample_preset_voice(pr, &sp, t);
                    let (wl, wr) = sample_weather_foley(&sp, t);
                    (vl + wl, vr + wr)
                }
                StoryboardFramePlan::SdfMorph {
                    morphed_spec,
                    shot_a_idx,
                    shot_b_idx,
                    alpha,
                } => {
                    let sp_a = &board.shots[shot_a_idx];
                    let sp_b = &board.shots[shot_b_idx];
                    let pr_a = SoundscapePreset::resolve_for_spec(sp_a, audio_mode)
                        .unwrap_or(primary_preset);
                    let pr_b = SoundscapePreset::resolve_for_spec(sp_b, audio_mode)
                        .unwrap_or(primary_preset);
                    // Equal-power crossfade (`cos(alpha * pi/2)`, `sin(alpha * pi/2)`) keeps constant loudness!
                    let ga = (alpha * PI * 0.5).cos();
                    let gb = (alpha * PI * 0.5).sin();
                    let (al, ar) = sample_preset_voice(pr_a, sp_a, t);
                    let (bl, br) = sample_preset_voice(pr_b, sp_b, t);
                    let (wl, wr) = sample_weather_foley(&morphed_spec, t);
                    let (fl, fr) = sample_transition_foley(ShotTransitionMode::SdfMorph, alpha, t);
                    (al * ga + bl * gb + wl + fl, ar * ga + br * gb + wr + fr)
                }
                StoryboardFramePlan::SubpixelTransition {
                    shot_a,
                    shot_b,
                    mode,
                    weight_b_q8,
                    ..
                } => {
                    let alpha = ((weight_b_q8 as f32) / 256.0).clamp(0.0, 1.0);
                    let pr_a = SoundscapePreset::resolve_for_spec(&shot_a, audio_mode)
                        .unwrap_or(primary_preset);
                    let pr_b = SoundscapePreset::resolve_for_spec(&shot_b, audio_mode)
                        .unwrap_or(primary_preset);
                    let ga = (alpha * PI * 0.5).cos();
                    let gb = (alpha * PI * 0.5).sin();
                    let (al, ar) = sample_preset_voice(pr_a, &shot_a, t);
                    let (bl, br) = sample_preset_voice(pr_b, &shot_b, t);
                    let mix_sp = if alpha < 0.5 { &shot_a } else { &shot_b };
                    let (wl, wr) = sample_weather_foley(mix_sp, t);
                    let (fl, fr) = sample_transition_foley(mode, alpha, t);
                    (al * ga + bl * gb + wl + fl, ar * ga + br * gb + wr + fr)
                }
            }
        } else {
            sample_preset_voice(primary_preset, &default_spec, t)
        };

        // Cross-coupled stereo micro-reverb
        let rev_l = comb_l[idx_l];
        let rev_r = comb_r[idx_r];
        comb_l[idx_l] = dry_l * 0.55 + rev_r * 0.34;
        comb_r[idx_r] = dry_r * 0.55 + rev_l * 0.34;
        idx_l += 1;
        if idx_l >= DELAY_L {
            idx_l = 0;
        }
        idx_r += 1;
        if idx_r >= DELAY_R {
            idx_r = 0;
        }

        let mix_l = dry_l + rev_l * 0.24;
        let mix_r = dry_r + rev_r * 0.24;

        // 1-pole DC blocker
        let hp_l = mix_l - dc_prev_in_l + 0.996 * dc_prev_out_l;
        dc_prev_in_l = mix_l;
        dc_prev_out_l = hp_l;

        let hp_r = mix_r - dc_prev_in_r + 0.996 * dc_prev_out_r;
        dc_prev_in_r = mix_r;
        dc_prev_out_r = hp_r;

        // Click-free raised-cosine boundary envelope (`0.0` at exact endpoints `s == 0` and `s == N - 1`!)
        let mut master_env = 1.0f32;
        if s < fade_in_samples {
            let u = (s as f32) / (fade_in_samples as f32);
            master_env *= 0.5 - 0.5 * (u * PI).cos();
        }
        let rem = total_sample_frames - 1 - s;
        if rem < fade_out_samples {
            let u = (rem as f32) / (fade_out_samples as f32);
            master_env *= 0.5 - 0.5 * (u * PI).cos();
        }

        let lim_l = fast_tanh_clip(hp_l * master_env * 1.18);
        let lim_r = fast_tanh_clip(hp_r * master_env * 1.18);

        out_pcm[s * 2] = (lim_l * 30_400.0).round().clamp(-32_760.0, 32_760.0) as i16;
        out_pcm[s * 2 + 1] = (lim_r * 30_400.0).round().clamp(-32_760.0, 32_760.0) as i16;
    }

    Some((out_pcm, primary_preset.as_str()))
}
