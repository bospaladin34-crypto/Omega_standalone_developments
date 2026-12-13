// =============================================================================
// prompt_engine.rs - 64-Archetype Multi-Subject CSG Natural-Language Text-to-3D,
// Soft Shadows & Ambient Occlusion, Extruded 3D Text, & Prompt FX Engine (v2.2.0)
//   - 64 Procedural 3D SDF & Volumetric Worlds (IDs 0..=63 shared 1:1 with GPU HLSL)
//   - Multi-Subject Smooth-Union CSG (`secondary_archetype` hero + companion/world)
//   - 6-Step Penumbra Soft Shadows + 4-Tap Tetrahedral/IQ Ambient Occlusion
//   - True 3D Extruded Beveled Text (`Extruded3dLogoText`) from FONT_8X16 ROM
// =============================================================================

use std::f32::consts::PI;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::Once;
use std::thread;
use std::time::Duration;

use crate::arena_render::HudBannerSpec;
use crate::codecs::RgbImage;
use crate::font_atlas::FONT_8X16;

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SubjectArchetype {
    // 00..13: v2.0 Core Worlds
    MonolithGyroid = 0,
    BlackHoleGargantua = 1,
    MengerCathedral = 2,
    MandelbulbFractal = 3,
    CyberpunkMetropolis = 4,
    MountainCitadel = 5,
    HopfVillarceau = 6,
    Polytope24Cell = 7,
    GothicRuinsArch = 8,
    SpiralGalaxyNebula = 9,
    E8VoronoiLattice = 10,
    PoincareKleinian = 11,
    DarkAstralOrrery = 12,
    DragonVortex = 13,
    // 14..31: v2.1 Worlds
    PulsarMagnetosphere = 14,
    RingedGasGiant = 15,
    SupernovaRemnant = 16,
    VolcanicCaldera = 17,
    AncientWorldTree = 18,
    CrystalCavern = 19,
    FloatingSkyIslands = 20,
    PineForestAurora = 21,
    SamuraiToriiShrine = 22,
    DesertPyramids = 23,
    SpaceStationRing = 24,
    RetroArcadeCrt = 25,
    SailingGalleonStorm = 26,
    MechaSentinel = 27,
    DeepSeaJellyfish = 28,
    SteamLocomotive = 29,
    LorenzAttractor = 30,
    KleinBottleSurface = 31,
    // 32..37: v2.2 Mythic Beasts & Bosses (+6)
    PhoenixSolarWings = 32,
    LeviathanSeaSerpent = 33,
    ColossusStoneGolem = 34,
    EldritchEyePortal = 35,
    ValkyrieHaloStatue = 36,
    ClockworkMechanicalOwl = 37,
    // 38..43: v2.2 Vehicles & Aerospace (+6)
    OutrunSupercarChase = 38,
    StarfighterTrenchRun = 39,
    SteampunkAirshipFleet = 40,
    AbyssalSubmarineTrench = 41,
    OrbitalSpaceElevator = 42,
    NeonHoverbikeAlley = 43,
    // 44..49: v2.2 Grand Interiors & Wonders (+6)
    InfiniteBabelLibrary = 44,
    DwarvenMoltenForge = 45,
    HimejiPagodaBlossoms = 46,
    TempestLighthouseBeam = 47,
    RomanColosseumNave = 48,
    ArtDecoUnderseaAtrium = 49,
    // 50..55: v2.2 Biomes & Natural Phenomena (+6)
    BioluminescentMushroomGrove = 50,
    MonumentCanyonArches = 51,
    GlacierIcebergLagoon = 52,
    BambooMistForest = 53,
    CoralReefCaustics = 54,
    SupercellTornadoFunnel = 55,
    // 56..59: v2.2 Physics, Cymatics & Mergers (+4)
    FerrofluidMagneticCrown = 56,
    TokamakFusionTorus = 57,
    ChladniCymaticPlate = 58,
    BinaryBlackHoleMerger = 59,
    // 60..63: v2.2 Demoscene, Runic & Extruded 3D Text (+4)
    AmigaChromeCheckers = 60,
    RunicStandingStone = 61,
    Extruded3dLogoText = 62,
    MatrixCathedralCore = 63,
    // 64..127: v2.8 Track-6 64-World Expansion (Total 128 Archetypes)
    DysonSphereSwarm = 64,
    ONeillCylinderHabitat = 65,
    RingworldHaloArch = 66,
    StellarAstrolabeRings = 67,
    WarpStargatePortal = 68,
    SolarSailClipper = 69,
    OrbitalDrydockShipyard = 70,
    PlanetaryDefenseCannon = 71,
    MayanStepZiggurat = 72,
    TajMahalOnionDome = 73,
    ParthenonDoricTemple = 74,
    StonehengeTrilithonCircle = 75,
    AngkorLotusTowers = 76,
    FloatingToriiLanternWalk = 77,
    ByzantineChandelierBasilica = 78,
    SunkenAtlantisObelisks = 79,
    TrefoilTorusKnot = 80,
    DNAHelixDoubleStrand = 81,
    MobiusTwistedRibbon = 82,
    SierpinskiTetrahedron = 83,
    ApollonianSpherePacking = 84,
    CostaMinimalCathedral = 85,
    BoySurfaceImmersion = 86,
    HyperbolicOctahedron120 = 87,
    QuantumDilutionChandelier = 88,
    SpiderWalkerMech = 89,
    HolographicCityTable = 90,
    ServerRackVault = 91,
    ParticleColliderDetector = 92,
    CyberSamuraiKatana = 93,
    DroneSwarmHexGrid = 94,
    NeuralSynapseNetwork = 95,
    KrakenTentacleMaelstrom = 96,
    ExcaliburSwordInStone = 97,
    DraconicSkullThrone = 98,
    FloatingGrimoireAltar = 99,
    CrownedLichPhylactery = 100,
    GargoyleBellTower = 101,
    AlchemistAlembicLab = 102,
    WorldSerpentOuroboros = 103,
    BulletShinkansenViaduct = 104,
    BiplaneBarnstormerCanyon = 105,
    ArmoredHovertank = 106,
    LunarLanderTouchdown = 107,
    DeepSpaceProbeDish = 108,
    MonowheelCyberRacer = 109,
    VikingLongshipFjord = 110,
    GyroscopeTurbineCore = 111,
    BasaltHexagonColumns = 112,
    DesertSandwormDunes = 113,
    GeyserHotSpringTerrace = 114,
    MeteorCraterImpact = 115,
    IceCrystalSnowflake3d = 116,
    ZenBonsaiMoonGate = 117,
    RedwoodCanopyCathedral = 118,
    SubterraneanLavaTube = 119,
    PlasmaGlobeFilaments = 120,
    SynthEqualizerCity = 121,
    VinylTurntableStylus = 122,
    ArcadeCabinetShrine = 123,
    RubiksHypercubePuzzle = 124,
    ChessKingCheckmate = 125,
    HourglassChronosSand = 126,
    SovereignCrownReliquary = 127,
}

impl SubjectArchetype {
    pub const ALL: [SubjectArchetype; 128] = [
        Self::MonolithGyroid,
        Self::BlackHoleGargantua,
        Self::MengerCathedral,
        Self::MandelbulbFractal,
        Self::CyberpunkMetropolis,
        Self::MountainCitadel,
        Self::HopfVillarceau,
        Self::Polytope24Cell,
        Self::GothicRuinsArch,
        Self::SpiralGalaxyNebula,
        Self::E8VoronoiLattice,
        Self::PoincareKleinian,
        Self::DarkAstralOrrery,
        Self::DragonVortex,
        Self::PulsarMagnetosphere,
        Self::RingedGasGiant,
        Self::SupernovaRemnant,
        Self::VolcanicCaldera,
        Self::AncientWorldTree,
        Self::CrystalCavern,
        Self::FloatingSkyIslands,
        Self::PineForestAurora,
        Self::SamuraiToriiShrine,
        Self::DesertPyramids,
        Self::SpaceStationRing,
        Self::RetroArcadeCrt,
        Self::SailingGalleonStorm,
        Self::MechaSentinel,
        Self::DeepSeaJellyfish,
        Self::SteamLocomotive,
        Self::LorenzAttractor,
        Self::KleinBottleSurface,
        Self::PhoenixSolarWings,
        Self::LeviathanSeaSerpent,
        Self::ColossusStoneGolem,
        Self::EldritchEyePortal,
        Self::ValkyrieHaloStatue,
        Self::ClockworkMechanicalOwl,
        Self::OutrunSupercarChase,
        Self::StarfighterTrenchRun,
        Self::SteampunkAirshipFleet,
        Self::AbyssalSubmarineTrench,
        Self::OrbitalSpaceElevator,
        Self::NeonHoverbikeAlley,
        Self::InfiniteBabelLibrary,
        Self::DwarvenMoltenForge,
        Self::HimejiPagodaBlossoms,
        Self::TempestLighthouseBeam,
        Self::RomanColosseumNave,
        Self::ArtDecoUnderseaAtrium,
        Self::BioluminescentMushroomGrove,
        Self::MonumentCanyonArches,
        Self::GlacierIcebergLagoon,
        Self::BambooMistForest,
        Self::CoralReefCaustics,
        Self::SupercellTornadoFunnel,
        Self::FerrofluidMagneticCrown,
        Self::TokamakFusionTorus,
        Self::ChladniCymaticPlate,
        Self::BinaryBlackHoleMerger,
        Self::AmigaChromeCheckers,
        Self::RunicStandingStone,
        Self::Extruded3dLogoText,
        Self::MatrixCathedralCore,
        Self::DysonSphereSwarm,
        Self::ONeillCylinderHabitat,
        Self::RingworldHaloArch,
        Self::StellarAstrolabeRings,
        Self::WarpStargatePortal,
        Self::SolarSailClipper,
        Self::OrbitalDrydockShipyard,
        Self::PlanetaryDefenseCannon,
        Self::MayanStepZiggurat,
        Self::TajMahalOnionDome,
        Self::ParthenonDoricTemple,
        Self::StonehengeTrilithonCircle,
        Self::AngkorLotusTowers,
        Self::FloatingToriiLanternWalk,
        Self::ByzantineChandelierBasilica,
        Self::SunkenAtlantisObelisks,
        Self::TrefoilTorusKnot,
        Self::DNAHelixDoubleStrand,
        Self::MobiusTwistedRibbon,
        Self::SierpinskiTetrahedron,
        Self::ApollonianSpherePacking,
        Self::CostaMinimalCathedral,
        Self::BoySurfaceImmersion,
        Self::HyperbolicOctahedron120,
        Self::QuantumDilutionChandelier,
        Self::SpiderWalkerMech,
        Self::HolographicCityTable,
        Self::ServerRackVault,
        Self::ParticleColliderDetector,
        Self::CyberSamuraiKatana,
        Self::DroneSwarmHexGrid,
        Self::NeuralSynapseNetwork,
        Self::KrakenTentacleMaelstrom,
        Self::ExcaliburSwordInStone,
        Self::DraconicSkullThrone,
        Self::FloatingGrimoireAltar,
        Self::CrownedLichPhylactery,
        Self::GargoyleBellTower,
        Self::AlchemistAlembicLab,
        Self::WorldSerpentOuroboros,
        Self::BulletShinkansenViaduct,
        Self::BiplaneBarnstormerCanyon,
        Self::ArmoredHovertank,
        Self::LunarLanderTouchdown,
        Self::DeepSpaceProbeDish,
        Self::MonowheelCyberRacer,
        Self::VikingLongshipFjord,
        Self::GyroscopeTurbineCore,
        Self::BasaltHexagonColumns,
        Self::DesertSandwormDunes,
        Self::GeyserHotSpringTerrace,
        Self::MeteorCraterImpact,
        Self::IceCrystalSnowflake3d,
        Self::ZenBonsaiMoonGate,
        Self::RedwoodCanopyCathedral,
        Self::SubterraneanLavaTube,
        Self::PlasmaGlobeFilaments,
        Self::SynthEqualizerCity,
        Self::VinylTurntableStylus,
        Self::ArcadeCabinetShrine,
        Self::RubiksHypercubePuzzle,
        Self::ChessKingCheckmate,
        Self::HourglassChronosSand,
        Self::SovereignCrownReliquary,
    ];

    #[inline]
    pub fn id(self) -> u32 {
        self as u8 as u32
    }

    pub fn is_pure_2d_or_analytic(self) -> bool {
        matches!(
            self,
            Self::BlackHoleGargantua
                | Self::SpiralGalaxyNebula
                | Self::E8VoronoiLattice
                | Self::PoincareKleinian
                | Self::DarkAstralOrrery
                | Self::PulsarMagnetosphere
                | Self::RingedGasGiant
                | Self::SupernovaRemnant
                | Self::PineForestAurora
                | Self::RetroArcadeCrt
                | Self::LorenzAttractor
                | Self::EldritchEyePortal
                | Self::BinaryBlackHoleMerger
        )
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::MonolithGyroid => "monolith-gyroid",
            Self::BlackHoleGargantua => "black-hole-gargantua",
            Self::MengerCathedral => "menger-cathedral",
            Self::MandelbulbFractal => "mandelbulb-fractal",
            Self::CyberpunkMetropolis => "cyberpunk-metropolis",
            Self::MountainCitadel => "mountain-citadel",
            Self::HopfVillarceau => "hopf-villarceau",
            Self::Polytope24Cell => "polytope-24cell",
            Self::GothicRuinsArch => "gothic-ruins-arch",
            Self::SpiralGalaxyNebula => "spiral-galaxy-nebula",
            Self::E8VoronoiLattice => "e8-voronoi-lattice",
            Self::PoincareKleinian => "poincare-kleinian",
            Self::DarkAstralOrrery => "dark-astral-orrery",
            Self::DragonVortex => "dragon-vortex",
            Self::PulsarMagnetosphere => "pulsar-magnetosphere",
            Self::RingedGasGiant => "ringed-gas-giant",
            Self::SupernovaRemnant => "supernova-remnant",
            Self::VolcanicCaldera => "volcanic-caldera",
            Self::AncientWorldTree => "ancient-world-tree",
            Self::CrystalCavern => "crystal-cavern",
            Self::FloatingSkyIslands => "floating-sky-islands",
            Self::PineForestAurora => "pine-forest-aurora",
            Self::SamuraiToriiShrine => "samurai-torii-shrine",
            Self::DesertPyramids => "desert-pyramids",
            Self::SpaceStationRing => "space-station-ring",
            Self::RetroArcadeCrt => "retro-arcade-crt",
            Self::SailingGalleonStorm => "sailing-galleon-storm",
            Self::MechaSentinel => "mecha-sentinel",
            Self::DeepSeaJellyfish => "deep-sea-jellyfish",
            Self::SteamLocomotive => "steam-locomotive",
            Self::LorenzAttractor => "lorenz-attractor",
            Self::KleinBottleSurface => "klein-bottle-surface",
            Self::PhoenixSolarWings => "phoenix-solar-wings",
            Self::LeviathanSeaSerpent => "leviathan-sea-serpent",
            Self::ColossusStoneGolem => "colossus-stone-golem",
            Self::EldritchEyePortal => "eldritch-eye-portal",
            Self::ValkyrieHaloStatue => "valkyrie-halo-statue",
            Self::ClockworkMechanicalOwl => "clockwork-mechanical-owl",
            Self::OutrunSupercarChase => "outrun-supercar-chase",
            Self::StarfighterTrenchRun => "starfighter-trench-run",
            Self::SteampunkAirshipFleet => "steampunk-airship-fleet",
            Self::AbyssalSubmarineTrench => "abyssal-submarine-trench",
            Self::OrbitalSpaceElevator => "orbital-space-elevator",
            Self::NeonHoverbikeAlley => "neon-hoverbike-alley",
            Self::InfiniteBabelLibrary => "infinite-babel-library",
            Self::DwarvenMoltenForge => "dwarven-molten-forge",
            Self::HimejiPagodaBlossoms => "himeji-pagoda-blossoms",
            Self::TempestLighthouseBeam => "tempest-lighthouse-beam",
            Self::RomanColosseumNave => "roman-colosseum-nave",
            Self::ArtDecoUnderseaAtrium => "art-deco-undersea-atrium",
            Self::BioluminescentMushroomGrove => "bioluminescent-mushroom-grove",
            Self::MonumentCanyonArches => "monument-canyon-arches",
            Self::GlacierIcebergLagoon => "glacier-iceberg-lagoon",
            Self::BambooMistForest => "bamboo-mist-forest",
            Self::CoralReefCaustics => "coral-reef-caustics",
            Self::SupercellTornadoFunnel => "supercell-tornado-funnel",
            Self::FerrofluidMagneticCrown => "ferrofluid-magnetic-crown",
            Self::TokamakFusionTorus => "tokamak-fusion-torus",
            Self::ChladniCymaticPlate => "chladni-cymatic-plate",
            Self::BinaryBlackHoleMerger => "binary-black-hole-merger",
            Self::AmigaChromeCheckers => "amiga-chrome-checkers",
            Self::RunicStandingStone => "runic-standing-stone",
            Self::Extruded3dLogoText => "extruded-3d-logo-text",
            Self::MatrixCathedralCore => "matrix-cathedral-core",
            Self::DysonSphereSwarm => "dyson-sphere-swarm",
            Self::ONeillCylinderHabitat => "oneill-cylinder-habitat",
            Self::RingworldHaloArch => "ringworld-halo-arch",
            Self::StellarAstrolabeRings => "stellar-astrolabe-rings",
            Self::WarpStargatePortal => "warp-stargate-portal",
            Self::SolarSailClipper => "solar-sail-clipper",
            Self::OrbitalDrydockShipyard => "orbital-drydock-shipyard",
            Self::PlanetaryDefenseCannon => "planetary-defense-cannon",
            Self::MayanStepZiggurat => "mayan-step-ziggurat",
            Self::TajMahalOnionDome => "taj-mahal-onion-dome",
            Self::ParthenonDoricTemple => "parthenon-doric-temple",
            Self::StonehengeTrilithonCircle => "stonehenge-trilithon-circle",
            Self::AngkorLotusTowers => "angkor-lotus-towers",
            Self::FloatingToriiLanternWalk => "floating-torii-lantern-walk",
            Self::ByzantineChandelierBasilica => "byzantine-chandelier-basilica",
            Self::SunkenAtlantisObelisks => "sunken-atlantis-obelisks",
            Self::TrefoilTorusKnot => "trefoil-torus-knot",
            Self::DNAHelixDoubleStrand => "dna-helix-double-strand",
            Self::MobiusTwistedRibbon => "mobius-twisted-ribbon",
            Self::SierpinskiTetrahedron => "sierpinski-tetrahedron",
            Self::ApollonianSpherePacking => "apollonian-sphere-packing",
            Self::CostaMinimalCathedral => "costa-minimal-cathedral",
            Self::BoySurfaceImmersion => "boy-surface-immersion",
            Self::HyperbolicOctahedron120 => "hyperbolic-octahedron-120",
            Self::QuantumDilutionChandelier => "quantum-dilution-chandelier",
            Self::SpiderWalkerMech => "spider-walker-mech",
            Self::HolographicCityTable => "holographic-city-table",
            Self::ServerRackVault => "server-rack-vault",
            Self::ParticleColliderDetector => "particle-collider-detector",
            Self::CyberSamuraiKatana => "cyber-samurai-katana",
            Self::DroneSwarmHexGrid => "drone-swarm-hexgrid",
            Self::NeuralSynapseNetwork => "neural-synapse-network",
            Self::KrakenTentacleMaelstrom => "kraken-tentacle-maelstrom",
            Self::ExcaliburSwordInStone => "excalibur-sword-in-stone",
            Self::DraconicSkullThrone => "draconic-skull-throne",
            Self::FloatingGrimoireAltar => "floating-grimoire-altar",
            Self::CrownedLichPhylactery => "crowned-lich-phylactery",
            Self::GargoyleBellTower => "gargoyle-bell-tower",
            Self::AlchemistAlembicLab => "alchemist-alembic-lab",
            Self::WorldSerpentOuroboros => "world-serpent-ouroboros",
            Self::BulletShinkansenViaduct => "bullet-shinkansen-viaduct",
            Self::BiplaneBarnstormerCanyon => "biplane-barnstormer-canyon",
            Self::ArmoredHovertank => "armored-hovertank",
            Self::LunarLanderTouchdown => "lunar-lander-touchdown",
            Self::DeepSpaceProbeDish => "deep-space-probe-dish",
            Self::MonowheelCyberRacer => "monowheel-cyber-racer",
            Self::VikingLongshipFjord => "viking-longship-fjord",
            Self::GyroscopeTurbineCore => "gyroscope-turbine-core",
            Self::BasaltHexagonColumns => "basalt-hexagon-columns",
            Self::DesertSandwormDunes => "desert-sandworm-dunes",
            Self::GeyserHotSpringTerrace => "geyser-hot-spring-terrace",
            Self::MeteorCraterImpact => "meteor-crater-impact",
            Self::IceCrystalSnowflake3d => "ice-crystal-snowflake-3d",
            Self::ZenBonsaiMoonGate => "zen-bonsai-moon-gate",
            Self::RedwoodCanopyCathedral => "redwood-canopy-cathedral",
            Self::SubterraneanLavaTube => "subterranean-lava-tube",
            Self::PlasmaGlobeFilaments => "plasma-globe-filaments",
            Self::SynthEqualizerCity => "synth-equalizer-city",
            Self::VinylTurntableStylus => "vinyl-turntable-stylus",
            Self::ArcadeCabinetShrine => "arcade-cabinet-shrine",
            Self::RubiksHypercubePuzzle => "rubiks-hypercube-puzzle",
            Self::ChessKingCheckmate => "chess-king-checkmate",
            Self::HourglassChronosSand => "hourglass-chronos-sand",
            Self::SovereignCrownReliquary => "sovereign-crown-reliquary",
        }
    }

    pub fn sample_prompt(self) -> &'static str {
        match self {
            Self::MonolithGyroid => "golden crystal monolith gyroid levitating over penrose floor with aurora",
            Self::BlackHoleGargantua => "crimson black hole gargantua over reflective ocean with golden aurora, dolly zoom, \"OMEGA\"",
            Self::MengerCathedral => "emerald and gold menger cathedral sanctum with floating embers and mist",
            Self::MandelbulbFractal => "bioluminescent cyan and magenta alien mandelbulb fractal bloom in nebula",
            Self::CyberpunkMetropolis => "neon pink and cyan cyberpunk metropolis skyscrapers in heavy rain, fly through",
            Self::MountainCitadel => "icy mountain citadel peaks in blizzard snow under emerald aurora borealis",
            Self::HopfVillarceau => "interlinked golden and cyan 4d hopf villarceau torus rings in deep space",
            Self::Polytope24Cell => "violet and cyan 24-cell hypercube polytope over penrose floor with shockwave",
            Self::GothicRuinsArch => "gothic ruins ogival cloister arches under crimson eclipse sun",
            Self::SpiralGalaxyNebula => "andromeda spiral galaxy cosmic dust arms with golden core and star clusters",
            Self::E8VoronoiLattice => "sapphire and gold e8 voronoi 8d crystal lattice portal",
            Self::PoincareKleinian => "crimson and gold poincare hyperbolic kleinian kaleidoscope disk",
            Self::DarkAstralOrrery => "vedic jyotisha zodiac astral orrery with rahu solar eclipse corona",
            Self::DragonVortex => "emerald and gold helical dragon thuum vortex over reflective sea",
            Self::PulsarMagnetosphere => "electric cyan pulsar magnetosphere with twin relativistic polar jets",
            Self::RingedGasGiant => "golden and cobalt ringed saturn gas giant planet with ice rings and moons",
            Self::SupernovaRemnant => "magenta and cyan filamentary supernova remnant shock shell in deep space",
            Self::VolcanicCaldera => "erupting volcanic caldera lava crater with magma rivers and rising embers",
            Self::AncientWorldTree => "colossal emerald and golden yggdrasil ancient world tree with fireflies",
            Self::CrystalCavern => "subterranean amethyst and cyan crystal cavern geode stalactites",
            Self::FloatingSkyIslands => "floating sky islands laputa archipelago with waterfalls at sunset",
            Self::PineForestAurora => "misty boreal pine forest taiga silhouette under emerald northern lights",
            Self::SamuraiToriiShrine => "crimson samurai torii shrine gate over misty lake under blood moon",
            Self::DesertPyramids => "golden giza desert pyramids and sahara dunes under twin suns at dusk",
            Self::SpaceStationRing => "rotating silver and cyan stanford orbital space station ring",
            Self::RetroArcadeCrt => "retro arcade outrun sunset synthwave sun with crt scanlines",
            Self::SailingGalleonStorm => "sailing galleon tall pirate ship on stormy ocean waves with lightning",
            Self::MechaSentinel => "crimson and cyan armored mecha gundam sentinel titan in rain",
            Self::DeepSeaJellyfish => "bioluminescent neon pink and cyan deep sea medusa jellyfish pulsing",
            Self::SteamLocomotive => "midnight steam locomotive express train crossing viaduct bridge with embers",
            Self::LorenzAttractor => "glowing cyan and violet lorenz strange attractor chaos butterfly",
            Self::KleinBottleSurface => "iridescent emerald and magenta klein bottle non-orientable surface",
            Self::PhoenixSolarWings => "blazing gold and crimson phoenix firebird with solar wings and embers",
            Self::LeviathanSeaSerpent => "colossal emerald leviathan sea serpent breaching stormy ocean waves",
            Self::ColossusStoneGolem => "ancient obsidian colossus stone golem guardian with glowing amber rune core",
            Self::EldritchEyePortal => "violet and crimson eldritch abyssal eye portal in cosmic void",
            Self::ValkyrieHaloStatue => "ivory and golden winged valkyrie statue with radiant spear halo",
            Self::ClockworkMechanicalOwl => "golden brass clockwork mechanical owl with interlocking astrolabe gears",
            Self::OutrunSupercarChase => "magenta and cyan outrun supercar sports car speeding on neon laser grid",
            Self::StarfighterTrenchRun => "silver and scarlet starfighter spacecraft banking through trench run",
            Self::SteampunkAirshipFleet => "copper and gold steampunk zeppelin airship fleet above sunset clouds",
            Self::AbyssalSubmarineTrench => "cobalt deep ocean submarine submersible scanning hydrothermal trench",
            Self::OrbitalSpaceElevator => "towering silver and cyan orbital space elevator tether megastructure",
            Self::NeonHoverbikeAlley => "cyan and neon pink hoverbike lightcycle racing with plasma trail",
            Self::InfiniteBabelLibrary => "amber and bronze infinite library of babel hexagonal escher staircases",
            Self::DwarvenMoltenForge => "orange and bronze dwarven molten forge hall with giant hammer and anvil",
            Self::HimejiPagodaBlossoms => "vermilion and rose himeji pagoda temple with drifting sakura blossoms",
            Self::TempestLighthouseBeam => "coastal tempest lighthouse cliff casting golden beam over stormy waves",
            Self::RomanColosseumNave => "golden ivory roman colosseum amphitheater colonnade arches at dusk",
            Self::ArtDecoUnderseaAtrium => "emerald and brass art deco rapture undersea observatory atrium",
            Self::BioluminescentMushroomGrove => "cyan and violet bioluminescent giant mushroom grove with glowing spores",
            Self::MonumentCanyonArches => "burnt orange monument canyon sandstone mesa arches at golden sunset",
            Self::GlacierIcebergLagoon => "frost cyan and sapphire polar glacier iceberg lagoon with mirror water",
            Self::BambooMistForest => "verdant emerald zen bamboo grove swaying in morning mist",
            Self::CoralReefCaustics => "turquoise and rose underwater coral reef domes with sunlit caustics",
            Self::SupercellTornadoFunnel => "dark cobalt supercell cyclone tornado funnel with forked lightning",
            Self::FerrofluidMagneticCrown => "chrome silver and cyan ferrofluid magnetic spike crown over obsidian",
            Self::TokamakFusionTorus => "violet and electric cyan tokamak magnetic fusion plasma chamber",
            Self::ChladniCymaticPlate => "golden and cyan chladni cymatic standing wave resonance plate",
            Self::BinaryBlackHoleMerger => "crimson and gold binary black hole merger inspiral gravitational waves",
            Self::AmigaChromeCheckers => "demoscene amiga bouncing chrome sphere over red and silver checker floor",
            Self::RunicStandingStone => "skyrim runic standing stone carved monolith with cyan sovereign beam",
            Self::Extruded3dLogoText => "metallic gold and cyan extruded 3d text monument \"OMEGA\"",
            Self::MatrixCathedralCore => "emerald matrix digital rain data core pillars in pitch black void",
            Self::DysonSphereSwarm => "golden and cyan dyson sphere swarm orbital collector rings around blazing star",
            Self::ONeillCylinderHabitat => "rotating silver and emerald oneill cylinder habitat colony drum in orbit",
            Self::RingworldHaloArch => "sapphire and gold ringworld halo megaring arch ribbon in starfield",
            Self::StellarAstrolabeRings => "brass and cyan stellar armillary astrolabe gimbal rings over mirror floor",
            Self::WarpStargatePortal => "cobalt and gold warp stargate chevron portal ring over obsidian floor",
            Self::SolarSailClipper => "golden and silver solar sail clipper yacht unfurling photon wings in space",
            Self::OrbitalDrydockShipyard => "cyan and amber orbital drydock shipyard gantry cradling battlecruiser hull",
            Self::PlanetaryDefenseCannon => "crimson and steel planetary defense railgun cannon turret firing skyward",
            Self::MayanStepZiggurat => "golden sandstone mayan step ziggurat chichen pyramid temple at sunset",
            Self::TajMahalOnionDome => "ivory and gold taj mahal onion dome mausoleum with minarets over mirror pool",
            Self::ParthenonDoricTemple => "marble ivory parthenon doric acropolis temple columns under golden sunbeams",
            Self::StonehengeTrilithonCircle => "emerald aurora over stonehenge trilithon sarsen megalith circle in mist",
            Self::AngkorLotusTowers => "golden bronze angkor wat lotus quincunx sanctuary towers over mirror pond",
            Self::FloatingToriiLanternWalk => "vermilion fushimi inari torii lantern arcade walkway over misty mirror water",
            Self::ByzantineChandelierBasilica => "golden byzantine hagia basilica dome with suspended polycandelon chandelier",
            Self::SunkenAtlantisObelisks => "turquoise and gold sunken atlantis concentric canal rings and glyph obelisks",
            Self::TrefoilTorusKnot => "iridescent cyan and gold trefoil torus knot topological ribbon over mirror floor",
            Self::DNAHelixDoubleStrand => "bioluminescent cyan and magenta dna double helix base pair strands rotating",
            Self::MobiusTwistedRibbon => "golden and violet mobius twisted ribbon non-orientable band over penrose floor",
            Self::SierpinskiTetrahedron => "emerald and gold sierpinski tetrahedron 3d fractal pyramid lattice",
            Self::ApollonianSpherePacking => "sapphire and amber apollonian sphere packing 3d kleinian foam crystal",
            Self::CostaMinimalCathedral => "rose gold and cyan schwarz costa minimal surface triply periodic pavilion",
            Self::BoySurfaceImmersion => "violet and gold boy surface projective three-lobed topological immersion",
            Self::HyperbolicOctahedron120 => "electric cyan and gold hyperbolic octahedron 120-cell stereographic cage",
            Self::QuantumDilutionChandelier => "polished gold and cyan quantum dilution refrigerator chandelier core",
            Self::SpiderWalkerMech => "crimson and gunmetal spider walker hexapod mech striding across rainy street",
            Self::HolographicCityTable => "electric cyan and violet holographic city command table projecting skyscrapers",
            Self::ServerRackVault => "emerald and cyan datacenter server rack vault corridor over mirror floor",
            Self::ParticleColliderDetector => "cobalt and gold cern particle collider muon wheel detector barrel",
            Self::CyberSamuraiKatana => "neon crimson and silver cyber samurai katana blade shrine with sakura petals",
            Self::DroneSwarmHexGrid => "electric cyan and orange quadrotor drone swarm hexgrid formation in sky",
            Self::NeuralSynapseNetwork => "violet and electric cyan 3d neural synapse dendritic network pulsing",
            Self::KrakenTentacleMaelstrom => "emerald and violet kraken tentacle maelstrom rising from stormy ocean",
            Self::ExcaliburSwordInStone => "golden and cyan excalibur broadsword in stone altar with divine sunbeams",
            Self::DraconicSkullThrone => "crimson and obsidian draconic skull sovereign throne with rising embers",
            Self::FloatingGrimoireAltar => "violet and gold floating arcane grimoire spellbook altar with glowing runes",
            Self::CrownedLichPhylactery => "emerald and silver crowned lich phylactery soul crystal over obsidian",
            Self::GargoyleBellTower => "bronze and crimson gothic gargoyle bell tower belfry swinging in thunderstorm",
            Self::AlchemistAlembicLab => "amber and emerald alchemist alembic glass retort flask and helical coil",
            Self::WorldSerpentOuroboros => "emerald and gold world serpent ouroboros ring biting its tail in space",
            Self::BulletShinkansenViaduct => "white and cobalt bullet shinkansen high speed maglev gliding over mirror lake",
            Self::BiplaneBarnstormerCanyon => "scarlet and gold vintage biplane barnstormer banking above sunset clouds",
            Self::ArmoredHovertank => "cobalt and cyan armored plasma hovertank gliding over synthwave laser grid",
            Self::LunarLanderTouchdown => "gold foil and silver apollo lunar lander touchdown module over crater rim",
            Self::DeepSpaceProbeDish => "gold and silver voyager deep space probe parabolic dish in cosmic nebula",
            Self::MonowheelCyberRacer => "neon magenta and cyan gyroscopic monowheel cyber racer banking on wet asphalt",
            Self::VikingLongshipFjord => "bronze and sapphire viking drakkar longship sailing aurora fjord waves",
            Self::GyroscopeTurbineCore => "electric cyan and brass counter-spinning gyroscope turbine reactor core",
            Self::BasaltHexagonColumns => "obsidian and cyan giants causeway basalt hexagon columns by ocean surf",
            Self::DesertSandwormDunes => "amber and burnt orange colossal arrakis desert sandworm breaching dunes",
            Self::GeyserHotSpringTerrace => "turquoise and gold travertine geyser hot spring terrace erupting mist",
            Self::MeteorCraterImpact => "molten orange and violet meteor asteroid crater impact shockwave embers",
            Self::IceCrystalSnowflake3d => "frost cyan and silver 3d dendritic ice crystal snowflake in snowfall",
            Self::ZenBonsaiMoonGate => "emerald and rose zen bonsai tree framed inside circular stone moon gate",
            Self::RedwoodCanopyCathedral => "golden and emerald giant sequoia redwood canopy cathedral with sunbeams",
            Self::SubterraneanLavaTube => "orange magma and obsidian subterranean lava tube cavern arch with embers",
            Self::PlasmaGlobeFilaments => "electric violet and cyan tesla plasma globe filaments over obsidian desk",
            Self::SynthEqualizerCity => "neon magenta and cyan 3d audio spectrum synth equalizer bar towers pulsing",
            Self::VinylTurntableStylus => "gold and neon pink vinyl record turntable platter and glowing tonearm stylus",
            Self::ArcadeCabinetShrine => "neon pink and electric cyan upright arcade cabinet machine on synthwave grid",
            Self::RubiksHypercubePuzzle => "crimson gold and cyan twisting 3x3 rubiks puzzle cube levitating",
            Self::ChessKingCheckmate => "ivory and gold royal chess king and queen pieces on checkered board",
            Self::HourglassChronosSand => "golden brass and cyan hourglass chronos timepiece with falling starlight sand",
            Self::SovereignCrownReliquary => "imperial gold and ruby sovereign crown reliquary with levitating gem shards",
        }
    }

    pub fn parse_tag(s: &str) -> Option<Self> {
        let low = s.trim().to_ascii_lowercase();
        for a in Self::ALL {
            if low == a.as_str() {
                return Some(a);
            }
        }
        None
    }
}

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum GroundLayer {
    None = 0,
    PenroseQuasicrystal = 1,
    ReflectiveOcean = 2,
    SynthwaveGrid = 3,
    SnowyTerrain = 4,
    MirrorObsidian = 5,
    CheckerboardDemo = 6,
}

impl GroundLayer {
    pub fn as_str(self) -> &'static str {
        match self {
            GroundLayer::None => "void",
            GroundLayer::PenroseQuasicrystal => "penrose-floor",
            GroundLayer::ReflectiveOcean => "reflective-ocean",
            GroundLayer::SynthwaveGrid => "synthwave-grid",
            GroundLayer::SnowyTerrain => "ridged-terrain",
            GroundLayer::MirrorObsidian => "mirror-obsidian",
            GroundLayer::CheckerboardDemo => "checker-floor",
        }
    }
}

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SkyLayer {
    Starfield = 0,
    SovngardeAurora = 1,
    NodalEclipseSun = 2,
    SunsetDusk = 3,
    VolumetricNebula = 4,
    VoidMinimal = 5,
}

impl SkyLayer {
    pub fn as_str(self) -> &'static str {
        match self {
            SkyLayer::Starfield => "starfield",
            SkyLayer::SovngardeAurora => "sovngarde-aurora",
            SkyLayer::NodalEclipseSun => "nodal-eclipse",
            SkyLayer::SunsetDusk => "sunset-dusk",
            SkyLayer::VolumetricNebula => "volumetric-nebula",
            SkyLayer::VoidMinimal => "minimal-void",
        }
    }
}

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CameraMotion {
    Orbit360 = 0,
    DollyZoomIn = 1,
    PullBackReveal = 2,
    FlyThrough = 3,
    CraneRise = 4,
    DutchRollVortex = 5,
    StaticBreath = 6,
}

impl CameraMotion {
    pub fn as_str(self) -> &'static str {
        match self {
            CameraMotion::Orbit360 => "orbit-360",
            CameraMotion::DollyZoomIn => "dolly-zoom-in",
            CameraMotion::PullBackReveal => "pull-back-reveal",
            CameraMotion::FlyThrough => "fly-through",
            CameraMotion::CraneRise => "crane-rise",
            CameraMotion::DutchRollVortex => "dutch-roll-vortex",
            CameraMotion::StaticBreath => "static-breath",
        }
    }
}

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ShotTransitionMode {
    AutoSmart = 0,
    SdfMorph = 1,
    Crossfade = 2,
    VortexPortal = 3,
    LaserWipe = 4,
    FlashCut = 5,
}

impl ShotTransitionMode {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "sdf-morph" | "morph" | "3d-morph" | "sdf" => Self::SdfMorph,
            "crossfade" | "dissolve" | "fade" | "blend" => Self::Crossfade,
            "vortex-portal" | "portal" | "vortex" | "warp" | "wormhole" => Self::VortexPortal,
            "laser-wipe" | "wipe" | "directional-wipe" | "sweep" => Self::LaserWipe,
            "flash-cut" | "flash" | "strobe" | "cut" => Self::FlashCut,
            _ => Self::AutoSmart,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::AutoSmart => "auto",
            Self::SdfMorph => "sdf-morph",
            Self::Crossfade => "crossfade",
            Self::VortexPortal => "vortex-portal",
            Self::LaserWipe => "laser-wipe",
            Self::FlashCut => "flash-cut",
        }
    }

    /// Maps non-SDF subpixel transition modes to `CSTransitionSubpixels` `BInfo.w` mode ID (0..=3).
    #[inline]
    pub fn gpu_subpixel_mode_id(self) -> u32 {
        match self {
            Self::VortexPortal => 1,
            Self::LaserWipe => 2,
            Self::FlashCut => 3,
            _ => 0,
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub enum StoryboardFramePlan {
    Single(PromptSceneSpec),
    SdfMorph {
        morphed_spec: PromptSceneSpec,
        shot_a_idx: usize,
        shot_b_idx: usize,
        alpha: f32,
    },
    SubpixelTransition {
        shot_a: PromptSceneSpec,
        shot_b: PromptSceneSpec,
        shot_a_idx: usize,
        shot_b_idx: usize,
        mode: ShotTransitionMode,
        weight_b_q8: u32,
        accent_srgb: [u8; 3],
    },
}

/// Stack-only Copy scene descriptor (shared seamlessly between CPU threads and GPU cbuffer packer!).
/// Track 7: Interactive 6-DOF Mouse-Orbit, Camera-Plane Pan & Wheel Dolly-Zoom state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InteractiveCamOrbit {
    pub yaw_delta: f32,
    pub pitch_delta: f32,
    pub dist_scale: f32,
    pub pan_x: f32,
    pub pan_y: f32,
    pub roll_delta: f32,
}

impl Default for InteractiveCamOrbit {
    fn default() -> Self {
        Self {
            yaw_delta: 0.0,
            pitch_delta: 0.0,
            dist_scale: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
            roll_delta: 0.0,
        }
    }
}

impl InteractiveCamOrbit {
    #[inline]
    pub fn is_active(&self) -> bool {
        self.yaw_delta.abs() > 1e-4
            || self.pitch_delta.abs() > 1e-4
            || (self.dist_scale - 1.0).abs() > 1e-4
            || self.pan_x.abs() > 1e-4
            || self.pan_y.abs() > 1e-4
            || self.roll_delta.abs() > 1e-4
    }

    pub fn sanitized(self) -> Self {
        let clean = |v: f32, def: f32, lo: f32, hi: f32| -> f32 {
            if v.is_finite() {
                v.clamp(lo, hi)
            } else {
                def
            }
        };
        Self {
            yaw_delta: clean(self.yaw_delta, 0.0, -62.8318, 62.8318),
            pitch_delta: clean(self.pitch_delta, 0.0, -1.35, 1.38),
            dist_scale: clean(self.dist_scale, 1.0, 0.22, 4.50),
            pan_x: clean(self.pan_x, 0.0, -8.0, 8.0),
            pan_y: clean(self.pan_y, 0.0, -6.0, 6.0),
            roll_delta: clean(self.roll_delta, 0.0, -3.1416, 3.1416),
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct PromptSceneSpec {
    pub archetype: SubjectArchetype,
    pub secondary_archetype: Option<SubjectArchetype>,
    pub morph_target: Option<SubjectArchetype>,
    pub morph_alpha: f32,
    pub cam_override: Option<([f32; 3], [f32; 3], f32)>,
    pub user_cam: InteractiveCamOrbit,
    pub ground: GroundLayer,
    pub sky: SkyLayer,
    pub camera: CameraMotion,
    pub primary_rgb: [f32; 3],
    pub accent_rgb: [f32; 3],
    pub bg_rgb: [f32; 3],
    pub speed: f32,
    pub zoom: f32,
    pub bloom_gain: f32,
    pub fog_density: f32,
    pub rain_amount: f32,
    pub snow_or_embers: f32,
    pub warm_particles: bool,
    pub lightning_gain: f32,
    pub shockwave_gain: f32,
    pub reflection_gain: f32,
    pub god_rays_gain: f32,
    pub hdr_bloom_enable: bool,
    pub domain_repeat_period: f32,
    pub volumetric_3d_weather: bool,
    pub soft_shadows_ao: bool,
    pub scanline_crt: bool,
    pub letterbox: bool,
    pub has_explicit_color: bool,
    pub eclipse_overlay: bool,
    pub aurora_overlay: bool,
    pub monochrome: bool,
    pub complexity: u8,
    pub seed: u64,
    pub banner_bytes: [u8; 32],
    pub banner_len: u8,
    pub giant_banner: bool,
}

impl Default for PromptSceneSpec {
    fn default() -> Self {
        Self {
            archetype: SubjectArchetype::BlackHoleGargantua,
            secondary_archetype: None,
            morph_target: None,
            morph_alpha: 0.0,
            cam_override: None,
            user_cam: InteractiveCamOrbit::default(),
            ground: GroundLayer::ReflectiveOcean,
            sky: SkyLayer::SovngardeAurora,
            camera: CameraMotion::Orbit360,
            primary_rgb: [1.55, 0.36, 0.24],
            accent_rgb: [1.45, 1.05, 0.38],
            bg_rgb: [0.012, 0.016, 0.030],
            speed: 1.0,
            zoom: 1.35,
            bloom_gain: 1.15,
            fog_density: 0.08,
            rain_amount: 0.0,
            snow_or_embers: 0.0,
            warm_particles: false,
            lightning_gain: 0.0,
            shockwave_gain: 0.0,
            reflection_gain: 0.74,
            god_rays_gain: 0.0,
            hdr_bloom_enable: true,
            domain_repeat_period: 0.0,
            volumetric_3d_weather: true,
            soft_shadows_ao: true,
            scanline_crt: false,
            letterbox: false,
            has_explicit_color: false,
            eclipse_overlay: true,
            aurora_overlay: true,
            monochrome: false,
            complexity: 6,
            seed: 0xCBF2_9CE4_8422_2325,
            banner_bytes: [0u8; 32],
            banner_len: 0,
            giant_banner: false,
        }
    }
}

impl PromptSceneSpec {
    pub fn banner_str(&self) -> &str {
        let n = (self.banner_len as usize).min(32);
        std::str::from_utf8(&self.banner_bytes[..n]).unwrap_or("")
    }

    pub fn set_banner(&mut self, text: &str) {
        self.banner_bytes = [0u8; 32];
        let mut len = 0usize;
        for ch in text.chars() {
            if len >= 32 {
                break;
            }
            let b = if (ch as u32) >= 0x20 && (ch as u32) <= 0x7E {
                ch as u8
            } else {
                b' '
            };
            self.banner_bytes[len] = b;
            len += 1;
        }
        self.banner_len = len as u8;
    }

    /// Builds the post-quantizer Cell-Native HUD Typography spec (`None` when empty
    /// or when `Extruded3dLogoText` already renders the banner as a 3D beveled sculpture).
    pub fn hud_banner_spec(&self) -> Option<HudBannerSpec> {
        if self.banner_len == 0
            || self.archetype == SubjectArchetype::Extruded3dLogoText
            || self.secondary_archetype == Some(SubjectArchetype::Extruded3dLogoText)
        {
            return None;
        }
        let (fg_rgb, border_rgb, pill_tint_rgb) = if self.monochrome {
            ([246, 248, 252], [164, 174, 188], [10, 12, 16])
        } else {
            let acc_s = hdr_to_srgb_u8(self.accent_rgb);
            let pri_s = hdr_to_srgb_u8(self.primary_rgb);
            let fg = [
                ((acc_s[0] as u16 + 255) >> 1).max(210) as u8,
                ((acc_s[1] as u16 + 255) >> 1).max(205) as u8,
                ((acc_s[2] as u16 + 255) >> 1).max(195) as u8,
            ];
            let brd = [
                acc_s[0].max(pri_s[0]).max(120),
                acc_s[1].max(pri_s[1]).max(110),
                acc_s[2].max(pri_s[2]).max(110),
            ];
            let tint = [
                (8 + (pri_s[0] as u16) / 14).min(32) as u8,
                (9 + (pri_s[1] as u16) / 15).min(32) as u8,
                (14 + (pri_s[2] as u16) / 13).min(38) as u8,
            ];
            (fg, brd, tint)
        };
        Some(HudBannerSpec {
            bytes: self.banner_bytes,
            len: self.banner_len,
            fg_rgb,
            border_rgb,
            pill_tint_rgb,
            giant_mosaic: self.giant_banner,
        })
    }

    pub fn primary_hex(&self) -> String {
        hdr_to_hex(self.primary_rgb)
    }

    pub fn accent_hex(&self) -> String {
        hdr_to_hex(self.accent_rgb)
    }

    #[inline]
    pub fn uv_2d_transform(&self) -> [f32; 3] {
        if !self.user_cam.is_active() {
            return [1.0, 0.0, 0.0];
        }
        let sc = self.user_cam.dist_scale.clamp(0.22, 4.50);
        let ox = -self.user_cam.pan_x * 0.42 + self.user_cam.yaw_delta * 0.32;
        let oy = -self.user_cam.pan_y * 0.42 - self.user_cam.pitch_delta * 0.32;
        [sc, ox, oy]
    }

    pub fn compute_camera(&self, t: f32) -> ([f32; 3], [f32; 3], f32) {
        let (ro0, la0, roll0) = self
            .cam_override
            .unwrap_or_else(|| compute_camera_pose(self, t));
        if !self.user_cam.is_active() {
            return (ro0, la0, roll0);
        }
        let uc = self.user_cam.sanitized();
        let rel = [ro0[0] - la0[0], ro0[1] - la0[1], ro0[2] - la0[2]];
        let r0 = (rel[0] * rel[0] + rel[1] * rel[1] + rel[2] * rel[2])
            .sqrt()
            .max(0.35);
        let az0 = rel[0].atan2(-rel[2]);
        let el0 = (rel[1] / r0).clamp(-0.985, 0.985).asin();

        let r = (r0 * uc.dist_scale).clamp(0.50, 22.0);
        let az = az0 + uc.yaw_delta;
        let min_el = if self.ground != GroundLayer::None {
            -0.20
        } else {
            -1.32
        };
        let el = (el0 + uc.pitch_delta).clamp(min_el, 1.36);
        let (se, ce) = el.sin_cos();
        let (sa, ca) = az.sin_cos();
        let rel1 = [sa * ce * r, se * r, -ca * ce * r];

        let fwd1 = norm3([-rel1[0], -rel1[1], -rel1[2]]);
        let right1 = norm3(cross3([0.0, 1.0, 0.0], fwd1));
        let up1 = cross3(fwd1, right1);
        let pan_off = [
            right1[0] * uc.pan_x + up1[0] * uc.pan_y,
            right1[1] * uc.pan_x + up1[1] * uc.pan_y,
            right1[2] * uc.pan_x + up1[2] * uc.pan_y,
        ];
        let min_y_la = if self.ground != GroundLayer::None {
            -0.42
        } else {
            -10.0
        };
        let min_y_ro = if self.ground != GroundLayer::None {
            -0.46
        } else {
            -18.0
        };
        let la = [
            la0[0] + pan_off[0],
            (la0[1] + pan_off[1]).max(min_y_la),
            la0[2] + pan_off[2],
        ];
        let ro = [
            la[0] + rel1[0],
            (la[1] + rel1[1]).max(min_y_ro),
            la[2] + rel1[2],
        ];
        (ro, la, roll0 + uc.roll_delta)
    }

    pub fn accent_srgb_u8(&self) -> [u8; 3] {
        hdr_to_srgb_u8(self.accent_rgb)
    }

    #[inline]
    pub fn can_3d_sdf_morph_with(&self, next: &PromptSceneSpec) -> bool {
        !self.archetype.is_pure_2d_or_analytic()
            && !next.archetype.is_pure_2d_or_analytic()
            && self.archetype != SubjectArchetype::BlackHoleGargantua
            && next.archetype != SubjectArchetype::BlackHoleGargantua
            && self.secondary_archetype.is_none()
            && next.secondary_archetype.is_none()
            && !(self.archetype == SubjectArchetype::Extruded3dLogoText
                && next.archetype == SubjectArchetype::Extruded3dLogoText
                && self.banner_bytes != next.banner_bytes)
    }

    /// Builds a single-pass interpolated 3D SDF morph descriptor smoothly blending geometry,
    /// camera orbit `(ro, look_at, roll)`, palette, lighting, reflections, and weather!
    pub fn interpolate_3d_morph(a: &PromptSceneSpec, b: &PromptSceneSpec, time_sec: f32, alpha: f32) -> Self {
        let t = alpha.clamp(0.0, 1.0);
        let om = 1.0 - t;
        let lerp_f = |x: f32, y: f32| x * om + y * t;
        let lerp_3 = |x: [f32; 3], y: [f32; 3]| [lerp_f(x[0], y[0]), lerp_f(x[1], y[1]), lerp_f(x[2], y[2])];

        let (ro_a, lk_a, rl_a) = a.compute_camera(time_sec);
        let (ro_b, lk_b, rl_b) = b.compute_camera(time_sec);
        let cam_pose = (lerp_3(ro_a, ro_b), lerp_3(lk_a, lk_b), lerp_f(rl_a, rl_b));

        let mut out = if t < 0.5 { *a } else { *b };
        out.archetype = a.archetype;
        out.secondary_archetype = None;
        out.morph_target = Some(b.archetype);
        out.morph_alpha = t;
        out.cam_override = Some(cam_pose);
        out.user_cam = InteractiveCamOrbit::default();
        out.primary_rgb = lerp_3(a.primary_rgb, b.primary_rgb);
        out.accent_rgb = lerp_3(a.accent_rgb, b.accent_rgb);
        out.bg_rgb = lerp_3(a.bg_rgb, b.bg_rgb);
        out.speed = lerp_f(a.speed, b.speed);
        out.zoom = lerp_f(a.zoom, b.zoom);
        out.bloom_gain = lerp_f(a.bloom_gain, b.bloom_gain);
        out.fog_density = lerp_f(a.fog_density, b.fog_density);
        out.rain_amount = lerp_f(a.rain_amount, b.rain_amount);
        out.snow_or_embers = lerp_f(a.snow_or_embers, b.snow_or_embers);
        out.lightning_gain = lerp_f(a.lightning_gain, b.lightning_gain);
        out.shockwave_gain = lerp_f(a.shockwave_gain, b.shockwave_gain);
        out.reflection_gain = lerp_f(a.reflection_gain, b.reflection_gain);
        out.god_rays_gain = lerp_f(a.god_rays_gain, b.god_rays_gain);
        out.hdr_bloom_enable = a.hdr_bloom_enable || b.hdr_bloom_enable;
        out.domain_repeat_period = if a.domain_repeat_period > 0.01 && b.domain_repeat_period > 0.01 {
            lerp_f(a.domain_repeat_period, b.domain_repeat_period)
        } else if t < 0.5 {
            a.domain_repeat_period
        } else {
            b.domain_repeat_period
        };
        out.volumetric_3d_weather = a.volumetric_3d_weather || b.volumetric_3d_weather;
        out.soft_shadows_ao = a.soft_shadows_ao || b.soft_shadows_ao;
        if b.archetype == SubjectArchetype::Extruded3dLogoText && b.banner_len > 0 {
            out.banner_bytes = b.banner_bytes;
            out.banner_len = b.banner_len;
        } else if a.archetype == SubjectArchetype::Extruded3dLogoText && a.banner_len > 0 {
            out.banner_bytes = a.banner_bytes;
            out.banner_len = a.banner_len;
        }
        out
    }

    pub fn to_json(&self, ai_enriched: bool, shot_count: usize) -> String {
        let mut esc_banner = String::new();
        for ch in self.banner_str().chars() {
            if ch == '"' || ch == '\\' {
                esc_banner.push('\\');
            }
            esc_banner.push(ch);
        }
        let sec_str = match self.secondary_archetype {
            Some(sa) => format!("\"{}\"", sa.as_str()),
            None => "null".to_string(),
        };
        format!(
            "{{\"archetype\":\"{}\",\"secondary\":{},\"ground\":\"{}\",\"sky\":\"{}\",\"camera\":\"{}\",\"primary_hex\":\"{}\",\"accent_hex\":\"{}\",\"speed\":{:.2},\"zoom\":{:.2},\"bloom\":{:.2},\"reflection\":{:.2},\"god_rays\":{:.2},\"hdr_bloom\":{},\"domain_repeat\":{:.2},\"weather_3d\":{},\"rain\":{:.2},\"particles\":{:.2},\"lightning\":{:.2},\"shockwave\":{:.2},\"shadows_ao\":{},\"crt\":{},\"eclipse\":{},\"aurora\":{},\"monochrome\":{},\"banner\":\"{}\",\"seed\":\"0x{:016X}\",\"cam_yaw\":{:.3},\"cam_pitch\":{:.3},\"cam_dist\":{:.3},\"cam_active\":{},\"shots\":{},\"ai_copilot\":{}}}",
            self.archetype.as_str(),
            sec_str,
            self.ground.as_str(),
            self.sky.as_str(),
            self.camera.as_str(),
            self.primary_hex(),
            self.accent_hex(),
            self.speed,
            self.zoom,
            self.bloom_gain,
            self.reflection_gain,
            self.god_rays_gain,
            if self.hdr_bloom_enable { "true" } else { "false" },
            self.domain_repeat_period,
            if self.volumetric_3d_weather { "true" } else { "false" },
            self.rain_amount,
            self.snow_or_embers,
            self.lightning_gain,
            self.shockwave_gain,
            if self.soft_shadows_ao { "true" } else { "false" },
            if self.scanline_crt { "true" } else { "false" },
            if self.eclipse_overlay { "true" } else { "false" },
            if self.aurora_overlay { "true" } else { "false" },
            if self.monochrome { "true" } else { "false" },
            esc_banner,
            self.seed,
            self.user_cam.yaw_delta,
            self.user_cam.pitch_delta,
            self.user_cam.dist_scale,
            if self.user_cam.is_active() { "true" } else { "false" },
            shot_count.max(1),
            if ai_enriched { "true" } else { "false" }
        )
    }
}

#[derive(Clone, Debug)]
pub struct PromptStoryboard {
    pub raw_prompt: String,
    pub shots: Vec<PromptSceneSpec>,
    pub transitions: Vec<ShotTransitionMode>,
    pub shot_weights: Vec<f32>,
    pub transition_override: Option<ShotTransitionMode>,
    pub ai_enriched: bool,
    pub preferred_mode: Option<&'static str>,
}

impl PromptStoryboard {
    #[inline]
    pub fn resolve_shot_and_local_t(&self, progress_0_to_1: f32) -> (usize, f32) {
        let n = self.shots.len();
        if n <= 1 {
            return (0, progress_0_to_1.clamp(0.0, 1.0));
        }
        let p = progress_0_to_1.clamp(0.0, 0.99999);
        let total_w: f32 = if self.shot_weights.len() == n {
            self.shot_weights.iter().map(|w| w.max(0.1)).sum::<f32>().max(0.1)
        } else {
            n as f32
        };
        let target = p * total_w;
        let mut accum = 0.0f32;
        for idx in 0..n {
            let w = self
                .shot_weights
                .get(idx)
                .copied()
                .unwrap_or(1.0)
                .max(0.1);
            if target < accum + w || idx + 1 == n {
                let lt = ((target - accum) / w).clamp(0.0, 0.99999);
                return (idx, lt);
            }
            accum += w;
        }
        (n - 1, 0.99999)
    }

    #[inline]
    pub fn active_shot_index(&self, progress_0_to_1: f32) -> usize {
        self.resolve_shot_and_local_t(progress_0_to_1).0
    }

    #[inline]
    pub fn resolve_pair_transition(&self, idx_a: usize) -> ShotTransitionMode {
        let req = self
            .transition_override
            .filter(|&m| m != ShotTransitionMode::AutoSmart)
            .unwrap_or_else(|| {
                self.transitions
                    .get(idx_a)
                    .copied()
                    .unwrap_or(ShotTransitionMode::AutoSmart)
            });
        let a = &self.shots[idx_a];
        let b = &self.shots[(idx_a + 1).min(self.shots.len() - 1)];
        match req {
            ShotTransitionMode::AutoSmart => {
                if a.can_3d_sdf_morph_with(b) && a.archetype != b.archetype {
                    ShotTransitionMode::SdfMorph
                } else if matches!(
                    a.archetype,
                    SubjectArchetype::BlackHoleGargantua
                        | SubjectArchetype::BinaryBlackHoleMerger
                        | SubjectArchetype::EldritchEyePortal
                ) || matches!(
                    b.archetype,
                    SubjectArchetype::BlackHoleGargantua
                        | SubjectArchetype::BinaryBlackHoleMerger
                        | SubjectArchetype::EldritchEyePortal
                ) {
                    ShotTransitionMode::VortexPortal
                } else {
                    ShotTransitionMode::Crossfade
                }
            }
            ShotTransitionMode::SdfMorph => {
                if a.can_3d_sdf_morph_with(b) && a.archetype != b.archetype {
                    ShotTransitionMode::SdfMorph
                } else {
                    ShotTransitionMode::VortexPortal
                }
            }
            other => other,
        }
    }

    /// Evaluates the exact frame plan (single shot, 1-pass 3D SDF topological morph, or 2-shot
    /// subpixel transition) at normalized video progress `progress_0_to_1 in [0, 1)`.
    pub fn evaluate_frame(&self, time_sec: f32, progress_0_to_1: f32) -> StoryboardFramePlan {
        let n = self.shots.len();
        if n == 0 {
            return StoryboardFramePlan::Single(PromptSceneSpec::default());
        }
        if n == 1 {
            return StoryboardFramePlan::Single(self.shots[0]);
        }
        let (idx_a, local_t) = self.resolve_shot_and_local_t(progress_0_to_1);
        if idx_a + 1 >= n {
            return StoryboardFramePlan::Single(self.shots[idx_a]);
        }
        let mode = self.resolve_pair_transition(idx_a);
        let win = match mode {
            ShotTransitionMode::SdfMorph => 0.36,
            ShotTransitionMode::VortexPortal | ShotTransitionMode::LaserWipe => 0.30,
            ShotTransitionMode::Crossfade => 0.24,
            ShotTransitionMode::FlashCut => 0.18,
            ShotTransitionMode::AutoSmart => 0.28,
        };
        let start_t = 1.0 - win;
        if local_t <= start_t {
            return StoryboardFramePlan::Single(self.shots[idx_a]);
        }
        let u = ((local_t - start_t) / win).clamp(0.0, 1.0);
        // Quintic C2 Perlin smootherstep: zero 1st & 2nd derivative snap at transition boundaries!
        let smooth = u * u * u * (u * (u * 6.0 - 15.0) + 10.0);

        if mode == ShotTransitionMode::SdfMorph {
            let morphed = PromptSceneSpec::interpolate_3d_morph(
                &self.shots[idx_a],
                &self.shots[idx_a + 1],
                time_sec,
                smooth,
            );
            StoryboardFramePlan::SdfMorph {
                morphed_spec: morphed,
                shot_a_idx: idx_a,
                shot_b_idx: idx_a + 1,
                alpha: smooth,
            }
        } else {
            let wb = (smooth * 256.0 + 0.5).clamp(0.0, 256.0) as u32;
            if wb == 0 {
                StoryboardFramePlan::Single(self.shots[idx_a])
            } else if wb >= 256 && mode != ShotTransitionMode::FlashCut {
                StoryboardFramePlan::Single(self.shots[idx_a + 1])
            } else {
                StoryboardFramePlan::SubpixelTransition {
                    shot_a: self.shots[idx_a],
                    shot_b: self.shots[idx_a + 1],
                    shot_a_idx: idx_a,
                    shot_b_idx: idx_a + 1,
                    mode,
                    weight_b_q8: wb,
                    accent_srgb: self.shots[idx_a + 1].accent_srgb_u8(),
                }
            }
        }
    }

    #[inline]
    pub fn hud_banner_at_progress(&self, progress_0_to_1: f32) -> Option<HudBannerSpec> {
        if self.shots.is_empty() {
            return None;
        }
        match self.evaluate_frame(0.0, progress_0_to_1) {
            StoryboardFramePlan::Single(sp) => sp.hud_banner_spec(),
            StoryboardFramePlan::SdfMorph {
                shot_a_idx,
                shot_b_idx,
                alpha,
                ..
            } => {
                let primary_pick = if alpha < 0.5 { shot_a_idx } else { shot_b_idx };
                self.shots[primary_pick]
                    .hud_banner_spec()
                    .or_else(|| self.shots[shot_a_idx].hud_banner_spec())
                    .or_else(|| self.shots[shot_b_idx].hud_banner_spec())
            }
            StoryboardFramePlan::SubpixelTransition {
                shot_a_idx,
                shot_b_idx,
                weight_b_q8,
                ..
            } => {
                let primary_pick = if weight_b_q8 < 128 { shot_a_idx } else { shot_b_idx };
                self.shots[primary_pick]
                    .hud_banner_spec()
                    .or_else(|| self.shots[shot_a_idx].hud_banner_spec())
                    .or_else(|| self.shots[shot_b_idx].hud_banner_spec())
            }
        }
    }

    pub fn timeline_hud_json(&self, progress_0_to_1: f32) -> String {
        let n = self.shots.len().max(1);
        let (idx_a, local_t) = self.resolve_shot_and_local_t(progress_0_to_1);
        let active_sp = &self.shots[idx_a.min(n - 1)];
        let (trans_str, morph_pct) = if idx_a + 1 < n {
            let m = self.resolve_pair_transition(idx_a);
            let pct = match self.evaluate_frame(0.0, progress_0_to_1) {
                StoryboardFramePlan::SdfMorph { alpha, .. } => (alpha * 100.0).round() as u32,
                StoryboardFramePlan::SubpixelTransition { weight_b_q8, .. } => {
                    ((weight_b_q8 * 100) / 256).min(100)
                }
                StoryboardFramePlan::Single(_) => 0,
            };
            (m.as_str(), pct)
        } else {
            ("end", 0)
        };
        let base_j = active_sp.to_json(self.ai_enriched, n);
        let prefix = base_j.strip_suffix('}').unwrap_or(&base_j);
        format!(
            "{},\"shot_index\":{},\"shot_local\":{:.2},\"transition\":\"{}\",\"transition_pct\":{}}}",
            prefix,
            idx_a + 1,
            local_t,
            trans_str,
            morph_pct
        )
    }

    pub fn apply_user_cam(&mut self, cam: InteractiveCamOrbit) {
        let clean = cam.sanitized();
        for sh in &mut self.shots {
            sh.user_cam = clean;
        }
    }

    pub fn storyboard_manifest_json(&self) -> String {
        let n = self.shots.len().max(1);
        let total_w: f32 = if self.shot_weights.len() == n {
            self.shot_weights.iter().map(|w| w.max(0.1)).sum::<f32>().max(0.1)
        } else {
            (n as f32) * 2.0
        };
        let mut items = Vec::with_capacity(n);
        let mut accum = 0.0f32;
        for idx in 0..n {
            let sp = &self.shots[idx];
            let w = self
                .shot_weights
                .get(idx)
                .copied()
                .unwrap_or(2.0)
                .max(0.1);
            let start_p = (accum / total_w).clamp(0.0, 0.999);
            let end_p = ((accum + w) / total_w).clamp(0.0, 1.0);
            let span = (end_p - start_p).max(0.001);
            let mid_p = if idx + 1 < n {
                (start_p + span * 0.36).clamp(0.0, 0.999)
            } else {
                (start_p + span * 0.50).clamp(0.0, 0.999)
            };
            let trans_p = (start_p + span * 0.86).clamp(0.0, 0.999);
            let (t_str, t_op) = if idx + 1 < n {
                let m = self.resolve_pair_transition(idx);
                let op = match m {
                    ShotTransitionMode::SdfMorph => "=~>",
                    ShotTransitionMode::VortexPortal => "~>",
                    ShotTransitionMode::LaserWipe => "=>",
                    ShotTransitionMode::FlashCut => "|>",
                    ShotTransitionMode::Crossfade | ShotTransitionMode::AutoSmart => "->",
                };
                (m.as_str(), op)
            } else {
                ("end", "")
            };
            let sec_str = match sp.secondary_archetype {
                Some(sa) => format!("\"{}\"", sa.as_str()),
                None => "null".to_string(),
            };
            items.push(format!(
                "{{\"index\":{},\"archetype\":\"{}\",\"secondary\":{},\"camera\":\"{}\",\"ground\":\"{}\",\"sky\":\"{}\",\"duration_sec\":{:.2},\"start_prog\":{:.4},\"mid_prog\":{:.4},\"trans_prog\":{:.4},\"end_prog\":{:.4},\"transition_out\":\"{}\",\"transition_op\":\"{}\",\"primary_hex\":\"{}\",\"accent_hex\":\"{}\",\"domain_repeat\":{:.2}}}",
                idx + 1,
                sp.archetype.as_str(),
                sec_str,
                sp.camera.as_str(),
                sp.ground.as_str(),
                sp.sky.as_str(),
                w,
                start_p,
                mid_p,
                trans_p,
                end_p,
                t_str,
                t_op,
                sp.primary_hex(),
                sp.accent_hex(),
                sp.domain_repeat_period
            ));
            accum += w;
        }
        format!(
            "{{\"shot_count\":{},\"total_duration_sec\":{:.2},\"ai_copilot\":{},\"shots\":[{}]}}",
            n,
            total_w,
            if self.ai_enriched { "true" } else { "false" },
            items.join(",")
        )
    }
}

// -----------------------------------------------------------------------------
// Track 7: Dual-Engine 128-World Storyboard Co-Pilot Director (Deterministic + :19791/:8099 AI)
// -----------------------------------------------------------------------------
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopilotDirectorStyle {
    AutoDirector,
    CosmicOdyssey,
    CyberNoir,
    SacredMythic,
    MathDemoscene,
    TempestEpic,
}

impl CopilotDirectorStyle {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "cosmic" | "cosmic-odyssey" | "space" => Self::CosmicOdyssey,
            "cyber" | "cyber-noir" | "synthwave" => Self::CyberNoir,
            "mythic" | "sacred" | "sacred-mythic" | "zen" => Self::SacredMythic,
            "math" | "math-demoscene" | "topological" | "demoscene" => Self::MathDemoscene,
            "storm" | "tempest" | "tempest-epic" | "fire" => Self::TempestEpic,
            _ => Self::AutoDirector,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::AutoDirector => "auto",
            Self::CosmicOdyssey => "cosmic-odyssey",
            Self::CyberNoir => "cyber-noir",
            Self::SacredMythic => "sacred-mythic",
            Self::MathDemoscene => "math-demoscene",
            Self::TempestEpic => "tempest-epic",
        }
    }

    pub fn recommended_audio(self) -> &'static str {
        match self {
            Self::CosmicOdyssey | Self::AutoDirector => "cosmic",
            Self::CyberNoir => "cyber",
            Self::SacredMythic => "zen",
            Self::MathDemoscene => "harmonic",
            Self::TempestEpic => "storm",
        }
    }

    pub fn infer_from_archetype(arch: SubjectArchetype) -> Self {
        match crate::audio_synth::SoundscapePreset::from_archetype(arch) {
            crate::audio_synth::SoundscapePreset::CosmicSingularity => Self::CosmicOdyssey,
            crate::audio_synth::SoundscapePreset::CyberSynthwave => Self::CyberNoir,
            crate::audio_synth::SoundscapePreset::SacredZenTemple => Self::SacredMythic,
            crate::audio_synth::SoundscapePreset::TempestIndustrial => Self::TempestEpic,
            crate::audio_synth::SoundscapePreset::MathematicalHarmonic => Self::MathDemoscene,
        }
    }

    fn curated_pool(self) -> &'static [(SubjectArchetype, &'static str)] {
        match self {
            Self::CosmicOdyssey | Self::AutoDirector => &[
                (SubjectArchetype::DysonSphereSwarm, "golden and cyan dyson sphere swarm orbital collector rings around blazing star"),
                (SubjectArchetype::WarpStargatePortal, "cobalt and electric cyan warp stargate chevron portal ring over obsidian mirror"),
                (SubjectArchetype::RingworldHaloArch, "emerald and gold ringworld halo megaring arch rising into starlight"),
                (SubjectArchetype::TokamakFusionTorus, "violet and electric cyan tokamak magnetic fusion plasma chamber"),
                (SubjectArchetype::ONeillCylinderHabitat, "rotating silver and emerald oneill cylinder habitat colony drum in orbit"),
                (SubjectArchetype::BlackHoleGargantua, "crimson black hole gargantua over reflective ocean with golden aurora, dolly zoom"),
                (SubjectArchetype::OrbitalSpaceElevator, "infinite cyan and gold orbital space elevator tether towers in starlight"),
                (SubjectArchetype::SolarSailClipper, "iridescent gold and violet solar sail photon wings starship"),
            ],
            Self::CyberNoir => &[
                (SubjectArchetype::NeonHoverbikeAlley, "cyan and neon pink hoverbike racing through rain-slick obsidian alley"),
                (SubjectArchetype::QuantumDilutionChandelier, "golden brass quantum dilution chandelier cryostat in neon lab mist"),
                (SubjectArchetype::HolographicCityTable, "electric cyan and magenta holographic city command holotable"),
                (SubjectArchetype::SpiderWalkerMech, "crimson and gunmetal hexapod spider walker mech in heavy rain"),
                (SubjectArchetype::PlasmaGlobeFilaments, "electric violet and cyan tesla plasma globe filaments over obsidian desk"),
                (SubjectArchetype::SynthEqualizerCity, "infinite neon magenta and cyan 3d audio spectrum synth equalizer bar towers pulsing"),
                (SubjectArchetype::BulletShinkansenViaduct, "silver and cyan maglev bullet train shinkansen streaking across neon viaduct in rain"),
                (SubjectArchetype::CyberSamuraiKatana, "neon crimson and chrome cyber samurai katana shrine in falling rain"),
            ],
            Self::SacredMythic => &[
                (SubjectArchetype::HimejiPagodaBlossoms, "vermilion and rose himeji pagoda temple with drifting sakura blossoms over mirror lake and god rays at sunset"),
                (SubjectArchetype::TajMahalOnionDome, "ivory and gold taj mahal onion dome mausoleum with minarets over mirror pool at sunset"),
                (SubjectArchetype::AngkorLotusTowers, "golden bronze angkor wat lotus quincunx sanctuary towers over mirror pond"),
                (SubjectArchetype::ExcaliburSwordInStone, "radiant gold and cyan excalibur sword in stone altar under sunbeams"),
                (SubjectArchetype::FloatingToriiLanternWalk, "infinite vermilion fushimi inari torii lantern arcade walkway over misty mirror water"),
                (SubjectArchetype::FloatingGrimoireAltar, "violet and gold floating grimoire arcane tome altar with glowing runes"),
                (SubjectArchetype::ZenBonsaiMoonGate, "emerald and rose zen bonsai pine framed in circular stone moon gate over mirror water"),
                (SubjectArchetype::WorldSerpentOuroboros, "emerald and gold world serpent ouroboros ring over mirror ocean with aurora"),
            ],
            Self::MathDemoscene => &[
                (SubjectArchetype::TrefoilTorusKnot, "iridescent cyan and gold trefoil torus knot mathematical sculpture over mirror floor in heavy rain"),
                (SubjectArchetype::CostaMinimalCathedral, "pearlescent cyan and gold costa minimal surface topological cathedral over mirror floor"),
                (SubjectArchetype::ApollonianSpherePacking, "golden and violet apollonian sphere packing kleinian fractal cluster"),
                (SubjectArchetype::MengerCathedral, "infinite emerald and gold menger cathedral sanctum over mirror floor in snowfall"),
                (SubjectArchetype::DNAHelixDoubleStrand, "bioluminescent cyan and magenta dna double helix base pair strands rotating"),
                (SubjectArchetype::SierpinskiTetrahedron, "emerald and gold sierpinski tetrahedron 3d fractal pyramid lattice"),
                (SubjectArchetype::StellarAstrolabeRings, "brass and cyan stellar armillary astrolabe gimbal rings over penrose floor"),
                (SubjectArchetype::HyperbolicOctahedron120, "golden and electric cyan 120-cell hyperbolic stereographic cage"),
            ],
            Self::TempestEpic => &[
                (SubjectArchetype::SailingGalleonStorm, "stormy ocean galleon ship battling lightning waves and heavy rain"),
                (SubjectArchetype::KrakenTentacleMaelstrom, "emerald and violet giant kraken tentacles rising from stormy ocean maelstrom"),
                (SubjectArchetype::DraconicSkullThrone, "crimson and obsidian draconic skull sovereign throne with rising embers"),
                (SubjectArchetype::MeteorCraterImpact, "molten orange and violet meteor asteroid crater impact shockwave embers"),
                (SubjectArchetype::PhoenixSolarWings, "blazing gold and crimson phoenix firebird with solar wings and rising embers"),
                (SubjectArchetype::VikingLongshipFjord, "icy cyan and amber viking longship drakkar cutting through snowy aurora fjord"),
                (SubjectArchetype::BasaltHexagonColumns, "infinite stormy obsidian basalt hexagon giants causeway columns in crashing surf"),
                (SubjectArchetype::DwarvenMoltenForge, "molten gold and crimson dwarven forge anvil chamber with rising embers"),
            ],
        }
    }
}

pub struct CopilotStoryboardPlan {
    pub director_style: CopilotDirectorStyle,
    pub engine_used: &'static str,
    pub recommended_audio: &'static str,
    pub dsl_prompt: String,
    pub board: PromptStoryboard,
}

impl CopilotStoryboardPlan {
    pub fn to_json(&self) -> String {
        let mut esc_dsl = String::with_capacity(self.dsl_prompt.len() + 16);
        for ch in self.dsl_prompt.chars() {
            if ch == '"' || ch == '\\' {
                esc_dsl.push('\\');
            }
            if !ch.is_control() {
                esc_dsl.push(ch);
            }
        }
        format!(
            "{{\"style\":\"{}\",\"engine\":\"{}\",\"recommended_audio\":\"{}\",\"dsl_prompt\":\"{}\",\"storyboard\":{}}}",
            self.director_style.as_str(),
            self.engine_used,
            self.recommended_audio,
            esc_dsl,
            self.board.storyboard_manifest_json()
        )
    }
}

fn strip_quotes_banner_and_weight(seg: &str) -> (String, Option<String>) {
    let mut banner: Option<String> = None;
    let mut out = String::with_capacity(seg.len());
    let chars: Vec<char> = seg.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '"' {
            let mut j = i + 1;
            let mut b_txt = String::new();
            while j < chars.len() && chars[j] != '"' {
                b_txt.push(chars[j]);
                j += 1;
            }
            if j < chars.len() && !b_txt.trim().is_empty() {
                banner = Some(b_txt.trim().to_string());
                i = j + 1;
                continue;
            }
        }
        if chars[i] == '[' {
            let mut j = i + 1;
            while j < chars.len() && chars[j] != ']' {
                j += 1;
            }
            if j < chars.len() {
                let inside: String = chars[i + 1..j].iter().collect();
                let low = inside.trim().to_ascii_lowercase();
                if low.ends_with('s') || low.ends_with('x') || low.parse::<f32>().is_ok() {
                    i = j + 1;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    let cleaned = out.trim().trim_end_matches(',').trim().to_string();
    (cleaned, banner)
}

fn try_query_local_llm_storyboard(seed: &str, style: CopilotDirectorStyle, shots: usize) -> Option<String> {
    let endpoints = ["127.0.0.1:19791", "127.0.0.1:8099"];
    let mut clean_seed = String::with_capacity(seed.len());
    for ch in seed.chars().take(180) {
        if ch != '"' && ch != '\\' && !ch.is_control() {
            clean_seed.push(ch);
        }
    }
    let body = format!(
        "{{\"model\":\"omega-glyph-director\",\"temperature\":0.35,\"max_tokens\":220,\"messages\":[{{\"role\":\"system\",\"content\":\"Write a {}-shot OmegaGlyph 3D storyboard DSL on ONE single line separating shots with =~> (3D morph) or ~> (vortex portal) and [2.2s] durations in {} style.\"}},{{\"role\":\"user\",\"content\":\"{}\"}}]}}",
        shots,
        style.as_str(),
        clean_seed
    );
    for ep in endpoints {
        let addr: SocketAddr = match ep.parse() {
            Ok(a) => a,
            Err(_) => continue,
        };
        let mut stream = match TcpStream::connect_timeout(&addr, Duration::from_millis(260)) {
            Ok(s) => s,
            Err(_) => continue,
        };
        let _ = stream.set_read_timeout(Some(Duration::from_millis(750)));
        let _ = stream.set_write_timeout(Some(Duration::from_millis(350)));
        let req = format!(
            "POST /v1/chat/completions HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            ep,
            body.len(),
            body
        );
        if stream.write_all(req.as_bytes()).is_err() {
            continue;
        }
        let mut resp = Vec::with_capacity(2048);
        let _ = stream.read_to_end(&mut resp);
        let txt = String::from_utf8_lossy(&resp);
        if let Some(ci) = txt.find("\"content\":") {
            let after = &txt[ci + 10..];
            if let Some(q1) = after.find('"') {
                let rest = &after[q1 + 1..];
                let mut extracted = String::new();
                let mut esc = false;
                for ch in rest.chars() {
                    if esc {
                        if ch == 'n' {
                            extracted.push(' ');
                        } else {
                            extracted.push(ch);
                        }
                        esc = false;
                    } else if ch == '\\' {
                        esc = true;
                    } else if ch == '"' {
                        break;
                    } else {
                        extracted.push(ch);
                    }
                }
                let candidate = extracted.trim().to_string();
                if candidate.contains("=~>") || candidate.contains("~>") || candidate.contains("->") {
                    let b = compile_prompt_storyboard(&candidate, false);
                    if b.shots.len() >= 2 && b.shots[0].archetype != b.shots[1].archetype {
                        return Some(candidate);
                    }
                }
            }
        }
    }
    None
}

fn choose_optimal_transition_op(a: &PromptSceneSpec, b: &PromptSceneSpec, style: CopilotDirectorStyle) -> &'static str {
    if a.can_3d_sdf_morph_with(b) && a.archetype != b.archetype {
        "=~>"
    } else if matches!(
        a.archetype,
        SubjectArchetype::BlackHoleGargantua
            | SubjectArchetype::BinaryBlackHoleMerger
            | SubjectArchetype::WarpStargatePortal
    ) || matches!(
        b.archetype,
        SubjectArchetype::BlackHoleGargantua
            | SubjectArchetype::BinaryBlackHoleMerger
            | SubjectArchetype::WarpStargatePortal
    ) {
        "~>"
    } else if style == CopilotDirectorStyle::CyberNoir {
        "=>"
    } else {
        "~>"
    }
}

pub fn synthesize_copilot_storyboard(
    seed_prompt: &str,
    requested_style: CopilotDirectorStyle,
    target_shots: usize,
    variation: usize,
    use_ai: bool,
) -> CopilotStoryboardPlan {
    let n_shots = target_shots.clamp(2, 5);
    let seed_trimmed = if seed_prompt.trim().is_empty() {
        "golden and cyan dyson sphere swarm orbital collector rings around blazing star, \"OMEGA\""
    } else {
        seed_prompt.trim()
    };
    let seed_board = compile_prompt_storyboard(seed_trimmed, false);
    let first_spec = seed_board.shots[0];
    let eff_style = if requested_style == CopilotDirectorStyle::AutoDirector {
        CopilotDirectorStyle::infer_from_archetype(first_spec.archetype)
    } else {
        requested_style
    };

    if use_ai {
        if let Some(llm_dsl) = try_query_local_llm_storyboard(seed_trimmed, eff_style, n_shots) {
            let b = compile_prompt_storyboard(&llm_dsl, false);
            return CopilotStoryboardPlan {
                director_style: eff_style,
                engine_used: "omega-tensor-19791+director",
                recommended_audio: eff_style.recommended_audio(),
                dsl_prompt: llm_dsl,
                board: b,
            };
        }
    }

    // Extract clean Shot 1 text & any banner string
    let first_raw_seg = seed_trimmed
        .split("=~>")
        .next()
        .unwrap_or(seed_trimmed)
        .split("~>")
        .next()
        .unwrap_or(seed_trimmed)
        .split("=>")
        .next()
        .unwrap_or(seed_trimmed)
        .split("|>")
        .next()
        .unwrap_or(seed_trimmed)
        .split("->")
        .next()
        .unwrap_or(seed_trimmed);
    let (shot1_clean, mut found_banner) = strip_quotes_banner_and_weight(first_raw_seg);
    if found_banner.is_none() {
        let (_, tail_b) = strip_quotes_banner_and_weight(seed_trimmed);
        found_banner = tail_b;
    }
    let banner_final = found_banner.unwrap_or_else(|| "OMEGA".to_string());

    let pool = eff_style.curated_pool();
    let mut used_archs = Vec::with_capacity(n_shots);
    used_archs.push(first_spec.archetype);

    let mut chosen_segments: Vec<(PromptSceneSpec, String)> = Vec::with_capacity(n_shots);
    let s1_txt = if shot1_clean.is_empty() {
        first_spec.archetype.sample_prompt().to_string()
    } else {
        shot1_clean
    };
    let (s1_no_b, _) = strip_quotes_banner_and_weight(&s1_txt);
    chosen_segments.push((first_spec, s1_no_b));

    let hash_off = ((first_spec.seed as usize).wrapping_shr(3)).wrapping_add(variation.wrapping_mul(3));
    for step in 1..n_shots {
        let mut pick_idx = (hash_off + step * 2) % pool.len();
        for probe in 0..pool.len() {
            let cand_idx = (hash_off + step * 2 + probe) % pool.len();
            let cand_arch = pool[cand_idx].0;
            if !used_archs.contains(&cand_arch) {
                // Prefer a 3D-morphable neighbor right after Shot 1 for maximum visual wow!
                if step == 1 {
                    let prev_sp = &chosen_segments[step - 1].0;
                    if !prev_sp.archetype.is_pure_2d_or_analytic() && !cand_arch.is_pure_2d_or_analytic() && cand_arch != SubjectArchetype::BlackHoleGargantua {
                        pick_idx = cand_idx;
                        break;
                    }
                } else {
                    pick_idx = cand_idx;
                    break;
                }
            }
        }
        // Fallback scan if step == 1 didn't find morphable unused
        if used_archs.contains(&pool[pick_idx].0) {
            for probe in 0..pool.len() {
                let cand_idx = (hash_off + probe) % pool.len();
                if !used_archs.contains(&pool[cand_idx].0) {
                    pick_idx = cand_idx;
                    break;
                }
            }
        }
        let (_, seg_desc) = pool[pick_idx];
        let seg_b = compile_prompt_storyboard(seg_desc, false);
        used_archs.push(seg_b.shots[0].archetype);
        chosen_segments.push((seg_b.shots[0], seg_desc.to_string()));
    }

    let mut dsl = String::with_capacity(320);
    for idx in 0..chosen_segments.len() {
        let dur = if idx + 1 == chosen_segments.len() { 2.5 } else { 2.0 };
        dsl.push_str(&format!("{} [{:.1}s]", chosen_segments[idx].1, dur));
        if idx + 1 < chosen_segments.len() {
            let op = choose_optimal_transition_op(
                &chosen_segments[idx].0,
                &chosen_segments[idx + 1].0,
                eff_style,
            );
            dsl.push(' ');
            dsl.push_str(op);
            dsl.push(' ');
        }
    }
    if !banner_final.is_empty() {
        dsl.push_str(&format!(", \"{}\"", banner_final));
    }

    let compiled = compile_prompt_storyboard(&dsl, false);
    CopilotStoryboardPlan {
        director_style: eff_style,
        engine_used: "deterministic-128-director",
        recommended_audio: eff_style.recommended_audio(),
        dsl_prompt: dsl,
        board: compiled,
    }
}

/// Appends one dramaturgically matched next shot onto an existing single or multi-shot prompt!
pub fn append_copilot_next_shot(
    current_prompt: &str,
    requested_style: CopilotDirectorStyle,
    force_morph: bool,
    variation: usize,
) -> CopilotStoryboardPlan {
    let base_trimmed = if current_prompt.trim().is_empty() {
        "golden and cyan dyson sphere swarm orbital collector rings around blazing star, \"OMEGA\""
    } else {
        current_prompt.trim()
    };
    let cur_board = compile_prompt_storyboard(base_trimmed, false);
    let last_sp = *cur_board.shots.last().unwrap_or(&cur_board.shots[0]);
    let eff_style = if requested_style == CopilotDirectorStyle::AutoDirector {
        CopilotDirectorStyle::infer_from_archetype(last_sp.archetype)
    } else {
        requested_style
    };
    let used: Vec<SubjectArchetype> = cur_board.shots.iter().map(|s| s.archetype).collect();
    let pool = eff_style.curated_pool();
    let hash_off = (cur_board.shots.len() * 3 + variation * 5 + (last_sp.seed as usize & 0x1F)) % pool.len();

    let mut chosen_txt = pool[hash_off].1;
    let mut chosen_sp = compile_prompt_storyboard(chosen_txt, false).shots[0];
    for probe in 0..pool.len() {
        let (cand_arch, cand_txt) = pool[(hash_off + probe) % pool.len()];
        if !used.contains(&cand_arch) {
            let c_sp = compile_prompt_storyboard(cand_txt, false).shots[0];
            if !force_morph || last_sp.can_3d_sdf_morph_with(&c_sp) {
                chosen_txt = cand_txt;
                chosen_sp = c_sp;
                break;
            }
        }
    }

    let op = if force_morph && last_sp.can_3d_sdf_morph_with(&chosen_sp) {
        "=~>"
    } else if force_morph {
        "~>"
    } else {
        "~>"
    };

    // Strip any trailing ", \"BANNER\"" from base_trimmed so we place it cleanly at the end
    let (_, existing_banner) = strip_quotes_banner_and_weight(base_trimmed);
    let mut prefix = base_trimmed.to_string();
    if let Some(ref b_txt) = existing_banner {
        let pat = format!("\"{}\"", b_txt);
        if let Some(pos) = prefix.rfind(&pat) {
            let mut left = prefix[..pos].trim_end().to_string();
            if left.ends_with(',') {
                left.pop();
            }
            let right = prefix[pos + pat.len()..].trim();
            prefix = if right.is_empty() {
                left
            } else {
                format!("{} {}", left, right)
            };
        }
    }
    let prefix_trimmed = prefix.trim();
    let needs_dur = !prefix_trimmed.ends_with(']');
    let mut dsl = if needs_dur {
        format!("{} [2.0s] {} {} [2.2s]", prefix_trimmed, op, chosen_txt)
    } else {
        format!("{} {} {} [2.2s]", prefix_trimmed, op, chosen_txt)
    };
    if let Some(b_txt) = existing_banner {
        dsl.push_str(&format!(", \"{}\"", b_txt));
    }

    let compiled = compile_prompt_storyboard(&dsl, false);
    CopilotStoryboardPlan {
        director_style: eff_style,
        engine_used: "deterministic-128-director",
        recommended_audio: eff_style.recommended_audio(),
        dsl_prompt: dsl,
        board: compiled,
    }
}

// -----------------------------------------------------------------------------
// Roofline Math Tables: 4096-entry ACES+sRGB LUT (0 powf!) + Rational fast_exp_neg
// -----------------------------------------------------------------------------
#[inline]
pub fn aces_srgb_lut() -> &'static [u8; 4096] {
    static INIT: Once = Once::new();
    static mut LUT: [u8; 4096] = [0u8; 4096];
    unsafe {
        INIT.call_once(|| {
            for i in 0..4096usize {
                let x = (i as f32) * (8.0 / 4095.0);
                let mapped = (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14);
                let srgb = mapped.clamp(0.0, 1.0).powf(1.0 / 2.2);
                LUT[i] = (srgb * 255.0 + 0.5) as u8;
            }
        });
        &*std::ptr::addr_of!(LUT)
    }
}

#[inline(always)]
fn aces_tonemap_srgb_fast(hdr: [f32; 3], lut: &[u8; 4096]) -> [u8; 3] {
    let r = (hdr[0].clamp(0.0, 8.0) * 511.875) as usize;
    let g = (hdr[1].clamp(0.0, 8.0) * 511.875) as usize;
    let b = (hdr[2].clamp(0.0, 8.0) * 511.875) as usize;
    [lut[r.min(4095)], lut[g.min(4095)], lut[b.min(4095)]]
}

#[inline(always)]
fn fast_exp_neg(x: f32) -> f32 {
    if x <= 0.0 {
        1.0
    } else if x >= 16.0 {
        0.0
    } else {
        let x2 = x * x;
        1.0 / (1.0 + x + 0.48 * x2 + 0.235 * x * x2)
    }
}

#[inline]
fn smin_poly(a: f32, b: f32, k: f32) -> f32 {
    let h = (0.5 + 0.5 * (b - a) / k.max(1e-4)).clamp(0.0, 1.0);
    b * (1.0 - h) + a * h - k * h * (1.0 - h)
}

#[inline]
fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut h = 0xCBF2_9CE4_8422_2325u64;
    for &b in bytes {
        let low = b.to_ascii_lowercase();
        if !low.is_ascii_whitespace() {
            h ^= low as u64;
            h = h.wrapping_mul(0x0100_0000_01B3);
        }
    }
    h
}

fn hdr_to_hex(c: [f32; 3]) -> String {
    let r = ((c[0] / 1.65).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let g = ((c[1] / 1.65).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let b = ((c[2] / 1.65).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    format!("#{:02X}{:02X}{:02X}", r, g, b)
}

fn parse_hex_color(tok: &str) -> Option<[f32; 3]> {
    let hex = tok.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()? as f32 / 255.0;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()? as f32 / 255.0;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()? as f32 / 255.0;
    Some([0.15 + r * 1.50, 0.15 + g * 1.50, 0.15 + b * 1.50])
}

fn hdr_to_srgb_u8(rgb: [f32; 3]) -> [u8; 3] {
    let mut out = [0u8; 3];
    for c in 0..3 {
        let x = rgb[c].clamp(0.0, 8.0);
        let mapped = ((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14)).clamp(0.0, 1.0);
        out[c] = (mapped.powf(1.0 / 2.2) * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
    }
    out
}

fn strip_giant_banner_prefix(s: &str) -> (&str, bool) {
    let low = s.to_ascii_lowercase();
    for pfx in ["poster:", "giant:", "big:", "2x:"] {
        if low.starts_with(pfx) {
            let rest = s[pfx.len()..].trim();
            if !rest.is_empty() {
                return (rest, true);
            }
        }
    }
    (s, false)
}

fn extract_quoted_banner(text: &str) -> Option<(String, bool)> {
    let low = text.to_ascii_lowercase();
    let prompt_wants_giant = low.contains("giant banner")
        || low.contains("poster banner")
        || low.contains("poster title")
        || low.contains("big banner")
        || low.contains("2x banner");

    for quote in ['"', '\''] {
        if let Some(s) = text.find(quote) {
            if let Some(e) = text[s + 1..].find(quote) {
                let raw_inner = text[s + 1..s + 1 + e].trim();
                let (inner, pfx_giant) = strip_giant_banner_prefix(raw_inner);
                if !inner.is_empty() && inner.len() <= 32 {
                    return Some((inner.to_string(), prompt_wants_giant || pfx_giant));
                }
            }
        }
    }
    for (marker, is_giant) in [
        ("poster:", true),
        ("giant:", true),
        ("big:", true),
        ("2x:", true),
        ("banner:", false),
        ("title:", false),
        ("text:", false),
    ] {
        if let Some(pos) = low.find(marker) {
            let rest = text[pos + marker.len()..].trim();
            let end = rest.find([',', ';']).unwrap_or(rest.len());
            let clean = rest[..end].trim().trim_matches('"').trim_matches('\'').trim();
            if !clean.is_empty() {
                return Some((clean.chars().take(32).collect(), is_giant || prompt_wants_giant));
            }
        }
    }
    None
}

#[inline]
fn has_any(hay: &str, words: &[&str]) -> bool {
    words.iter().any(|w| contains_word_or_phrase(hay, w))
}

fn contains_word_or_phrase(hay: &str, needle: &str) -> bool {
    if needle.contains(' ') || needle.contains('-') {
        return hay.contains(needle);
    }
    let hb = hay.as_bytes();
    let nb = needle.as_bytes();
    if nb.is_empty() || nb.len() > hb.len() {
        return false;
    }
    let mut i = 0usize;
    while i + nb.len() <= hb.len() {
        if &hb[i..i + nb.len()] == nb {
            let left_ok = i == 0 || !hb[i - 1].is_ascii_alphanumeric();
            let right_ok =
                i + nb.len() == hb.len() || !hb[i + nb.len()].is_ascii_alphanumeric();
            if left_ok && right_ok {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn apply_archetype_defaults(spec: &mut PromptSceneSpec) {
    match spec.archetype {
        SubjectArchetype::BlackHoleGargantua | SubjectArchetype::BinaryBlackHoleMerger => {
            spec.ground = GroundLayer::MirrorObsidian;
            spec.sky = SkyLayer::Starfield;
        }
        SubjectArchetype::CyberpunkMetropolis
        | SubjectArchetype::NeonHoverbikeAlley
        | SubjectArchetype::SpiderWalkerMech
        | SubjectArchetype::CyberSamuraiKatana
        | SubjectArchetype::DroneSwarmHexGrid
        | SubjectArchetype::MonowheelCyberRacer => {
            spec.ground = GroundLayer::MirrorObsidian;
            spec.sky = SkyLayer::Starfield;
            spec.aurora_overlay = false;
            spec.camera = CameraMotion::FlyThrough;
        }
        SubjectArchetype::OutrunSupercarChase
        | SubjectArchetype::RetroArcadeCrt
        | SubjectArchetype::ArmoredHovertank
        | SubjectArchetype::SynthEqualizerCity
        | SubjectArchetype::ArcadeCabinetShrine => {
            spec.ground = GroundLayer::SynthwaveGrid;
            spec.sky = SkyLayer::SunsetDusk;
            spec.scanline_crt = spec.archetype == SubjectArchetype::RetroArcadeCrt;
            spec.aurora_overlay = false;
            spec.camera = CameraMotion::FlyThrough;
        }
        SubjectArchetype::AmigaChromeCheckers
        | SubjectArchetype::RubiksHypercubePuzzle
        | SubjectArchetype::ChessKingCheckmate => {
            spec.ground = GroundLayer::CheckerboardDemo;
            spec.sky = SkyLayer::SunsetDusk;
            spec.aurora_overlay = false;
        }
        SubjectArchetype::GothicRuinsArch | SubjectArchetype::RomanColosseumNave => {
            spec.ground = GroundLayer::SnowyTerrain;
            spec.sky = SkyLayer::NodalEclipseSun;
            spec.eclipse_overlay = true;
        }
        SubjectArchetype::MengerCathedral
        | SubjectArchetype::InfiniteBabelLibrary
        | SubjectArchetype::DwarvenMoltenForge
        | SubjectArchetype::MatrixCathedralCore
        | SubjectArchetype::StellarAstrolabeRings
        | SubjectArchetype::WarpStargatePortal
        | SubjectArchetype::PlanetaryDefenseCannon
        | SubjectArchetype::ByzantineChandelierBasilica
        | SubjectArchetype::DNAHelixDoubleStrand
        | SubjectArchetype::ApollonianSpherePacking
        | SubjectArchetype::CostaMinimalCathedral
        | SubjectArchetype::QuantumDilutionChandelier
        | SubjectArchetype::HolographicCityTable
        | SubjectArchetype::ServerRackVault
        | SubjectArchetype::ParticleColliderDetector
        | SubjectArchetype::FloatingGrimoireAltar
        | SubjectArchetype::CrownedLichPhylactery
        | SubjectArchetype::AlchemistAlembicLab
        | SubjectArchetype::WorldSerpentOuroboros
        | SubjectArchetype::GyroscopeTurbineCore
        | SubjectArchetype::PlasmaGlobeFilaments
        | SubjectArchetype::VinylTurntableStylus
        | SubjectArchetype::HourglassChronosSand
        | SubjectArchetype::SovereignCrownReliquary => {
            spec.ground = GroundLayer::MirrorObsidian;
            spec.sky = SkyLayer::VoidMinimal;
            spec.aurora_overlay = false;
        }
        SubjectArchetype::MandelbulbFractal
        | SubjectArchetype::DeepSeaJellyfish
        | SubjectArchetype::AbyssalSubmarineTrench
        | SubjectArchetype::CoralReefCaustics => {
            spec.ground = GroundLayer::None;
            spec.sky = SkyLayer::VolumetricNebula;
            spec.aurora_overlay = false;
        }
        SubjectArchetype::MountainCitadel
        | SubjectArchetype::RunicStandingStone
        | SubjectArchetype::StonehengeTrilithonCircle
        | SubjectArchetype::ExcaliburSwordInStone
        | SubjectArchetype::IceCrystalSnowflake3d => {
            spec.ground = GroundLayer::SnowyTerrain;
            spec.sky = SkyLayer::SovngardeAurora;
            spec.aurora_overlay = true;
        }
        SubjectArchetype::Polytope24Cell
        | SubjectArchetype::KleinBottleSurface
        | SubjectArchetype::ChladniCymaticPlate
        | SubjectArchetype::ClockworkMechanicalOwl
        | SubjectArchetype::TrefoilTorusKnot
        | SubjectArchetype::MobiusTwistedRibbon
        | SubjectArchetype::SierpinskiTetrahedron
        | SubjectArchetype::BoySurfaceImmersion
        | SubjectArchetype::HyperbolicOctahedron120 => {
            spec.ground = GroundLayer::PenroseQuasicrystal;
            spec.sky = SkyLayer::Starfield;
        }
        SubjectArchetype::HopfVillarceau
        | SubjectArchetype::SpiralGalaxyNebula
        | SubjectArchetype::PulsarMagnetosphere
        | SubjectArchetype::RingedGasGiant
        | SubjectArchetype::SupernovaRemnant
        | SubjectArchetype::SpaceStationRing
        | SubjectArchetype::StarfighterTrenchRun
        | SubjectArchetype::OrbitalSpaceElevator
        | SubjectArchetype::TokamakFusionTorus
        | SubjectArchetype::DysonSphereSwarm
        | SubjectArchetype::ONeillCylinderHabitat
        | SubjectArchetype::RingworldHaloArch
        | SubjectArchetype::SolarSailClipper
        | SubjectArchetype::OrbitalDrydockShipyard
        | SubjectArchetype::NeuralSynapseNetwork
        | SubjectArchetype::LunarLanderTouchdown
        | SubjectArchetype::DeepSpaceProbeDish => {
            spec.ground = GroundLayer::None;
            spec.sky = SkyLayer::Starfield;
            spec.aurora_overlay = false;
        }
        SubjectArchetype::DarkAstralOrrery | SubjectArchetype::EldritchEyePortal => {
            spec.ground = GroundLayer::None;
            spec.sky = SkyLayer::NodalEclipseSun;
            spec.eclipse_overlay = true;
        }
        SubjectArchetype::E8VoronoiLattice
        | SubjectArchetype::PoincareKleinian
        | SubjectArchetype::LorenzAttractor => {
            spec.ground = GroundLayer::None;
            spec.sky = SkyLayer::VoidMinimal;
            spec.aurora_overlay = false;
        }
        SubjectArchetype::VolcanicCaldera
        | SubjectArchetype::PhoenixSolarWings
        | SubjectArchetype::DraconicSkullThrone
        | SubjectArchetype::MeteorCraterImpact
        | SubjectArchetype::SubterraneanLavaTube => {
            spec.ground = GroundLayer::MirrorObsidian;
            spec.sky = SkyLayer::SunsetDusk;
            spec.snow_or_embers = 0.85;
            spec.warm_particles = true;
            spec.aurora_overlay = false;
        }
        SubjectArchetype::AncientWorldTree
        | SubjectArchetype::BioluminescentMushroomGrove
        | SubjectArchetype::BambooMistForest => {
            spec.ground = GroundLayer::ReflectiveOcean;
            spec.sky = SkyLayer::SovngardeAurora;
            spec.aurora_overlay = true;
            spec.snow_or_embers = 0.45;
            spec.warm_particles = true;
        }
        SubjectArchetype::CrystalCavern | SubjectArchetype::FerrofluidMagneticCrown => {
            spec.ground = GroundLayer::MirrorObsidian;
            spec.sky = SkyLayer::VoidMinimal;
            spec.aurora_overlay = false;
        }
        SubjectArchetype::FloatingSkyIslands
        | SubjectArchetype::SteampunkAirshipFleet
        | SubjectArchetype::MonumentCanyonArches
        | SubjectArchetype::TajMahalOnionDome
        | SubjectArchetype::AngkorLotusTowers
        | SubjectArchetype::FloatingToriiLanternWalk
        | SubjectArchetype::BulletShinkansenViaduct
        | SubjectArchetype::BiplaneBarnstormerCanyon
        | SubjectArchetype::GeyserHotSpringTerrace
        | SubjectArchetype::ZenBonsaiMoonGate
        | SubjectArchetype::MayanStepZiggurat
        | SubjectArchetype::ParthenonDoricTemple
        | SubjectArchetype::DesertSandwormDunes
        | SubjectArchetype::RedwoodCanopyCathedral => {
            spec.ground = GroundLayer::ReflectiveOcean;
            spec.sky = SkyLayer::SunsetDusk;
            spec.fog_density = 0.11;
        }
        SubjectArchetype::SamuraiToriiShrine | SubjectArchetype::HimejiPagodaBlossoms => {
            spec.ground = GroundLayer::ReflectiveOcean;
            spec.sky = SkyLayer::SunsetDusk;
            spec.camera = CameraMotion::StaticBreath;
            spec.eclipse_overlay = true;
            spec.aurora_overlay = false;
        }
        SubjectArchetype::DesertPyramids | SubjectArchetype::ColossusStoneGolem => {
            spec.ground = GroundLayer::SnowyTerrain;
            spec.sky = SkyLayer::SunsetDusk;
            spec.eclipse_overlay = true;
            spec.aurora_overlay = false;
        }
        SubjectArchetype::SailingGalleonStorm
        | SubjectArchetype::KrakenTentacleMaelstrom
        | SubjectArchetype::GargoyleBellTower
        | SubjectArchetype::LeviathanSeaSerpent
        | SubjectArchetype::TempestLighthouseBeam
        | SubjectArchetype::SupercellTornadoFunnel => {
            spec.ground = GroundLayer::ReflectiveOcean;
            spec.sky = SkyLayer::Starfield;
            spec.fog_density = 0.12;
            spec.rain_amount = 0.80;
            spec.lightning_gain = 1.05;
            spec.aurora_overlay = false;
        }
        SubjectArchetype::GlacierIcebergLagoon
        | SubjectArchetype::PineForestAurora
        | SubjectArchetype::SunkenAtlantisObelisks
        | SubjectArchetype::VikingLongshipFjord
        | SubjectArchetype::BasaltHexagonColumns => {
            spec.ground = GroundLayer::ReflectiveOcean;
            spec.sky = SkyLayer::SovngardeAurora;
            spec.aurora_overlay = true;
        }
        SubjectArchetype::Extruded3dLogoText => {
            spec.ground = GroundLayer::MirrorObsidian;
            spec.sky = SkyLayer::Starfield;
            spec.camera = CameraMotion::StaticBreath;
        }
        SubjectArchetype::MechaSentinel
        | SubjectArchetype::ValkyrieHaloStatue
        | SubjectArchetype::ArtDecoUnderseaAtrium
        | SubjectArchetype::MonolithGyroid
        | SubjectArchetype::DragonVortex
        | SubjectArchetype::SteamLocomotive => {
            spec.ground = GroundLayer::ReflectiveOcean;
            spec.sky = SkyLayer::Starfield;
        }
    }
    sync_track3_lighting_defaults(spec);
}

#[inline]
fn sync_track3_lighting_defaults(spec: &mut PromptSceneSpec) {
    spec.reflection_gain = match spec.ground {
        GroundLayer::MirrorObsidian => 0.86,
        GroundLayer::ReflectiveOcean => 0.76,
        GroundLayer::SynthwaveGrid => 0.52,
        GroundLayer::PenroseQuasicrystal => 0.48,
        GroundLayer::CheckerboardDemo => 0.44,
        GroundLayer::SnowyTerrain | GroundLayer::None => 0.0,
    };
    let is_3d = !spec.archetype.is_pure_2d_or_analytic()
        && !matches!(
            spec.archetype,
            SubjectArchetype::BlackHoleGargantua | SubjectArchetype::AmigaChromeCheckers
        );
    spec.god_rays_gain = if is_3d
        && (spec.eclipse_overlay
            || spec.sky == SkyLayer::NodalEclipseSun
            || (spec.sky == SkyLayer::SunsetDusk && spec.fog_density >= 0.10))
    {
        if spec.fog_density >= 0.11 {
            0.68
        } else {
            0.50
        }
    } else {
        0.0
    };
}

/// Deterministic 64-archetype + Multi-Subject CSG natural-language scene compiler (< 30 us).
pub fn compile_single_shot(prompt: &str, fallback_seed: u64) -> (PromptSceneSpec, Option<&'static str>) {
    let trimmed = prompt.trim();
    let mut seed = if trimmed.is_empty() {
        fallback_seed
    } else {
        fnv1a_64(trimmed.as_bytes())
    };
    let low = trimmed.to_ascii_lowercase();

    for marker in ["seed:", "seed="] {
        if let Some(pos) = low.find(marker) {
            let rest = low[pos + marker.len()..].trim_start();
            let tok: String = rest
                .chars()
                .take_while(|c| c.is_ascii_hexdigit() || *c == 'x')
                .collect();
            if let Some(hex) = tok.strip_prefix("0x") {
                if let Ok(v) = u64::from_str_radix(hex, 16) {
                    seed = v;
                }
            } else if let Ok(v) = tok.parse::<u64>() {
                seed = v;
            }
        }
    }

    let mut spec = PromptSceneSpec {
        seed,
        ..PromptSceneSpec::default()
    };

    spec.archetype = SubjectArchetype::ALL[(seed as usize) % SubjectArchetype::ALL.len()];
    let seed_palettes: [([f32; 3], [f32; 3], [f32; 3]); 8] = [
        ([1.52, 0.34, 0.26], [1.45, 1.04, 0.36], [0.015, 0.014, 0.026]),
        ([0.28, 1.38, 1.56], [1.28, 0.42, 1.48], [0.010, 0.018, 0.036]),
        ([0.26, 1.48, 0.78], [1.35, 1.25, 0.42], [0.008, 0.022, 0.018]),
        ([1.48, 0.76, 0.22], [0.38, 1.18, 1.48], [0.018, 0.015, 0.028]),
        ([0.92, 0.48, 1.56], [0.35, 1.45, 1.28], [0.016, 0.012, 0.034]),
        ([1.28, 1.32, 1.38], [0.68, 0.86, 1.12], [0.010, 0.012, 0.016]),
        ([1.56, 0.32, 1.08], [1.52, 0.92, 0.26], [0.020, 0.010, 0.032]),
        ([0.32, 0.88, 1.56], [0.36, 1.52, 1.12], [0.006, 0.016, 0.030]),
    ];
    let pal = seed_palettes[((seed >> 8) as usize) % seed_palettes.len()];
    spec.primary_rgb = pal.0;
    spec.accent_rgb = pal.1;
    spec.bg_rgb = pal.2;
    spec.eclipse_overlay = false;
    spec.aurora_overlay = ((seed >> 15) & 1) != 0;

    let rules: &[(SubjectArchetype, i32, &[&str])] = &[
        // --- 64..127 New v2.8.0 Track-6 64-World Expansion Rules ---
        (SubjectArchetype::DysonSphereSwarm, 22, &["dyson-sphere-swarm", "dyson sphere", "dyson swarm", "orbital collector"]),
        (SubjectArchetype::ONeillCylinderHabitat, 22, &["oneill-cylinder-habitat", "oneill cylinder", "habitat drum", "colony cylinder"]),
        (SubjectArchetype::RingworldHaloArch, 22, &["ringworld-halo-arch", "ringworld", "halo megaring", "niven ring"]),
        (SubjectArchetype::StellarAstrolabeRings, 22, &["stellar-astrolabe-rings", "armillary", "astrolabe gimbal", "celestial sphere"]),
        (SubjectArchetype::WarpStargatePortal, 22, &["warp-stargate-portal", "stargate", "chevron portal", "warp gate"]),
        (SubjectArchetype::SolarSailClipper, 22, &["solar-sail-clipper", "solar sail", "photon wings", "light sail"]),
        (SubjectArchetype::OrbitalDrydockShipyard, 22, &["orbital-drydock-shipyard", "orbital drydock", "space shipyard", "drydock gantry"]),
        (SubjectArchetype::PlanetaryDefenseCannon, 22, &["planetary-defense-cannon", "defense railgun", "orbital cannon", "railgun turret"]),
        (SubjectArchetype::MayanStepZiggurat, 22, &["mayan-step-ziggurat", "mayan", "ziggurat", "chichen", "step pyramid"]),
        (SubjectArchetype::TajMahalOnionDome, 22, &["taj-mahal-onion-dome", "taj mahal", "onion dome", "minarets", "mausoleum"]),
        (SubjectArchetype::ParthenonDoricTemple, 22, &["parthenon-doric-temple", "parthenon", "doric", "acropolis"]),
        (SubjectArchetype::StonehengeTrilithonCircle, 22, &["stonehenge-trilithon-circle", "stonehenge", "trilithon", "sarsen"]),
        (SubjectArchetype::AngkorLotusTowers, 22, &["angkor-lotus-towers", "angkor", "lotus quincunx", "khmer temple"]),
        (SubjectArchetype::FloatingToriiLanternWalk, 22, &["floating-torii-lantern-walk", "fushimi", "inari", "torii lantern arcade"]),
        (SubjectArchetype::ByzantineChandelierBasilica, 22, &["byzantine-chandelier-basilica", "byzantine", "hagia", "polycandelon"]),
        (SubjectArchetype::SunkenAtlantisObelisks, 22, &["sunken-atlantis-obelisks", "sunken atlantis", "atlantean", "glyph obelisks"]),
        (SubjectArchetype::TrefoilTorusKnot, 22, &["trefoil-torus-knot", "trefoil", "torus knot", "trefoil knot"]),
        (SubjectArchetype::DNAHelixDoubleStrand, 22, &["dna-helix-double-strand", "dna double helix", "double helix", "base pair"]),
        (SubjectArchetype::MobiusTwistedRibbon, 22, &["mobius-twisted-ribbon", "mobius", "mobius strip", "mobius ribbon"]),
        (SubjectArchetype::SierpinskiTetrahedron, 22, &["sierpinski-tetrahedron", "sierpinski", "fractal tetrahedron"]),
        (SubjectArchetype::ApollonianSpherePacking, 22, &["apollonian-sphere-packing", "apollonian", "sphere packing", "kleinian foam"]),
        (SubjectArchetype::CostaMinimalCathedral, 22, &["costa-minimal-cathedral", "costa minimal", "schwarz surface", "triply periodic"]),
        (SubjectArchetype::BoySurfaceImmersion, 22, &["boy-surface-immersion", "boy surface", "boys surface", "three-lobed immersion"]),
        (SubjectArchetype::HyperbolicOctahedron120, 22, &["hyperbolic-octahedron-120", "120-cell", "hyperbolic octahedron", "stereographic cage"]),
        (SubjectArchetype::QuantumDilutionChandelier, 22, &["quantum-dilution-chandelier", "quantum dilution", "dilution refrigerator", "quantum chandelier"]),
        (SubjectArchetype::SpiderWalkerMech, 22, &["spider-walker-mech", "spider walker", "hexapod mech", "arachnid tank"]),
        (SubjectArchetype::HolographicCityTable, 22, &["holographic-city-table", "holographic city", "holotable", "command table"]),
        (SubjectArchetype::ServerRackVault, 22, &["server-rack-vault", "server rack", "datacenter", "mainframe vault"]),
        (SubjectArchetype::ParticleColliderDetector, 22, &["particle-collider-detector", "particle collider", "cern", "hadron collider", "muon wheel"]),
        (SubjectArchetype::CyberSamuraiKatana, 22, &["cyber-samurai-katana", "katana", "cyber samurai", "tsuba blade"]),
        (SubjectArchetype::DroneSwarmHexGrid, 22, &["drone-swarm-hexgrid", "drone swarm", "quadrotor", "quadcopter"]),
        (SubjectArchetype::NeuralSynapseNetwork, 22, &["neural-synapse-network", "neural synapse", "dendritic", "neuron soma"]),
        (SubjectArchetype::KrakenTentacleMaelstrom, 22, &["kraken-tentacle-maelstrom", "kraken", "maelstrom", "kraken tentacles"]),
        (SubjectArchetype::ExcaliburSwordInStone, 22, &["excalibur-sword-in-stone", "excalibur", "sword in stone", "broadsword"]),
        (SubjectArchetype::DraconicSkullThrone, 22, &["draconic-skull-throne", "skull throne", "draconic throne", "sovereign throne"]),
        (SubjectArchetype::FloatingGrimoireAltar, 22, &["floating-grimoire-altar", "grimoire", "spellbook", "arcane tome"]),
        (SubjectArchetype::CrownedLichPhylactery, 22, &["crowned-lich-phylactery", "phylactery", "lich crown", "soul crystal"]),
        (SubjectArchetype::GargoyleBellTower, 22, &["gargoyle-bell-tower", "bell tower", "belfry", "cathedral bell"]),
        (SubjectArchetype::AlchemistAlembicLab, 22, &["alchemist-alembic-lab", "alchemist", "alembic", "retort flask"]),
        (SubjectArchetype::WorldSerpentOuroboros, 22, &["world-serpent-ouroboros", "ouroboros", "world serpent", "serpent ring"]),
        (SubjectArchetype::BulletShinkansenViaduct, 22, &["bullet-shinkansen-viaduct", "shinkansen", "bullet train", "maglev"]),
        (SubjectArchetype::BiplaneBarnstormerCanyon, 22, &["biplane-barnstormer-canyon", "biplane", "barnstormer", "twin wing"]),
        (SubjectArchetype::ArmoredHovertank, 22, &["armored-hovertank", "hovertank", "plasma tank", "grav tank"]),
        (SubjectArchetype::LunarLanderTouchdown, 22, &["lunar-lander-touchdown", "lunar lander", "apollo module", "moon lander"]),
        (SubjectArchetype::DeepSpaceProbeDish, 22, &["deep-space-probe-dish", "space probe", "voyager", "parabolic dish"]),
        (SubjectArchetype::MonowheelCyberRacer, 22, &["monowheel-cyber-racer", "monowheel", "gyro wheel", "cyber racer"]),
        (SubjectArchetype::VikingLongshipFjord, 22, &["viking-longship-fjord", "viking", "longship", "drakkar"]),
        (SubjectArchetype::GyroscopeTurbineCore, 22, &["gyroscope-turbine-core", "gyroscope", "turbine core", "rotor blades"]),
        (SubjectArchetype::BasaltHexagonColumns, 22, &["basalt-hexagon-columns", "basalt", "giants causeway", "hexagon columns"]),
        (SubjectArchetype::DesertSandwormDunes, 22, &["desert-sandworm-dunes", "sandworm", "arrakis", "shai hulud"]),
        (SubjectArchetype::GeyserHotSpringTerrace, 22, &["geyser-hot-spring-terrace", "geyser", "hot spring", "travertine"]),
        (SubjectArchetype::MeteorCraterImpact, 22, &["meteor-crater-impact", "meteor crater", "asteroid crater", "crater impact", "asteroid impact", "meteorite"]),
        (SubjectArchetype::IceCrystalSnowflake3d, 22, &["ice-crystal-snowflake-3d", "ice crystal", "snowflake", "dendritic crystal"]),
        (SubjectArchetype::ZenBonsaiMoonGate, 22, &["zen-bonsai-moon-gate", "bonsai", "moon gate", "chinese garden"]),
        (SubjectArchetype::RedwoodCanopyCathedral, 22, &["redwood-canopy-cathedral", "sequoia", "redwood canopy", "giant sequoia"]),
        (SubjectArchetype::SubterraneanLavaTube, 22, &["subterranean-lava-tube", "lava tube", "subterranean lava", "lava tube cavern", "magma cavern", "basalt tunnel"]),
        (SubjectArchetype::PlasmaGlobeFilaments, 22, &["plasma-globe-filaments", "plasma globe", "tesla sphere", "plasma ball"]),
        (SubjectArchetype::SynthEqualizerCity, 22, &["synth-equalizer-city", "equalizer", "spectrum analyzer", "audio bars"]),
        (SubjectArchetype::VinylTurntableStylus, 22, &["vinyl-turntable-stylus", "vinyl", "record player", "tonearm", "phonograph"]),
        (SubjectArchetype::ArcadeCabinetShrine, 22, &["arcade-cabinet-shrine", "arcade cabinet", "upright arcade", "cabinet machine", "coin-op", "arcade machine"]),
        (SubjectArchetype::RubiksHypercubePuzzle, 22, &["rubiks-hypercube-puzzle", "rubiks", "rubik", "puzzle cube"]),
        (SubjectArchetype::ChessKingCheckmate, 22, &["chess-king-checkmate", "chess king", "checkmate", "chessboard", "chess pieces"]),
        (SubjectArchetype::HourglassChronosSand, 22, &["hourglass-chronos-sand", "hourglass", "chronos", "sandglass"]),
        (SubjectArchetype::SovereignCrownReliquary, 22, &["sovereign-crown-reliquary", "sovereign crown", "reliquary", "imperial crown"]),
        // --- 32..63 New v2.2.0 Specific Hero Rules ---
        (SubjectArchetype::BinaryBlackHoleMerger, 22, &["binary-black-hole-merger", "binary black hole", "black hole merger", "inspiral", "gravitational waves"]),
        (SubjectArchetype::Extruded3dLogoText, 22, &["extruded-3d-logo-text", "extruded 3d", "3d text", "3d logo", "beveled text", "text monument"]),
        (SubjectArchetype::RunicStandingStone, 21, &["runic-standing-stone", "standing stone", "runic monolith", "guardian stone", "waystone"]),
        (SubjectArchetype::AmigaChromeCheckers, 21, &["amiga-chrome-checkers", "amiga", "boing", "bouncing chrome", "checker floor", "demoscene"]),
        (SubjectArchetype::MatrixCathedralCore, 21, &["matrix-cathedral-core", "matrix digital", "digital rain", "data core", "cyber core"]),
        (SubjectArchetype::PhoenixSolarWings, 20, &["phoenix-solar-wings", "phoenix", "firebird", "solar wings"]),
        (SubjectArchetype::LeviathanSeaSerpent, 20, &["leviathan-sea-serpent", "leviathan", "sea serpent", "jormungandr", "hydra"]),
        (SubjectArchetype::ColossusStoneGolem, 20, &["colossus-stone-golem", "golem", "colossus", "stone guardian", "rune core"]),
        (SubjectArchetype::EldritchEyePortal, 20, &["eldritch-eye-portal", "eldritch", "abyssal eye", "cosmic eye", "beholder"]),
        (SubjectArchetype::ValkyrieHaloStatue, 20, &["valkyrie-halo-statue", "valkyrie", "angelic", "winged statue", "seraph"]),
        (SubjectArchetype::ClockworkMechanicalOwl, 20, &["clockwork-mechanical-owl", "clockwork", "mechanical owl", "gears", "horology"]),
        (SubjectArchetype::OutrunSupercarChase, 20, &["outrun-supercar-chase", "supercar", "sports car", "delorean", "racecar", "countach"]),
        (SubjectArchetype::StarfighterTrenchRun, 20, &["starfighter-trench-run", "starfighter", "spacecraft", "trench run", "x-wing", "spaceship"]),
        (SubjectArchetype::SteampunkAirshipFleet, 20, &["steampunk-airship-fleet", "airship", "zeppelin", "dirigible", "blimp", "steampunk"]),
        (SubjectArchetype::AbyssalSubmarineTrench, 20, &["abyssal-submarine-trench", "submarine", "submersible", "nautilus", "hydrothermal"]),
        (SubjectArchetype::OrbitalSpaceElevator, 20, &["orbital-space-elevator", "space elevator", "orbital tether", "beanstalk", "megastructure"]),
        (SubjectArchetype::NeonHoverbikeAlley, 20, &["neon-hoverbike-alley", "hoverbike", "lightcycle", "motorcycle", "cyberbike", "akira"]),
        (SubjectArchetype::InfiniteBabelLibrary, 20, &["infinite-babel-library", "library of babel", "babel", "infinite library", "bookshelves", "staircases"]),
        (SubjectArchetype::DwarvenMoltenForge, 20, &["dwarven-molten-forge", "dwarven", "molten forge", "anvil", "smithy", "foundry"]),
        (SubjectArchetype::HimejiPagodaBlossoms, 20, &["himeji-pagoda-blossoms", "pagoda", "himeji", "sakura", "cherry blossoms"]),
        (SubjectArchetype::TempestLighthouseBeam, 20, &["tempest-lighthouse-beam", "lighthouse", "beacon", "coastal cliff"]),
        (SubjectArchetype::RomanColosseumNave, 20, &["roman-colosseum-nave", "colosseum", "amphitheater", "colonnade", "pantheon", "aqueduct"]),
        (SubjectArchetype::ArtDecoUnderseaAtrium, 20, &["art-deco-undersea-atrium", "art deco", "rapture", "undersea observatory", "atrium"]),
        (SubjectArchetype::BioluminescentMushroomGrove, 20, &["bioluminescent-mushroom-grove", "mushroom", "mushrooms", "fungi", "mycelium", "spores"]),
        (SubjectArchetype::MonumentCanyonArches, 20, &["monument-canyon-arches", "monument canyon", "mesa", "sandstone arch", "butte", "red rock"]),
        (SubjectArchetype::GlacierIcebergLagoon, 20, &["glacier-iceberg-lagoon", "iceberg", "icebergs", "polar lagoon", "arctic", "fjord"]),
        (SubjectArchetype::BambooMistForest, 20, &["bamboo-mist-forest", "bamboo", "arashiyama"]),
        (SubjectArchetype::CoralReefCaustics, 20, &["coral-reef-caustics", "coral reef", "caustics", "seafloor", "anemone"]),
        (SubjectArchetype::SupercellTornadoFunnel, 20, &["supercell-tornado-funnel", "tornado", "supercell", "cyclone", "twister", "funnel cloud"]),
        (SubjectArchetype::FerrofluidMagneticCrown, 20, &["ferrofluid-magnetic-crown", "ferrofluid", "magnetic spike", "liquid metal"]),
        (SubjectArchetype::TokamakFusionTorus, 20, &["tokamak-fusion-torus", "tokamak", "fusion plasma", "stellarator", "fusion reactor"]),
        (SubjectArchetype::ChladniCymaticPlate, 20, &["chladni-cymatic-plate", "chladni", "standing wave", "resonance plate"]),
        // --- 00..31 Original 32 Worlds ---
        (SubjectArchetype::BlackHoleGargantua, 18, &["black-hole-gargantua", "black hole", "blackhole", "gargantua", "event horizon", "singularity", "accretion", "quasar", "wormhole"]),
        (SubjectArchetype::PulsarMagnetosphere, 18, &["pulsar-magnetosphere", "pulsar", "magnetar", "neutron star", "polar jets", "magnetosphere"]),
        (SubjectArchetype::RingedGasGiant, 18, &["ringed-gas-giant", "saturn", "gas giant", "ringed planet", "exoplanet", "jupiter", "ice rings", "cassini"]),
        (SubjectArchetype::SupernovaRemnant, 17, &["supernova-remnant", "supernova", "crab nebula", "shock shell", "remnant", "hypernova"]),
        (SubjectArchetype::VolcanicCaldera, 18, &["volcanic-caldera", "volcano", "volcanic", "caldera", "magma", "eruption", "erupting", "lava crater"]),
        (SubjectArchetype::AncientWorldTree, 18, &["ancient-world-tree", "world tree", "yggdrasil", "erdtree", "giant tree", "sacred tree", "ancient oak"]),
        (SubjectArchetype::CrystalCavern, 18, &["crystal-cavern", "cavern", "cave", "stalactite", "stalactites", "stalagmite", "geode", "grotto"]),
        (SubjectArchetype::FloatingSkyIslands, 18, &["floating-sky-islands", "sky island", "sky islands", "floating island", "floating islands", "laputa", "archipelago"]),
        (SubjectArchetype::PineForestAurora, 15, &["pine-forest-aurora", "pine forest", "taiga", "conifer", "redwood", "boreal"]),
        (SubjectArchetype::SamuraiToriiShrine, 19, &["samurai-torii-shrine", "torii", "samurai", "miyajima", "shinto", "japanese gate"]),
        (SubjectArchetype::DesertPyramids, 18, &["desert-pyramids", "pyramid", "pyramids", "giza", "pharaoh", "sphinx", "sahara"]),
        (SubjectArchetype::SpaceStationRing, 18, &["space-station-ring", "space station", "orbital ring", "stanford orbital", "stanford torus", "starbase"]),
        (SubjectArchetype::RetroArcadeCrt, 17, &["retro-arcade-crt", "retro arcade", "outrun sunset", "synthwave sun", "vaporwave sun"]),
        (SubjectArchetype::SailingGalleonStorm, 19, &["sailing-galleon-storm", "galleon", "pirate ship", "tall ship", "frigate", "sailboat", "sailing"]),
        (SubjectArchetype::MechaSentinel, 19, &["mecha-sentinel", "mecha", "mech", "gundam", "sentinel titan", "jaeger", "robot"]),
        (SubjectArchetype::DeepSeaJellyfish, 19, &["deep-sea-jellyfish", "jellyfish", "medusa", "tentacles"]),
        (SubjectArchetype::SteamLocomotive, 19, &["steam-locomotive", "locomotive", "express train", "train", "railway", "viaduct"]),
        (SubjectArchetype::LorenzAttractor, 19, &["lorenz-attractor", "lorenz", "strange attractor", "chaos butterfly"]),
        (SubjectArchetype::KleinBottleSurface, 19, &["klein-bottle-surface", "klein bottle", "klein", "non-orientable"]),
        (SubjectArchetype::Polytope24Cell, 17, &["polytope-24cell", "24-cell", "24cell", "tesseract", "hypercube", "polychoron", "polytope"]),
        (SubjectArchetype::HopfVillarceau, 17, &["hopf-villarceau", "hopf", "villarceau", "torus rings", "fibers", "interlinked"]),
        (SubjectArchetype::MengerCathedral, 16, &["menger-cathedral", "menger", "sanctum", "labyrinth", "cube fractal"]),
        (SubjectArchetype::MandelbulbFractal, 16, &["mandelbulb-fractal", "mandelbulb", "julia", "fractal bloom"]),
        (SubjectArchetype::DarkAstralOrrery, 17, &["dark-astral-orrery", "vedic", "jyotisha", "astrology", "zodiac", "orrery"]),
        (SubjectArchetype::E8VoronoiLattice, 17, &["e8-voronoi-lattice", "e8", "voronoi", "leech", "coxeter", "crystal lattice"]),
        (SubjectArchetype::PoincareKleinian, 17, &["poincare-kleinian", "poincare", "kleinian", "hyperbolic", "kaleidoscope"]),
        (SubjectArchetype::DragonVortex, 16, &["dragon-vortex", "dragon", "vortex", "helix", "dna", "thuum"]),
        (SubjectArchetype::MonolithGyroid, 15, &["monolith-gyroid", "gyroid", "obelisk", "monolith gyroid"]),
        (SubjectArchetype::GothicRuinsArch, 14, &["gothic-ruins-arch", "gothic", "ruins", "cloister", "ogival", "castle", "fortress"]),
        (SubjectArchetype::SpiralGalaxyNebula, 13, &["spiral-galaxy-nebula", "spiral galaxy", "milky way", "andromeda"]),
        (SubjectArchetype::CyberpunkMetropolis, 11, &["cyberpunk-metropolis", "cyberpunk", "metropolis", "skyscrapers", "skyline", "downtown", "city"]),
        (SubjectArchetype::MountainCitadel, 10, &["mountain-citadel", "mountain", "mountains", "peaks", "alps", "tundra", "citadel"]),
    ];

    let mut top1: Option<(SubjectArchetype, i32)> = None;
    let mut top2: Option<(SubjectArchetype, i32)> = None;
    for &(arch, weight, keys) in rules {
        let mut hits = 0i32;
        for &kw in keys {
            if contains_word_or_phrase(&low, kw) {
                hits += 1;
            }
        }
        if hits > 0 {
            let sc = weight + (hits - 1) * 4;
            if top1.map(|(_, s)| sc > s).unwrap_or(true) {
                top2 = top1;
                top1 = Some((arch, sc));
            } else if top1.map(|(a, _)| a != arch).unwrap_or(false)
                && top2.map(|(_, s)| sc > s).unwrap_or(true)
            {
                top2 = Some((arch, sc));
            }
        }
    }

    if let Some((best_arch, _)) = top1 {
        spec.archetype = best_arch;
        // Enable Multi-Subject Smooth-Union CSG when BOTH primary and secondary are 3D SDF worlds
        // and the prompt contains explicit multi-subject composition cues (or two strong subjects >= 11)!
        if let Some((sec_arch, sec_sc)) = top2 {
            if !best_arch.is_pure_2d_or_analytic()
                && !sec_arch.is_pure_2d_or_analytic()
                && sec_sc >= 11
                && has_any(
                    &low,
                    &[
                        "chasing",
                        "fighting",
                        "versus",
                        "vs",
                        "around",
                        "coiling",
                        "beside",
                        "through",
                        "attacking",
                        "guardian of",
                        "above",
                        "inside",
                        "+",
                    ],
                )
            {
                spec.secondary_archetype = Some(sec_arch);
            }
        }
    }
    apply_archetype_defaults(&mut spec);

    // Ground overrides
    if has_any(&low, &["checker", "checkerboard", "checkered"]) {
        spec.ground = GroundLayer::CheckerboardDemo;
    } else if has_any(&low, &["ocean", "sea", "water", "lake", "waves", "beach", "river", "flooded"])
        && !matches!(
            spec.archetype,
            SubjectArchetype::DeepSeaJellyfish
                | SubjectArchetype::AbyssalSubmarineTrench
                | SubjectArchetype::CoralReefCaustics
        )
    {
        spec.ground = GroundLayer::ReflectiveOcean;
    } else if has_any(&low, &["synthwave", "outrun", "retro grid", "laser grid", "tron", "vaporwave"]) {
        spec.ground = GroundLayer::SynthwaveGrid;
    } else if has_any(&low, &["penrose floor", "quasicrystal", "tiled floor"]) {
        spec.ground = GroundLayer::PenroseQuasicrystal;
    } else if has_any(&low, &["snow", "icy", "dunes", "desert", "hills", "terrain"]) {
        spec.ground = GroundLayer::SnowyTerrain;
    } else if has_any(&low, &["mirror", "obsidian floor", "wet street", "reflection"]) {
        spec.ground = GroundLayer::MirrorObsidian;
    } else if has_any(&low, &["deep space", "no ground", "zero gravity", "floating in space"]) {
        spec.ground = GroundLayer::None;
    }

    // Sky overrides
    if has_any(&low, &["aurora", "northern lights", "sovngarde", "borealis"]) {
        spec.sky = SkyLayer::SovngardeAurora;
        spec.aurora_overlay = true;
    }
    if has_any(&low, &["eclipse", "blood moon", "solar corona", "rahu", "twin moons", "twin suns"]) {
        spec.eclipse_overlay = true;
        if !spec.aurora_overlay {
            spec.sky = SkyLayer::NodalEclipseSun;
        }
    }
    if has_any(&low, &["sunset", "sunrise", "dusk", "dawn", "twilight", "golden hour"]) {
        spec.sky = SkyLayer::SunsetDusk;
    } else if has_any(&low, &["nebula", "cosmic cloud", "astral mist"]) {
        spec.sky = SkyLayer::VolumetricNebula;
    } else if has_any(&low, &["pitch black", "void", "minimalist"]) {
        spec.sky = SkyLayer::VoidMinimal;
    }

    // Weather & FX
    if has_any(&low, &["rain", "raining", "downpour", "rainstorm", "drizzle", "monsoon"]) {
        spec.rain_amount = 0.85;
    }
    if has_any(&low, &["blizzard", "snowfall", "snowing", "snowstorm", "flakes", "blossoms", "sakura", "petals"]) {
        spec.snow_or_embers = 0.80;
        spec.warm_particles = has_any(&low, &["blossoms", "sakura", "petals"]);
    }
    if has_any(&low, &["embers", "sparks", "fireflies", "ashfire", "inferno", "lava", "spores"]) {
        spec.snow_or_embers = 0.85;
        spec.warm_particles = true;
    }
    if has_any(&low, &["lightning", "thunder", "thunderstorm", "tempest", "stormy"]) {
        spec.lightning_gain = 1.10;
    }
    if has_any(&low, &["shockwave", "pulse", "ripple", "explosion", "blast"]) {
        spec.shockwave_gain = 1.15;
    }
    if has_any(&low, &["no shadows", "flatlit"]) {
        spec.soft_shadows_ao = false;
    }
    if has_any(&low, &["fog", "foggy", "mist", "misty", "haze", "liminal"]) {
        spec.fog_density = 0.16;
    }
    if has_any(&low, &["crt", "scanline", "scanlines", "vhs"]) {
        spec.scanline_crt = true;
    }
    if has_any(&low, &["letterbox", "widescreen", "cinema"])
        || (contains_word_or_phrase(&low, "anamorphic") && !contains_word_or_phrase(&low, "anamorphic bloom"))
    {
        spec.letterbox = true;
    }

    // Track 3: Re-sync baseline reflection/god-ray gains after ground/sky overrides, then apply NL cues!
    sync_track3_lighting_defaults(&mut spec);
    if has_any(
        &low,
        &[
            "mirror",
            "mirror lake",
            "glassy",
            "glossy",
            "wet street",
            "reflection",
            "reflections",
            "reflective",
            "chrome floor",
        ],
    ) && spec.ground != GroundLayer::None
    {
        spec.reflection_gain = spec.reflection_gain.max(0.88);
    }
    if has_any(&low, &["no reflection", "no reflections", "matte floor", "rough water"]) {
        spec.reflection_gain = 0.0;
    }
    if has_any(
        &low,
        &[
            "god rays",
            "god-rays",
            "godrays",
            "sunbeams",
            "light shafts",
            "crepuscular",
            "volumetric light",
            "sun shafts",
            "divine rays",
        ],
    ) {
        spec.god_rays_gain = 1.08;
    }
    if has_any(&low, &["no god rays", "no sunbeams"]) {
        spec.god_rays_gain = 0.0;
    }
    if has_any(&low, &["no bloom", "unbloomed", "raw edges"]) {
        spec.hdr_bloom_enable = false;
    } else if has_any(&low, &["anamorphic bloom", "heavy bloom", "neon glow", "hdr bloom"]) {
        spec.hdr_bloom_enable = true;
        spec.bloom_gain = 1.26;
    }

    // Track 6: Universal 3D Infinite Domain Repetition (`U[14].z`) & 3D Volumetric Weather (`U[14].w`)
    if !spec.archetype.is_pure_2d_or_analytic()
        && spec.archetype != SubjectArchetype::InfiniteBabelLibrary
        && has_any(
            &low,
            &[
                "infinite",
                "endless",
                "armada",
                "legion",
                "array of",
                "field of",
                "hall of",
                "thousands of",
                "repeating",
                "domain repeat",
                "grid of",
            ],
        )
    {
        spec.domain_repeat_period = 5.4;
    }
    if has_any(&low, &["single hero", "no repeat", "isolated"]) {
        spec.domain_repeat_period = 0.0;
    }
    if has_any(&low, &["2d weather", "screen weather"]) {
        spec.volumetric_3d_weather = false;
    }

    // Camera
    if has_any(&low, &["zoom in", "dolly", "push in", "dive", "approach", "closer"]) {
        spec.camera = CameraMotion::DollyZoomIn;
    } else if has_any(&low, &["zoom out", "pull back", "wide reveal", "retreat"]) {
        spec.camera = CameraMotion::PullBackReveal;
    } else if has_any(&low, &["fly", "flight", "flying", "soaring", "hyperdrive", "warp", "chase", "racing", "speeding"]) {
        spec.camera = CameraMotion::FlyThrough;
    } else if has_any(&low, &["crane", "rising", "ascend", "ascending", "pan up"]) {
        spec.camera = CameraMotion::CraneRise;
    } else if has_any(&low, &["roll", "spinning", "whirling", "hypnotic", "barrel roll"]) {
        spec.camera = CameraMotion::DutchRollVortex;
    } else if has_any(&low, &["static", "still", "calm", "tripod", "meditative"]) {
        spec.camera = CameraMotion::StaticBreath;
    } else if has_any(&low, &["orbit", "turntable", "360", "rotate", "revolve"]) {
        spec.camera = CameraMotion::Orbit360;
    }

    if has_any(&low, &["fast", "rapid", "hyper", "intense", "storm"]) {
        spec.speed = 1.65;
    } else if has_any(&low, &["slow", "gentle", "serene", "ambient", "dreamy"]) {
        spec.speed = 0.55;
    }

    if has_any(&low, &["close-up", "closeup", "macro", "telephoto"]) {
        spec.zoom = 1.85;
    } else if has_any(&low, &["wide angle", "panoramic", "vast", "ultrawide"]) {
        spec.zoom = 0.95;
    }

    // Palette
    let mut named_colors: Vec<[f32; 3]> = Vec::new();
    for tok in trimmed.split(|c: char| c.is_whitespace() || c == ',' || c == ';') {
        if let Some(rgb) = parse_hex_color(tok) {
            named_colors.push(rgb);
        }
    }
    let color_lexicon: &[(&[&str], [f32; 3])] = &[
        (&["crimson", "blood", "scarlet", "ruby", "vermilion", "red"], [1.58, 0.24, 0.22]),
        (&["gold", "golden", "brass", "amber", "bronze", "sand", "yellow"], [1.52, 1.12, 0.32]),
        (&["emerald", "jade", "verdant", "matrix", "moss", "green"], [0.22, 1.50, 0.68]),
        (&["cyan", "aqua", "turquoise", "electric blue", "ice", "frost"], [0.28, 1.38, 1.58]),
        (&["cobalt", "sapphire", "azure", "deep blue"], [0.26, 0.62, 1.58]),
        (&["violet", "purple", "amethyst", "indigo", "lavender"], [1.05, 0.36, 1.58]),
        (&["magenta", "neon pink", "pink", "rose", "sakura", "fuchsia"], [1.56, 0.32, 1.12]),
        (&["orange", "fire", "flame", "solar", "lava", "magma", "copper", "burnt orange"], [1.60, 0.68, 0.18]),
        (&["silver", "ivory", "white", "alabaster", "chrome", "platinum"], [1.42, 1.45, 1.50]),
    ];
    for &(keys, col) in color_lexicon {
        if has_any(&low, keys) {
            named_colors.push(col);
        }
    }

    if !named_colors.is_empty() {
        spec.has_explicit_color = true;
        spec.primary_rgb = named_colors[0];
        if named_colors.len() >= 2 {
            spec.accent_rgb = named_colors[1];
        } else {
            spec.accent_rgb = [
                (1.65 - spec.primary_rgb[0] * 0.55).clamp(0.3, 1.55),
                (spec.primary_rgb[2] * 0.85 + 0.35).clamp(0.3, 1.55),
                (spec.primary_rgb[0] * 0.85 + 0.25).clamp(0.3, 1.55),
            ];
        }
    }

    if has_any(&low, &["monochrome", "noir", "black and white", "nihilist", "grayscale", "ink"]) {
        spec.monochrome = true;
        spec.primary_rgb = [1.45, 1.45, 1.48];
        spec.accent_rgb = [0.85, 0.88, 0.94];
        spec.bg_rgb = [0.008, 0.008, 0.010];
    }

    if let Some((btxt, is_giant)) = extract_quoted_banner(trimmed) {
        spec.set_banner(&btxt);
        spec.giant_banner = is_giant;
    } else if spec.archetype == SubjectArchetype::Extruded3dLogoText {
        spec.set_banner("OMEGA");
    }

    let pref_mode = if has_any(&low, &["braille", "dots"]) {
        Some("braille-2x4")
    } else if has_any(&low, &["ascii", "terminal text", "matrix code"]) {
        Some("edge-ascii")
    } else if has_any(&low, &["quadrant", "mosaic", "pixel art"]) {
        Some("quadrant-2x2")
    } else if has_any(&low, &["halfblock", "half-block"]) {
        Some("halfblock-1x2")
    } else {
        None
    };

    (spec, pref_mode)
}

fn try_enrich_via_local_copilot(prompt: &str, spec: &mut PromptSceneSpec) -> bool {
    let endpoints = ["127.0.0.1:19791", "127.0.0.1:8099"];
    let mut clean_prompt = String::with_capacity(prompt.len());
    for ch in prompt.chars().take(240) {
        if ch != '"' && ch != '\\' && !ch.is_control() {
            clean_prompt.push(ch);
        }
    }
    let arch_list: Vec<&str> = SubjectArchetype::ALL.iter().map(|a| a.as_str()).collect();
    let body = format!(
        "{{\"model\":\"omega-glyph-director\",\"temperature\":0.1,\"max_tokens\":140,\"messages\":[{{\"role\":\"system\",\"content\":\"Map the visual prompt to compact JSON keys: archetype ({}), primary (#RRGGBB), accent (#RRGGBB).\"}},{{\"role\":\"user\",\"content\":\"{}\"}}]}}",
        arch_list.join("|"),
        clean_prompt
    );

    for ep in endpoints {
        let addr: SocketAddr = match ep.parse() {
            Ok(a) => a,
            Err(_) => continue,
        };
        let mut stream = match TcpStream::connect_timeout(&addr, Duration::from_millis(280)) {
            Ok(s) => s,
            Err(_) => continue,
        };
        let _ = stream.set_read_timeout(Some(Duration::from_millis(850)));
        let _ = stream.set_write_timeout(Some(Duration::from_millis(400)));
        let req = format!(
            "POST /v1/chat/completions HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            ep,
            body.len(),
            body
        );
        if stream.write_all(req.as_bytes()).is_err() {
            continue;
        }
        let mut resp = Vec::with_capacity(2048);
        let _ = stream.take(16384).read_to_end(&mut resp);
        if resp.is_empty() {
            continue;
        }
        let text = String::from_utf8_lossy(&resp);
        if !text.starts_with("HTTP/1.1 200") && !text.starts_with("HTTP/1.0 200") {
            continue;
        }
        let mut matched_any = false;
        for arch in SubjectArchetype::ALL {
            if text.contains(arch.as_str()) {
                spec.archetype = arch;
                apply_archetype_defaults(spec);
                matched_any = true;
                break;
            }
        }
        let mut hexes = Vec::new();
        let bytes = text.as_bytes();
        let mut i = 0usize;
        while i + 7 <= bytes.len() {
            if bytes[i] == b'#' {
                if let Ok(sub) = std::str::from_utf8(&bytes[i..i + 7]) {
                    if let Some(c) = parse_hex_color(sub) {
                        hexes.push(c);
                        i += 7;
                        continue;
                    }
                }
            }
            i += 1;
        }
        if !hexes.is_empty() {
            spec.primary_rgb = hexes[0];
            if hexes.len() >= 2 {
                spec.accent_rgb = hexes[1];
            }
            matched_any = true;
        }
        if matched_any {
            return true;
        }
    }
    false
}

/// Extracts optional `[2s]`, `[2.5s]`, `[1.5x]`, `(2s)` shot-duration weight token from a shot segment.
fn extract_shot_duration_weight(seg: &str) -> (String, f32) {
    let bytes = seg.as_bytes();
    let mut out = String::with_capacity(seg.len());
    let mut weight = 1.0f32;
    let mut i = 0usize;
    while i < bytes.len() {
        let open = bytes[i];
        if open == b'[' || open == b'(' {
            let close = if open == b'[' { b']' } else { b')' };
            if let Some(rel_end) = bytes[i + 1..].iter().position(|&b| b == close) {
                let inner = seg[i + 1..i + 1 + rel_end].trim();
                let num_opt = inner
                    .strip_suffix('s')
                    .or_else(|| inner.strip_suffix('S'))
                    .or_else(|| inner.strip_suffix('x'))
                    .or_else(|| inner.strip_suffix('X'));
                if let Some(ns) = num_opt {
                    if let Ok(val) = ns.trim().parse::<f32>() {
                        if val.is_finite() && (0.2..=12.0).contains(&val) {
                            weight = val.clamp(0.25, 10.0);
                            i += rel_end + 2;
                            continue;
                        }
                    }
                }
            }
        }
        let ch = seg[i..].chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }
    (out.trim().to_string(), weight)
}

/// Tokenizes multi-shot prompts across `=~>` (3D SDF Morph), `~>` (Vortex Portal),
/// `=>` (Laser Wipe), `|>` (Flash Cut), and `->` (Auto Smart Morph / Cinema).
fn split_storyboard_segments(clean: &str) -> (Vec<&str>, Vec<ShotTransitionMode>) {
    let ops: &[(&str, ShotTransitionMode)] = &[
        ("=~>", ShotTransitionMode::SdfMorph),
        ("~>", ShotTransitionMode::VortexPortal),
        ("=>", ShotTransitionMode::LaserWipe),
        ("|>", ShotTransitionMode::FlashCut),
        ("->", ShotTransitionMode::AutoSmart),
    ];
    let mut segs = Vec::new();
    let mut trans = Vec::new();
    let mut start = 0usize;
    let mut cur = 0usize;
    let bytes = clean.as_bytes();
    let mut in_quotes = false;

    while cur < bytes.len() {
        if bytes[cur] == b'"' {
            in_quotes = !in_quotes;
            cur += 1;
            continue;
        }
        if !in_quotes && segs.len() < 7 {
            let rem = &clean[cur..];
            let mut matched = None;
            for &(tok, mode) in ops {
                if rem.starts_with(tok) {
                    matched = Some((tok.len(), mode));
                    break;
                }
            }
            if let Some((oplen, mode)) = matched {
                let piece = clean[start..cur].trim();
                if !piece.is_empty() {
                    segs.push(piece);
                    trans.push(mode);
                }
                cur += oplen;
                start = cur;
                continue;
            }
        }
        cur += 1;
    }
    let tail = clean[start..].trim();
    if !tail.is_empty() {
        segs.push(tail);
    }
    while trans.len() >= segs.len() && !trans.is_empty() {
        trans.pop();
    }
    if segs.is_empty() {
        segs.push(clean);
    }
    (segs, trans)
}

pub fn compile_prompt_storyboard(prompt: &str, use_ai_copilot: bool) -> PromptStoryboard {
    let clean = prompt.trim();
    let (segments, mut transitions) = split_storyboard_segments(clean);

    let mut shots = Vec::with_capacity(segments.len().max(1));
    let mut shot_weights = Vec::with_capacity(segments.len().max(1));
    let mut pref_mode = None;
    let mut ai_used = false;
    let mut shared_banner: Option<([u8; 32], u8, bool)> = None;

    for (idx, raw_seg) in segments.iter().enumerate() {
        let (seg_clean, w) = extract_shot_duration_weight(raw_seg);
        let seg_low = seg_clean.to_ascii_lowercase();
        if idx > 0 && idx - 1 < transitions.len() && transitions[idx - 1] == ShotTransitionMode::AutoSmart {
            if has_any(&seg_low, &["morph", "morphing", "transform"]) {
                transitions[idx - 1] = ShotTransitionMode::SdfMorph;
            } else if has_any(&seg_low, &["vortex portal", "wormhole", "portal transition"]) {
                transitions[idx - 1] = ShotTransitionMode::VortexPortal;
            } else if has_any(&seg_low, &["laser wipe", "wipe"]) {
                transitions[idx - 1] = ShotTransitionMode::LaserWipe;
            } else if has_any(&seg_low, &["flash cut", "smash cut", "strobe cut"]) {
                transitions[idx - 1] = ShotTransitionMode::FlashCut;
            } else if has_any(&seg_low, &["crossfade", "dissolve"]) {
                transitions[idx - 1] = ShotTransitionMode::Crossfade;
            }
        }

        let (mut sp, pm) =
            compile_single_shot(&seg_clean, 0x9E37_79B9_7F4A_7C15u64.wrapping_add(idx as u64));
        if sp.banner_len > 0 && sp.archetype != SubjectArchetype::Extruded3dLogoText {
            shared_banner = Some((sp.banner_bytes, sp.banner_len, sp.giant_banner));
        }
        if pref_mode.is_none() {
            pref_mode = pm;
        }
        if use_ai_copilot && idx == 0 {
            ai_used = try_enrich_via_local_copilot(&seg_clean, &mut sp);
        }
        shots.push(sp);
        shot_weights.push(w);
    }

    // If the user placed a trailing quoted caption `"OMEGA"` on the last shot of a multi-shot
    // storyboard, carry that HUD caption across uncaptioned shots so the pill never blinks out!
    if shots.len() > 1 {
        if let Some((bb, bl, gb)) = shared_banner {
            for sp in &mut shots {
                if sp.banner_len == 0 && sp.archetype != SubjectArchetype::Extruded3dLogoText {
                    sp.banner_bytes = bb;
                    sp.banner_len = bl;
                    sp.giant_banner = gb;
                }
            }
        }
    }

    if shots.is_empty() {
        shots.push(PromptSceneSpec::default());
        shot_weights.push(1.0);
    }
    while transitions.len() + 1 < shots.len() {
        transitions.push(ShotTransitionMode::AutoSmart);
    }

    PromptStoryboard {
        raw_prompt: clean.to_string(),
        shots,
        transitions,
        shot_weights,
        transition_override: None,
        ai_enriched: ai_used,
        preferred_mode: pref_mode,
    }
}

pub fn synthesize_uploaded_image_with_fx(
    img: &RgbImage,
    spec_opt: Option<&PromptSceneSpec>,
    t_sec: f32,
    sw: usize,
    sh: usize,
    out_rgb: &mut [u8],
    worker_threads: usize,
) {
    assert!(out_rgb.len() >= sw * sh * 3);
    let lut = aces_srgb_lut();
    let workers = if worker_threads > 0 {
        worker_threads
    } else {
        thread::available_parallelism().map(|n| n.get()).unwrap_or(4)
    }
    .clamp(1, 16)
    .min(sh);

    let rows_per = (sh + workers - 1) / workers;
    let slice = &mut out_rgb[..sw * sh * 3];
    let spec_copy = spec_opt.copied();

    thread::scope(|scope| {
        let mut rem = slice;
        let mut y0 = 0usize;
        while y0 < sh && !rem.is_empty() {
            let cnt = (sh - y0).min(rows_per);
            let (band, rest) = rem.split_at_mut(cnt * sw * 3);
            rem = rest;
            let start_y = y0;
            scope.spawn(move || {
                let aspect = (sw as f32) / (sh.max(1) as f32);
                let inv_w = 1.0 / (sw.max(1) as f32);
                let inv_h = 1.0 / (sh.max(1) as f32);
                for ly in 0..cnt {
                    let py = start_y + ly;
                    let v = 1.0 - 2.0 * (((py as f32) + 0.5) * inv_h);
                    let row_out = &mut band[ly * sw * 3..(ly + 1) * sw * 3];
                    for px in 0..sw {
                        let u = (2.0 * (((px as f32) + 0.5) * inv_w) - 1.0) * aspect;
                        let mut iu = ((px as f32) + 0.5) * inv_w;
                        let mut iv = ((py as f32) + 0.5) * inv_h;

                        if let Some(ref sp) = spec_copy {
                            let ts = t_sec * sp.speed;
                            match sp.camera {
                                CameraMotion::DollyZoomIn => {
                                    let z = 1.0 - 0.22 * (ts * 0.28).fract();
                                    iu = 0.5 + (iu - 0.5) * z;
                                    iv = 0.5 + (iv - 0.5) * z;
                                }
                                CameraMotion::PullBackReveal => {
                                    let z = 0.78 + 0.22 * (ts * 0.25).fract();
                                    iu = 0.5 + (iu - 0.5) * z;
                                    iv = 0.5 + (iv - 0.5) * z;
                                }
                                CameraMotion::CraneRise => {
                                    let z = 0.88;
                                    let pan_y = 0.05 * (ts * 0.45).sin();
                                    iu = 0.5 + (iu - 0.5) * z;
                                    iv = 0.5 + (iv - 0.5) * z - pan_y;
                                }
                                CameraMotion::DutchRollVortex => {
                                    let (sr, cr) = (0.12 * (ts * 0.7).sin()).sin_cos();
                                    let dx = (iu - 0.5) * 0.90;
                                    let dy = (iv - 0.5) * 0.90;
                                    iu = 0.5 + dx * cr - dy * sr;
                                    iv = 0.5 + dx * sr + dy * cr;
                                }
                                CameraMotion::FlyThrough => {
                                    let z = 0.86 + 0.08 * (ts * 0.9).sin();
                                    let rip = (u * u + v * v).sqrt();
                                    let wv = (rip * 18.0 - ts * 3.8).sin() * 0.004;
                                    iu = 0.5 + (iu - 0.5) * z + wv;
                                    iv = 0.5 + (iv - 0.5) * z + wv;
                                }
                                CameraMotion::Orbit360 => {
                                    let z = 0.92;
                                    iu = 0.5 + (iu - 0.5) * z + 0.03 * (ts * 0.6).cos();
                                    iv = 0.5 + (iv - 0.5) * z + 0.02 * (ts * 0.6).sin();
                                }
                                CameraMotion::StaticBreath => {
                                    let z = 0.97 + 0.025 * (ts * 0.6).sin();
                                    iu = 0.5 + (iu - 0.5) * z;
                                    iv = 0.5 + (iv - 0.5) * z;
                                }
                            }
                        } else {
                            let z = 0.96 + 0.03 * (t_sec * 0.8).sin();
                            iu = 0.5 + (iu - 0.5) * z;
                            iv = 0.5 + (iv - 0.5) * z;
                        }

                        let base = img.sample_bilinear(iu, iv);
                        if let Some(ref sp) = spec_copy {
                            let ts = t_sec * sp.speed;
                            let mut hdr = [
                                (base[0] as f32 / 255.0).powi(2) * 1.15,
                                (base[1] as f32 / 255.0).powi(2) * 1.15,
                                (base[2] as f32 / 255.0).powi(2) * 1.15,
                            ];
                            if sp.has_explicit_color {
                                hdr[0] *= 0.65 + 0.35 * sp.primary_rgb[0];
                                hdr[1] *= 0.65 + 0.35 * sp.primary_rgb[1];
                                hdr[2] *= 0.65 + 0.35 * sp.primary_rgb[2];
                            }
                            apply_post_fx(sp, &mut hdr, u, v, px, py, sw, sh, ts);
                            if sp.monochrome {
                                let lum = 0.2126 * hdr[0] + 0.7152 * hdr[1] + 0.0722 * hdr[2];
                                hdr = [lum, lum, lum * 1.04];
                            }
                            let rgb = aces_tonemap_srgb_fast(hdr, lut);
                            let di = px * 3;
                            row_out[di] = rgb[0];
                            row_out[di + 1] = rgb[1];
                            row_out[di + 2] = rgb[2];
                        } else {
                            let di = px * 3;
                            row_out[di] = base[0];
                            row_out[di + 1] = base[1];
                            row_out[di + 2] = base[2];
                        }
                    }
                }
            });
            y0 += cnt;
        }
    });
}

#[inline]
pub fn isqrt32_exact(n: u32) -> u32 {
    if n == 0 {
        return 0;
    }
    let mut x = n;
    let mut y = (x + 1) >> 1;
    for _ in 0..14 {
        if y >= x {
            break;
        }
        x = y;
        y = (x + n / x) >> 1;
    }
    x
}

/// Bit-exact Q8 integer multi-mode shot transition (`Crossfade`, `VortexPortal`, `LaserWipe`, `FlashCut`)
/// operating on packed pre-bloom `[r, g, b, meta8]` subpixels in 0-LSB parity with `CSTransitionSubpixels`!
pub fn apply_cpu_shot_transition(
    main_px: &mut [u32],
    aux_px: &[u32],
    width: usize,
    height: usize,
    wb_q8: u32,
    subpixel_mode_id: u32,
    accent_srgb: [u8; 3],
) {
    let n_px = width * height;
    assert!(main_px.len() >= n_px && aux_px.len() >= n_px);
    let wb = wb_q8.min(256);
    let w_i = width.max(1) as i32;
    let h_i = height.max(1) as i32;
    let cr = accent_srgb[0] as u32;
    let cg = accent_srgb[1] as u32;
    let cb = accent_srgb[2] as u32;

    for y in 0..height {
        let uy = ((h_i - ((y as i32) * 2 + 1)) * 1024) / h_i;
        let row_off = y * width;
        for x in 0..width {
            let i = row_off + x;
            let pa = main_px[i];
            let pb = aux_px[i];
            let ux = ((((x as i32) * 2 + 1) - w_i) * 1024) / h_i;

            let (w_b, ring_q8): (u32, u32) = match subpixel_mode_id {
                1 => {
                    // VortexPortal (~>): Expanding relativistic shockwave portal with HDR rim!
                    let r_q10 = isqrt32_exact((ux * ux + uy * uy) as u32) as i32;
                    let p_rad = ((wb as i32) * 2320) >> 8;
                    let dr = r_q10 - p_rad;
                    let mix = if dr <= -112 {
                        256u32
                    } else if dr >= 112 {
                        0u32
                    } else {
                        (((112 - dr) * 256) / 224) as u32
                    };
                    let ad = dr.unsigned_abs();
                    let edge_env = (wb * 4).min((256 - wb) * 4).min(256);
                    let r_raw = if ad < 96 { ((96 - ad) * 256) / 96 } else { 0 };
                    (mix, (r_raw * edge_env) >> 8)
                }
                2 => {
                    // LaserWipe (=>): Angled anamorphic laser-blade sweep with HDR seam!
                    let proj = (ux * 180 + uy * 96) >> 8;
                    let sweep = -1820 + (((wb as i32) * 3640) >> 8);
                    let dp = proj - sweep;
                    let mix = if dp <= -96 {
                        256u32
                    } else if dp >= 96 {
                        0u32
                    } else {
                        (((96 - dp) * 256) / 192) as u32
                    };
                    let ad = dp.unsigned_abs();
                    let edge_env = (wb * 4).min((256 - wb) * 4).min(256);
                    let b_raw = if ad < 72 { ((72 - ad) * 256) / 72 } else { 0 };
                    (mix, (b_raw * edge_env) >> 8)
                }
                3 => {
                    // FlashCut (|>): Midpoint smash-cut inside quadratic HDR strobe flash!
                    let mix = if wb >= 128 { 256u32 } else { 0u32 };
                    let d_mid = if wb >= 128 { wb - 128 } else { 128 - wb };
                    let lin_f = if d_mid < 128 { (128 - d_mid) * 2 } else { 0 };
                    (mix, (lin_f * lin_f) >> 8)
                }
                _ => (wb, 0u32),
            };

            let w_a = 256 - w_b;
            let ra = pa & 0xFF;
            let ga = (pa >> 8) & 0xFF;
            let ba = (pa >> 16) & 0xFF;
            let ha = (pa >> 24) & 0x7F;
            let rb = pb & 0xFF;
            let gb = (pb >> 8) & 0xFF;
            let bb = (pb >> 16) & 0xFF;
            let hb = (pb >> 24) & 0x7F;

            let mut ro = (ra * w_a + rb * w_b) >> 8;
            let mut go = (ga * w_a + gb * w_b) >> 8;
            let mut bo = (ba * w_a + bb * w_b) >> 8;
            let mut ho = (ha * w_a + hb * w_b) >> 8;

            if ring_q8 > 0 {
                let (fr, fg, fb) = if subpixel_mode_id == 3 {
                    ((cr + 255) >> 1, (cg + 255) >> 1, (cb + 255) >> 1)
                } else {
                    ((cr + 48).min(255), (cg + 48).min(255), (cb + 48).min(255))
                };
                ro = (ro + ((fr * ring_q8) >> 8)).min(255);
                go = (go + ((fg * ring_q8) >> 8)).min(255);
                bo = (bo + ((fb * ring_q8) >> 8)).min(255);
                ho = ho.max((ring_q8 * 116) >> 8).min(127);
            }

            let sing = if ring_q8 > 0 {
                0
            } else if w_b == 0 {
                pa & 0x8000_0000
            } else if w_b == 256 {
                pb & 0x8000_0000
            } else {
                (pa & pb) & 0x8000_0000
            };

            main_px[i] = (ro & 0xFF) | ((go & 0xFF) << 8) | ((bo & 0xFF) << 16) | ((ho & 0x7F) << 24) | sing;
        }
    }
}

fn synthesize_prompt_spec_packed_prebloom(
    spec: &PromptSceneSpec,
    time_sec: f32,
    width: usize,
    height: usize,
    out_packed: &mut [u32],
    workers: usize,
) {
    let lut = aces_srgb_lut();
    let spec_val = *spec;
    let aspect = (width as f32) / (height as f32);
    let inv_w = 1.0 / (width as f32);
    let inv_h = 1.0 / (height as f32);

    if workers <= 1 {
        for py in 0..height {
            let v = 1.0 - 2.0 * (((py as f32) + 0.5) * inv_h);
            let row_p = &mut out_packed[py * width..(py + 1) * width];
            for px in 0..width {
                let u = (2.0 * (((px as f32) + 0.5) * inv_w) - 1.0) * aspect;
                let rgba = shade_prompt_pixel(&spec_val, u, v, px, py, width, height, time_sec, lut);
                row_p[px] = (rgba[0] as u32)
                    | ((rgba[1] as u32) << 8)
                    | ((rgba[2] as u32) << 16)
                    | ((rgba[3] as u32) << 24);
            }
        }
    } else {
        let rows_per = (height + workers - 1) / workers;
        thread::scope(|scope| {
            let mut rem = &mut out_packed[..width * height];
            let mut y0 = 0usize;
            while y0 < height && !rem.is_empty() {
                let cnt = (height - y0).min(rows_per);
                let (band, rest) = rem.split_at_mut(cnt * width);
                rem = rest;
                let start_y = y0;
                scope.spawn(move || {
                    for ly in 0..cnt {
                        let py = start_y + ly;
                        let v = 1.0 - 2.0 * (((py as f32) + 0.5) * inv_h);
                        let row_p = &mut band[ly * width..(ly + 1) * width];
                        for px in 0..width {
                            let u = (2.0 * (((px as f32) + 0.5) * inv_w) - 1.0) * aspect;
                            let rgba = shade_prompt_pixel(
                                &spec_val, u, v, px, py, width, height, time_sec, lut,
                            );
                            row_p[px] = (rgba[0] as u32)
                                | ((rgba[1] as u32) << 8)
                                | ((rgba[2] as u32) << 16)
                                | ((rgba[3] as u32) << 24);
                        }
                    }
                });
                y0 += cnt;
            }
        });
    }
}

pub fn synthesize_storyboard_rgb(
    board: &PromptStoryboard,
    time_sec: f32,
    progress_0_to_1: f32,
    width: usize,
    height: usize,
    out_rgb: &mut [u8],
    worker_threads: usize,
) {
    match board.evaluate_frame(time_sec, progress_0_to_1) {
        StoryboardFramePlan::Single(sp) => {
            synthesize_prompt_spec_rgb(&sp, time_sec, width, height, out_rgb, worker_threads);
        }
        StoryboardFramePlan::SdfMorph { morphed_spec, .. } => {
            synthesize_prompt_spec_rgb(
                &morphed_spec,
                time_sec,
                width,
                height,
                out_rgb,
                worker_threads,
            );
        }
        StoryboardFramePlan::SubpixelTransition {
            shot_a,
            shot_b,
            mode,
            weight_b_q8,
            accent_srgb,
            ..
        } => {
            let workers = if worker_threads > 0 {
                worker_threads
            } else {
                thread::available_parallelism().map(|n| n.get()).unwrap_or(4)
            }
            .clamp(1, 16)
            .min(height.max(1));
            let n_px = width * height;
            let mut pk_a = vec![0u32; n_px];
            let mut pk_b = vec![0u32; n_px];
            synthesize_prompt_spec_packed_prebloom(&shot_a, time_sec, width, height, &mut pk_a, workers);
            synthesize_prompt_spec_packed_prebloom(&shot_b, time_sec, width, height, &mut pk_b, workers);
            apply_cpu_shot_transition(
                &mut pk_a,
                &pk_b,
                width,
                height,
                weight_b_q8,
                mode.gpu_subpixel_mode_id(),
                accent_srgb,
            );
            if shot_a.hdr_bloom_enable || shot_b.hdr_bloom_enable {
                apply_cpu_separable_hdr_bloom(&pk_a, width, height, &mut out_rgb[..n_px * 3], workers);
            } else {
                for i in 0..n_px {
                    let p = pk_a[i];
                    out_rgb[i * 3] = (p & 0xFF) as u8;
                    out_rgb[i * 3 + 1] = ((p >> 8) & 0xFF) as u8;
                    out_rgb[i * 3 + 2] = ((p >> 16) & 0xFF) as u8;
                }
            }
        }
    }
}

pub fn synthesize_prompt_spec_rgb(
    spec: &PromptSceneSpec,
    time_sec: f32,
    width: usize,
    height: usize,
    out_rgb: &mut [u8],
    worker_threads: usize,
) {
    assert!(width >= 4 && height >= 4);
    assert!(out_rgb.len() >= width * height * 3);

    let lut = aces_srgb_lut();
    let workers = if worker_threads > 0 {
        worker_threads
    } else {
        thread::available_parallelism().map(|n| n.get()).unwrap_or(4)
    }
    .clamp(1, 16)
    .min(height);

    let spec_val = *spec;
    let aspect = (width as f32) / (height as f32);
    let inv_w = 1.0 / (width as f32);
    let inv_h = 1.0 / (height as f32);

    let n_px = width * height;
    if !spec_val.hdr_bloom_enable {
        if workers == 1 {
            for py in 0..height {
                let v = 1.0 - 2.0 * (((py as f32) + 0.5) * inv_h);
                let row_out = &mut out_rgb[py * width * 3..(py + 1) * width * 3];
                for px in 0..width {
                    let u = (2.0 * (((px as f32) + 0.5) * inv_w) - 1.0) * aspect;
                    let rgba =
                        shade_prompt_pixel(&spec_val, u, v, px, py, width, height, time_sec, lut);
                    let i = px * 3;
                    row_out[i] = rgba[0];
                    row_out[i + 1] = rgba[1];
                    row_out[i + 2] = rgba[2];
                }
            }
            return;
        }
        let rows_per = (height + workers - 1) / workers;
        let slice = &mut out_rgb[..n_px * 3];
        thread::scope(|scope| {
            let mut rem = slice;
            let mut y0 = 0usize;
            while y0 < height && !rem.is_empty() {
                let cnt = (height - y0).min(rows_per);
                let (band, rest) = rem.split_at_mut(cnt * width * 3);
                rem = rest;
                let start_y = y0;
                scope.spawn(move || {
                    for ly in 0..cnt {
                        let py = start_y + ly;
                        let v = 1.0 - 2.0 * (((py as f32) + 0.5) * inv_h);
                        let row_out = &mut band[ly * width * 3..(ly + 1) * width * 3];
                        for px in 0..width {
                            let u = (2.0 * (((px as f32) + 0.5) * inv_w) - 1.0) * aspect;
                            let rgba = shade_prompt_pixel(
                                &spec_val, u, v, px, py, width, height, time_sec, lut,
                            );
                            let i = px * 3;
                            row_out[i] = rgba[0];
                            row_out[i + 1] = rgba[1];
                            row_out[i + 2] = rgba[2];
                        }
                    }
                });
                y0 += cnt;
            }
        });
        return;
    }

    let mut packed_px = vec![0u32; n_px];
    if workers == 1 {
        for py in 0..height {
            let v = 1.0 - 2.0 * (((py as f32) + 0.5) * inv_h);
            let row_p = &mut packed_px[py * width..(py + 1) * width];
            for px in 0..width {
                let u = (2.0 * (((px as f32) + 0.5) * inv_w) - 1.0) * aspect;
                let rgba =
                    shade_prompt_pixel(&spec_val, u, v, px, py, width, height, time_sec, lut);
                row_p[px] = (rgba[0] as u32)
                    | ((rgba[1] as u32) << 8)
                    | ((rgba[2] as u32) << 16)
                    | ((rgba[3] as u32) << 24);
            }
        }
    } else {
        let rows_per = (height + workers - 1) / workers;
        thread::scope(|scope| {
            let mut rem = packed_px.as_mut_slice();
            let mut y0 = 0usize;
            while y0 < height && !rem.is_empty() {
                let cnt = (height - y0).min(rows_per);
                let (band, rest) = rem.split_at_mut(cnt * width);
                rem = rest;
                let start_y = y0;
                scope.spawn(move || {
                    for ly in 0..cnt {
                        let py = start_y + ly;
                        let v = 1.0 - 2.0 * (((py as f32) + 0.5) * inv_h);
                        let row_p = &mut band[ly * width..(ly + 1) * width];
                        for px in 0..width {
                            let u = (2.0 * (((px as f32) + 0.5) * inv_w) - 1.0) * aspect;
                            let rgba = shade_prompt_pixel(
                                &spec_val, u, v, px, py, width, height, time_sec, lut,
                            );
                            row_p[px] = (rgba[0] as u32)
                                | ((rgba[1] as u32) << 8)
                                | ((rgba[2] as u32) << 16)
                                | ((rgba[3] as u32) << 24);
                        }
                    }
                });
                y0 += cnt;
            }
        });
    }

    apply_cpu_separable_hdr_bloom(&packed_px, width, height, &mut out_rgb[..n_px * 3], workers);
}

/// Bit-exact Q8 fixed-point 9-tap Horizontal Anamorphic + 7-tap Vertical Dual-Kawase HDR Halo Bloom.
/// Matches `pass1c_bloom_horiz.hlsl` + `pass1d_bloom_vert.hlsl` to 0 LSB!
pub fn apply_cpu_separable_hdr_bloom(
    packed_in: &[u32],
    width: usize,
    height: usize,
    out_rgb: &mut [u8],
    worker_threads: usize,
) {
    const WH: [u32; 9] = [13, 23, 36, 48, 56, 48, 36, 23, 13];
    const WV: [u32; 7] = [18, 34, 52, 64, 52, 34, 18];

    let n_px = width * height;
    assert!(packed_in.len() >= n_px && out_rgb.len() >= n_px * 3);
    let step_x = (width / 220).clamp(1, 6) as isize;
    let step_y = (height / 190).clamp(1, 4) as isize;
    let w_max = (width as isize) - 1;
    let h_max = (height as isize) - 1;
    let workers = worker_threads.clamp(1, 16).min(height.max(1));

    let mut horiz_rgb = vec![0u32; n_px];
    if workers <= 1 {
        for y in 0..height {
            let row_in = &packed_in[y * width..(y + 1) * width];
            let row_h = &mut horiz_rgb[y * width..(y + 1) * width];
            for x in 0..width {
                let mut acc_r = 0u32;
                let mut acc_g = 0u32;
                let mut acc_b = 0u32;
                for k in -4isize..=4isize {
                    let tx = ((x as isize) + k * step_x).clamp(0, w_max) as usize;
                    let p = row_in[tx];
                    let glow7 = (p >> 24) & 0x7F;
                    if glow7 != 0 {
                        let wk = WH[(k + 4) as usize];
                        let er = (((p & 0xFF) * glow7) + 63) >> 7;
                        let eg = ((((p >> 8) & 0xFF) * glow7) + 63) >> 7;
                        let eb = ((((p >> 16) & 0xFF) * glow7) + 63) >> 7;
                        acc_r += er * wk;
                        acc_g += eg * wk;
                        acc_b += eb * wk;
                    }
                }
                let hr = ((acc_r + 128) >> 8).min(255);
                let hg = ((acc_g + 128) >> 8).min(255);
                let hb = ((acc_b + 128) >> 8).min(255);
                row_h[x] = hr | (hg << 8) | (hb << 16);
            }
        }
    } else {
        let rows_per = (height + workers - 1) / workers;
        thread::scope(|scope| {
            let mut rem_h = horiz_rgb.as_mut_slice();
            let mut y0 = 0usize;
            while y0 < height && !rem_h.is_empty() {
                let cnt = (height - y0).min(rows_per);
                let (band_h, rest_h) = rem_h.split_at_mut(cnt * width);
                rem_h = rest_h;
                let start_y = y0;
                scope.spawn(move || {
                    for ly in 0..cnt {
                        let y = start_y + ly;
                        let row_in = &packed_in[y * width..(y + 1) * width];
                        let row_h = &mut band_h[ly * width..(ly + 1) * width];
                        for x in 0..width {
                            let mut acc_r = 0u32;
                            let mut acc_g = 0u32;
                            let mut acc_b = 0u32;
                            for k in -4isize..=4isize {
                                let tx = ((x as isize) + k * step_x).clamp(0, w_max) as usize;
                                let p = row_in[tx];
                                let glow7 = (p >> 24) & 0x7F;
                                if glow7 != 0 {
                                    let wk = WH[(k + 4) as usize];
                                    let er = (((p & 0xFF) * glow7) + 63) >> 7;
                                    let eg = ((((p >> 8) & 0xFF) * glow7) + 63) >> 7;
                                    let eb = ((((p >> 16) & 0xFF) * glow7) + 63) >> 7;
                                    acc_r += er * wk;
                                    acc_g += eg * wk;
                                    acc_b += eb * wk;
                                }
                            }
                            let hr = ((acc_r + 128) >> 8).min(255);
                            let hg = ((acc_g + 128) >> 8).min(255);
                            let hb = ((acc_b + 128) >> 8).min(255);
                            row_h[x] = hr | (hg << 8) | (hb << 16);
                        }
                    }
                });
                y0 += cnt;
            }
        });
    }

    let horiz_ref = horiz_rgb.as_slice();
    if workers <= 1 {
        for y in 0..height {
            let row_out = &mut out_rgb[y * width * 3..(y + 1) * width * 3];
            for x in 0..width {
                let c_px = packed_in[y * width + x];
                let o = x * 3;
                if (c_px & 0x8000_0000) != 0 {
                    row_out[o] = (c_px & 0xFF) as u8;
                    row_out[o + 1] = ((c_px >> 8) & 0xFF) as u8;
                    row_out[o + 2] = ((c_px >> 16) & 0xFF) as u8;
                    continue;
                }
                let mut vr = 0u32;
                let mut vg = 0u32;
                let mut vb = 0u32;
                for k in -3isize..=3isize {
                    let ty = ((y as isize) + k * step_y).clamp(0, h_max) as usize;
                    let hp = horiz_ref[ty * width + x];
                    let wk = WV[(k + 3) as usize];
                    vr += (hp & 0xFF) * wk;
                    vg += ((hp >> 8) & 0xFF) * wk;
                    vb += ((hp >> 16) & 0xFF) * wk;
                }
                let br = ((vr + 128) >> 8).min(255);
                let bg = ((vg + 128) >> 8).min(255);
                let bb = ((vb + 128) >> 8).min(255);
                let r0 = c_px & 0xFF;
                let g0 = (c_px >> 8) & 0xFF;
                let b0 = (c_px >> 16) & 0xFF;
                row_out[o] = (r0 + ((br * (512 - r0)) >> 9)).min(255) as u8;
                row_out[o + 1] = (g0 + ((bg * (512 - g0)) >> 9)).min(255) as u8;
                row_out[o + 2] = (b0 + ((bb * (512 - b0)) >> 9)).min(255) as u8;
            }
        }
    } else {
        let rows_per = (height + workers - 1) / workers;
        thread::scope(|scope| {
            let mut rem_o = &mut out_rgb[..n_px * 3];
            let mut y0 = 0usize;
            while y0 < height && !rem_o.is_empty() {
                let cnt = (height - y0).min(rows_per);
                let (band_o, rest_o) = rem_o.split_at_mut(cnt * width * 3);
                rem_o = rest_o;
                let start_y = y0;
                scope.spawn(move || {
                    for ly in 0..cnt {
                        let y = start_y + ly;
                        let row_out = &mut band_o[ly * width * 3..(ly + 1) * width * 3];
                        for x in 0..width {
                            let c_px = packed_in[y * width + x];
                            let o = x * 3;
                            if (c_px & 0x8000_0000) != 0 {
                                row_out[o] = (c_px & 0xFF) as u8;
                                row_out[o + 1] = ((c_px >> 8) & 0xFF) as u8;
                                row_out[o + 2] = ((c_px >> 16) & 0xFF) as u8;
                                continue;
                            }
                            let mut vr = 0u32;
                            let mut vg = 0u32;
                            let mut vb = 0u32;
                            for k in -3isize..=3isize {
                                let ty = ((y as isize) + k * step_y).clamp(0, h_max) as usize;
                                let hp = horiz_ref[ty * width + x];
                                let wk = WV[(k + 3) as usize];
                                vr += (hp & 0xFF) * wk;
                                vg += ((hp >> 8) & 0xFF) * wk;
                                vb += ((hp >> 16) & 0xFF) * wk;
                            }
                            let br = ((vr + 128) >> 8).min(255);
                            let bg = ((vg + 128) >> 8).min(255);
                            let bb = ((vb + 128) >> 8).min(255);
                            let r0 = c_px & 0xFF;
                            let g0 = (c_px >> 8) & 0xFF;
                            let b0 = (c_px >> 16) & 0xFF;
                            row_out[o] = (r0 + ((br * (512 - r0)) >> 9)).min(255) as u8;
                            row_out[o + 1] = (g0 + ((bg * (512 - g0)) >> 9)).min(255) as u8;
                            row_out[o + 2] = (b0 + ((bb * (512 - b0)) >> 9)).min(255) as u8;
                        }
                    }
                });
                y0 += cnt;
            }
        });
    }
}

#[inline]
fn compute_camera_pose(spec: &PromptSceneSpec, t: f32) -> ([f32; 3], [f32; 3], f32) {
    let ts = t * spec.speed;
    let rep_lift = if spec.domain_repeat_period > 0.01 { 0.65 } else { 0.0 };
    // Subtle front-hemisphere seed offset (-0.38..+0.38 rad) so still shots always frame the hero face,
    // while video sequences still orbit full 360 degrees smoothly as `ts` advances!
    let phase = (((spec.seed & 0xFF) as f32) - 128.0) * 0.003;
    match spec.camera {
        CameraMotion::Orbit360 => {
            let ang = (ts - 1.2) * 0.42 + phase;
            let rad = 4.5;
            (
                [ang.sin() * rad, 1.38 + rep_lift + 0.22 * (ts * 0.6).sin(), -ang.cos() * rad],
                [0.0, 0.48, 0.0],
                0.0,
            )
        }
        CameraMotion::DollyZoomIn => {
            let cyc = (ts * 0.28).fract();
            let rad = 5.8 - cyc * 2.6;
            let ang = (ts - 1.2) * 0.20 + phase;
            (
                [ang.sin() * rad, 1.32 - cyc * 0.35, -ang.cos() * rad],
                [0.0, 0.48, 0.0],
                0.0,
            )
        }
        CameraMotion::PullBackReveal => {
            let cyc = (ts * 0.25).fract();
            let rad = 2.9 + cyc * 3.4;
            let ang = (ts - 1.2) * 0.18 + phase;
            (
                [ang.sin() * rad, 0.95 + cyc * 1.0, -ang.cos() * rad],
                [0.0, 0.48, 0.0],
                0.0,
            )
        }
        CameraMotion::FlyThrough => {
            let is_infinite_corridor = spec.domain_repeat_period > 0.01 || matches!(
                spec.archetype,
                SubjectArchetype::CyberpunkMetropolis
                    | SubjectArchetype::BambooMistForest
                    | SubjectArchetype::MatrixCathedralCore
            ) && spec.secondary_archetype.is_none();
            if is_infinite_corridor {
                let z_travel = ts * 2.4;
                (
                    [0.45 * (ts * 0.4).sin(), 1.55 + 0.15 * (ts * 0.8).cos(), -4.5 + z_travel],
                    [0.15 * (ts * 0.4).cos(), 0.75, 2.5 + z_travel],
                    0.08 * (ts * 0.4).cos(),
                )
            } else {
                // Hero-tracking chase camera: keeps vehicles & dual-subject CSG framed in action!
                (
                    [0.75 * (ts * 0.55).sin(), 1.15 + 0.18 * (ts * 0.9).cos(), -4.15 + 0.45 * (ts * 0.7).sin()],
                    [0.0, 0.42, 0.15],
                    0.09 * (ts * 0.65).cos(),
                )
            }
        }
        CameraMotion::CraneRise => {
            let cyc = 0.5 + 0.5 * (ts * 0.45).sin();
            let ang = ts * 0.25 + phase;
            (
                [ang.sin() * 4.5, 0.25 + cyc * 2.8, -ang.cos() * 4.5],
                [0.0, 0.65, 0.0],
                0.0,
            )
        }
        CameraMotion::DutchRollVortex => {
            let ang = ts * 0.45 + phase;
            (
                [ang.sin() * 4.0, 1.15, -ang.cos() * 4.0],
                [0.0, 0.45, 0.0],
                ts * 0.65,
            )
        }
        CameraMotion::StaticBreath => (
            [0.35 * (ts * 0.25).sin(), 1.35 + 0.08 * (ts * 0.5).sin(), -4.6],
            [0.0, 0.48, 0.0],
            0.0,
        ),
    }
}

#[inline]
fn apply_post_fx(
    spec: &PromptSceneSpec,
    hdr: &mut [f32; 3],
    u: f32,
    v: f32,
    _px: usize,
    py: usize,
    _width: usize,
    _height: usize,
    ts: f32,
) {
    let use_2d_weather = !spec.volumetric_3d_weather || spec.archetype.is_pure_2d_or_analytic();
    if use_2d_weather && spec.rain_amount > 0.01 {
        let rain_u = u * 18.0 + v * 3.5 + ts * 1.8;
        let cell = rain_u.floor();
        let h = hash11(cell * 19.7 + ((spec.seed & 0xFF) as f32));
        let drop_y = (v * 2.5 + ts * (4.5 + h * 3.0) + h * 17.0).fract();
        let streak =
            fast_exp_neg((rain_u.fract() - 0.5).abs() * 26.0) * fast_exp_neg(drop_y * 7.5);
        let r_int = streak * spec.rain_amount * 0.85;
        hdr[0] += spec.accent_rgb[0] * r_int * 0.6;
        hdr[1] += spec.accent_rgb[1] * r_int * 0.8;
        hdr[2] += spec.accent_rgb[2] * r_int * 1.1;
    }

    if use_2d_weather && spec.snow_or_embers > 0.01 {
        let dir = if spec.warm_particles { -1.0 } else { 1.0 };
        let mut flake_acc = 0.0f32;
        for layer in 0..2 {
            let sc = if layer == 0 { 9.0 } else { 15.0 };
            let gx = u * sc + (ts * 0.4 + (layer as f32) * 2.1).sin() * 0.8;
            let gy = v * sc + dir * ts * (1.3 + (layer as f32) * 0.7);
            let ix = gx.floor();
            let iy = gy.floor();
            let jx = hash21(ix, iy + (layer as f32) * 31.0);
            if jx > 0.55 {
                let jy = hash21(iy + 7.3, ix + 13.1);
                let dx = gx.fract() - (0.2 + 0.6 * jx);
                let dy = gy.fract() - (0.2 + 0.6 * jy);
                let d = (dx * dx + dy * dy).sqrt();
                flake_acc += fast_exp_neg(d * 18.0);
            }
        }
        let p_col = if spec.warm_particles {
            [1.65, 0.72, 0.18]
        } else {
            [1.25, 1.35, 1.50]
        };
        let amt = flake_acc * spec.snow_or_embers * 0.75;
        hdr[0] += p_col[0] * amt;
        hdr[1] += p_col[1] * amt;
        hdr[2] += p_col[2] * amt;
    }

    if spec.lightning_gain > 0.01 {
        let flash_cyc = (ts * 1.35 + ((spec.seed & 0x3F) as f32) * 0.1).fract();
        let active = if flash_cyc < 0.22 {
            1.0 - flash_cyc / 0.22
        } else if flash_cyc > 0.55 && flash_cyc < 0.67 {
            1.0 - (flash_cyc - 0.55) / 0.12
        } else {
            0.0
        };
        if active > 0.01 && v > -0.25 {
            let bolt_id = (ts * 1.35).floor();
            let bx0 = (hash11(bolt_id * 11.3) - 0.5) * 1.1;
            let jag = (v * 11.0 + bolt_id).sin() * 0.07 + (v * 27.0).cos() * 0.03;
            let dist_b = (u - (bx0 + jag + (1.0 - v) * 0.12)).abs();
            let core = fast_exp_neg(dist_b * 55.0) * active * spec.lightning_gain * 2.2;
            let halo = fast_exp_neg(dist_b * 9.0) * active * spec.lightning_gain * 0.35;
            hdr[0] += (core + halo) * 1.15;
            hdr[1] += (core + halo) * 1.35;
            hdr[2] += (core + halo) * 1.65;
        }
    }

    if spec.shockwave_gain > 0.01 {
        let r = (u * u + v * v).sqrt();
        let wave_r = (ts * 0.75) % 1.85;
        let fade = (1.0 - wave_r / 1.85).max(0.0);
        let ring = fast_exp_neg((r - wave_r).abs() * 22.0) * fade * spec.shockwave_gain;
        hdr[0] += spec.accent_rgb[0] * ring;
        hdr[1] += spec.accent_rgb[1] * ring;
        hdr[2] += spec.accent_rgb[2] * ring;
    }

    if spec.scanline_crt && (py & 1) == 1 {
        hdr[0] *= 0.74;
        hdr[1] *= 0.74;
        hdr[2] *= 0.78;
    }

    if spec.letterbox && v.abs() > 0.78 {
        hdr[0] *= 0.06;
        hdr[1] *= 0.06;
        hdr[2] *= 0.08;
    }

    // Note (v2.3.0+): 2D quoted HUD captions are now composited post-quantizer directly onto
    // the GlyphCell grid (`overlay_hud_banner_on_cells`), eliminating subpixel text garbling!
}

#[inline]
fn shade_prompt_pixel(
    spec: &PromptSceneSpec,
    mut u: f32,
    mut v: f32,
    px: usize,
    py: usize,
    width: usize,
    height: usize,
    t: f32,
    lut: &[u8; 4096],
) -> [u8; 4] {
    let ts = t * spec.speed;
    let (ro, look_at, roll) = spec.compute_camera(t);
    if roll.abs() > 1e-4 {
        let (sr, cr) = roll.sin_cos();
        let ru = u * cr - v * sr;
        let rv = u * sr + v * cr;
        u = ru;
        v = rv;
    }

    let uv2 = spec.uv_2d_transform();
    let u2 = u * uv2[0] + uv2[1];
    let v2 = v * uv2[0] + uv2[2];
    let mut hdr = match spec.archetype {
        SubjectArchetype::E8VoronoiLattice => shade_2d_e8_portal(spec, u2, v2, ts),
        SubjectArchetype::PoincareKleinian => shade_2d_poincare(spec, u2, v2, ts),
        SubjectArchetype::DarkAstralOrrery => shade_2d_astral_orrery(spec, u2, v2, ts),
        SubjectArchetype::EldritchEyePortal => shade_eldritch_eye_portal(spec, u2, v2, ts),
        SubjectArchetype::SpiralGalaxyNebula => shade_volumetric_galaxy(spec, u2, v2, ts),
        SubjectArchetype::PulsarMagnetosphere => shade_pulsar_magnetosphere(spec, u2, v2, ts),
        SubjectArchetype::RingedGasGiant => shade_ringed_gas_giant(spec, u2, v2, ts),
        SubjectArchetype::SupernovaRemnant => shade_supernova_remnant(spec, u2, v2, ts),
        SubjectArchetype::BinaryBlackHoleMerger => shade_binary_black_hole_merger(spec, u2, v2, ts),
        SubjectArchetype::PineForestAurora => shade_pine_forest_aurora(spec, u2, v2, ts),
        SubjectArchetype::RetroArcadeCrt => shade_retro_arcade_crt(spec, u2, v2, ts),
        SubjectArchetype::LorenzAttractor => shade_lorenz_attractor(spec, u2, v2, ts),
        SubjectArchetype::BlackHoleGargantua => {
            shade_black_hole_gargantua(spec, ro, look_at, u, v, ts)
        }
        _ => shade_3d_raymarched_world(spec, ro, look_at, u, v, px, py, ts),
    };

    apply_post_fx(spec, &mut hdr, u, v, px, py, width, height, ts);

    let max_pre = hdr[0].max(hdr[1]).max(hdr[2]);
    let is_singularity = max_pre < 1e-4;

    let vig = (1.0 - 0.16 * (u * u * 0.5 + v * v)).clamp(0.32, 1.0);
    hdr[0] *= vig * spec.bloom_gain;
    hdr[1] *= vig * spec.bloom_gain;
    hdr[2] *= vig * spec.bloom_gain;

    if spec.monochrome {
        let lum = 0.2126 * hdr[0] + 0.7152 * hdr[1] + 0.0722 * hdr[2];
        hdr = [lum, lum, lum * 1.04];
    }

    let max_hdr = hdr[0].max(hdr[1]).max(hdr[2]);
    let glow7 = (((max_hdr - 0.78).max(0.0) * 72.0 + 0.5) as u32).min(127) as u8;
    let meta8 = if is_singularity { 0x80 } else { glow7 };
    let rgb = aces_tonemap_srgb_fast(hdr, lut);
    [rgb[0], rgb[1], rgb[2], meta8]
}

#[inline]
fn shade_black_hole_gargantua(
    spec: &PromptSceneSpec,
    ro: [f32; 3],
    look_at: [f32; 3],
    u: f32,
    v: f32,
    ts: f32,
) -> [f32; 3] {
    let fwd = norm3(sub3(look_at, ro));
    let right = norm3(cross3([0.0, 1.0, 0.0], fwd));
    let up = cross3(fwd, right);
    let mut rd = norm3([
        fwd[0] * spec.zoom + right[0] * u + up[0] * v,
        fwd[1] * spec.zoom + right[1] * u + up[1] * v,
        fwd[2] * spec.zoom + right[2] * u + up[2] * v,
    ]);

    let bh = [0.0f32, 0.55, 0.0];
    let cam_to_bh = norm3(sub3(bh, ro));
    let r_horizon = 0.52f32;
    let mut pos = ro;
    let mut front_disk = [0.0f32; 3];
    let mut rear_glow = [0.0f32; 3];
    let mut min_r = 99.0f32;
    let mut swallowed = false;
    let tilt = 0.22 * (ts * 0.35).sin();
    let (st, ct) = tilt.sin_cos();

    let mut step = 0usize;
    while step < 46 {
        let rel = sub3(pos, bh);
        let r2 = dot3(rel, rel).max(1e-4);
        let r = r2.sqrt();
        if r < min_r {
            min_r = r;
        }
        if r < r_horizon {
            swallowed = true;
            break;
        }
        let dt = (r * 0.15).clamp(0.038, 0.48);
        let pull = 0.24 / (r2 * r.max(0.35));
        let next_rd = norm3([
            rd[0] - rel[0] * pull * dt,
            rd[1] - rel[1] * pull * dt,
            rd[2] - rel[2] * pull * dt,
        ]);
        let next_pos = [
            pos[0] + next_rd[0] * dt,
            pos[1] + next_rd[1] * dt,
            pos[2] + next_rd[2] * dt,
        ];

        let y_a = rel[1] * ct - rel[2] * st;
        let rel_b = sub3(next_pos, bh);
        let y_b = rel_b[1] * ct - rel_b[2] * st;
        if (y_a * y_b <= 0.0 || y_a.abs() < 0.045) && r > r_horizon * 1.34 && r < 2.95 {
            let disk_z = rel[1] * st + rel[2] * ct;
            let rad_d = (rel[0] * rel[0] + disk_z * disk_z).sqrt();
            if rad_d > r_horizon * 1.34 && rad_d < 2.90 {
                let phi = disk_z.atan2(rel[0]);
                let rings = 0.55 + 0.45 * (rad_d * 14.0 - ts * 3.2 + phi * 2.0).sin();
                let doppler = (1.0 + 0.45 * (phi + ts * 0.5).cos()).clamp(0.35, 1.65);
                let falloff = fast_exp_neg((rad_d - r_horizon * 1.55).abs() * 1.35);
                let e = rings * doppler * falloff * 0.95;
                let c0 = spec.primary_rgb[0] * e + spec.accent_rgb[0] * e * 0.45;
                let c1 = spec.primary_rgb[1] * e * 0.85 + spec.accent_rgb[1] * e * 0.55;
                let c2 = spec.primary_rgb[2] * e * 0.70 + spec.accent_rgb[2] * e * 0.65;
                if dot3(rel, cam_to_bh) < 0.0 {
                    front_disk[0] += c0;
                    front_disk[1] += c1;
                    front_disk[2] += c2;
                } else {
                    rear_glow[0] += c0;
                    rear_glow[1] += c1;
                    rear_glow[2] += c2;
                }
            }
        }

        pos = next_pos;
        rd = next_rd;
        if r > 14.0 || (r > 3.15 && dot3(rel_b, rd) > 0.0) {
            break;
        }
        step += 1;
    }

    if swallowed {
        return front_disk;
    }

    let photon = fast_exp_neg((min_r - r_horizon * 1.04).max(0.0) * 26.0) * 1.15;
    rear_glow[0] += spec.accent_rgb[0] * photon;
    rear_glow[1] += spec.accent_rgb[1] * photon;
    rear_glow[2] += spec.accent_rgb[2] * photon;

    let bg = if rd[1] < -0.03 && spec.ground != GroundLayer::None {
        let mut g_base = eval_ground_plane(spec, ro, rd, ts);
        if spec.reflection_gain > 0.01 {
            let plane_y = -0.65f32;
            let tp = (plane_y - ro[1]) / rd[1].min(-1e-4);
            if tp > 0.0 && tp <= 30.0 {
                let wx = ro[0] + rd[0] * tp;
                let wz = ro[2] + rd[2] * tp;
                let gn = eval_ground_wave_normal(spec.ground, wx, wz, ts);
                let d_rg = dot3(rd, gn);
                let mut rd_r = norm3([
                    rd[0] - 2.0 * d_rg * gn[0],
                    (rd[1] - 2.0 * d_rg * gn[1]).max(0.015),
                    rd[2] - 2.0 * d_rg * gn[2],
                ]);
                rd_r = norm3(rd_r);
                let gp = [wx, plane_y, wz];
                let to_bh = sub3(bh, gp);
                let t_ca = dot3(to_bh, rd_r).max(0.0);
                let ca_vec = sub3(to_bh, [rd_r[0] * t_ca, rd_r[1] * t_ca, rd_r[2] * t_ca]);
                let d_bh = dot3(ca_vec, ca_vec).sqrt();
                let gfog = fast_exp_neg(tp * spec.fog_density.max(0.05));
                let om_f = 1.0 - (-rd[1]).clamp(0.0, 1.0);
                let fres_w = ((0.30 + 0.70 * om_f * om_f * om_f) * spec.reflection_gain).clamp(0.0, 0.90) * gfog;

                if d_bh < r_horizon * 0.98 {
                    g_base[0] *= 1.0 - 0.78 * fres_w;
                    g_base[1] *= 1.0 - 0.78 * fres_w;
                    g_base[2] *= 1.0 - 0.78 * fres_w;
                } else {
                    let p_ring = fast_exp_neg((d_bh - r_horizon * 1.05).max(0.0) * 18.0) * 1.05 * fres_w;
                    g_base[0] += spec.accent_rgb[0] * p_ring;
                    g_base[1] += spec.accent_rgb[1] * p_ring;
                    g_base[2] += spec.accent_rgb[2] * p_ring;
                }

                // Reflected ray intersection with Gargantua's tilted accretion disk plane!
                let n_disk = [0.0f32, ct, -st];
                let denom_d = dot3(rd_r, n_disk);
                if denom_d.abs() > 1e-3 {
                    let t_d = dot3(to_bh, n_disk) / denom_d;
                    if t_d > 0.0 && t_d < 18.0 {
                        let hp = [
                            gp[0] + rd_r[0] * t_d - bh[0],
                            gp[1] + rd_r[1] * t_d - bh[1],
                            gp[2] + rd_r[2] * t_d - bh[2],
                        ];
                        let dz = hp[1] * st + hp[2] * ct;
                        let rad_d = (hp[0] * hp[0] + dz * dz).sqrt();
                        if rad_d > r_horizon * 1.30 && rad_d < 2.95 {
                            let phi = dz.atan2(hp[0]);
                            let rings = 0.55 + 0.45 * (rad_d * 14.0 - ts * 3.2 + phi * 2.0).sin();
                            let dop = (1.0 + 0.45 * (phi + ts * 0.5).cos()).clamp(0.35, 1.65);
                            let fall = fast_exp_neg((rad_d - r_horizon * 1.55).abs() * 1.25);
                            let e = rings * dop * fall * 1.05 * fres_w;
                            g_base[0] += (spec.primary_rgb[0] + spec.accent_rgb[0] * 0.45) * e;
                            g_base[1] += (spec.primary_rgb[1] * 0.85 + spec.accent_rgb[1] * 0.55) * e;
                            g_base[2] += (spec.primary_rgb[2] * 0.70 + spec.accent_rgb[2] * 0.65) * e;
                        }
                    }
                }
            }
        }
        g_base
    } else {
        eval_sky_backdrop(spec, rd, u, v, ts)
    };
    add3(bg, add3(front_disk, rear_glow))
}

/// Evaluates composite SDF: 3D SDF Topological Storyboard Morph (`morph_target`), Dual-Subject
/// Smooth-Union CSG (`secondary_archetype`), or single hero SDF!
#[inline]
fn domain_cell_step_cap(rep: f32, p: [f32; 3], rd: [f32; 3]) -> f32 {
    if rep <= 0.5 {
        return 1e9;
    }
    let half = rep * 0.5;
    let px = p[0] - rep * (p[0] / rep + 0.5).floor();
    let pz = p[2] - rep * (p[2] / rep + 0.5).floor();
    let sx = if rd[0] >= 0.0 { 1.0 } else { -1.0 };
    let sz = if rd[2] >= 0.0 { 1.0 } else { -1.0 };
    let tx = (half - px * sx) / rd[0].abs().max(1e-3);
    let tz = (half - pz * sz) / rd[2].abs().max(1e-3);
    tx.min(tz).max(0.0) + 0.045
}

#[inline]
fn eval_composite_sdf(spec: &PromptSceneSpec, p_in: [f32; 3], ts: f32) -> f32 {
    let rep = spec.domain_repeat_period;
    let p = if rep > 0.5 && !spec.archetype.is_pure_2d_or_analytic() {
        let px = p_in[0] - rep * (p_in[0] / rep + 0.5).floor();
        let pz = p_in[2] - rep * (p_in[2] / rep + 0.5).floor();
        [px, p_in[1], pz]
    } else {
        p_in
    };
    if let Some(mt) = spec.morph_target {
        let ma = spec.morph_alpha.clamp(0.0, 1.0);
        let tw = 0.36 * (ma * PI).sin() * (p[1] - 0.45);
        let (stw, ctw) = tw.sin_cos();
        let pm = [p[0] * ctw - p[2] * stw, p[1], p[0] * stw + p[2] * ctw];
        let da = eval_single_archetype_sdf(spec, spec.archetype, pm, ts);
        let db = eval_single_archetype_sdf(spec, mt, pm, ts);
        da + (db - da) * ma
    } else if let Some(sec) = spec.secondary_archetype {
        // Frame primary hero on left (-0.95) and secondary companion on right (+1.05) in clear view!
        let p1 = [p[0] + 0.95, p[1], p[2] - 0.15];
        let p2 = [p[0] - 1.05, p[1], p[2] - 0.35];
        let d1 = eval_single_archetype_sdf(spec, spec.archetype, p1, ts);
        let d2 = eval_single_archetype_sdf(spec, sec, p2, ts);
        smin_poly(d1, d2, 0.22)
    } else {
        eval_single_archetype_sdf(spec, spec.archetype, p, ts)
    }
}

/// 4-step IQ Ambient Occlusion along surface normal.
#[inline]
fn calc_ao(spec: &PromptSceneSpec, p: [f32; 3], n: [f32; 3], ts: f32) -> f32 {
    let mut occ = 0.0f32;
    let mut sca = 1.0f32;
    for i in 1..=4 {
        let h = 0.04 + 0.09 * (i as f32);
        let d = eval_composite_sdf(spec, [p[0] + n[0] * h, p[1] + n[1] * h, p[2] + n[2] * h], ts);
        occ += (h - d).max(0.0) * sca;
        sca *= 0.68;
    }
    (1.0 - 2.4 * occ).clamp(0.22, 1.0)
}

/// 6-step Penumbra Soft Shadow march toward `light_dir`.
#[inline]
fn calc_soft_shadow(spec: &PromptSceneSpec, ro: [f32; 3], rd: [f32; 3], ts: f32) -> f32 {
    let mut res = 1.0f32;
    let mut t = 0.06f32;
    for _ in 0..6 {
        let h = eval_composite_sdf(
            spec,
            [ro[0] + rd[0] * t, ro[1] + rd[1] * t, ro[2] + rd[2] * t],
            ts,
        );
        if h < 0.003 {
            return 0.18;
        }
        res = res.min((8.0 * h / t).clamp(0.18, 1.0));
        t += h.clamp(0.06, 0.45);
        if t > 4.2 {
            break;
        }
    }
    res
}

#[inline]
fn eval_ground_wave_normal(ground: GroundLayer, wx: f32, wz: f32, ts: f32) -> [f32; 3] {
    match ground {
        GroundLayer::ReflectiveOcean => {
            let nx = 0.055 * (wx * 2.4 + ts * 2.1).cos() * (wz * 1.9 - ts * 1.6).cos()
                + 0.025 * (wx * 5.1 - ts * 3.0 + wz * 3.7).cos();
            let nz = -0.045 * (wx * 2.4 + ts * 2.1).sin() * (wz * 1.9 - ts * 1.6).sin()
                + 0.020 * (wx * 5.1 - ts * 3.0 + wz * 3.7).cos();
            norm3([nx, 1.0, nz])
        }
        GroundLayer::MirrorObsidian => {
            let r = 0.014 * (wx * 3.0 + wz * 3.0 + ts).cos();
            norm3([r, 1.0, r])
        }
        _ => [0.0, 1.0, 0.0],
    }
}

#[inline]
fn shade_3d_raymarched_world(
    spec: &PromptSceneSpec,
    ro: [f32; 3],
    look_at: [f32; 3],
    u: f32,
    v: f32,
    px: usize,
    py: usize,
    ts: f32,
) -> [f32; 3] {
    let fwd = norm3(sub3(look_at, ro));
    let right = norm3(cross3([0.0, 1.0, 0.0], fwd));
    let up = cross3(fwd, right);
    let rd = norm3([
        fwd[0] * spec.zoom + right[0] * u + up[0] * v,
        fwd[1] * spec.zoom + right[1] * u + up[1] * v,
        fwd[2] * spec.zoom + right[2] * u + up[2] * v,
    ]);

    let mut dist = 0.0f32;
    let mut hit = false;
    let mut glow_accum = 0.0f32;
    let max_dist = 20.0f32;

    let mut steps = 0usize;
    let max_steps = if spec.domain_repeat_period > 0.5 { 54 } else { 42 };
    while steps < max_steps {
        let p = [
            ro[0] + rd[0] * dist,
            ro[1] + rd[1] * dist,
            ro[2] + rd[2] * dist,
        ];
        let d = eval_composite_sdf(spec, p, ts);
        glow_accum += fast_exp_neg(d.abs() * 14.0) * 0.008;
        if d < 0.0055 {
            hit = true;
            break;
        }
        dist += (d * 0.82).min(domain_cell_step_cap(spec.domain_repeat_period, p, rd));
        if dist > max_dist {
            break;
        }
        steps += 1;
    }

    let light_dir = norm3([0.55, 0.78, -0.32]);
    let ground_tp = if !hit && rd[1] < -0.02 && spec.ground != GroundLayer::None {
        (-0.65 - ro[1]) / rd[1].min(-1e-4)
    } else {
        -1.0
    };
    let valid_ground = !hit && ground_tp > 0.0 && ground_tp <= 30.0;

    let mut out_col = if hit {
        let p = [
            ro[0] + rd[0] * dist,
            ro[1] + rd[1] * dist,
            ro[2] + rd[2] * dist,
        ];
        let n = estimate_subject_normal(spec, p, ts);
        let (ao, shd) = if spec.soft_shadows_ao {
            let a = calc_ao(spec, p, n, ts);
            let s = calc_soft_shadow(
                spec,
                [p[0] + n[0] * 0.015, p[1] + n[1] * 0.015, p[2] + n[2] * 0.015],
                light_dir,
                ts,
            );
            (a, s)
        } else {
            (1.0, 1.0)
        };
        let ndl = dot3(n, light_dir).max(0.0) * shd;
        let view_d = [-rd[0], -rd[1], -rd[2]];
        let one_m_ndv = (1.0 - dot3(n, view_d).max(0.0)).clamp(0.0, 1.0);
        let fres = one_m_ndv * one_m_ndv * one_m_ndv;
        let half_v = norm3(add3(light_dir, view_d));
        let spec_hi = dot3(n, half_v).max(0.0).powi(18) * shd;

        let emissive = eval_archetype_emissive(spec, p, n, ts);
        let fog = fast_exp_neg(dist * spec.fog_density);
        let sky_fog = eval_sky_backdrop(spec, rd, u, v, ts);

        let active_body_arch = match spec.morph_target {
            Some(mt) if spec.morph_alpha >= 0.5 => mt,
            _ => spec.archetype,
        };
        let body_scale = match active_body_arch {
            SubjectArchetype::CyberpunkMetropolis => (0.09 * ao) + 0.24 * ndl,
            SubjectArchetype::SailingGalleonStorm => {
                if p[1] < 0.12 { (0.10 * ao) + 0.28 * ndl } else { (0.35 * ao) + 0.95 * ndl }
            }
            SubjectArchetype::GlacierIcebergLagoon => (0.14 * ao) + 0.64 * ndl,
            SubjectArchetype::AmigaChromeCheckers => (0.25 * ao) + 0.95 * ndl,
            _ => (0.16 * ao) + 0.88 * ndl,
        };
        let em_scale = 0.82f32;
        let mut lit = [
            spec.primary_rgb[0] * body_scale
                + spec.accent_rgb[0] * (fres * 1.05 * ao + emissive * em_scale)
                + spec_hi * 0.95,
            spec.primary_rgb[1] * body_scale
                + spec.accent_rgb[1] * (fres * 1.05 * ao + emissive * em_scale)
                + spec_hi * 0.95,
            spec.primary_rgb[2] * body_scale
                + spec.accent_rgb[2] * (fres * 1.05 * ao + emissive * em_scale)
                + spec_hi * 1.05,
        ];

        // True Chrome Sphere 1-Bounce Checkerboard/Sky Environment Reflection on AmigaChromeCheckers!
        if spec.archetype == SubjectArchetype::AmigaChromeCheckers {
            let d_rn = dot3(rd, n);
            let rd_c = norm3([
                rd[0] - 2.0 * d_rn * n[0],
                rd[1] - 2.0 * d_rn * n[1],
                rd[2] - 2.0 * d_rn * n[2],
            ]);
            let env_c = if rd_c[1] < -0.02 && spec.ground != GroundLayer::None {
                eval_ground_plane(spec, p, rd_c, ts)
            } else {
                eval_sky_backdrop(spec, rd_c, rd_c[0], rd_c[1], ts)
            };
            let cmix = (0.52 + 0.36 * fres).clamp(0.0, 0.88);
            lit[0] = lit[0] * (1.0 - cmix) + env_c[0] * cmix + spec_hi * 0.75;
            lit[1] = lit[1] * (1.0 - cmix) + env_c[1] * cmix + spec_hi * 0.75;
            lit[2] = lit[2] * (1.0 - cmix) + env_c[2] * cmix + spec_hi * 0.85;
        }

        [
            lit[0] * fog + sky_fog[0] * (1.0 - fog),
            lit[1] * fog + sky_fog[1] * (1.0 - fog),
            lit[2] * fog + sky_fog[2] * (1.0 - fog),
        ]
    } else {
        let mut bg = if valid_ground {
            let mut g_col = eval_ground_plane(spec, ro, rd, ts);
            // Track 3: True 1-Bounce Planar 3D SDF Water & Mirror Reflection March!
            if spec.reflection_gain > 0.01 && spec.ground != GroundLayer::SnowyTerrain {
                let wx = ro[0] + rd[0] * ground_tp;
                let wz = ro[2] + rd[2] * ground_tp;
                let gn = eval_ground_wave_normal(spec.ground, wx, wz, ts);
                let d_rg = dot3(rd, gn);
                let rd_refl = norm3([
                    rd[0] - 2.0 * d_rg * gn[0],
                    (rd[1] - 2.0 * d_rg * gn[1]).max(0.015),
                    rd[2] - 2.0 * d_rg * gn[2],
                ]);
                let ro_refl = [wx, -0.632, wz];
                let mut r_dist = 0.04f32;
                let mut r_hit = false;
                let mut r_last_d = 1.0f32;
                let mut r_glow = 0.0f32;
                for _ in 0..16 {
                    let rp = [
                        ro_refl[0] + rd_refl[0] * r_dist,
                        ro_refl[1] + rd_refl[1] * r_dist,
                        ro_refl[2] + rd_refl[2] * r_dist,
                    ];
                    let ds = eval_composite_sdf(spec, rp, ts);
                    r_last_d = ds;
                    r_glow += fast_exp_neg(ds.abs() * 12.0) * 0.014;
                    if ds < 0.012 {
                        r_hit = true;
                        break;
                    }
                    r_dist += (ds * 0.90).clamp(0.035, 0.85).min(domain_cell_step_cap(spec.domain_repeat_period, rp, rd_refl));
                    if r_dist > 11.0 {
                        break;
                    }
                }
                let gfog = fast_exp_neg(ground_tp * spec.fog_density.max(0.05));
                let om_f = 1.0 - (-rd[1]).clamp(0.0, 1.0);
                let fres_w = ((0.32 + 0.68 * om_f * om_f * om_f) * spec.reflection_gain)
                    .clamp(0.0, 0.92)
                    * gfog;
                if r_hit {
                    let rp = [
                        ro_refl[0] + rd_refl[0] * r_dist,
                        ro_refl[1] + rd_refl[1] * r_dist,
                        ro_refl[2] + rd_refl[2] * r_dist,
                    ];
                    let d_step = eval_composite_sdf(
                        spec,
                        [
                            rp[0] + light_dir[0] * 0.035,
                            rp[1] + light_dir[1] * 0.035,
                            rp[2] + light_dir[2] * 0.035,
                        ],
                        ts,
                    );
                    let r_ndl = ((d_step - r_last_d) / 0.035).clamp(0.0, 1.0);
                    let r_em = eval_archetype_emissive(spec, rp, [0.0, 1.0, 0.0], ts);
                    let r_lit = [
                        spec.primary_rgb[0] * (0.20 + 0.82 * r_ndl)
                            + spec.accent_rgb[0] * (0.24 + r_em * 0.85),
                        spec.primary_rgb[1] * (0.20 + 0.82 * r_ndl)
                            + spec.accent_rgb[1] * (0.24 + r_em * 0.85),
                        spec.primary_rgb[2] * (0.20 + 0.82 * r_ndl)
                            + spec.accent_rgb[2] * (0.24 + r_em * 0.85),
                    ];
                    let w_mix = (fres_w * fast_exp_neg(r_dist * 0.12)).clamp(0.0, 0.90);
                    g_col[0] = g_col[0] * (1.0 - w_mix) + r_lit[0] * w_mix;
                    g_col[1] = g_col[1] * (1.0 - w_mix) + r_lit[1] * w_mix;
                    g_col[2] = g_col[2] * (1.0 - w_mix) + r_lit[2] * w_mix;
                }
                let rg_s = r_glow * spec.reflection_gain * 0.65 * gfog;
                g_col[0] += spec.accent_rgb[0] * rg_s;
                g_col[1] += spec.accent_rgb[1] * rg_s;
                g_col[2] += spec.accent_rgb[2] * rg_s;
            }
            g_col
        } else if rd[1] < -0.02 && spec.ground != GroundLayer::None {
            spec.bg_rgb
        } else {
            eval_sky_backdrop(spec, rd, u, v, ts)
        };
        // Volumetric lighthouse / submarine / standing-stone beam glow!
        if spec.archetype == SubjectArchetype::TempestLighthouseBeam {
            let beam_ang = (ts * 1.2).sin() * 0.85;
            let beam_d =
                ((u - (v - 0.35) * beam_ang * 2.2).abs() / (0.08 + (u.abs() * 0.35))).max(0.0);
            let beam = fast_exp_neg(beam_d * 1.8) * if v > -0.15 { 0.85 } else { 0.0 };
            bg[0] += spec.accent_rgb[0] * beam;
            bg[1] += spec.accent_rgb[1] * beam * 0.95;
            bg[2] += spec.accent_rgb[2] * beam * 0.7;
        } else if spec.archetype == SubjectArchetype::RunicStandingStone {
            let pillar_beam = fast_exp_neg(u.abs() * 12.0) * if v > -0.2 { 0.95 } else { 0.0 };
            bg[0] += spec.accent_rgb[0] * pillar_beam * 0.6;
            bg[1] += spec.accent_rgb[1] * pillar_beam;
            bg[2] += spec.accent_rgb[2] * pillar_beam * 1.2;
        }
        bg[0] += spec.accent_rgb[0] * glow_accum * 0.55;
        bg[1] += spec.accent_rgb[1] * glow_accum * 0.55;
        bg[2] += spec.accent_rgb[2] * glow_accum * 0.55;
        bg
    };

    // Track 3: 6-Step Jittered Henyey-Greenstein Volumetric Crepuscular God-Ray Occlusion Shafts!
    if spec.god_rays_gain > 0.01 {
        let (sx, sy) = if spec.eclipse_overlay {
            (0.45 * (ts * 0.12).cos(), 0.52)
        } else {
            (0.32 * (ts * 0.10).cos(), 0.36)
        };
        let sun_dir = norm3([
            fwd[0] * spec.zoom + right[0] * sx + up[0] * sy,
            fwd[1] * spec.zoom + right[1] * sx + up[1] * sy,
            fwd[2] * spec.zoom + right[2] * sx + up[2] * sy,
        ]);
        let cos_th = dot3(rd, sun_dir);
        if cos_th > 0.18 {
            let g_aniso = 0.68f32;
            let denom = (1.0 + g_aniso * g_aniso - 2.0 * g_aniso * cos_th).max(0.095);
            let hg = (((1.0 - g_aniso * g_aniso) / (denom * denom.sqrt())) * 0.14).min(0.82);
            let ang_s = (v - sy).atan2(u - sx + 1e-5);
            let spk0 = 0.5 + 0.5 * (ang_s * 11.0 + ts * 0.35).sin() * (ang_s * 7.0 - ts * 0.22).cos();
            let spokes = 0.30 + 0.70 * spk0 * spk0;
            let hit_atten = if hit { 0.34 } else { 1.0 };
            let march_max = if hit {
                dist
            } else if valid_ground {
                ground_tp
            } else {
                7.5
            }
            .min(7.5);
            let jit = hash21(px as f32, py as f32);
            let mut shaft_acc = 0.0f32;
            for s_idx in 0..6 {
                let t_s = 0.55 + ((s_idx as f32) + jit) * 0.90;
                if t_s < march_max {
                    let sp = [
                        ro[0] + rd[0] * t_s + sun_dir[0] * 0.48,
                        ro[1] + rd[1] * t_s + sun_dir[1] * 0.48,
                        ro[2] + rd[2] * t_s + sun_dir[2] * 0.48,
                    ];
                    let d_occ = eval_composite_sdf(spec, sp, ts);
                    let vis = (d_occ * 4.5 - 0.08).clamp(0.0, 1.0);
                    let py_w = ro[1] + rd[1] * t_s;
                    let mist = fast_exp_neg((py_w + 0.55).max(0.0) * 0.42);
                    shaft_acc += vis * mist * (1.0 / 6.0);
                }
            }
            let gain = shaft_acc * hg * spokes * hit_atten * spec.god_rays_gain * 0.54;
            out_col[0] += (spec.primary_rgb[0] * 0.92 + spec.accent_rgb[0] * 0.52) * gain;
            out_col[1] += (spec.primary_rgb[1] * 0.74 + spec.accent_rgb[1] * 0.48) * gain;
            out_col[2] += (spec.primary_rgb[2] * 0.52 + spec.accent_rgb[2] * 0.36) * gain;
        }
    }

    // Track 6: True 3D Volumetric Depth-Occluded World-Space Weather Particles (Rain + Splash Ripples + 3D Snow/Embers)!
    if spec.volumetric_3d_weather && (spec.rain_amount > 0.01 || spec.snow_or_embers > 0.01) {
        let scene_depth = if hit {
            dist
        } else if valid_ground {
            ground_tp
        } else {
            14.0
        };
        let jit_w = hash21((px as f32) * 1.37 + 11.0, (py as f32) * 1.49 + 7.0);
        let seed_f = (spec.seed & 0xFF) as f32;

        if spec.rain_amount > 0.01 {
            let mut r_acc = 0.0f32;
            for sh in 0..4 {
                let t_r = 1.10 + ((sh as f32) + jit_w * 0.55) * 1.45;
                if t_r < scene_depth {
                    let wx = ro[0] + rd[0] * t_r;
                    let wy = ro[1] + rd[1] * t_r;
                    let wz = ro[2] + rd[2] * t_r;
                    let sc = 2.8 + (sh as f32) * 0.65;
                    let rx = (wx + wy * 0.16 + ts * 0.45) * sc;
                    let rz = (wz + wy * 0.10) * sc;
                    let ix = rx.floor();
                    let iz = rz.floor();
                    let h = hash21(ix * 1.7 + seed_f, iz * 2.3 + (sh as f32) * 19.0);
                    if h > 0.64 {
                        let cx = 0.22 + 0.56 * h;
                        let cz = 0.22 + 0.56 * hash21(iz + 5.1, ix + 9.7);
                        let d_rad = ((rx - ix) - cx).hypot((rz - iz) - cz);
                        let raw_dy = wy * 1.25 + ts * (5.2 + h * 3.2) + h * 13.0;
                        let drop_y = raw_dy - raw_dy.floor();
                        let persp = 1.0 / (0.65 + 0.30 * t_r);
                        r_acc += fast_exp_neg(d_rad * 13.5) * fast_exp_neg(drop_y * 5.8) * persp;
                    }
                }
            }
            if valid_ground && ground_tp < 13.0 {
                let gwx = (ro[0] + rd[0] * ground_tp) * 2.2;
                let gwz = (ro[2] + rd[2] * ground_tp) * 2.2;
                let gix = gwx.floor();
                let giz = gwz.floor();
                let rh = hash21(gix, giz);
                if rh > 0.44 {
                    let rcx = 0.28 + 0.44 * rh;
                    let rcz = 0.28 + 0.44 * hash21(giz + 3.1, gix + 7.9);
                    let raw_rp = ts * (1.3 + rh * 0.7) + rh * 5.0;
                    let rip_r = (raw_rp - raw_rp.floor()) * 0.38;
                    let d_rip = (((gwx - gix) - rcx).hypot((gwz - giz) - rcz) - rip_r).abs();
                    r_acc += fast_exp_neg(d_rip * 26.0) * (1.0 - rip_r * 2.4).max(0.0) * fast_exp_neg(ground_tp * 0.15) * 0.92;
                }
            }
            let r_gain = r_acc * spec.rain_amount * 1.18;
            out_col[0] += (0.28 + spec.accent_rgb[0] * 0.65) * r_gain;
            out_col[1] += (0.36 + spec.accent_rgb[1] * 0.82) * r_gain;
            out_col[2] += (0.48 + spec.accent_rgb[2] * 1.05) * r_gain;
        }

        if spec.snow_or_embers > 0.01 {
            let p_dir = if spec.warm_particles { -1.0 } else { 1.0 };
            let mut flk_acc = 0.0f32;
            for sh in 0..4 {
                let t_p = 1.05 + ((sh as f32) + jit_w * 0.50) * 1.48;
                if t_p < scene_depth {
                    let wx = ro[0] + rd[0] * t_p;
                    let wy = ro[1] + rd[1] * t_p;
                    let wz = ro[2] + rd[2] * t_p;
                    let sc = 1.75 + (sh as f32) * 0.55;
                    let gx = wx * sc + (ts * 0.55 + wy * 0.85 + (sh as f32)).sin() * 0.38;
                    let gy = wy * sc + p_dir * ts * (1.25 + (sh as f32) * 0.25);
                    let gz = wz * sc + (ts * 0.48 + wx * 0.75 + (sh as f32) * 1.7).cos() * 0.38;
                    let ix = gx.floor();
                    let iy = gy.floor();
                    let iz = gz.floor();
                    let h1 = hash21(ix + iz * 17.0 + seed_f, iy + (sh as f32) * 31.0);
                    if h1 > 0.70 {
                        let cx = 0.22 + 0.56 * h1;
                        let cy = 0.22 + 0.56 * hash21(iy + 7.3, ix + 13.1);
                        let cz = 0.22 + 0.56 * hash21(iz + 3.7, iy + 19.3);
                        let d3 = ((gx - ix) - cx).hypot((gy - iy) - cy).hypot((gz - iz) - cz);
                        flk_acc += fast_exp_neg(d3 * 14.5) / (0.55 + 0.26 * t_p);
                    }
                }
            }
            let p_col = if spec.warm_particles {
                [1.65, 0.72, 0.18]
            } else {
                [1.25, 1.35, 1.50]
            };
            let amt = flk_acc * spec.snow_or_embers * 1.15;
            out_col[0] += p_col[0] * amt;
            out_col[1] += p_col[1] * amt;
            out_col[2] += p_col[2] * amt;
        }
    }

    out_col
}

#[inline]
fn eval_archetype_emissive(spec: &PromptSceneSpec, p: [f32; 3], n: [f32; 3], ts: f32) -> f32 {
    let ea = eval_single_archetype_emissive(spec.archetype, p, n, ts);
    if let Some(mt) = spec.morph_target {
        let eb = eval_single_archetype_emissive(mt, p, n, ts);
        ea + (eb - ea) * spec.morph_alpha.clamp(0.0, 1.0)
    } else {
        ea
    }
}

#[inline]
fn eval_single_archetype_emissive(arch: SubjectArchetype, p: [f32; 3], n: [f32; 3], ts: f32) -> f32 {
    match arch {
        SubjectArchetype::CyberpunkMetropolis => {
            let wx = (p[0] * 7.5).fract().abs();
            let wy = (p[1] * 9.0).fract().abs();
            let wz = (p[2] * 7.5).fract().abs();
            if (wx > 0.25 && wx < 0.75 || wz > 0.25 && wz < 0.75)
                && wy > 0.28
                && wy < 0.72
                && n[1].abs() < 0.4
            {
                let h = hash21((p[0] * 4.0).floor(), (p[1] * 9.0).floor() + (p[2] * 4.0).floor());
                if h > 0.42 { 1.35 } else { 0.05 }
            } else {
                0.0
            }
        }
        SubjectArchetype::VolcanicCaldera | SubjectArchetype::DwarvenMoltenForge => {
            let r_xz = p[0].hypot(p[2]);
            let crater = fast_exp_neg(r_xz * 2.0) * 1.9;
            let ang = p[2].atan2(p[0] + 1e-6);
            let river = fast_exp_neg(((ang * 4.0 + r_xz * 2.5 - ts * 0.8).sin()).abs() * 9.0)
                * (1.2 - p[1]).clamp(0.0, 1.0);
            crater + river * 1.4
        }
        SubjectArchetype::PhoenixSolarWings => 1.15 + 0.55 * (p[0] * 5.0 - ts * 4.0).sin(),
        SubjectArchetype::ColossusStoneGolem | SubjectArchetype::MechaSentinel => {
            let visor = fast_exp_neg((p[1] - 1.18).abs() * 22.0) * if p[0].abs() < 0.36 { 2.4 } else { 0.0 };
            let core = fast_exp_neg(p[0].hypot(p[1] - 0.42) * 7.0) * 2.1;
            visor + core
        }
        SubjectArchetype::OutrunSupercarChase | SubjectArchetype::NeonHoverbikeAlley => {
            fast_exp_neg((p[1] + 0.28).abs() * 16.0) * 1.65
        }
        SubjectArchetype::RunicStandingStone => {
            let rune = ((p[1] * 14.0).sin() * (p[0] * 18.0).cos()).abs();
            if rune > 0.68 && p[0].abs() < 0.36 { 1.95 } else { 0.08 }
        }
        SubjectArchetype::BioluminescentMushroomGrove | SubjectArchetype::DeepSeaJellyfish => {
            0.85 + 0.55 * (p[1] * 6.0 - ts * 3.2).sin()
        }
        SubjectArchetype::TokamakFusionTorus => {
            let ang = p[2].atan2(p[0] + 1e-6);
            0.95 + 0.75 * (ang * 6.0 + p[1] * 8.0 - ts * 5.0).sin()
        }
        SubjectArchetype::MatrixCathedralCore => {
            let rain = ((p[1] * 8.0 + ts * 5.0 + hash11((p[0] * 6.0).floor()) * 11.0).fract() - 0.5).abs();
            fast_exp_neg(rain * 14.0) * 1.85
        }
        SubjectArchetype::DysonSphereSwarm | SubjectArchetype::WarpStargatePortal => {
            fast_exp_neg((p[0].hypot(p[1] - 0.55).hypot(p[2]) - 0.50).max(0.0) * 3.5) * 1.75
        }
        SubjectArchetype::PlasmaGlobeFilaments
        | SubjectArchetype::SynthEqualizerCity
        | SubjectArchetype::HolographicCityTable
        | SubjectArchetype::NeuralSynapseNetwork => {
            0.95 + 0.65 * (p[1] * 7.0 - ts * 4.5 + p[0] * 3.0).sin()
        }
        SubjectArchetype::MeteorCraterImpact | SubjectArchetype::SubterraneanLavaTube => {
            fast_exp_neg((p[1] + 0.45).max(0.0) * 2.8) * 1.55
        }
        _ => 0.32 * (0.5 + 0.5 * (p[0] * 4.2 + ts).sin() * (p[1] * 4.2 - ts * 0.6).cos()),
    }
}

#[inline]
fn sd_box3(p: [f32; 3], b: [f32; 3]) -> f32 {
    let qx = p[0].abs() - b[0];
    let qy = p[1].abs() - b[1];
    let qz = p[2].abs() - b[2];
    let out = qx.max(0.0).hypot(qy.max(0.0)).hypot(qz.max(0.0));
    let ins = qx.max(qy).max(qz).min(0.0);
    out + ins
}

#[inline]
fn sd_capsule_y(p: [f32; 3], h: f32, r: f32) -> f32 {
    let py = p[1] - p[1].clamp(0.0, h);
    (p[0] * p[0] + py * py + p[2] * p[2]).sqrt() - r
}

#[inline]
fn sd_torus_xz(p: [f32; 3], r_maj: f32, r_min: f32) -> f32 {
    (p[0].hypot(p[2]) - r_maj).hypot(p[1]) - r_min
}

#[inline]
fn eval_extruded_banner_sdf(spec: &PromptSceneSpec, p: [f32; 3], ts: f32) -> f32 {
    let (sa, ca) = (0.24 * (ts * 0.65).sin()).sin_cos();
    let x = p[0] * ca - p[2] * sa;
    let y = p[1] - 0.68;
    let z = p[0] * sa + p[2] * ca;

    let n = if spec.banner_len > 0 {
        (spec.banner_len as usize).clamp(1, 10)
    } else {
        5
    };
    let cw = (3.4 / (n.max(3) as f32)).clamp(0.42, 0.76);
    let ch_h = cw * 1.85;
    let half_w = (n as f32) * cw * 0.5;
    let half_h = ch_h * 0.5;

    let plinth = sd_box3([x, y + half_h + 0.16, z], [half_w + 0.22, 0.09, 0.30]);
    let slab_bound = sd_box3([x, y, z], [half_w + 0.12, half_h + 0.12, 0.24]);
    if slab_bound > 0.16 {
        return slab_bound.min(plinth);
    }

    let lx = x + half_w;
    let base_cx = ((lx / cw).floor() as i32).clamp(0, (n as i32) - 1);
    let pix_rx = cw / 15.0;
    let pix_ry = ch_h / 30.0;
    let mut min_2d = 1.5f32;

    for c_off in -1..=1 {
        let ci = (base_cx + c_off).clamp(0, (n as i32) - 1) as usize;
        let ascii = if spec.banner_len > 0 {
            spec.banner_bytes[ci].clamp(0x20, 0x7E)
        } else {
            b"OMEGA"[ci % 5]
        };
        let glyph = &FONT_8X16[(ascii - 0x20) as usize];
        let cell_x0 = -half_w + (ci as f32) * cw;
        for ry in 0..16usize {
            let row_bits = glyph[ry];
            if row_bits == 0 {
                continue;
            }
            let py_c = half_h - ((ry as f32) + 0.5) * (ch_h / 16.0);
            let dy = (y - py_c).abs() - pix_ry;
            if dy > min_2d {
                continue;
            }
            for rx in 0..8usize {
                if ((row_bits >> (7 - rx)) & 1) != 0 {
                    let px_c = cell_x0 + ((rx as f32) + 0.5) * (cw / 8.0);
                    let d_box = ((x - px_c).abs() - pix_rx).max(dy);
                    if d_box < min_2d {
                        min_2d = d_box;
                    }
                }
            }
        }
    }
    let dz = z.abs() - 0.18;
    let outside = min_2d.max(0.0).hypot(dz.max(0.0));
    let inside = min_2d.max(dz).min(0.0);
    let letters = (outside + inside - 0.016) * 0.80;
    letters.min(plinth)
}

#[inline]
fn eval_single_archetype_sdf(
    spec: &PromptSceneSpec,
    arch: SubjectArchetype,
    p: [f32; 3],
    ts: f32,
) -> f32 {
    match arch {
        SubjectArchetype::MonolithGyroid => {
            let qy = p[1] - 0.58 - 0.10 * (ts * 1.2).sin();
            let (sa, ca) = (ts * 0.45).sin_cos();
            let qx = p[0] * ca - p[2] * sa;
            let qz = p[0] * sa + p[2] * ca;
            let oct = (qx.abs() + (qy * 0.62).abs() + qz.abs() - 1.12) * 0.57735;
            let box_d = qx.abs().max(qz.abs()) - 0.70;
            let base = oct.max(box_d).max(qy.abs() - 1.28);
            let gyr = ((qx * 5.2).sin() * (qy * 5.2).cos()
                + (qy * 5.2).sin() * (qz * 5.2).cos()
                + (qz * 5.2).sin() * (qx * 5.2).cos())
            .abs()
                - 0.22;
            base.max(-gyr * 0.14)
        }
        SubjectArchetype::MengerCathedral => {
            let (sa, ca) = (ts * 0.28).sin_cos();
            let mut x = p[0] * ca - p[2] * sa;
            let mut y = p[1] - 0.55;
            let mut z = p[0] * sa + p[2] * ca;
            let bound = (x * x + y * y + z * z).sqrt() - 2.3;
            if bound > 0.3 {
                return bound;
            }
            let mut d = x.abs().max(y.abs()).max(z.abs()) - 1.25;
            let mut s = 1.0f32;
            for _ in 0..3 {
                let ax = ((x * s + 1.0) * 0.5).fract() * 2.0 - 1.0;
                let ay = ((y * s + 1.0) * 0.5).fract() * 2.0 - 1.0;
                let az = ((z * s + 1.0) * 0.5).fract() * 2.0 - 1.0;
                s *= 3.0;
                let rx = (1.0 - 3.0 * ax.abs()).abs();
                let ry = (1.0 - 3.0 * ay.abs()).abs();
                let rz = (1.0 - 3.0 * az.abs()).abs();
                let c = (rx.max(ry).min(ry.max(rz)).min(rz.max(rx)) - 1.0) / s;
                d = d.max(c);
                x *= 1.01;
                y *= 1.01;
                z *= 1.01;
            }
            d
        }
        SubjectArchetype::MandelbulbFractal => {
            let (sa, ca) = (ts * 0.32).sin_cos();
            let px = (p[0] * ca - p[2] * sa) * 0.85;
            let py = (p[1] - 0.55) * 0.85;
            let pz = (p[0] * sa + p[2] * ca) * 0.85;
            let r0 = (px * px + py * py + pz * pz).sqrt();
            if r0 > 1.75 {
                return (r0 - 1.45) / 0.85;
            }
            let mut zx = px;
            let mut zy = py;
            let mut zz = pz;
            let mut dr = 1.0f32;
            let mut r = 0.0f32;
            for _ in 0..6 {
                r = (zx * zx + zy * zy + zz * zz).sqrt();
                if r > 2.2 {
                    break;
                }
                let theta = (zz / r.max(1e-5)).clamp(-1.0, 1.0).acos() * 8.0;
                let phi = zy.atan2(zx + 1e-6) * 8.0;
                let zr = r.powi(8);
                dr = r.powi(7) * 8.0 * dr + 1.0;
                let (st, ct) = theta.sin_cos();
                let (sp, cp) = phi.sin_cos();
                zx = zr * st * cp + px;
                zy = zr * st * sp + py;
                zz = zr * ct + pz;
            }
            (0.5 * r.max(1e-5).ln() * r / dr) / 0.85
        }
        SubjectArchetype::CyberpunkMetropolis => {
            if p[1] > 3.8 {
                return p[1] - 3.4;
            }
            let abs_x = p[0].abs();
            if abs_x < 0.92 {
                return (1.02 - abs_x).max(0.08);
            }
            let gx = ((abs_x - 1.0) / 1.55).floor();
            let gz = (p[2] / 1.55).floor();
            let lx = (abs_x - 1.0) - (gx + 0.5) * 1.55;
            let lz = p[2] - (gz + 0.5) * 1.55;
            let tower_h = 0.85 + hash21(gx * 3.1 + p[0].signum() * 7.0, gz) * 2.35;
            sd_box3([lx, (p[1] + 0.65) - tower_h * 0.5, lz], [0.52, tower_h * 0.5, 0.52]) * 0.75
        }
        SubjectArchetype::MountainCitadel => {
            if p[1] > 3.2 {
                return p[1] - 2.8;
            }
            let r_center = p[0].hypot(p[2]);
            let terrain_h = ridged_fbm(p[0] * 0.52, p[2] * 0.52) * 1.65 - 0.65;
            let d_mtn = (p[1] - terrain_h) * 0.58;
            let spire = (r_center - (0.38 - p[1] * 0.14).max(0.05)).max(p[1] - 2.15);
            d_mtn.min(spire)
        }
        SubjectArchetype::HopfVillarceau => {
            let s = 0.55f32;
            let x = p[0] * s;
            let y = (p[1] - 0.45) * s;
            let z = p[2] * s;
            let r2 = x * x + y * y + z * z;
            let bound = (r2.sqrt() / s) - 3.6;
            if bound > 0.25 {
                return bound;
            }
            let inv = 1.0 / (1.0 + r2);
            let mut z4 = [2.0 * x * inv, 2.0 * y * inv, 2.0 * z * inv, (r2 - 1.0) * inv];
            let (sa, ca) = (ts * 0.45).sin_cos();
            z4 = [
                z4[0] * ca - z4[1] * sa,
                z4[0] * sa + z4[1] * ca,
                z4[2] * ca + z4[3] * sa,
                -z4[2] * sa + z4[3] * ca,
            ];
            let bx = 2.0 * (z4[0] * z4[2] + z4[1] * z4[3]);
            let by = 2.0 * (z4[1] * z4[2] - z4[0] * z4[3]);
            let bz = z4[0] * z4[0] + z4[1] * z4[1] - z4[2] * z4[2] - z4[3] * z4[3];
            let conformal = (1.0 + r2) * 0.85;
            let mut min_d = 1.0e9f32;
            for k in 0..6 {
                let phi = (k as f32) * (PI / 3.0);
                let tz = if (k & 1) == 0 { 0.5 } else { -0.5 };
                let chord = ((bx - phi.cos() * 0.866).powi(2)
                    + (by - phi.sin() * 0.866).powi(2)
                    + (bz - tz).powi(2))
                .sqrt();
                min_d = min_d.min(chord * conformal * 0.48 - 0.14);
            }
            min_d
        }
        SubjectArchetype::Polytope24Cell => {
            let q = [p[0], p[1] - 0.55, p[2]];
            let r3 = dot3(q, q).sqrt();
            if r3 > 2.6 {
                return r3 - 2.3;
            }
            let (s1, c1) = (ts * 0.52).sin_cos();
            let (s2, c2) = (ts * 0.37).sin_cos();
            let mut min_strut = 10.0f32;
            for w_sign in [-0.75f32, 0.75f32] {
                let xw_x = (q[0] * c1 - w_sign * s1).abs() - 0.82;
                let yz_y = (q[1] * c2 - q[2] * s2).abs() - 0.82;
                let yz_z = (q[1] * s2 + q[2] * c2).abs() - 0.82;
                let e1 = xw_x.max(0.0).hypot(yz_y.max(0.0)) + xw_x.max(yz_y).min(0.0);
                let e2 = yz_y.max(0.0).hypot(yz_z.max(0.0)) + yz_y.max(yz_z).min(0.0);
                let e3 = yz_z.max(0.0).hypot(xw_x.max(0.0)) + yz_z.max(xw_x).min(0.0);
                let frame = (e1.min(e2).min(e3) - 0.085)
                    .max(q[0].abs().max(q[1].abs()).max(q[2].abs()) - 1.42);
                min_strut = min_strut.min(frame);
            }
            min_strut.min((q[0].abs() + q[1].abs() + q[2].abs() - 0.62) * 0.57735)
        }
        SubjectArchetype::GothicRuinsArch => {
            let y = p[1] + 0.65;
            let z_clamped = p[2].clamp(-1.8, 1.8);
            let z_rep = ((p[2] - z_clamped).abs()).max(((z_clamped + 0.9).rem_euclid(1.8)) - 0.9);
            let col = ((p[0].abs() - 1.18).hypot(z_rep) - 0.16).max(y - 1.55).max(-y);
            let ogive_r = ((p[0].abs() + 0.38).hypot((y - 1.45).max(0.0)) - 1.56).abs() - 0.12;
            let arch = ogive_r.max(z_rep.abs() - 0.15).max(1.42 - y).max(y - 2.75);
            let rose = (p[0].hypot(y - 1.65) - 0.52).hypot(p[2]) - 0.075;
            col.min(arch).min(rose) * 0.8
        }
        SubjectArchetype::DragonVortex => {
            let y = p[1] - 0.55;
            let r_xz = p[0].hypot(p[2]);
            if r_xz > 2.4 || y.abs() > 2.4 {
                return (r_xz - 2.1).max(y.abs() - 2.1);
            }
            let twist = y * 2.8 - ts * 2.4;
            let rad = 0.72 + 0.18 * (y * 1.6 + ts).sin();
            let h1 = (p[0] - twist.cos() * rad).hypot(p[2] - twist.sin() * rad) - 0.15;
            let h2 = (p[0] + twist.cos() * rad).hypot(p[2] + twist.sin() * rad) - 0.15;
            let core = (p[0] * p[0] + y * y + p[2] * p[2]).sqrt() - 0.42;
            h1.min(h2).min(core) * 0.72
        }
        SubjectArchetype::VolcanicCaldera => {
            if p[1] > 2.8 {
                return p[1] - 2.4;
            }
            let r = p[0].hypot(p[2]);
            let ridges = 0.16 * (p[2].atan2(p[0] + 1e-6) * 7.0 + r * 1.5).cos()
                + ridged_fbm(p[0] * 0.7, p[2] * 0.7) * 0.35;
            let cone_h = (1.65 - r * 0.62 + ridges) - 0.85 * fast_exp_neg(r * r * 3.2);
            (p[1] - cone_h) * 0.62
        }
        SubjectArchetype::AncientWorldTree => {
            let y = p[1] + 0.65;
            let r = p[0].hypot(p[2]);
            if r > 3.2 || y > 3.6 {
                return (r - 2.9).max(y - 3.3);
            }
            let twist = (y * 1.8).sin() * 0.12;
            let root_flare = 0.36
                + 0.42 * fast_exp_neg(y * 2.2)
                + 0.08 * (p[2].atan2(p[0] + 1e-6) * 5.0 + y * 2.0).cos();
            let trunk = ((p[0] - twist).hypot(p[2]) - root_flare).max(y - 2.05).max(-y);
            let crown = (p[0] * 0.62).hypot((y - 2.15) * 1.15).hypot(p[2] * 0.62)
                - (1.18 + 0.09 * (p[0] * 4.0 + ts).sin() * (p[2] * 4.0).cos());
            trunk.min(crown) * 0.75
        }
        SubjectArchetype::CrystalCavern => {
            let ceil_h = 2.05 - 0.75 * ridged_fbm(p[0] * 1.1, p[2] * 1.1);
            let floor_h = -0.65 + 0.55 * ridged_fbm(p[0] * 1.1 + 4.2, p[2] * 1.1 - 3.1);
            let mut min_c = (ceil_h - p[1]).min(p[1] - floor_h) * 0.62;
            for k in -1i32..=1i32 {
                let tilt_x = p[0] - (k as f32) * 0.48 - (p[1] + 0.4) * (k as f32) * 0.22;
                let cz = p[2] + ((k * k) as f32 - 0.5) * 0.25;
                let hex = (tilt_x.abs() * 0.866 + cz.abs() * 0.5).max(cz.abs())
                    - (0.24 - (p[1] + 0.5) * 0.08).max(0.03);
                let spire = hex.max(p[1] - (1.25 - (k.abs() as f32) * 0.28));
                min_c = min_c.min(spire * 0.75);
            }
            min_c
        }
        SubjectArchetype::FloatingSkyIslands => {
            let mut best = 10.0f32;
            let islands = [
                ([0.0f32, 0.75 + 0.12 * (ts * 0.8).sin(), 0.0], 1.25f32),
                ([-1.75, 1.25 + 0.14 * (ts * 0.7 + 1.5).sin(), 0.85], 0.78),
                ([1.65, 0.42 + 0.10 * (ts * 0.9 + 3.0).sin(), 0.65], 0.82),
            ];
            for &(ctr, rad) in &islands {
                let dx = p[0] - ctr[0];
                let dy = p[1] - ctr[1];
                let dz = p[2] - ctr[2];
                let top = dy - 0.12 * value_noise2(dx * 2.5, dz * 2.5);
                let cone = dx.hypot(dz) - (rad * (1.0 + dy * 0.85)).max(0.04);
                best = best.min(top.max(cone).max(-dy - rad * 1.25));
            }
            let wf = (p[0].hypot(p[2] + 0.85) - 0.11).max(p[1] - 0.72).max(-0.75 - p[1]);
            best.min(wf) * 0.72
        }
        SubjectArchetype::SamuraiToriiShrine => {
            let y = p[1] + 0.65;
            let cant_x = p[0].abs() - (1.05 - y * 0.04);
            let pillar = (cant_x.hypot(p[2]) - 0.13).max(y - 2.15).max(-y);
            let kasagi = sd_box3([p[0], y - (2.15 + 0.11 * p[0] * p[0]), p[2]], [1.58, 0.10, 0.16]);
            let nuki = sd_box3([p[0], y - 1.68, p[2]], [1.32, 0.075, 0.11]);
            let gakuzuka = sd_box3([p[0], y - 1.92, p[2]], [0.10, 0.22, 0.09]);
            let lan = sd_box3([p[0].abs() - 1.75, y - 0.35, p[2] + 0.4], [0.16, 0.35, 0.16]);
            pillar.min(kasagi).min(nuki).min(gakuzuka).min(lan) * 0.78
        }
        SubjectArchetype::DesertPyramids => {
            let y = p[1] + 0.65;
            let dunes = 0.14 * (p[0] * 1.4 + p[2] * 0.8).sin() - 0.65;
            let mut best = (p[1] - dunes) * 0.75;
            for &(c, h) in &[([0.0f32, 0.0, 0.35], 1.65f32), ([-1.95, 0.0, 1.35], 1.05), ([1.85, 0.0, 1.15], 0.92)] {
                let pyr = ((p[0] - c[0]).abs().max((p[2] - c[2]).abs()) + y * 0.82 - h * 0.85) * 0.68;
                best = best.min(pyr.max(-y));
            }
            best
        }
        SubjectArchetype::SpaceStationRing => {
            let (st, ct) = (0.48f32).sin_cos();
            let qy = (p[1] - 0.55) * ct - p[2] * st;
            let qz_t = (p[1] - 0.55) * st + p[2] * ct;
            let (sr, cr) = (ts * 0.42).sin_cos();
            let rx = p[0] * cr - qz_t * sr;
            let rz = p[0] * sr + qz_t * cr;
            let r_ring = rx.hypot(rz);
            let torus = (r_ring - 1.68).hypot(qy) - 0.20;
            let hub = (r_ring - 0.24).max(qy.abs() - 0.68);
            let spoke_ang = ((rz.atan2(rx + 1e-6) + PI / 6.0).rem_euclid(PI / 3.0)) - PI / 6.0;
            let spoke = ((r_ring * spoke_ang.sin()).hypot(qy) - 0.055).max(r_ring - 1.65);
            torus.min(hub).min(spoke) * 0.82
        }
        SubjectArchetype::SailingGalleonStorm => {
            let (sr, cr) = (0.14 * (ts * 1.6).sin()).sin_cos();
            let (syaw, cyaw) = (0.55f32).sin_cos();
            let qx = p[0] * cyaw - p[2] * syaw;
            let rz_w = p[0] * syaw + p[2] * cyaw;
            let qy = (p[1] + 0.25 - 0.08 * (ts * 1.9).cos()) * cr - rz_w * sr;
            let qz = (p[1] + 0.25) * sr + rz_w * cr;
            let beam = (0.48 * (1.0 - (qx / 1.55).powi(2)).max(0.05))
                * (0.65 + 0.5 * (qy + 0.3).clamp(0.0, 0.8));
            let hull = (qz.abs() - beam).max(qx.abs() - 1.48).max(qy - 0.28).max(-0.42 - qy);
            let mut sails = 10.0f32;
            for &(mx, mh, sw_w) in &[(-0.68f32, 1.65f32, 0.36f32), (0.05, 2.05, 0.46), (0.75, 1.55, 0.34)] {
                let mast = sd_capsule_y([qx - mx, qy - 0.2, qz], mh, 0.045);
                let billow = 0.16 * (1.0 - ((qy - 1.05) / (mh * 0.45)).powi(2).min(1.0));
                let sail = sd_box3([qx - mx - billow, qy - (0.38 + mh * 0.45), qz], [0.035, mh * 0.36, sw_w]);
                sails = sails.min(mast).min(sail);
            }
            hull.min(sails) * 0.72
        }
        SubjectArchetype::MechaSentinel => {
            let (sa, ca) = (0.28 * (ts * 0.5).sin()).sin_cos();
            let x = p[0] * ca - p[2] * sa;
            let y = p[1] - 0.25;
            let z = p[0] * sa + p[2] * ca;
            let chest = sd_box3([x, y - 0.22, z], [0.68, 0.52, 0.42]);
            let pauldron = sd_box3([x.abs() - 0.98, y - 0.52 + (x.abs() - 0.98) * 0.25, z], [0.34, 0.28, 0.46]);
            let head = sd_box3([x, y - 0.98, z + 0.05], [0.32, 0.28, 0.32]);
            let vfin = sd_box3([x.abs() - 0.36, y - 1.32 - x.abs() * 0.42, z + 0.24], [0.34, 0.045, 0.04]);
            chest.min(pauldron).min(head).min(vfin) * 0.78
        }
        SubjectArchetype::DeepSeaJellyfish => {
            let pulse = 1.0 + 0.14 * (ts * 2.6).sin();
            let x = p[0] / pulse;
            let y = p[1] - 0.85 - 0.18 * (ts * 1.5).sin();
            let z = p[2] / pulse;
            let r_xz = x.hypot(z);
            let bell = ((r_xz.hypot(y * 1.15) - 0.92).abs() - 0.075).max(-y - 0.12);
            let mut tent = 10.0f32;
            if y < 0.05 && y > -1.95 {
                for k in 0..6 {
                    let a = (k as f32) * (PI / 3.0);
                    let tx = a.cos() * 0.48 + 0.14 * (y * 3.5 - ts * 2.8 + k as f32).sin();
                    let tz = a.sin() * 0.48 + 0.14 * (y * 3.1 - ts * 2.4 + k as f32 * 2.0).cos();
                    tent = tent.min((x - tx).hypot(z - tz) - (0.055 * (1.0 + y * 0.35).max(0.25)));
                }
            }
            bell.min(tent) * 0.72
        }
        SubjectArchetype::SteamLocomotive => {
            let y = p[1] + 0.65;
            let deck = sd_box3([0.0, y - 0.92, p[2]], [8.0, 0.10, 0.36]);
            let arch_x = ((p[0] + 0.75).rem_euclid(1.5)) - 0.75;
            let pier = sd_box3([arch_x, y - 0.45, p[2]], [0.16, 0.48, 0.32]);
            let rel_x = p[0] - (((ts * 1.15).rem_euclid(6.0)) - 3.0);
            let boiler = ((y - 1.24).hypot(p[2]) - 0.20).max((rel_x - 0.45).abs() - 0.55);
            let stack = ((rel_x - 0.82).hypot(p[2]) - 0.07).max((y - 1.52).abs() - 0.18);
            let cars = sd_box3([rel_x + 1.05, y - 1.25, p[2]], [0.85, 0.20, 0.22]);
            deck.min(pier).min(boiler).min(stack).min(cars) * 0.76
        }
        SubjectArchetype::KleinBottleSurface => {
            let (sa, ca) = (ts * 0.38).sin_cos();
            let x = p[0] * ca - p[2] * sa;
            let y = p[1] - 0.55;
            let z = p[0] * sa + p[2] * ca;
            let r_xz = x.hypot(z);
            let (sh, ch) = (z.atan2(x + 1e-6) * 0.5).sin_cos();
            let lx = (r_xz - 1.18) * ch + y * sh;
            let ly = -(r_xz - 1.18) * sh + y * ch;
            (((lx.abs() - 0.32).hypot(ly) - 0.26).abs() - 0.055) * 0.68
        }
        // ==================== 32..63 NEW v2.2.0 3D WORLDS ====================
        SubjectArchetype::PhoenixSolarWings => {
            let span = p[0].abs();
            let flap = 0.26 * (ts * 2.6).sin() * span;
            let y = p[1] - 0.78 + flap * 0.35;
            let body = sd_capsule_y([p[0], y + 0.42, p[2]], 1.05, 0.18);
            let head_crest = p[0].hypot(y - 0.76).hypot(p[2] + 0.08) - 0.20;
            let solar_halo = ((p[0].hypot(y - 0.55) - 0.92).abs() - 0.045).hypot(p[2] - 0.18) - 0.035;
            let wing_curve = span * 0.52 - 0.11 * span * span;
            let feathers = 0.08 * (span * 13.0 - ts * 3.0).sin();
            let wings = sd_box3(
                [span - 1.18, y - wing_curve, p[2] - span * 0.12],
                [1.18, (0.34 - span * 0.08).max(0.10) + feathers * 0.5, 0.065],
            );
            let tail = sd_box3([p[0], y + 0.72, p[2] - 0.18], [0.28 + (y + 0.72).abs() * 0.25, 0.52, 0.05]);
            smin_poly(body.min(head_crest), wings.min(tail), 0.16).min(solar_halo) * 0.72
        }
        SubjectArchetype::LeviathanSeaSerpent => {
            // 3 giant sinusoidal sea-serpent coils breaching out of the ocean!
            let mut best = 10.0f32;
            for k in -1i32..=1i32 {
                let cx = (k as f32) * 1.35;
                let wave_y = 0.35 + 0.55 * ((k as f32) * 1.4 + ts * 1.8).sin();
                let ring = ((p[0] - cx).hypot(p[1] - wave_y) - 0.68).hypot(p[2] - (k as f32) * 0.35) - (0.20 - (k.abs() as f32) * 0.03);
                best = best.min(ring);
            }
            best * 0.75
        }
        SubjectArchetype::ColossusStoneGolem => {
            let y = p[1] + 0.55;
            let torso = sd_box3([p[0], y - 1.15, p[2]], [0.75, 0.65, 0.45]);
            let legs = sd_box3([p[0].abs() - 0.42, y - 0.35, p[2]], [0.24, 0.45, 0.28]);
            let arms = sd_box3([p[0].abs() - 1.12, y - 0.95 + 0.12 * (ts * 1.5).sin(), p[2] - 0.15], [0.24, 0.62, 0.26]);
            let head = sd_box3([p[0], y - 1.98, p[2] + 0.05], [0.30, 0.25, 0.28]);
            let core_hole = p[0].hypot(y - 1.22).hypot(p[2] + 0.45) - 0.24;
            torso.max(-core_hole * 0.5).min(legs).min(arms).min(head) * 0.78
        }
        SubjectArchetype::ValkyrieHaloStatue => {
            let y = p[1] + 0.55;
            let robe = (p[0].hypot(p[2]) - (0.52 - y * 0.18).max(0.14)).max(y - 1.75).max(-y);
            let head = p[0].hypot(y - 1.95).hypot(p[2]) - 0.20;
            let halo = ((p[0].hypot(y - 2.02) - 0.62).abs() - 0.045).hypot(p[2] - 0.18) - 0.03;
            let wing = sd_box3([p[0].abs() - 0.88, y - 1.55 - p[0].abs() * 0.35, p[2] - 0.20], [0.72, 0.34, 0.04]);
            let spear = sd_capsule_y([p[0] - 0.62, y, p[2] + 0.15], 2.55, 0.035);
            smin_poly(robe, head, 0.10).min(halo).min(wing).min(spear) * 0.76
        }
        SubjectArchetype::ClockworkMechanicalOwl => {
            let y = p[1] - 0.55;
            // Outer astrolabe gear ring + counter-rotating inner gear + owl head/eyes
            let r1 = p[0].hypot(y);
            let teeth1 = 0.06 * (y.atan2(p[0] + 1e-6) * 16.0 + ts * 1.5).cos();
            let gear1 = ((r1 - 1.32 - teeth1).abs() - 0.11).hypot(p[2]) - 0.08;
            let teeth2 = 0.05 * (y.atan2(p[0] + 1e-6) * 12.0 - ts * 2.2).cos();
            let gear2 = ((r1 - 0.86 - teeth2).abs() - 0.09).hypot(p[2] + 0.08) - 0.07;
            let body = (p[0] * 1.15).hypot(y * 0.85).hypot(p[2] * 1.3) - 0.58;
            let eyes = ((p[0].abs() - 0.22).hypot(y - 0.22) - 0.14).hypot(p[2] + 0.42) - 0.05;
            gear1.min(gear2).min(body).min(eyes) * 0.75
        }
        SubjectArchetype::OutrunSupercarChase => {
            let sway = 0.28 * (ts * 1.3).sin();
            let x = p[0] - sway;
            let y = p[1] + 0.38;
            let z = p[2] - ((ts * 2.4) % 0.001); // centered ahead of FlyThrough or Orbit
            let chassis = sd_box3([x, y, z], [0.78, 0.16, 1.48]);
            let cabin = sd_box3([x, y - 0.24, z - 0.10], [0.56, 0.16, 0.68]);
            let spoiler = sd_box3([x, y - 0.28, z + 1.35], [0.76, 0.04, 0.14]);
            let wheels = ((y + 0.12).hypot(z.abs() - 0.92) - 0.22).max(x.abs() - 0.84);
            smin_poly(chassis, cabin, 0.08).min(spoiler).min(wheels) * 0.78
        }
        SubjectArchetype::StarfighterTrenchRun => {
            let bank = 0.35 * (ts * 1.4).sin();
            let (sb, cb) = bank.sin_cos();
            let sx = (p[0] - 0.25 * (ts * 1.1).cos()) * cb - (p[1] - 0.55) * sb;
            let sy = (p[0] - 0.25 * (ts * 1.1).cos()) * sb + (p[1] - 0.55) * cb;
            let fuselage = (sx.hypot(sy) - (0.18 - p[2] * 0.05).clamp(0.05, 0.24)).max(p[2].abs() - 1.15);
            // S-foil X-wings!
            let wing1 = sd_box3([sx, sy - sx.abs() * 0.28, p[2] + 0.2], [1.25, 0.03, 0.35]);
            let wing2 = sd_box3([sx, sy + sx.abs() * 0.28, p[2] + 0.2], [1.25, 0.03, 0.35]);
            // Canyon trench walls at |x| > 2.1
            let trench = (2.25 - p[0].abs()).max(p[1] - 1.85);
            fuselage.min(wing1).min(wing2).min(trench) * 0.76
        }
        SubjectArchetype::SteampunkAirshipFleet => {
            let bob = 0.14 * (ts * 1.1).sin();
            let x = p[0];
            let y = p[1] - 0.85 - bob;
            let z = p[2];
            // Ribbed cigar envelope + underslung gondola
            let ribs = 0.025 * (z.atan2(y + 1e-6) * 14.0).cos();
            let hull = (x * 0.42).hypot(y * 1.15).hypot(z * 1.15) - 0.78 + ribs;
            let gondola = sd_box3([x, y + 0.82, z], [0.62, 0.14, 0.18]);
            let fin = sd_box3([x + 1.45, y, z], [0.28, 0.45, 0.03]);
            hull.min(gondola).min(fin) * 0.78
        }
        SubjectArchetype::AbyssalSubmarineTrench => {
            let x = p[0];
            let y = p[1] - 0.45 - 0.10 * (ts * 0.9).sin();
            let z = p[2];
            let sub_hull = (x * 0.45).hypot(y).hypot(z) - 0.52;
            let sail = sd_box3([x - 0.15, y - 0.52, z], [0.24, 0.22, 0.10]);
            // Abyssal trench rock walls flanking left/right
            let rock = (2.15 - p[0].abs() - 0.35 * ridged_fbm(p[1], p[2])) * 0.65;
            sub_hull.min(sail).min(rock) * 0.78
        }
        SubjectArchetype::OrbitalSpaceElevator => {
            let r_xz = p[0].hypot(p[2]);
            let tether = r_xz - 0.14;
            let climber_y = ((ts * 0.85).sin()) * 1.15 + 0.55;
            let ring1 = sd_torus_xz([p[0], p[1] - climber_y, p[2]], 0.95, 0.13);
            let ring2 = sd_torus_xz([p[0], p[1] - 0.55, p[2]], 1.55, 0.08);
            tether.min(ring1).min(ring2) * 0.80
        }
        SubjectArchetype::NeonHoverbikeAlley => {
            let lean = 0.26 * (ts * 1.8).sin();
            let (sl, cl) = lean.sin_cos();
            let bx = (p[0] - lean * 0.8) * cl - (p[1] + 0.25) * sl;
            let by = (p[0] - lean * 0.8) * sl + (p[1] + 0.25) * cl;
            let bike = sd_box3([bx, by, p[2]], [0.18, 0.24, 0.85]);
            let w_front = (by.hypot(p[2] - 0.72) - 0.28).max(bx.abs() - 0.12);
            let w_rear = (by.hypot(p[2] + 0.72) - 0.28).max(bx.abs() - 0.12);
            // Glowing light-ribbon wall trailing behind!
            let ribbon = sd_box3([p[0] - (p[2] * 0.15 + ts * 1.8).sin() * 0.22, p[1] + 0.22, p[2] - 2.2], [0.025, 0.28, 1.8]);
            bike.min(w_front).min(w_rear).min(ribbon) * 0.78
        }
        SubjectArchetype::InfiniteBabelLibrary => {
            let y_rep = ((p[1] + 0.65).rem_euclid(1.25)) - 0.625;
            let r_hex = (p[0].abs() * 0.866 + p[2].abs() * 0.5).max(p[2].abs());
            let shaft = (1.65 - r_hex).max(-0.25); // hollow central hexagonal atrium!
            let slab = y_rep.abs() - 0.08;
            let gallery = (r_hex - 1.45).abs() - 0.35;
            let lantern = (p[0].hypot(y_rep).hypot(p[2])) - 0.16;
            gallery.max(-shaft).min(slab.max(1.25 - r_hex)).min(lantern) * 0.76
        }
        SubjectArchetype::DwarvenMoltenForge => {
            let y = p[1] + 0.65;
            let anvil_base = sd_box3([p[0], y - 0.38, p[2]], [0.62, 0.38, 0.38]);
            let anvil_top = sd_box3([p[0], y - 0.82, p[2]], [0.95, 0.16, 0.42]);
            let drop_h = 1.55 + 0.48 * (ts * 2.4).sin().abs();
            let hammer = sd_box3([p[0], y - drop_h, p[2]], [0.52, 0.28, 0.38]);
            let pillars = (p[0].abs() - 2.1).hypot(p[2].abs() - 1.2) - 0.28;
            anvil_base.min(anvil_top).min(hammer).min(pillars) * 0.78
        }
        SubjectArchetype::HimejiPagodaBlossoms => {
            let y = p[1] + 0.65;
            if y > 3.5 || p[0].abs() > 2.6 || p[2].abs() > 2.6 {
                return (y - 3.2).max(p[0].abs() - 2.3).max(p[2].abs() - 2.3);
            }
            // 5 stacked pagoda tiers with upturned curved eaves!
            let mut best = sd_capsule_y([p[0], y, p[2]], 2.95, 0.07);
            for tier in 0..5 {
                let ty = 0.42 + (tier as f32) * 0.50;
                let scale_w = 1.25 - (tier as f32) * 0.18;
                let r_sq = p[0].abs().max(p[2].abs());
                let curl = 0.10 * (r_sq / scale_w).powi(2);
                let roof = sd_box3([p[0], y - (ty + curl), p[2]], [scale_w, 0.055, scale_w]);
                let core = sd_box3([p[0], y - (ty - 0.18), p[2]], [scale_w * 0.68, 0.18, scale_w * 0.68]);
                best = best.min(roof).min(core);
            }
            best * 0.76
        }
        SubjectArchetype::TempestLighthouseBeam => {
            let y = p[1] + 0.65;
            let cliff = (p[0].hypot(p[2]) - (1.25 - y * 0.45) - 0.18 * ridged_fbm(p[0] * 2.0, p[2] * 2.0)).max(y - 0.72);
            let tower = (p[0].hypot(p[2]) - (0.36 - (y - 0.65).max(0.0) * 0.08).max(0.18)).max(y - 2.35).max(0.55 - y);
            let lantern = (p[0].hypot(p[2]) - 0.24).max((y - 2.52).abs() - 0.18);
            cliff.min(tower).min(lantern) * 0.78
        }
        SubjectArchetype::RomanColosseumNave => {
            let y = p[1] + 0.65;
            let r = p[0].hypot(p[2]);
            let wall = ((r - 2.05).abs() - 0.18).max(y - 2.25).max(-y);
            // Carve arched openings around perimeter across 3 stories!
            let ang_cell = ((p[2].atan2(p[0] + 1e-6) * 16.0 / PI).fract() - 0.5).abs();
            let story_y = (y / 0.72).fract();
            let arch_cut = if story_y > 0.18 && story_y < 0.82 && ang_cell < 0.28 {
                0.18
            } else {
                -1.0
            };
            wall.max(arch_cut) * 0.78
        }
        SubjectArchetype::ArtDecoUnderseaAtrium => {
            let y = p[1] + 0.65;
            let z_rep = ((p[2] + 1.0).rem_euclid(2.0)) - 1.0;
            let rib = ((p[0].abs() - 1.45).hypot(z_rep) - 0.14).max(y - 2.4);
            let arch = ((p[0].hypot(y - 1.55) - 1.45).abs() - 0.12).max(z_rep.abs() - 0.14).max(1.45 - y);
            let sunburst = ((p[0].hypot(y - 1.55) - 0.68).abs() - 0.05).hypot(p[2] - 1.2) - 0.04;
            rib.min(arch).min(sunburst) * 0.78
        }
        SubjectArchetype::BioluminescentMushroomGrove => {
            let y = p[1] + 0.65;
            let shrooms = [
                ([0.0f32, 1.55, 0.0], 0.95f32),
                ([-1.35, 1.05, 0.55], 0.62),
                ([1.28, 0.92, 0.45], 0.58),
            ];
            let mut best = 10.0f32;
            for &(c, rad) in &shrooms {
                let sx = p[0] - c[0] - 0.08 * (y * 2.0).sin();
                let sz = p[2] - c[2];
                let stem = (sx.hypot(sz) - rad * 0.16).max(y - c[1]).max(-y);
                let dy = y - c[1];
                let cap = ((sx.hypot(sz) / rad).hypot(dy / (rad * 0.48)) - 1.0) * rad * 0.5;
                let dome = cap.max(-dy - 0.08);
                best = best.min(smin_poly(stem, dome, 0.08));
            }
            best * 0.76
        }
        SubjectArchetype::MonumentCanyonArches => {
            let y = p[1] + 0.65;
            let strata = 0.04 * (y * 14.0).sin();
            // Natural Delicate-Arch stone bridge + flanking sandstone mesas
            let arch_torus = ((p[0].hypot((y - 0.85).max(0.0)) - 1.18).abs() - 0.24 + strata)
                .hypot(p[2]) - 0.22;
            let mesa_l = ((p[0] + 2.4).hypot(p[2] - 1.2) - (0.85 - y * 0.22) + strata).max(y - 1.85);
            let mesa_r = ((p[0] - 2.3).hypot(p[2] - 1.4) - (0.78 - y * 0.20) + strata).max(y - 1.65);
            arch_torus.max(-y).min(mesa_l).min(mesa_r) * 0.76
        }
        SubjectArchetype::GlacierIcebergLagoon => {
            let y = p[1] + 0.65;
            let mut best = 10.0f32;
            for &(cx, cz, w, h) in &[(-0.85f32, 0.2f32, 0.92f32, 1.65f32), (0.95, 0.45, 0.78, 1.35)] {
                let facet = 0.14 * ridged_fbm(p[0] * 2.2, p[2] * 2.2);
                let berg = sd_box3([p[0] - cx, y - h * 0.5, p[2] - cz], [w - y * 0.22 + facet, h * 0.5, w * 0.75]);
                best = best.min(berg);
            }
            best * 0.74
        }
        SubjectArchetype::BambooMistForest => {
            let gx = ((p[0] + 0.55).rem_euclid(1.10)) - 0.55;
            let gz = ((p[2] + 0.55).rem_euclid(1.10)) - 0.55;
            let cid = (p[0] / 1.10).floor() * 7.0 + (p[2] / 1.10).floor() * 13.0;
            let sway = 0.08 * (p[1] * 0.8 + ts * 1.4 + cid).sin();
            let node = 0.018 * fast_exp_neg(((p[1] * 3.5).fract() - 0.5).abs() * 18.0);
            ((gx - sway).hypot(gz) - (0.095 + node)) * 0.78
        }
        SubjectArchetype::CoralReefCaustics => {
            let y = p[1] + 0.65;
            let r = p[0].hypot(p[2]);
            let gyroid = ((p[0] * 5.5).sin() * (y * 5.5).cos() + (y * 5.5).sin() * (p[2] * 5.5).cos()).abs() - 0.28;
            let dome = (r.hypot(y - 0.65) - 1.38).max(gyroid * 0.18).max(-y);
            dome * 0.72
        }
        SubjectArchetype::SupercellTornadoFunnel => {
            let y = (p[1] + 0.65).clamp(0.0, 3.2);
            let sway_x = 0.28 * (y * 1.5 - ts * 2.6).sin();
            let sway_z = 0.22 * (y * 1.3 - ts * 2.2).cos();
            let funnel_r = 0.14 + 0.26 * y * y * 0.35 + 0.05 * (y * 9.0 - ts * 6.0).sin();
            (((p[0] - sway_x).hypot(p[2] - sway_z) - funnel_r).abs() - 0.08)
                .max(p[1] - 2.45)
                .max(-0.65 - p[1])
                * 0.68
        }
        SubjectArchetype::FerrofluidMagneticCrown => {
            let y = p[1] + 0.35;
            let r = p[0].hypot(p[2]);
            let ang = p[2].atan2(p[0] + 1e-6);
            let spikes = 0.42 * ((ang * 8.0 + ts * 1.6).cos() * (r * 4.5 - ts * 1.2).cos()).max(0.0)
                * fast_exp_neg(r * 0.85);
            let dome = p[0].hypot(y * 1.1).hypot(p[2]) - (0.92 + spikes);
            dome * 0.65
        }
        SubjectArchetype::TokamakFusionTorus => {
            let y = p[1] - 0.55;
            let r_xz = p[0].hypot(p[2]);
            let outer_shell = ((r_xz - 1.35).hypot(y) - 0.52).abs() - 0.05;
            // Cut front window open (`p[2] < -0.15`) to reveal glowing twisted plasma core inside!
            let cutaway = outer_shell.max(-p[2] - 0.15);
            let ang = p[2].atan2(p[0] + 1e-6);
            let plasma_r = 1.35 + 0.12 * (ang * 5.0 - ts * 4.0).cos();
            let plasma_y = y + 0.12 * (ang * 5.0 - ts * 4.0).sin();
            let plasma = (r_xz - plasma_r).hypot(plasma_y) - 0.18;
            cutaway.min(plasma) * 0.74
        }
        SubjectArchetype::ChladniCymaticPlate => {
            let y = p[1] + 0.25;
            if p[0].abs() > 2.2 || p[2].abs() > 2.2 {
                return sd_box3([p[0], y, p[2]], [1.95, 0.15, 1.95]);
            }
            let n_m = 3.0 + (ts * 0.35).sin();
            let m_m = 5.0 + (ts * 0.27).cos();
            let wave = (p[0] * n_m).cos() * (p[2] * m_m).cos() - (p[0] * m_m).cos() * (p[2] * n_m).cos();
            let ridge_h = 0.35 * fast_exp_neg(wave.abs() * 4.5);
            (y - ridge_h).abs() - 0.06
        }
        SubjectArchetype::AmigaChromeCheckers => {
            let bounce = (ts * 2.6).sin().abs() * 1.15;
            let sx = 0.65 * (ts * 0.9).cos();
            p[0].sub_assign_val(sx).hypot(p[1] - (0.15 + bounce)).hypot(p[2]) - 0.78
        }
        SubjectArchetype::RunicStandingStone => {
            let y = p[1] + 0.65;
            let taper = (0.48 - y * 0.09).max(0.16);
            let stone = sd_box3([p[0], y - 1.15, p[2]], [taper, 1.18, 0.20]);
            let hole = p[0].hypot(y - 1.68) - 0.16;
            let plinth = sd_torus_xz([p[0], y - 0.08, p[2]], 1.05, 0.10);
            stone.max(-hole).min(plinth) * 0.78
        }
        SubjectArchetype::Extruded3dLogoText => eval_extruded_banner_sdf(spec, p, ts),
        SubjectArchetype::MatrixCathedralCore => {
            let gx = ((p[0] + 0.95).rem_euclid(1.90)) - 0.95;
            let gz = ((p[2] + 0.95).rem_euclid(1.90)) - 0.95;
            let pillar = gx.abs().max(gz.abs()) - 0.24;
            let core_sph = p[0].hypot(p[1] - 0.65).hypot(p[2]) - 0.72;
            pillar.max(0.85 - p[0].hypot(p[2])).min(core_sph) * 0.78
        }
        SubjectArchetype::DysonSphereSwarm => {
            let q = [p[0], p[1] - 0.55, p[2]];
            let (s1, c1) = (ts * 0.45).sin_cos();
            let (s2, c2) = (ts * 0.31 + 0.8).sin_cos();
            let r1 = sd_torus_xz([q[0] * c1 - q[1] * s1, q[0] * s1 + q[1] * c1, q[2]], 1.48, 0.085);
            let r2 = sd_torus_xz([q[0], q[1] * c2 - q[2] * s2, q[1] * s2 + q[2] * c2], 1.18, 0.075);
            let r3 = sd_torus_xz([q[0] * c2 + q[2] * s2, q[1], -q[0] * s2 + q[2] * c2], 1.76, 0.065);
            let star = q[0].hypot(q[1]).hypot(q[2]) - 0.46;
            r1.min(r2).min(r3).min(star) * 0.80
        }
        SubjectArchetype::ONeillCylinderHabitat => {
            let (sr, cr) = (ts * 0.42).sin_cos();
            let y = p[1] - 0.55;
            let rx = p[0] * cr - y * sr;
            let ry = p[0] * sr + y * cr;
            let rad = rx.hypot(ry);
            let shell = ((rad - 1.12).abs() - 0.075).max(p[2].abs() - 1.55).max(-ry - 0.55);
            let ribs = (rad - 1.04).abs().max(((p[2] + 0.5).rem_euclid(0.75) - 0.375).abs() - 0.05).max(p[2].abs() - 1.55);
            let hub = rad.hypot(0.0) - 0.12;
            shell.min(ribs).min(hub.max(p[2].abs() - 1.75)) * 0.78
        }
        SubjectArchetype::RingworldHaloArch => {
            let (st, ct) = 0.62f32.sin_cos();
            let qx = p[0] * ct - (p[1] - 0.55) * st;
            let qy = p[0] * st + (p[1] - 0.55) * ct;
            let rr = qx.hypot(p[2]);
            let band = (rr - 1.72).abs() - 0.065;
            let wall = band.max(qy.abs() - 0.28);
            let rim = ((rr - 1.66).abs() - 0.04).max((qy.abs() - 0.28).abs() - 0.045);
            wall.min(rim) * 0.80
        }
        SubjectArchetype::StellarAstrolabeRings => {
            let q = [p[0], p[1] - 0.65, p[2]];
            let (s1, c1) = (ts * 0.55).sin_cos();
            let (s2, c2) = (ts * 0.37).sin_cos();
            let g1 = sd_torus_xz([q[0], q[1] * c1 - q[2] * s1, q[1] * s1 + q[2] * c1], 1.32, 0.06);
            let g2 = sd_torus_xz([q[0] * c2 - q[1] * s2, q[0] * s2 + q[1] * c2, q[2]], 0.98, 0.055);
            let axis = sd_capsule_y([p[0], p[1] + 0.65, p[2]], 2.55, 0.04);
            let core = q[0].hypot(q[1]).hypot(q[2]) - 0.28;
            g1.min(g2).min(axis).min(core) * 0.80
        }
        SubjectArchetype::WarpStargatePortal => {
            let y = p[1] - 0.68;
            let r = p[0].hypot(y);
            let ang = y.atan2(p[0] + 1e-6);
            let chev = 0.06 * ((ang * 9.0).cos().max(0.5) - 0.5) * 2.0;
            let ring = (r - (1.38 + chev)).hypot(p[2]) - 0.15;
            let puddle = (r - 1.24).max((p[2] - 0.04 * (r * 14.0 - ts * 4.5).sin()).abs() - 0.03);
            let ramp = sd_box3([p[0], p[1] + 0.52, p[2] + 0.45], [0.68, 0.12, 0.75]);
            ring.min(puddle).min(ramp) * 0.78
        }
        SubjectArchetype::SolarSailClipper => {
            let y = p[1] - 0.55;
            let dish = p[2] - 0.18 * (p[0] * p[0] + y * y) + 0.25;
            let diamond = ((p[0].abs() + y.abs()) - 1.75) * 0.7071;
            let sail = (dish.abs() - 0.03).max(diamond);
            let spars = ((p[0].abs().min(y.abs())) - 0.035).max(dish.abs() - 0.055).max(diamond);
            let pod = p[0].hypot(y).hypot((p[2] + 0.45) * 0.55) - 0.22;
            sail.min(spars).min(pod) * 0.78
        }
        SubjectArchetype::OrbitalDrydockShipyard => {
            let y = p[1] - 0.55;
            let zr = ((p[2] + 0.4).rem_euclid(0.80)) - 0.40;
            let arch = ((p[0].hypot(y) - 1.35).abs() - 0.075).max(zr.abs() - 0.08).max(p[2].abs() - 1.65).max(-y - 0.65);
            let spine = sd_box3([0.0, y - 1.35, p[2]], [0.16, 0.08, 1.75]).max(p[0].abs() - 0.18);
            let ship = sd_box3([p[0], y, p[2]], [0.34 - (p[2] * 0.08).max(-0.1), 0.22, 1.25]);
            arch.min(spine).min(ship) * 0.78
        }
        SubjectArchetype::PlanetaryDefenseCannon => {
            let y = p[1] + 0.65;
            let (sy, cy) = (0.35 * (ts * 0.55).sin()).sin_cos();
            let qx = p[0] * cy - p[2] * sy;
            let qz = p[0] * sy + p[2] * cy;
            let base = sd_box3([qx, y - 0.35, qz], [0.95, 0.35, 0.95]);
            let (se, ce) = 0.68f32.sin_cos();
            let by = (y - 0.85) * ce - qz * se;
            let bz = (y - 0.85) * se + qz * ce;
            let turret = sd_box3([qx, y - 0.82, qz + 0.1], [0.58, 0.28, 0.65]);
            let barrels = ((qx.abs() - 0.24).hypot(by) - 0.085).max((bz - 0.95).abs() - 1.05);
            base.min(turret).min(barrels) * 0.78
        }
        SubjectArchetype::MayanStepZiggurat => {
            let y = p[1] + 0.65;
            let mut best = 10.0f32;
            for k in 0..5 {
                let fk = k as f32;
                let w = 1.68 - fk * 0.28;
                best = best.min(sd_box3([p[0], y - (0.18 + fk * 0.34), p[2]], [w, 0.17, w]));
            }
            let temple = sd_box3([p[0], y - 1.96, p[2]], [0.38, 0.24, 0.38]);
            let stair_x = sd_box3([p[0], y - 0.88 - p[2].abs() * 0.0, p[2].abs() - 0.95 + y * 0.45], [0.26, 0.92, 0.22]).max(y - 1.75);
            best.min(temple).min(stair_x) * 0.78
        }
        SubjectArchetype::TajMahalOnionDome => {
            let y = p[1] + 0.65;
            let plinth = sd_box3([p[0], y - 0.52, p[2]], [1.12, 0.52, 1.12]);
            let ac_z = (p[0].hypot((y - 0.44).max(0.0)) - 0.38).max(p[2].abs() - 1.22).max(0.68 - p[2].abs());
            let ac_x = (p[2].hypot((y - 0.44).max(0.0)) - 0.38).max(p[0].abs() - 1.22).max(0.68 - p[0].abs());
            let base = plinth.max(-ac_z.min(ac_x));
            let dy = y - 1.50;
            let onion_r = (0.64 * (1.0 - (dy * 1.12).powi(2)).max(0.0).sqrt() + 0.12 * fast_exp_neg((dy + 0.55).max(0.0) * 2.6)).min(0.72);
            let dome = (p[0].hypot(p[2]) - onion_r).max(dy.abs() - 0.66);
            let finial = sd_capsule_y([p[0], y - 2.10, p[2]], 0.38, 0.032);
            let minarets = sd_capsule_y([p[0].abs() - 1.68, y, p[2].abs() - 1.68], 1.98, 0.095)
                .min((p[0].abs() - 1.68).hypot(y - 2.08).hypot(p[2].abs() - 1.68) - 0.145);
            base.min(dome).min(finial).min(minarets) * 0.78
        }
        SubjectArchetype::ParthenonDoricTemple => {
            let y = p[1] + 0.65;
            let stylo = sd_box3([p[0], y - 0.14, p[2]], [1.65, 0.14, 1.25]);
            let gx = ((p[0] + 0.275).rem_euclid(0.55)) - 0.275;
            let gz = ((p[2] + 0.275).rem_euclid(0.55)) - 0.275;
            let perim = (p[0].abs() - 1.42).abs().min((p[2].abs() - 1.02).abs());
            let cols = (gx.hypot(gz) - 0.105).max(perim - 0.14).max(p[0].abs() - 1.55).max(p[2].abs() - 1.15).max(y - 1.45).max(0.24 - y);
            let ped = (y - (2.02 - p[0].abs() * 0.34)).max(1.45 - y).max(p[0].abs() - 1.62).max(p[2].abs() - 1.22);
            stylo.min(cols).min(ped) * 0.78
        }
        SubjectArchetype::StonehengeTrilithonCircle => {
            let y = p[1] + 0.65;
            let r = p[0].hypot(p[2]);
            let ang = p[2].atan2(p[0] + 1e-6);
            let sec = ((ang + PI / 8.0).rem_euclid(PI / 4.0)) - PI / 8.0;
            let upright = sd_box3([r - 1.58, y - 0.68, r * sec.sin()], [0.16, 0.68, 0.20]);
            let lintel = ((r - 1.58).abs() - 0.18).max((y - 1.46).abs() - 0.12);
            let altar = sd_box3([p[0], y - 0.16, p[2]], [0.48, 0.16, 0.28]);
            upright.min(lintel).min(altar) * 0.78
        }
        SubjectArchetype::AngkorLotusTowers => {
            let y = p[1] + 0.65;
            let base = sd_box3([p[0], y - 0.28, p[2]], [1.65, 0.28, 1.65]);
            let c_rad = 0.42 * (1.0 - ((y - 0.5) * 0.48).clamp(0.0, 0.85)) + 0.05 * (y * 14.0).sin();
            let center_t = (p[0].hypot(p[2]) - c_rad).max(y - 2.35).max(0.45 - y);
            let ox = p[0].abs() - 1.12;
            let oz = p[2].abs() - 1.12;
            let s_rad = 0.28 * (1.0 - ((y - 0.4) * 0.58).clamp(0.0, 0.85)) + 0.04 * (y * 14.0).sin();
            let side_t = (ox.hypot(oz) - s_rad).max(y - 1.68).max(0.45 - y);
            base.min(center_t).min(side_t) * 0.76
        }
        SubjectArchetype::FloatingToriiLanternWalk => {
            let y = p[1] + 0.65;
            let zr = ((p[2] + 0.45).rem_euclid(0.90)) - 0.45;
            let z_lim = (p[2].abs() - 2.75).max(0.0);
            let pil = ((p[0].abs() - 0.88).hypot(zr) - 0.09).max(y - 1.75).max(-y);
            let top = sd_box3([p[0], y - (1.78 + 0.07 * p[0] * p[0]), zr], [1.22, 0.075, 0.10]);
            let mid = sd_box3([p[0], y - 1.44, zr], [0.98, 0.055, 0.08]);
            (pil.min(top).min(mid) + z_lim) * 0.78
        }
        SubjectArchetype::ByzantineChandelierBasilica => {
            let y = p[1] + 0.65;
            let piers = sd_box3([p[0].abs() - 1.35, y - 1.05, p[2].abs() - 1.35], [0.24, 1.05, 0.24]);
            let dome = ((p[0].hypot(y - 1.75).hypot(p[2]) - 1.55).abs() - 0.09).max(1.72 - y);
            let swing = 0.12 * (ts * 1.1).sin();
            let ring = sd_torus_xz([p[0] - swing, y - 0.95, p[2]], 0.68, 0.055);
            let chain = sd_capsule_y([p[0] - swing * 0.5, y - 0.95, p[2]], 1.45, 0.025);
            piers.min(dome).min(ring).min(chain) * 0.78
        }
        SubjectArchetype::SunkenAtlantisObelisks => {
            let y = p[1] + 0.65;
            let r1 = sd_torus_xz([p[0], y - 0.12, p[2]], 1.65, 0.12);
            let r2 = sd_torus_xz([p[0], y - 0.22, p[2]], 0.95, 0.10);
            let tap = (0.28 - y * 0.08).max(0.06);
            let center_ob = sd_box3([p[0], y - 1.15, p[2]], [tap, 1.15, tap]);
            let side_ob = sd_box3([p[0].abs() - 1.45, y - 0.68, p[2]], [(0.20 - y * 0.07).max(0.05), 0.68, 0.18]);
            r1.min(r2).min(center_ob).min(side_ob) * 0.78
        }
        SubjectArchetype::TrefoilTorusKnot => {
            let ang = p[2].atan2(p[0]) + ts * 0.45;
            let rxz = p[0].hypot(p[2]) - 0.96;
            let py = p[1] - 0.64;
            let u1 = 1.5 * ang;
            let u2 = u1 + PI;
            let d1 = (rxz - 0.38 * u1.cos()).hypot(py - 0.38 * u1.sin()) - 0.175;
            let d2 = (rxz - 0.38 * u2.cos()).hypot(py - 0.38 * u2.sin()) - 0.175;
            d1.min(d2) * 0.68
        }
        SubjectArchetype::DNAHelixDoubleStrand => {
            let y = p[1] - 0.55;
            if p[0].hypot(p[2]) > 1.65 || y.abs() > 2.25 {
                return (p[0].hypot(p[2]) - 1.45).max(y.abs() - 2.05);
            }
            let a = y * 2.2 - ts * 1.6;
            let (sa, ca) = a.sin_cos();
            let rx = p[0] * ca + p[2] * sa;
            let rz = -p[0] * sa + p[2] * ca;
            let s1 = (rx - 0.72).hypot(rz) - 0.14;
            let s2 = (rx + 0.72).hypot(rz) - 0.14;
            let yr = ((y + 0.20).rem_euclid(0.40)) - 0.20;
            let rung = (yr.hypot(rz) - 0.055).max(rx.abs() - 0.72);
            s1.min(s2).min(rung) * 0.74
        }
        SubjectArchetype::MobiusTwistedRibbon => {
            let (sr, cr) = (ts * 0.38).sin_cos();
            let x = p[0] * cr - p[2] * sr;
            let z = p[0] * sr + p[2] * cr;
            let y = p[1] - 0.62;
            let ang = z.atan2(x + 1e-6);
            let rr = x.hypot(z) - 1.28;
            let (sh, ch) = (ang * 0.5 + ts * 0.4).sin_cos();
            let u = rr * ch + y * sh;
            let v = -rr * sh + y * ch;
            (u.abs() - 0.44).max(v.abs() - 0.075) * 0.76
        }
        SubjectArchetype::SierpinskiTetrahedron => {
            let (sr, cr) = (ts * 0.35).sin_cos();
            let mut z = [
                (p[0] * cr - p[2] * sr) * 0.85,
                (p[1] - 0.65) * 0.85,
                (p[0] * sr + p[2] * cr) * 0.85,
            ];
            let r0 = z[0].hypot(z[1]).hypot(z[2]);
            if r0 > 2.2 {
                return (r0 - 1.8) / 0.85;
            }
            for _ in 0..4 {
                if z[0] + z[1] < 0.0 { let t = -z[1]; z[1] = -z[0]; z[0] = t; }
                if z[0] + z[2] < 0.0 { let t = -z[2]; z[2] = -z[0]; z[0] = t; }
                if z[1] + z[2] < 0.0 { let t = -z[2]; z[2] = -z[1]; z[1] = t; }
                z = [z[0] * 2.0 - 1.0, z[1] * 2.0 - 1.0, z[2] * 2.0 - 1.0];
            }
            ((z[0].hypot(z[1]).hypot(z[2]) - 1.25) * 0.0625) / 0.85
        }
        SubjectArchetype::ApollonianSpherePacking => {
            let (sr, cr) = (ts * 0.25).sin_cos();
            let q0 = [p[0] * cr - p[2] * sr, p[1] - 0.62, p[0] * sr + p[2] * cr];
            let bound = q0[0].hypot(q0[1]).hypot(q0[2]) - 1.48;
            if bound > 0.25 {
                return bound;
            }
            let mut q = q0;
            let mut scale = 1.0f32;
            for _ in 0..4 {
                q = [
                    2.0 * ((q[0] * 0.5 + 0.5).fract()) - 1.0,
                    2.0 * ((q[1] * 0.5 + 0.5).fract()) - 1.0,
                    2.0 * ((q[2] * 0.5 + 0.5).fract()) - 1.0,
                ];
                let r2 = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).max(0.18);
                let k = 1.35 / r2;
                q = [q[0] * k, q[1] * k, q[2] * k];
                scale *= k;
            }
            ((q[0].abs().min(q[1].abs()).min(q[2].abs()) - 0.12) / scale).max(bound) * 0.75
        }
        SubjectArchetype::CostaMinimalCathedral => {
            let (sr, cr) = (ts * 0.30).sin_cos();
            let q = [p[0] * cr - p[2] * sr, p[1] - 0.58, p[0] * sr + p[2] * cr];
            let box_b = sd_box3(q, [1.42, 1.32, 1.42]);
            if box_b > 0.25 {
                return box_b;
            }
            let sp = ((q[0] * 3.2).cos() + (q[1] * 3.2).cos() + (q[2] * 3.2).cos()).abs() - 0.26;
            box_b.max(sp * 0.24)
        }
        SubjectArchetype::BoySurfaceImmersion => {
            let (sr, cr) = (ts * 0.40).sin_cos();
            let x = p[0] * cr - p[2] * sr;
            let z = p[0] * sr + p[2] * cr;
            let y = p[1] - 0.62;
            let r = x.hypot(z);
            let ang = z.atan2(x + 1e-6);
            let lobe = 0.92 + 0.42 * (3.0 * ang).cos();
            let shell = ((r - lobe).hypot(y * 1.15 - 0.22 * (3.0 * ang).sin()) - 0.34).abs() - 0.065;
            shell * 0.74
        }
        SubjectArchetype::HyperbolicOctahedron120 => {
            let (sr, cr) = (ts * 0.36).sin_cos();
            let q = [p[0] * cr - p[2] * sr, p[1] - 0.62, p[0] * sr + p[2] * cr];
            let oct_out = (q[0].abs() + q[1].abs() + q[2].abs() - 1.85) * 0.57735;
            let carve = q[0].hypot(q[1]).min(q[1].hypot(q[2])).min(q[2].hypot(q[0])) - 0.52;
            let inner = (q[0].abs() + q[1].abs() + q[2].abs() - 0.85) * 0.57735;
            oct_out.max(-carve).min(inner) * 0.80
        }
        SubjectArchetype::QuantumDilutionChandelier => {
            let y = p[1] + 0.45;
            let r = p[0].hypot(p[2]);
            let mut plates = 10.0f32;
            for k in 0..4 {
                let fk = k as f32;
                let py = 0.35 + fk * 0.48;
                let pr = 0.48 + fk * 0.24;
                plates = plates.min((r - pr).max((y - py).abs() - 0.045));
            }
            let rods = ((p[0].abs() - 0.36).hypot(p[2].abs() - 0.36) - 0.035).max(y - 1.95).max(0.25 - y);
            let qpu = sd_box3([p[0], y - 0.14, p[2]], [0.22, 0.14, 0.22]);
            plates.min(rods).min(qpu) * 0.78
        }
        SubjectArchetype::SpiderWalkerMech => {
            let y = p[1] + 0.65;
            let bob = 0.08 * (ts * 3.0).sin();
            let dome = p[0].hypot((y - 0.95 - bob) * 1.4).hypot(p[2] * 0.9) - 0.68;
            let ang = p[2].atan2(p[0] + 1e-6);
            let sec = ((ang + PI / 6.0).rem_euclid(PI / 3.0)) - PI / 6.0;
            let rr = p[0].hypot(p[2]);
            let arch_y = 0.85 - ((rr - 1.05) * 1.25).powi(2);
            let legs = ((y - arch_y).hypot(rr * sec.sin()) - 0.085).max(rr - 1.78).max(0.45 - rr);
            dome.min(legs) * 0.76
        }
        SubjectArchetype::HolographicCityTable => {
            let y = p[1] + 0.65;
            let r = p[0].hypot(p[2]);
            let ped = (r - 1.65).max(y - 0.42).max(-y);
            let rim = sd_torus_xz([p[0], y - 0.44, p[2]], 1.62, 0.08);
            let gx = ((p[0] + 0.22).rem_euclid(0.44)) - 0.22;
            let gz = ((p[2] + 0.22).rem_euclid(0.44)) - 0.22;
            let h = 0.55 + 1.15 * hash21((p[0] / 0.44).floor(), (p[2] / 0.44).floor());
            let bld = sd_box3([gx, y - 0.45 - h * 0.5, gz], [0.13, h * 0.5, 0.13]).max(r - 1.38);
            ped.min(rim).min(bld) * 0.78
        }
        SubjectArchetype::ServerRackVault => {
            let y = p[1] + 0.65;
            let zr = ((p[2] + 0.55).rem_euclid(1.10)) - 0.55;
            let z_lim = (p[2].abs() - 2.8).max(0.0);
            let racks = sd_box3([p[0].abs() - 1.25, y - 1.15, zr], [0.38, 1.15, 0.42]);
            let bridge = sd_box3([p[0], y - 2.35, zr], [1.45, 0.08, 0.14]);
            (racks.min(bridge) + z_lim) * 0.78
        }
        SubjectArchetype::ParticleColliderDetector => {
            let y = p[1] - 0.65;
            let r = p[0].hypot(y);
            let ang = y.atan2(p[0] + 1e-6);
            let wheel1 = ((r - 1.48).abs() - 0.22).max((p[2].abs() - 0.75).abs() - 0.12);
            let spokes = ((r * ((ang * 4.0).sin())).abs() - 0.065).max(r - 1.48).max((p[2].abs() - 0.75).abs() - 0.09);
            let pipe = (r - 0.14).max(p[2].abs() - 1.95);
            wheel1.min(spokes).min(pipe) * 0.78
        }
        SubjectArchetype::CyberSamuraiKatana => {
            let (sa, ca) = 0.25f32.sin_cos();
            let y0 = p[1] + 0.65;
            let x = p[0] * ca - (y0 - 1.1) * sa;
            let y = p[0] * sa + (y0 - 1.1) * ca;
            let curve = 0.08 * y * y;
            let blade = sd_box3([x - curve, y + 0.15, p[2]], [0.09, 1.18, 0.024]);
            let tsuba = (x - curve).hypot(p[2]).max((y - 1.05).abs() - 0.035) - 0.24;
            let hilt = sd_capsule_y([x - 0.09, y - 1.05, p[2]], 0.58, 0.055);
            let rock = sd_box3([p[0], y0 - 0.24, p[2]], [0.85, 0.24, 0.65]);
            blade.min(tsuba.max((y - 1.05).abs() - 0.04)).min(hilt).min(rock) * 0.78
        }
        SubjectArchetype::DroneSwarmHexGrid => {
            let mut best = 10.0f32;
            let offsets = [[0.0f32, 0.85, 0.0], [-1.35, 1.15, 0.55], [1.35, 0.65, 0.45]];
            for (k, c) in offsets.iter().enumerate() {
                let qx = p[0] - c[0];
                let qy = p[1] - c[1] - 0.10 * (ts * 2.2 + k as f32).sin();
                let qz = p[2] - c[2];
                let body = sd_box3([qx, qy, qz], [0.22, 0.08, 0.28]);
                let rot = sd_torus_xz([qx.abs() - 0.36, qy - 0.04, qz.abs() - 0.36], 0.18, 0.03);
                best = best.min(body.min(rot));
            }
            best * 0.78
        }
        SubjectArchetype::NeuralSynapseNetwork => {
            let q = [p[0], p[1] - 0.62, p[2]];
            let r = q[0].hypot(q[1]).hypot(q[2]).max(1e-4);
            let soma = r - (0.52 + 0.06 * (q[0] * 6.0 + ts * 2.0).sin() * (q[1] * 6.0).cos());
            let mut axons = 10.0f32;
            let dirs = [
                [0.707f32, 0.707, 0.0],
                [-0.707, 0.55, 0.44],
                [0.45, -0.65, 0.61],
                [-0.38, -0.52, -0.76],
            ];
            for d in &dirs {
                let proj = (q[0] * d[0] + q[1] * d[1] + q[2] * d[2]).clamp(0.0, 1.95);
                let perp = (q[0] - d[0] * proj).hypot(q[1] - d[1] * proj).hypot(q[2] - d[2] * proj);
                axons = axons.min(perp - (0.095 - proj * 0.032).max(0.025));
            }
            smin_poly(soma, axons, 0.18) * 0.78
        }
        SubjectArchetype::KrakenTentacleMaelstrom => {
            let y = (p[1] + 0.65).clamp(0.0, 2.6);
            let mut best = 10.0f32;
            for k in 0..6 {
                let a = (k as f32) * (PI / 3.0) + y * 0.45 + 0.25 * (ts * 1.8 + k as f32).sin();
                let rad = 1.28 - y * 0.22 + 0.18 * (y * 2.6 - ts * 2.2).sin();
                let tx = a.cos() * rad;
                let tz = a.sin() * rad;
                best = best.min(((p[0] - tx).hypot(p[2] - tz) - (0.20 - y * 0.055).max(0.035)).max(p[1] - 1.85));
            }
            best * 0.74
        }
        SubjectArchetype::ExcaliburSwordInStone => {
            let y = p[1] + 0.65;
            let stone = (p[0].hypot(p[2]) - (0.95 - y * 0.35) + 0.08 * (p[0] * 5.0).sin()).max(y - 0.82).max(-y);
            let blade = sd_box3([p[0], y - 1.35, p[2]], [0.11, 0.72, 0.028]);
            let guard = sd_box3([p[0], y - 1.98, p[2]], [0.46, 0.045, 0.065]);
            let grip = sd_capsule_y([p[0], y - 1.98, p[2]], 0.46, 0.048);
            let pommel = p[0].hypot(y - 2.48).hypot(p[2]) - 0.095;
            stone.min(blade).min(guard).min(grip).min(pommel) * 0.78
        }
        SubjectArchetype::DraconicSkullThrone => {
            let y = p[1] + 0.65;
            let dais = sd_box3([p[0], y - 0.18, p[2]], [1.35, 0.18, 1.15]);
            let seat = sd_box3([p[0], y - 0.62, p[2]], [0.68, 0.32, 0.55]);
            let back = sd_box3([p[0], y - 1.45, p[2] - 0.42], [0.58 - (y - 1.45).max(0.0) * 0.25, 0.88, 0.12]);
            let horns = sd_capsule_y([p[0].abs() - 0.72 - (y - 1.5).max(0.0) * 0.35, y - 1.35, p[2] - 0.35], 1.05, 0.075);
            dais.min(seat).min(back).min(horns) * 0.78
        }
        SubjectArchetype::FloatingGrimoireAltar => {
            let y = p[1] + 0.65;
            let ped = (p[0].hypot(p[2]) - (0.48 - y * 0.10).max(0.28)).max(y - 0.92).max(-y);
            let hover_y = y - (1.42 + 0.12 * (ts * 1.8).sin());
            let wing_y = hover_y - p[0].abs() * 0.24 + 0.04 * (p[0].abs() * 5.0).sin();
            let book = sd_box3([p[0].abs() - 0.46, wing_y, p[2]], [0.44, 0.06, 0.58]);
            let orb = p[0].hypot(hover_y - 0.48).hypot(p[2]) - 0.18;
            ped.min(book).min(orb) * 0.78
        }
        SubjectArchetype::CrownedLichPhylactery => {
            let y = p[1] - 0.65;
            let (sr, cr) = (ts * 0.55).sin_cos();
            let qx = p[0] * cr - p[2] * sr;
            let qz = p[0] * sr + p[2] * cr;
            let gem = (qx.abs() + (y * 0.65).abs() + qz.abs() - 0.72) * 0.57735;
            let r = qx.hypot(qz);
            let ang = qz.atan2(qx + 1e-6);
            let spikes = 0.24 * ((ang * 8.0).cos().max(0.0));
            let crown = ((r - 1.15).abs() - 0.075).max((y - 0.35).abs() - (0.16 + spikes));
            gem.min(crown) * 0.78
        }
        SubjectArchetype::GargoyleBellTower => {
            let y = p[1] + 0.65;
            let cols = sd_box3([p[0].abs() - 0.82, y - 1.05, p[2].abs() - 0.82], [0.16, 1.05, 0.16]);
            let roof = ((p[0].abs().max(p[2].abs())) - (1.15 - (y - 2.05).max(0.0) * 1.15)).max(2.05 - y).max(y - 3.05);
            let sw = 0.28 * (ts * 2.0).sin();
            let bx = p[0] - sw * (1.85 - y).max(0.0);
            let bell_r = 0.26 + 0.22 * (1.45 - y).clamp(0.0, 0.6);
            let bell = ((bx.hypot(p[2]) - bell_r).abs() - 0.06).max(y - 1.75).max(1.05 - y);
            cols.min(roof).min(bell) * 0.78
        }
        SubjectArchetype::AlchemistAlembicLab => {
            let y = p[1] + 0.65;
            let bulb = (p[0] + 0.65).hypot(y - 0.72).hypot(p[2]) - 0.56;
            let neck = ((p[0] + 0.65).hypot(p[2]) - 0.14).max(y - 1.65).max(1.1 - y);
            let coil_ang = y * 9.0 - ts * 3.0;
            let coil = ((p[0] - 0.75 - 0.28 * coil_ang.cos()).hypot(p[2] - 0.28 * coil_ang.sin()) - 0.075).max(y - 1.65).max(0.25 - y);
            let bridge = ((y - 1.62).hypot(p[2]) - 0.08).max((p[0] - 0.05).abs() - 0.75);
            bulb.min(neck).min(coil).min(bridge) * 0.78
        }
        SubjectArchetype::WorldSerpentOuroboros => {
            let y = p[1] - 0.68;
            let r = p[0].hypot(y);
            let ang = y.atan2(p[0] + 1e-6) - ts * 0.55;
            let scales = 0.04 * (ang * 24.0).cos();
            let thick = 0.18 + 0.06 * (ang * 0.5).cos().abs() + scales;
            let ring = (r - 1.32).hypot(p[2]) - thick;
            let core = (p[0].abs() + y.abs() + p[2].abs() - 0.52) * 0.57735;
            ring.min(core) * 0.78
        }
        SubjectArchetype::BulletShinkansenViaduct => {
            let y = p[1] + 0.65;
            let guide = sd_box3([0.0, y - 0.58, p[2]], [6.0, 0.09, 0.34]);
            let pylons = sd_box3([((p[0] + 0.9).rem_euclid(1.8)) - 0.9, y - 0.28, p[2]], [0.15, 0.28, 0.26]);
            let tx = p[0] + 0.35 * (ts * 1.4).sin();
            let nose_taper = (1.0 - ((tx - 0.85).max(0.0) * 0.55)).clamp(0.18, 1.0);
            let body = sd_box3([tx, y - 0.88, p[2]], [1.75, 0.20 * nose_taper, 0.24 * nose_taper]);
            guide.min(pylons).min(body) * 0.78
        }
        SubjectArchetype::BiplaneBarnstormerCanyon => {
            let (sb, cb) = (0.32 * (ts * 1.3).sin()).sin_cos();
            let x = p[0] * cb - (p[1] - 0.75) * sb;
            let y = p[0] * sb + (p[1] - 0.75) * cb;
            let fus = (x.hypot(y) - (0.20 - p[2] * 0.06).clamp(0.06, 0.22)).max(p[2].abs() - 1.15);
            let w_top = sd_box3([x, y - 0.32, p[2] + 0.15], [1.45, 0.035, 0.26]);
            let w_bot = sd_box3([x, y + 0.14, p[2] + 0.15], [1.35, 0.035, 0.26]);
            let prop = (x.hypot(y) - 0.48).max((p[2] + 1.20).abs() - 0.025);
            fus.min(w_top).min(w_bot).min(prop) * 0.78
        }
        SubjectArchetype::ArmoredHovertank => {
            let y = p[1] + 0.35 - 0.07 * (ts * 2.2).sin();
            let hull = sd_box3([p[0], y, p[2]], [0.92, 0.20, 1.35]);
            let pods = sd_box3([p[0].abs() - 1.05, y + 0.05, p[2].abs() - 0.85], [0.22, 0.14, 0.42]);
            let tur = sd_box3([p[0], y - 0.32, p[2] - 0.15], [0.54, 0.16, 0.62]);
            let gun = (p[0].hypot(y - 0.34) - 0.075).max((p[2] + 1.05).abs() - 0.75);
            hull.min(pods).min(tur).min(gun) * 0.78
        }
        SubjectArchetype::LunarLanderTouchdown => {
            let y = p[1] + 0.65;
            let desc = sd_box3([p[0], y - 0.72, p[2]], [0.68, 0.24, 0.68]);
            let asc = (p[0].hypot(y - 1.28).hypot(p[2]) - 0.52).max(sd_box3([p[0], y - 1.28, p[2]], [0.48, 0.42, 0.48]));
            let lx = p[0].abs() - (0.62 + (0.72 - y).max(0.0) * 0.85);
            let lz = p[2].abs() - (0.62 + (0.72 - y).max(0.0) * 0.85);
            let legs = (lx.hypot(lz) - 0.055).max(y - 0.75).max(-y);
            let pads = sd_torus_xz([p[0].abs() - 1.22, y - 0.04, p[2].abs() - 1.22], 0.16, 0.04);
            desc.min(asc).min(legs).min(pads) * 0.78
        }
        SubjectArchetype::DeepSpaceProbeDish => {
            let (sr, cr) = (ts * 0.35).sin_cos();
            let x = p[0] * cr - p[2] * sr;
            let z = p[0] * sr + p[2] * cr;
            let y = p[1] - 0.62;
            let r = x.hypot(y);
            let dish = ((z + 0.28 * r * r).abs() - 0.04).max(r - 1.25);
            let bus = sd_box3([x, y, z - 0.45], [0.34, 0.34, 0.28]);
            let boom = (y.hypot(z - 0.45) - 0.045).max((x - 1.1).abs() - 1.1);
            let feed = (r - 0.06).max((z + 0.35).abs() - 0.38);
            dish.min(bus).min(boom).min(feed) * 0.78
        }
        SubjectArchetype::MonowheelCyberRacer => {
            let (sl, cl) = (0.24 * (ts * 1.7).sin()).sin_cos();
            let x = p[0] * cl - (p[1] - 0.58) * sl;
            let y = p[0] * sl + (p[1] - 0.58) * cl;
            let wheel = (y.hypot(p[2]) - 1.18).hypot(x) - 0.16;
            let inner = (y.hypot(p[2]) - 0.92).hypot(x) - 0.07;
            let seat = sd_box3([x, y + 0.15, p[2]], [0.24, 0.32, 0.45]);
            wheel.min(inner).min(seat) * 0.78
        }
        SubjectArchetype::VikingLongshipFjord => {
            let y = p[1] + 0.45 + 0.08 * (ts * 1.8).sin();
            let taper = (1.0 - (p[0] / 1.65).powi(2)).max(0.05);
            let hull = ((p[2].abs() - 0.44 * taper).max(y - 0.24).max(-0.28 - y)).max(p[0].abs() - 1.62);
            let prow = ((p[0].abs() - 1.55 - (y - 0.2).max(0.0) * 0.18).hypot(p[2]) - 0.085).max(y - 1.05).max(0.1 - y);
            let mast = sd_capsule_y([p[0], y, p[2]], 1.75, 0.05);
            let sail = sd_box3([p[0] - 0.14 * (1.0 - ((y - 0.95) * 1.4).powi(2).min(1.0)), y - 0.98, p[2]], [0.035, 0.52, 0.62]);
            hull.min(prow).min(mast).min(sail) * 0.76
        }
        SubjectArchetype::GyroscopeTurbineCore => {
            let q = [p[0], p[1] - 0.65, p[2]];
            let r = q[0].hypot(q[1]);
            let ang = q[1].atan2(q[0] + 1e-6) + ts * 2.8;
            let shroud = ((r - 1.38).abs() - 0.11).max(q[2].abs() - 0.48);
            let blades = (((ang * 12.0).sin() * r * 0.25).abs() - 0.038).max(r - 1.28).max(0.28 - r).max(q[2].abs() - 0.22);
            let shaft = (r - 0.26).max(q[2].abs() - 0.92);
            shroud.min(blades).min(shaft) * 0.78
        }
        SubjectArchetype::BasaltHexagonColumns => {
            let y = p[1] + 0.65;
            if p[0].abs() > 2.4 || p[2].abs() > 2.2 || y > 2.4 {
                return (p[0].abs() - 2.1).max(p[2].abs() - 1.9).max(y - 2.1);
            }
            let gx = ((p[0] + 0.26).rem_euclid(0.52)) - 0.26;
            let gz = ((p[2] + 0.26).rem_euclid(0.52)) - 0.26;
            let cid = hash21((p[0] / 0.52).floor(), (p[2] / 0.52).floor());
            let h = 0.35 + 1.45 * cid * (1.2 - 0.35 * p[0].hypot(p[2])).clamp(0.15, 1.1);
            let hex = (gx.abs() * 0.866 + gz.abs() * 0.5).max(gz.abs()) - 0.21;
            hex.max(y - h).max(-y) * 0.75
        }
        SubjectArchetype::DesertSandwormDunes => {
            let y = p[1] + 0.65;
            let sway = 0.22 * (y * 1.4 - ts * 1.8).sin();
            let rad = 0.68 - y * 0.10 + 0.05 * (y * 16.0).sin();
            let worm = ((p[0] - sway).hypot(p[2] + y * 0.18) - rad).max(y - 2.15).max(-y);
            let maw = (p[0] - sway).hypot(p[2] + 2.05 * 0.18).max(1.85 - y) - 0.44;
            worm.max(-maw) * 0.76
        }
        SubjectArchetype::GeyserHotSpringTerrace => {
            let y = p[1] + 0.65;
            let r = p[0].hypot(p[2]);
            let terrace = ((r - 1.45).max(y - 0.24)).min((r - 0.95).max(y - 0.48));
            let surge = 1.45 + 0.65 * (ts * 2.4).sin().abs();
            let jet_r = 0.14 + y * 0.08 + 0.05 * (y * 9.0 - ts * 7.0).sin();
            let jet = (r - jet_r).max(y - surge).max(-y);
            terrace.min(jet) * 0.74
        }
        SubjectArchetype::MeteorCraterImpact => {
            let y = p[1] + 0.65;
            let r = p[0].hypot(p[2]);
            let rim = sd_torus_xz([p[0], y - 0.22, p[2]], 1.55, 0.26);
            let hover = 0.95 + 0.14 * (ts * 2.1).sin();
            let rock = p[0].hypot(y - hover).hypot(p[2]) - (0.52 + 0.08 * (p[0] * 5.0 + ts).sin() * (p[2] * 5.0).cos());
            let _ = r;
            rim.min(rock) * 0.76
        }
        SubjectArchetype::IceCrystalSnowflake3d => {
            let (sr, cr) = (ts * 0.38).sin_cos();
            let x = p[0] * cr - p[2] * sr;
            let z = p[0] * sr + p[2] * cr;
            let y = p[1] - 0.68;
            let r = x.hypot(y);
            let ang = y.atan2(x + 1e-6);
            let sec = ((ang + PI / 6.0).rem_euclid(PI / 3.0)) - PI / 6.0;
            let u = r * sec.cos();
            let v = (r * sec.sin()).abs();
            let arm = (v - 0.075).max(u - 1.52);
            let barb = (((v - (u - 0.55)).abs().min((v - (u - 0.98)).abs())) * 0.7071 - 0.055).max(v - 0.45).max(u - 1.45);
            arm.min(barb).max(z.abs() - 0.085) * 0.78
        }
        SubjectArchetype::ZenBonsaiMoonGate => {
            let y = p[1] + 0.65;
            let wall = sd_box3([p[0], y - 1.15, p[2] - 0.35], [1.95, 1.15, 0.14]);
            let hole = p[0].hypot(y - 1.15) - 0.92;
            let gate = wall.max(-hole);
            let trunk = sd_capsule_y([p[0] + 0.22 * (y * 2.2).sin(), y, p[2] + 0.15], 1.12, 0.09);
            let canopy = (p[0] - 0.18).hypot((y - 1.22) * 1.5).hypot(p[2] + 0.15) - 0.48;
            gate.min(smin_poly(trunk, canopy, 0.12)) * 0.78
        }
        SubjectArchetype::RedwoodCanopyCathedral => {
            let y = p[1] + 0.65;
            let mut best = 10.0f32;
            let pos = [[-1.15f32, 0.15], [1.15, -0.10], [0.0, 1.25]];
            for (k, c) in pos.iter().enumerate() {
                let r = (p[0] - c[0]).hypot(p[2] - c[1]);
                let bark = 0.03 * ((p[2] - c[1]).atan2(p[0] - c[0] + 1e-6) * 12.0).cos();
                let rad = 0.36 + 0.18 * fast_exp_neg(y * 1.8) + bark - k as f32 * 0.02;
                best = best.min((r - rad).max(y - 3.2).max(-y));
            }
            let arch_cut = p[0].hypot((y - 0.35).max(0.0)) - 0.42;
            best.max(-arch_cut.max(y - 0.85)) * 0.78
        }
        SubjectArchetype::SubterraneanLavaTube => {
            let y = p[1] + 0.65;
            let rough = 0.14 * (p[2] * 2.2 + p[0] * 1.7).sin() * (y * 2.6).cos();
            let arch = ((p[0].hypot(y - 0.85) - (1.58 + rough)).abs() - 0.24).max(p[2].abs() - 2.6).max(0.1 - y);
            let banks = sd_box3([p[0].abs() - 1.15, y - 0.14, p[2]], [0.55, 0.14, 2.5]);
            arch.min(banks) * 0.76
        }
        SubjectArchetype::PlasmaGlobeFilaments => {
            let y = p[1] + 0.65;
            let q = [p[0], y - 1.25, p[2]];
            let r = q[0].hypot(q[1]).hypot(q[2]);
            let base = (p[0].hypot(p[2]) - (0.72 - y * 0.25).max(0.42)).max(y - 0.42).max(-y);
            let core = r - 0.24;
            let mut arcs = 10.0f32;
            let dirs = [[0.8f32, 0.6, 0.0], [-0.75, 0.55, 0.36], [0.2, 0.85, -0.5], [-0.3, 0.65, -0.7]];
            for (k, d) in dirs.iter().enumerate() {
                let pr = (q[0] * d[0] + q[1] * d[1] + q[2] * d[2]).clamp(0.0, 1.15);
                let wig = 0.10 * (pr * 8.0 - ts * 5.0 + k as f32 * 2.0).sin();
                let perp = (q[0] - d[0] * pr + wig).hypot(q[1] - d[1] * pr).hypot(q[2] - d[2] * pr - wig);
                arcs = arcs.min(perp - 0.055);
            }
            let glass = (r - 1.18).abs() - 0.03;
            base.min(core).min(arcs).min(glass.max(q[2] + 0.15)) * 0.78
        }
        SubjectArchetype::SynthEqualizerCity => {
            let y = p[1] + 0.65;
            if p[0].abs() > 2.3 || p[2].abs() > 1.5 || y > 2.6 {
                return (p[0].abs() - 2.0).max(p[2].abs() - 1.2).max(y - 2.3);
            }
            let gx = ((p[0] + 0.225).rem_euclid(0.45)) - 0.225;
            let gz = ((p[2] + 0.225).rem_euclid(0.45)) - 0.225;
            let ix = (p[0] / 0.45).floor();
            let iz = (p[2] / 0.45).floor();
            let beat = 0.5 + 0.5 * (ts * 4.2 + ix * 0.85 + iz * 1.3).sin();
            let h = 0.28 + 1.65 * beat * fast_exp_neg(iz.abs() * 0.35);
            sd_box3([gx, y - h * 0.5, gz], [0.16, h * 0.5, 0.16]) * 0.78
        }
        SubjectArchetype::VinylTurntableStylus => {
            let y = p[1] + 0.55;
            let deck = sd_box3([p[0], y - 0.12, p[2]], [1.85, 0.12, 1.48]);
            let r = (p[0] + 0.22).hypot(p[2]);
            let grooves = 0.012 * (r * 38.0 - ts * 4.0).sin();
            let disc = (r - 1.18).max((y - 0.28 - grooves).abs() - 0.04);
            let spindle = (r - 0.05).max(y - 0.46).max(0.24 - y);
            let arm = sd_box3([p[0] - 1.15, y - 0.42, p[2] + 0.05], [0.045, 0.045, 0.88]);
            deck.min(disc).min(spindle).min(arm) * 0.78
        }
        SubjectArchetype::ArcadeCabinetShrine => {
            let y = p[1] + 0.65;
            let (sr, cr) = (0.35 * (ts * 0.55).sin()).sin_cos();
            let x = p[0] * cr - p[2] * sr;
            let z = p[0] * sr + p[2] * cr;
            let base = sd_box3([x, y - 1.05, z], [0.68, 1.05, 0.62]);
            let screen_cut = sd_box3([x, y - 1.38, z + 0.58], [0.52, 0.36, 0.18]);
            let marquee = sd_box3([x, y - 1.98, z + 0.12], [0.70, 0.16, 0.68]);
            let deck = sd_box3([x, y - 0.92, z + 0.45], [0.68, 0.09, 0.32]);
            base.max(-screen_cut).min(marquee).min(deck) * 0.78
        }
        SubjectArchetype::RubiksHypercubePuzzle => {
            let (sr, cr) = (ts * 0.42).sin_cos();
            let mut q = [p[0] * cr - p[2] * sr, p[1] - 0.68, p[0] * sr + p[2] * cr];
            if q[1] > 0.28 {
                let (st, ct) = (ts * 1.4).sin_cos();
                let nx = q[0] * ct - q[2] * st;
                let nz = q[0] * st + q[2] * ct;
                q[0] = nx;
                q[2] = nz;
            }
            let outer = sd_box3(q, [0.98, 0.98, 0.98]);
            let seam_x = (q[0].abs() - 0.33).abs();
            let seam_y = (q[1].abs() - 0.33).abs();
            let seam_z = (q[2].abs() - 0.33).abs();
            let groove = 0.045 - seam_x.min(seam_y).min(seam_z);
            outer.max(groove * 0.65) * 0.80
        }
        SubjectArchetype::ChessKingCheckmate => {
            let y = p[1] + 0.65;
            let mut best = 10.0f32;
            for side in [-0.72f32, 0.72] {
                let r = (p[0] - side).hypot(p[2]);
                let prof = 0.46 * fast_exp_neg(y * 1.25) + 0.14 + 0.07 * fast_exp_neg(((y - 1.35) * 8.0).powi(2));
                let body = (r - prof).max(y - 1.75).max(-y);
                let cross_v = sd_box3([p[0] - side, y - 1.98, p[2]], [0.06, 0.24, 0.06]);
                let cross_h = sd_box3([p[0] - side, y - 2.02, p[2]], [0.18, 0.055, 0.06]);
                best = best.min(body.min(if side < 0.0 { cross_v.min(cross_h) } else { (p[0] - side).hypot(y - 1.92).hypot(p[2]) - 0.14 }));
            }
            best * 0.76
        }
        SubjectArchetype::HourglassChronosSand => {
            let y = p[1] - 0.58;
            let r = p[0].hypot(p[2]);
            let bulb_r = 0.10 + 0.68 * (y.abs() * 1.15).powi(2).min(1.0);
            let glass = ((r - bulb_r).abs() - 0.045).max(y.abs() - 1.15);
            let caps = sd_box3([p[0], y.abs() - 1.20, p[2]], [0.92, 0.075, 0.92]);
            let posts = ((p[0].abs() - 0.76).hypot(p[2].abs() - 0.76) - 0.055).max(y.abs() - 1.20);
            let stream = (r - 0.045).max(y - 0.15).max(-1.05 - y);
            glass.min(caps).min(posts).min(stream) * 0.78
        }
        SubjectArchetype::SovereignCrownReliquary => {
            let y = p[1] + 0.65;
            let plinth = sd_box3([p[0], y - 0.18, p[2]], [1.15, 0.18, 1.15]);
            let (sr, cr) = (ts * 0.45).sin_cos();
            let qx = p[0] * cr - p[2] * sr;
            let qz = p[0] * sr + p[2] * cr;
            let cy = y - (0.95 + 0.10 * (ts * 1.6).sin());
            let r = qx.hypot(qz);
            let ang = qz.atan2(qx + 1e-6);
            let pts = 0.34 * (ang * 8.0).cos().max(0.0);
            let band = ((r - (0.92 + cy * 0.18)).abs() - 0.075).max(cy.abs() - (0.24 + pts));
            let jewel = qx.hypot(cy - 0.25).hypot(qz) - 0.24;
            plinth.min(band).min(jewel) * 0.78
        }
        _ => 10.0,
    }
}

trait FloatSubHelper {
    fn sub_assign_val(self, rhs: f32) -> f32;
}
impl FloatSubHelper for f32 {
    #[inline(always)]
    fn sub_assign_val(self, rhs: f32) -> f32 {
        self - rhs
    }
}

#[inline]
fn estimate_subject_normal(spec: &PromptSceneSpec, p: [f32; 3], ts: f32) -> [f32; 3] {
    let e = 0.0055;
    let d0 = eval_composite_sdf(spec, p, ts);
    norm3([
        eval_composite_sdf(spec, [p[0] + e, p[1], p[2]], ts) - d0,
        eval_composite_sdf(spec, [p[0], p[1] + e, p[2]], ts) - d0,
        eval_composite_sdf(spec, [p[0], p[1], p[2] + e], ts) - d0,
    ])
}

#[inline]
fn eval_ground_plane(spec: &PromptSceneSpec, ro: [f32; 3], rd: [f32; 3], ts: f32) -> [f32; 3] {
    let plane_y = -0.65f32;
    let tp = (plane_y - ro[1]) / rd[1].min(-1e-4);
    if tp <= 0.0 || tp > 30.0 {
        return spec.bg_rgb;
    }
    let wx = ro[0] + rd[0] * tp;
    let wz = ro[2] + rd[2] * tp;
    let fog = fast_exp_neg(tp * spec.fog_density.max(0.05));
    let sky = eval_sky_backdrop(spec, [rd[0], rd[1].abs(), rd[2]], 0.0, 0.25, ts);

    // Cast soft shadow from 3D subject onto ground plane!
    let g_shd = if spec.soft_shadows_ao && !spec.archetype.is_pure_2d_or_analytic() {
        calc_soft_shadow(
            spec,
            [wx, plane_y + 0.02, wz],
            norm3([0.55, 0.78, -0.32]),
            ts,
        )
    } else {
        1.0
    };

    let mut g_col = match spec.ground {
        GroundLayer::PenroseQuasicrystal => {
            let mut m = 1.0f32;
            for k in 0..5 {
                let a = (k as f32) * (2.0 * PI / 5.0);
                let g = if k < 4 { ts * 0.04 } else { -ts * 0.16 };
                let u = wx * 1.15 * a.cos() + wz * 1.15 * a.sin() + g;
                m = m.min((u - (u + 0.5).floor()).abs());
            }
            let seam = fast_exp_neg(m * 18.0);
            [
                0.02 + spec.accent_rgb[0] * seam * 0.85,
                0.02 + spec.accent_rgb[1] * seam * 0.85,
                0.04 + spec.accent_rgb[2] * seam * 0.85,
            ]
        }
        GroundLayer::ReflectiveOcean => {
            let w1 = (wx * 2.4 + ts * 2.1).sin() * (wz * 1.9 - ts * 1.6).cos();
            let w2 = (wx * 5.1 - ts * 3.0 + wz * 3.7).sin() * 0.5;
            let om = 1.0 - (-rd[1]).clamp(0.0, 1.0);
            let fres = om * om * om;
            let wg = (w1 + w2).max(0.0);
            let glint = wg * wg * wg * wg * 0.95;
            [
                0.015 + sky[0] * (0.35 + 0.65 * fres) + spec.accent_rgb[0] * glint,
                0.028 + sky[1] * (0.40 + 0.60 * fres) + spec.accent_rgb[1] * glint,
                0.055 + sky[2] * (0.45 + 0.55 * fres) + spec.accent_rgb[2] * glint,
            ]
        }
        GroundLayer::SynthwaveGrid => {
            let gx = (wx * 1.3 - (wx * 1.3 + 0.5).floor()).abs();
            let gz = ((wz + ts * 2.2) * 1.3 - ((wz + ts * 2.2) * 1.3 + 0.5).floor()).abs();
            let line = fast_exp_neg(gx.min(gz) * 24.0);
            [
                0.02 + spec.primary_rgb[0] * line * 1.05,
                0.01 + spec.primary_rgb[1] * line * 1.05,
                0.04 + spec.primary_rgb[2] * line * 1.05,
            ]
        }
        GroundLayer::SnowyTerrain => {
            let n0 = ridged_fbm(wx * 0.65, wz * 0.65);
            let n = n0 * n0;
            [
                0.012 + spec.primary_rgb[0] * n * 0.34,
                0.015 + spec.primary_rgb[1] * n * 0.34,
                0.024 + spec.primary_rgb[2] * n * 0.38,
            ]
        }
        GroundLayer::CheckerboardDemo => {
            let chk = (((wx * 1.2).floor() as i32) + ((wz * 1.2).floor() as i32)) & 1;
            if chk == 0 {
                [spec.primary_rgb[0] * 0.72, spec.primary_rgb[1] * 0.20, spec.primary_rgb[2] * 0.20]
            } else {
                [spec.accent_rgb[0] * 0.75, spec.accent_rgb[1] * 0.75, spec.accent_rgb[2] * 0.78]
            }
        }
        GroundLayer::MirrorObsidian | GroundLayer::None => {
            let ripple = 0.85 + 0.15 * (wx * 3.0 + wz * 3.0 + ts).sin();
            [sky[0] * 0.55 * ripple, sky[1] * 0.55 * ripple, sky[2] * 0.60 * ripple]
        }
    };
    g_col[0] *= 0.35 + 0.65 * g_shd;
    g_col[1] *= 0.35 + 0.65 * g_shd;
    g_col[2] *= 0.35 + 0.65 * g_shd;

    [
        g_col[0] * fog + sky[0] * (1.0 - fog),
        g_col[1] * fog + sky[1] * (1.0 - fog),
        g_col[2] * fog + sky[2] * (1.0 - fog),
    ]
}

#[inline]
fn eval_sky_backdrop(spec: &PromptSceneSpec, rd: [f32; 3], u: f32, v: f32, ts: f32) -> [f32; 3] {
    let up_y = rd[1].clamp(0.0, 1.0);
    let mut col = match spec.sky {
        SkyLayer::SunsetDusk => {
            let om = 1.0 - up_y;
            let horizon = om * om * om;
            [
                spec.bg_rgb[0] + spec.primary_rgb[0] * horizon * 0.72,
                spec.bg_rgb[1] + spec.primary_rgb[1] * horizon * 0.45 + spec.accent_rgb[1] * 0.12,
                spec.bg_rgb[2] + spec.accent_rgb[2] * (0.25 + 0.35 * up_y),
            ]
        }
        SkyLayer::VolumetricNebula => {
            let n = ridged_fbm(u * 1.8 + ts * 0.08, v * 1.8 - ts * 0.06);
            [
                spec.bg_rgb[0] + spec.primary_rgb[0] * n * 0.52,
                spec.bg_rgb[1] + spec.accent_rgb[1] * (1.0 - n) * 0.38,
                spec.bg_rgb[2] + (spec.primary_rgb[2] + spec.accent_rgb[2]) * n * 0.36,
            ]
        }
        SkyLayer::VoidMinimal => spec.bg_rgb,
        _ => spec.bg_rgb,
    };

    if spec.sky != SkyLayer::VoidMinimal {
        let sx = ((u + 5.0) * 26.0).floor();
        let sy = ((v + 5.0) * 26.0).floor();
        let h = hash21(sx, sy);
        if h > 0.985 && v > -0.15 {
            let tw = 0.65 + 0.35 * (ts * 3.5 + h * 40.0).sin();
            let s_val = (h - 0.985) * 55.0 * tw;
            col[0] += s_val;
            col[1] += s_val;
            col[2] += s_val * 1.15;
        }
    }

    if spec.aurora_overlay && up_y > 0.01 {
        let q = (u * 3.2 + ts * 0.38).sin()
            + (v * 4.4 - ts * 0.26).cos()
            + ((u - v) * 2.6 + ts * 0.22).sin();
        let curtain = fast_exp_neg(q.abs() * 1.45) * up_y;
        col[0] += spec.accent_rgb[0] * curtain * 0.68;
        col[1] += spec.accent_rgb[1] * curtain * 0.72;
        col[2] += spec.accent_rgb[2] * curtain * 0.76;
    }

    if spec.eclipse_overlay {
        let sx = 0.45 * (ts * 0.12).cos();
        let sy = 0.52;
        let d_sun = ((u - sx).powi(2) + (v - sy).powi(2)).sqrt();
        let d_moon = ((u - (sx + 0.03 * (ts * 0.4).sin())).powi(2) + (v - sy).powi(2)).sqrt();
        if d_moon < 0.19 {
            let rim = fast_exp_neg((0.19 - d_moon) * 38.0) * 0.7;
            col[0] = spec.primary_rgb[0] * rim;
            col[1] = spec.primary_rgb[1] * rim * 0.7;
            col[2] = spec.primary_rgb[2] * rim * 0.5;
        } else {
            let cor = fast_exp_neg((d_sun - 0.195).max(0.0) * 16.5) * 1.35;
            col[0] += spec.primary_rgb[0] * cor;
            col[1] += spec.accent_rgb[1] * cor * 0.78;
            col[2] += spec.accent_rgb[2] * cor * 0.55;
        }
    }

    col
}

// -----------------------------------------------------------------------------
// Analytic & Volumetric 2D/Field Archetypes
// -----------------------------------------------------------------------------
#[inline]
fn shade_eldritch_eye_portal(spec: &PromptSceneSpec, u: f32, v: f32, ts: f32) -> [f32; 3] {
    let r = (u * u * 0.65 + v * v * 1.45).sqrt().max(1e-4);
    let ang = v.atan2(u + 1e-6);
    // Vertical slit pupil (pure black) + fibrous glowing iris + outer runic tendrils!
    let slit = (u.abs() / 0.11).hypot((v / 0.34).powi(2));
    if slit < 1.0 {
        return [0.0, 0.0, 0.0];
    }
    let iris_fibers = 0.55 + 0.45 * (ang * 28.0 + (r * 9.0 - ts * 1.5).sin() * 2.0).cos();
    let iris = fast_exp_neg((r - 0.48).abs() * 5.5) * iris_fibers * 1.55;
    let ring = fast_exp_neg((r - 0.82).abs() * 22.0) * 1.25;
    [
        spec.bg_rgb[0] + spec.primary_rgb[0] * iris + spec.accent_rgb[0] * ring,
        spec.bg_rgb[1] + spec.primary_rgb[1] * iris * 0.65 + spec.accent_rgb[1] * ring,
        spec.bg_rgb[2] + spec.accent_rgb[2] * (iris * 0.9 + ring),
    ]
}

#[inline]
fn shade_binary_black_hole_merger(spec: &PromptSceneSpec, u: f32, v: f32, ts: f32) -> [f32; 3] {
    let orb = ts * 1.4;
    let sep = 0.42;
    let c1 = [orb.cos() * sep, orb.sin() * sep * 0.55];
    let c2 = [-c1[0], -c1[1]];
    let d1 = ((u - c1[0]).powi(2) + (v - c1[1]).powi(2)).sqrt();
    let d2 = ((u - c2[0]).powi(2) + (v - c2[1]).powi(2)).sqrt();
    // Dual pure-black Schwarzschild event horizons!
    if d1 < 0.19 || d2 < 0.16 {
        return [0.0, 0.0, 0.0];
    }
    let ring1 = fast_exp_neg((d1 - 0.21) * 18.0) * 1.5;
    let ring2 = fast_exp_neg((d2 - 0.18) * 18.0) * 1.4;
    let r_c = (u * u + v * v).sqrt().max(1e-4);
    let phi = v.atan2(u + 1e-6);
    // Inspiraling quadrupole gravitational-wave spiral wake!
    let gwave = (0.5 + 0.5 * (2.0 * (phi - orb) - r_c * 14.0).cos()).powi(3)
        * fast_exp_neg((r_c - 0.35).max(0.0) * 1.6);
    let mut sky = eval_sky_backdrop(spec, [0.0, 0.3, 1.0], u, v, ts);
    sky[0] += spec.primary_rgb[0] * (ring1 + gwave * 1.15) + spec.accent_rgb[0] * ring2;
    sky[1] += spec.primary_rgb[1] * gwave * 0.75 + spec.accent_rgb[1] * (ring1 + ring2);
    sky[2] += spec.accent_rgb[2] * (gwave * 0.85 + (ring1 + ring2) * 0.7);
    sky
}

#[inline]
fn shade_volumetric_galaxy(spec: &PromptSceneSpec, u: f32, v: f32, ts: f32) -> [f32; 3] {
    let gx = u * 1.15;
    let gy = v * 1.85;
    let r = (gx * gx + gy * gy).sqrt().max(1e-4);
    let ang = gy.atan2(gx + 1e-6) - ts * 0.32;
    let arm_phase = ang * 2.0 - (r * 4.8).ln() * 2.6;
    let c0 = 0.5 + 0.5 * arm_phase.cos();
    let arm = c0 * c0 * c0 * fast_exp_neg(r * 1.35);
    let dust = ridged_fbm(gx * 3.5 + ts * 0.1, gy * 3.5);
    let core = fast_exp_neg(r * 5.2) * 1.65;
    let mut sky = eval_sky_backdrop(spec, [0.0, 0.4, 1.0], u, v, ts);
    sky[0] += spec.primary_rgb[0] * (arm * (0.7 + 0.6 * dust)) + spec.accent_rgb[0] * core;
    sky[1] += spec.primary_rgb[1] * (arm * 0.85) + spec.accent_rgb[1] * core * 0.92;
    sky[2] += spec.accent_rgb[2] * (arm * 1.10) + core * 0.85;
    sky
}

#[inline]
fn shade_pulsar_magnetosphere(spec: &PromptSceneSpec, u: f32, v: f32, ts: f32) -> [f32; 3] {
    let tilt = 0.38 * (ts * 1.4).sin();
    let (st, ct) = tilt.sin_cos();
    let mu = u * ct - v * st;
    let mv = u * st + v * ct;
    let r = (mu * mu + mv * mv).sqrt().max(1e-4);
    let sin_th = (mu.abs() / r).clamp(0.0, 1.0);
    let l_shell = r / (sin_th * sin_th + 0.04);
    let loops = fast_exp_neg(((l_shell * 3.2 - ts * 0.8).sin()).abs() * 8.5)
        * fast_exp_neg(r * 1.1)
        * sin_th;
    let jet_w = 0.045 + mv.abs() * 0.11;
    let jet = fast_exp_neg(mu.abs() / jet_w * 1.6)
        * (0.75 + 0.25 * (mv.abs() * 14.0 - ts * 8.0).sin())
        * fast_exp_neg((0.08 - mv.abs()).max(0.0) * 18.0);
    let core = fast_exp_neg(r * 12.0) * 2.2;
    let mut sky = eval_sky_backdrop(spec, [0.0, 0.3, 1.0], u, v, ts);
    sky[0] += spec.primary_rgb[0] * (loops * 1.1 + core) + spec.accent_rgb[0] * jet * 1.35;
    sky[1] += spec.primary_rgb[1] * (loops * 1.2 + core) + spec.accent_rgb[1] * jet * 1.45;
    sky[2] += spec.accent_rgb[2] * (loops * 1.4 + jet * 1.55) + core;
    sky
}

#[inline]
fn shade_ringed_gas_giant(spec: &PromptSceneSpec, u: f32, v: f32, ts: f32) -> [f32; 3] {
    let mut col = eval_sky_backdrop(spec, [u * 0.3, v.max(0.0), 1.0], u, v, ts);
    let tilt = 0.36f32;
    let (st, ct) = tilt.sin_cos();
    let (sr, cr) = (0.16 * (ts * 0.25).sin()).sin_cos();
    let ru = u * cr - v * sr;
    let rv = u * sr + v * ct + 0.02;

    let r_p = 0.46f32;
    let d2 = ru * ru + rv * rv;
    let light = norm3([0.75, 0.42, 0.52]);

    let ring_y = rv / st.max(0.22);
    let rad_ring = ru.hypot(ring_y);
    let in_ring = rad_ring > 0.58 && rad_ring < 1.22;
    let ring_front = rv < 0.0;

    let eval_ring = |rad: f32| -> [f32; 3] {
        let cassini = 1.0 - 0.85 * fast_exp_neg(((rad - 0.91) * 32.0).powi(2));
        let bands = 0.58 + 0.42 * (rad * 46.0).sin() * (rad * 19.0).cos();
        let shadow = if !ring_front && ru < 0.18 && ru > -0.45 { 0.16 } else { 1.0 };
        let g = cassini * bands * shadow * 0.92;
        [
            spec.accent_rgb[0] * g,
            spec.accent_rgb[1] * g * 0.95,
            spec.primary_rgb[2] * g * 0.5 + spec.accent_rgb[2] * g * 0.65,
        ]
    };

    if in_ring && !ring_front && d2 >= r_p * r_p {
        col = add3(col, eval_ring(rad_ring));
    }

    if d2 < r_p * r_p {
        let pz = (r_p * r_p - d2).sqrt();
        let n = [ru / r_p, rv / r_p, pz / r_p];
        let ndl = (dot3(n, light) + 0.10).clamp(0.04, 1.15);
        let lat = n[1] * ct - n[2] * st;
        let bands = 0.68 + 0.32 * (lat * 18.0 + 0.25 * (n[0] * 6.0 + ts * 0.7).sin()).sin();
        let limb = (1.0 - n[2]).powi(3) * 0.55;
        col = [
            spec.primary_rgb[0] * bands * ndl + spec.accent_rgb[0] * limb,
            spec.primary_rgb[1] * (0.85 * bands + 0.15) * ndl + spec.accent_rgb[1] * limb,
            spec.primary_rgb[2] * 0.75 * ndl + spec.accent_rgb[2] * limb * 1.2,
        ];
    }

    if in_ring && ring_front {
        let rc = eval_ring(rad_ring);
        col = [col[0] * 0.22 + rc[0], col[1] * 0.22 + rc[1], col[2] * 0.22 + rc[2]];
    }

    let mx = 1.05 * (ts * 0.45).cos();
    let my = 0.32 * (ts * 0.45).sin();
    let dm = ((ru - mx).powi(2) + (rv - my).powi(2)).sqrt();
    if dm < 0.055 && (my < 0.0 || d2 >= r_p * r_p) {
        let shade_m = (1.0 - dm / 0.055).sqrt();
        col = [
            spec.accent_rgb[0] * shade_m * 1.2,
            spec.accent_rgb[1] * shade_m * 1.2,
            spec.accent_rgb[2] * shade_m * 1.25,
        ];
    }
    col
}

#[inline]
fn shade_supernova_remnant(spec: &PromptSceneSpec, u: f32, v: f32, ts: f32) -> [f32; 3] {
    let r = (u * u + v * v).sqrt().max(1e-4);
    let ang = v.atan2(u + 1e-6);
    let warp = ridged_fbm(u * 2.8 + ts * 0.15, v * 2.8 - ts * 0.12);
    let shell_r = 0.62 + 0.14 * warp + 0.05 * (ang * 7.0 + ts * 0.6).sin();
    let shock = fast_exp_neg((r - shell_r).abs() * 11.0) * (0.7 + 0.8 * warp);
    let filaments = warp * warp * fast_exp_neg((r - 0.55).max(0.0) * 3.5) * 1.15;
    let pulsar = fast_exp_neg(r * 16.0) * 1.8;
    let mut sky = eval_sky_backdrop(spec, [0.0, 0.3, 1.0], u, v, ts);
    sky[0] += spec.primary_rgb[0] * shock * 1.35 + spec.accent_rgb[0] * (filaments + pulsar);
    sky[1] += spec.primary_rgb[1] * filaments * 0.85 + spec.accent_rgb[1] * (shock * 0.9 + pulsar);
    sky[2] += spec.accent_rgb[2] * (shock * 1.15 + filaments * 1.2) + pulsar;
    sky
}

#[inline]
fn shade_pine_forest_aurora(spec: &PromptSceneSpec, u: f32, v: f32, ts: f32) -> [f32; 3] {
    let lake_line = -0.22f32;
    let sample_v = if v < lake_line {
        let ripple = 0.025 * (u * 18.0 + ts * 2.8).sin() * ((lake_line - v) * 8.0).min(1.0);
        lake_line + (lake_line - v) * 0.88 + ripple
    } else {
        v
    };
    let mut col = eval_sky_backdrop(spec, [u * 0.3, (sample_v + 0.25).max(0.02), 1.0], u, sample_v, ts);
    let mtn_h = -0.05 + 0.32 * ridged_fbm(u * 1.3 + 2.0, 0.5);
    if sample_v < mtn_h {
        col = [col[0] * 0.22 + 0.02, col[1] * 0.26 + 0.03, col[2] * 0.34 + 0.05];
    }
    for layer in 0..2 {
        let freq = if layer == 0 { 11.0 } else { 16.5 };
        let x_s = u * freq + (layer as f32) * 3.7;
        let cid = x_s.floor();
        let lx = (x_s.fract() - 0.5).abs();
        let th = 0.16 + 0.22 * hash11(cid * 17.3 + (layer as f32) * 9.0);
        let base_y = lake_line + (1 - layer) as f32 * 0.05;
        let rel_y = sample_v - base_y;
        let tier_w = ((th - rel_y).max(0.0) / th) * 0.52 * (0.72 + 0.28 * (rel_y * 42.0).sin());
        if rel_y >= 0.0 && rel_y < th && lx < tier_w {
            let shade = if layer == 0 { 0.14 } else { 0.05 };
            col = [spec.primary_rgb[0] * shade, spec.primary_rgb[1] * shade * 1.15, spec.bg_rgb[2] + 0.02];
        }
    }
    if v < lake_line {
        let glint = fast_exp_neg(u.abs() * 2.5) * (0.5 + 0.5 * (v * 48.0 + ts * 4.0).sin()) * 0.22;
        col = [
            col[0] * 0.72 + spec.accent_rgb[0] * glint,
            col[1] * 0.78 + spec.accent_rgb[1] * glint,
            col[2] * 0.88 + spec.accent_rgb[2] * glint,
        ];
    }
    col
}

#[inline]
fn shade_retro_arcade_crt(spec: &PromptSceneSpec, u: f32, v: f32, ts: f32) -> [f32; 3] {
    if v < -0.08 {
        let tp = 0.65 / (-v).max(0.02);
        let wx = u * tp;
        let wz = tp + ts * 2.8;
        let gx = (wx * 1.2 - (wx * 1.2 + 0.5).floor()).abs();
        let gz = (wz * 1.2 - (wz * 1.2 + 0.5).floor()).abs();
        let line = fast_exp_neg(gx.min(gz) * 24.0) * fast_exp_neg(tp * 0.08);
        let glow_h = fast_exp_neg((-v - 0.08) * 6.0) * 0.45;
        return [
            spec.bg_rgb[0] + spec.primary_rgb[0] * (line * 1.3 + glow_h),
            spec.bg_rgb[1] + spec.accent_rgb[1] * line * 0.55,
            spec.bg_rgb[2] + spec.accent_rgb[2] * (line * 1.25 + glow_h * 0.8),
        ];
    }
    let mut col = eval_sky_backdrop(spec, [0.0, v, 1.0], u, v, ts);
    let sy = v - 0.28;
    let d_sun = (u * u + sy * sy).sqrt();
    if d_sun < 0.42 {
        let stripe_gap = sy < 0.04 && ((sy * 28.0 - ts * 0.6).sin() > 0.35);
        if !stripe_gap {
            let t_grad = ((v + 0.14) / 0.84).clamp(0.0, 1.0);
            col = [
                spec.primary_rgb[0] * 1.25,
                spec.primary_rgb[1] * (0.35 + 0.85 * t_grad) + spec.accent_rgb[1] * 0.45 * t_grad,
                spec.primary_rgb[2] * (1.0 - 0.65 * t_grad),
            ];
        }
    }
    let mtn_h = -0.08 + (0.12 + 0.26 * u.abs().min(1.2)) * ridged_fbm(u * 2.1, 1.3);
    if v < mtn_h {
        let wf = fast_exp_neg(((u * 14.0).fract() - 0.5).abs() * 18.0)
            .max(fast_exp_neg((mtn_h - v) * 42.0));
        col = [
            0.02 + spec.accent_rgb[0] * wf * 0.95,
            0.01 + spec.accent_rgb[1] * wf * 1.05,
            0.04 + spec.accent_rgb[2] * wf * 1.20,
        ];
    }
    col
}

#[inline]
fn shade_lorenz_attractor(spec: &PromptSceneSpec, u: f32, v: f32, ts: f32) -> [f32; 3] {
    let (sa, ca) = (ts * 0.42).sin_cos();
    let mut lx = 0.1f32;
    let mut ly = 0.0f32;
    let mut lz = 0.0f32;
    for _ in 0..32 {
        let dx = 10.0 * (ly - lx);
        let dy = lx * (28.0 - lz) - ly;
        let dz = lx * ly - 2.6667 * lz;
        lx += dx * 0.012;
        ly += dy * 0.012;
        lz += dz * 0.012;
    }
    let mut glow_p = 0.0f32;
    let mut glow_a = 0.0f32;
    let head_phase = (ts * 18.0) % 96.0;
    for k in 0..96usize {
        let dx = 10.0 * (ly - lx);
        let dy = lx * (28.0 - lz) - ly;
        let dz = lx * ly - 2.6667 * lz;
        lx += dx * 0.011;
        ly += dy * 0.011;
        lz += dz * 0.011;

        let rx = (lx * ca - ly * sa) * 0.046;
        let ry = (lz - 25.0) * 0.046;
        let d = ((u - rx).powi(2) + (v - ry).powi(2)).sqrt();
        let spark = if ((k as f32) - head_phase).abs() < 6.0 { 2.2 } else { 1.0 };
        let w = fast_exp_neg(d * 30.0) * 0.22 * spark;
        if (k & 1) == 0 {
            glow_p += w;
        } else {
            glow_a += w;
        }
    }
    [
        spec.bg_rgb[0] + spec.primary_rgb[0] * glow_p + spec.accent_rgb[0] * glow_a,
        spec.bg_rgb[1] + spec.primary_rgb[1] * glow_p + spec.accent_rgb[1] * glow_a,
        spec.bg_rgb[2] + spec.primary_rgb[2] * glow_p + spec.accent_rgb[2] * glow_a,
    ]
}

#[inline]
fn shade_2d_e8_portal(spec: &PromptSceneSpec, u: f32, v: f32, ts: f32) -> [f32; 3] {
    let r = (u * u + v * v).sqrt();
    let zoom = 2.6 + 0.35 * (ts * 0.5).sin();
    let wx = u * zoom + (ts * 0.22).cos() * 0.6;
    let wy = v * zoom + (ts * 0.19).sin() * 0.6;
    let x8 = [
        wx * 0.85,
        wy * 0.85,
        (wx + wy) * 0.60,
        (wx - wy) * 0.60,
        wx * 0.42 - wy * 0.71,
        wy * 0.42 + wx * 0.71,
        ts * 0.32,
        (r * 2.1 - ts * 0.6).sin() * 0.5,
    ];
    let (f1_a, f2_a) = d8_pair(&x8, 0.0);
    let (f1_b, f2_b) = d8_pair(&x8, 0.5);
    let f1 = f1_a.min(f1_b);
    let f2 = f1_a.max(f1_b).min(f2_a.min(f2_b));
    let ridge = fast_exp_neg((f2 - f1).clamp(0.0, 1.0) * 15.0);
    let ring = fast_exp_neg((r - 0.82).abs() * 14.0);
    [
        spec.bg_rgb[0] + spec.primary_rgb[0] * ridge + spec.accent_rgb[0] * ring,
        spec.bg_rgb[1] + spec.primary_rgb[1] * ridge + spec.accent_rgb[1] * ring,
        spec.bg_rgb[2] + spec.primary_rgb[2] * ridge + spec.accent_rgb[2] * ring,
    ]
}

#[inline]
fn shade_2d_poincare(spec: &PromptSceneSpec, u: f32, v: f32, ts: f32) -> [f32; 3] {
    let r = (u * u + v * v).sqrt();
    if r >= 0.96 {
        let rim = fast_exp_neg((r - 0.96).abs() * 28.0);
        return [
            spec.bg_rgb[0] + spec.accent_rgb[0] * rim,
            spec.bg_rgb[1] + spec.accent_rgb[1] * rim,
            spec.bg_rgb[2] + spec.accent_rgb[2] * rim,
        ];
    }
    let (sr, cr) = (ts * 0.24).sin_cos();
    let mut zx = (u * cr - v * sr) * 0.98;
    let mut zy = (u * sr + v * cr) * 0.98;
    let mut inversions = 0u32;
    for _ in 0..12 {
        let mut folded = false;
        for k in 0..5 {
            let a = (k as f32) * (2.0 * PI / 5.0);
            let cx = a.cos() * 1.14;
            let cy = a.sin() * 1.14;
            let dx = zx - cx;
            let dy = zy - cy;
            let d2 = dx * dx + dy * dy;
            if d2 < 0.2916 {
                let sc = 0.2916 / d2.max(1e-5);
                zx = cx + dx * sc;
                zy = cy + dy * sc;
                inversions += 1;
                folded = true;
            }
        }
        if !folded {
            break;
        }
    }
    let fr = (zx * zx + zy * zy).sqrt();
    let geo = fast_exp_neg((fr - 0.36).abs() * 16.0);
    let par = (inversions & 1) as f32;
    let fade = (1.0 - r * r).sqrt();
    [
        (spec.bg_rgb[0] + spec.primary_rgb[0] * geo + spec.accent_rgb[0] * 0.22 * par) * fade,
        (spec.bg_rgb[1] + spec.primary_rgb[1] * geo + spec.accent_rgb[1] * 0.18 * (1.0 - par)) * fade,
        (spec.bg_rgb[2] + spec.primary_rgb[2] * geo + spec.accent_rgb[2] * 0.26 * (1.0 - par)) * fade,
    ]
}

#[inline]
fn shade_2d_astral_orrery(spec: &PromptSceneSpec, u: f32, v: f32, ts: f32) -> [f32; 3] {
    let r = (u * u + v * v).sqrt();
    let ang = v.atan2(u + 1e-6);
    let ring_o = fast_exp_neg((r - 0.82).abs() * 42.0);
    let ring_i = fast_exp_neg((r - 0.62).abs() * 42.0);
    let ring_n = fast_exp_neg((r - 0.90).abs() * 52.0);
    let spoke = if r >= 0.62 && r <= 0.82 {
        fast_exp_neg(((ang + ts * 0.08) * 6.0).sin().abs() * 28.0)
    } else {
        0.0
    };
    let nak = 0.45 * ring_n
        + if r >= 0.83 && r <= 0.90 {
            fast_exp_neg(((ang - ts * 0.05) * 13.5).sin().abs() * 24.0)
        } else {
            0.0
        };
    let mx = 0.14 * (ts * 0.45).cos();
    let my = 0.06 * (ts * 0.45).sin();
    let d_moon = ((u - mx).powi(2) + (v - my).powi(2)).sqrt();
    let corona = if d_moon < 0.24 {
        fast_exp_neg((0.24 - d_moon) * 36.0) * 0.8
    } else {
        fast_exp_neg((r - 0.245).max(0.0) * 9.5) * 1.45
    };
    let rings = ring_o + ring_i + spoke * 0.85;
    [
        spec.bg_rgb[0] + spec.accent_rgb[0] * rings + spec.primary_rgb[0] * (corona + nak * 0.4),
        spec.bg_rgb[1] + spec.accent_rgb[1] * rings + spec.primary_rgb[1] * (corona * 0.75 + nak * 0.5),
        spec.bg_rgb[2] + spec.accent_rgb[2] * rings + spec.primary_rgb[2] * (corona * 0.55 + nak * 0.6),
    ]
}



#[inline]
fn d8_pair(x: &[f32; 8], shift: f32) -> (f32, f32) {
    let mut sum_i = 0i32;
    let mut d2_base = 0.0f32;
    let mut max_abs = 0.0f32;
    let mut min_abs = 1.0f32;
    for &xi in x {
        let u = xi - shift;
        let fl = (u + 0.5).floor();
        sum_i += fl as i32;
        let af = (u - fl).abs();
        d2_base += af * af;
        if af > max_abs {
            max_abs = af;
        }
        if af < min_abs {
            min_abs = af;
        }
    }
    let min_delta = 1.0 - 2.0 * max_abs;
    let max_delta = 2.0 * min_abs - 1.0;
    if (sum_i & 1) == 0 {
        (d2_base, d2_base + min_delta.max(0.02))
    } else {
        (
            d2_base + min_delta,
            d2_base + (min_delta + 0.04).max(1.0 + max_delta),
        )
    }
}

#[inline]
fn hash11(x: f32) -> f32 {
    ((x * 127.1).sin() * 43758.5453).fract().abs()
}

#[inline]
fn hash21(x: f32, y: f32) -> f32 {
    ((x * 127.1 + y * 311.7).sin() * 43758.5453).fract().abs()
}

#[inline]
fn value_noise2(x: f32, y: f32) -> f32 {
    let ix = x.floor();
    let iy = y.floor();
    let fx = x - ix;
    let fy = y - iy;
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);
    let a = hash21(ix, iy);
    let b = hash21(ix + 1.0, iy);
    let c = hash21(ix, iy + 1.0);
    let d = hash21(ix + 1.0, iy + 1.0);
    a + (b - a) * ux + (c - a) * uy + (a - b - c + d) * ux * uy
}

#[inline]
fn ridged_fbm(mut x: f32, mut y: f32) -> f32 {
    let mut sum = 0.0f32;
    let mut amp = 0.55f32;
    for _ in 0..4 {
        let n = 1.0 - (value_noise2(x, y) * 2.0 - 1.0).abs();
        sum += n * n * amp;
        let nx = x * 1.62 - y * 1.18;
        let ny = x * 1.18 + y * 1.62;
        x = nx;
        y = ny;
        amp *= 0.5;
    }
    sum
}

#[inline]
fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
fn norm3(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
    [v[0] / l, v[1] / l, v[2] / l]
}
