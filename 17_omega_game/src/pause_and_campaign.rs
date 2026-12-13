// =============================================================================
// pause_and_campaign.rs - Phase 5 (`OmegaGame v1.0.0`) Native In-Window GPU
// Glassmorphic Pause Menu, 4-Tab Controls & Engine Help Encyclopedia (Xbox
// Controller, Mouse & Keyboard, 3D Forge Editor, `.omlvl` & Tech Tips), and
// 3-Stage Vertical-Slice `.omlvl` Arena Campaign Director!
// Zero External Crates | Zero HTTP Ports | 100% Mouse, Keyboard & Xbox Ready
// =============================================================================

use std::fs;
use std::path::{Path, PathBuf};

use crate::audio_winmm::{AudioMixMode, SfxEvent, SfxKind};
use crate::combat_ecs_ai::{CombatArenaState, EnemyKind};
use crate::d3d11_swapchain::FramePaceMode;
use crate::editor_omlvl::{
    build_default_citadel_gauntlet_omlvl, LevelDocument, SavedEnemySpawn, SavedObjProp,
    SavedPickupSpawn, WorldEditorState,
};
use crate::math3d::Vec3;
use crate::obj_mesh_bvh::MeshWorld;
use crate::physics_boomer::PlayerState;
use crate::sdf_csg_world::{ArenaBiome, CsgBrush, CsgEditOp, SdfCsgWorld};
use crate::world_interactives::{
    DoorLockMode, GravityAxis, InteractiveWorldState, PortalLinkKind, SavedBulkhead, SavedDoor,
    PlatformTrajectoryKind, SavedGravityVol, SavedInteractives, SavedMovingPlatform,
    SavedPortalArch, SavedTrigger, TriggerKind,
};

pub const MENU_COLS: usize = 64;
pub const MENU_ROWS: usize = 26;
pub const MENU_CELL_W: i32 = 12;
pub const MENU_CELL_H: i32 = 18;
pub const MENU_PAD_X: i32 = 20;
pub const MENU_PAD_Y: i32 = 18;
pub const MENU_ROW_COUNT: usize = 10;

// Foreground Palette IDs stored in `MenuTex[x, y].y`
pub const FG_WHITE: f32 = 0.0;
pub const FG_CYAN: f32 = 1.0;
pub const FG_GOLD: f32 = 2.0;
pub const FG_EMERALD: f32 = 3.0;
pub const FG_SLATE: f32 = 4.0;
pub const FG_CRIMSON: f32 = 5.0;

// Row Background Style IDs stored in `MenuTex[x, y].z`
pub const BG_GLASS: f32 = 0.0;
pub const BG_HEADER: f32 = 1.0;
pub const BG_SELECTED: f32 = 2.0;
pub const BG_SUBPILL: f32 = 3.0;

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum HelpTab {
    XboxPlay = 0,
    MouseKeyboardPlay = 1,
    ForgeEditor3D = 2,
    OmlvlAndTips = 3,
}

impl HelpTab {
    pub fn from_index(i: usize) -> Self {
        match i % 4 {
            0 => Self::XboxPlay,
            1 => Self::MouseKeyboardPlay,
            2 => Self::ForgeEditor3D,
            _ => Self::OmlvlAndTips,
        }
    }

    pub fn cycle(self, delta: i32) -> Self {
        Self::from_index((self as i32 + delta).rem_euclid(4) as usize)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PauseScreen {
    MainMenu,
    ControlsAndHelp(HelpTab),
    TelemetryAndLogs,
    ArtifactUpgradeBench,
}

#[derive(Copy, Clone, Debug, Default)]
pub struct MenuNavInput {
    pub toggle_pause: bool,          // Esc or Xbox Start
    pub open_help_direct: bool,          // H or F10
    pub open_telemetry_direct: bool,     // F12 or L or 5
    pub open_upgrade_bench_direct: bool, // F6 or Upgrade Terminal Pedestal
    pub export_snapshot_pressed: bool, // C or Xbox Y
    pub back_pressed: bool,      // Backspace or Xbox B
    pub up_pressed: bool,        // W / Up / Xbox DPad-Up / LS-Up
    pub down_pressed: bool,      // S / Down / Xbox DPad-Down / LS-Down
    pub left_pressed: bool,      // A / Left / Xbox DPad-Left / LB / LS-Left
    pub right_pressed: bool,     // D / Right / Xbox DPad-Right / RB / LS-Right
    pub confirm_pressed: bool,   // Enter / Space / Xbox A
    pub alt_save_pressed: bool,  // F5 or Xbox X (Quick-Save on Slot Row!)
    pub select_tab_num: Option<usize>, // 1..4 inside Help Screen
    pub mouse_moved: bool,
    pub mouse_x: i32,
    pub mouse_y: i32,
    pub mouse_clicked: bool,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PauseAction {
    None,
    ResumeGame,
    LaunchPanopticonHub,
    LaunchCampaignStage(usize),
    LaunchBossColossus,
    LaunchAct2Stairwell,
    LaunchAct2BossMonolith,
    LaunchNavierFallsCity,
    LaunchNavierSkylineTestbed,
    LaunchBreachGauntlet,
    LaunchAct3Abyss,
    LaunchAct3BossSingularity,
    ToggleForgeEditor,
    LoadActiveSlot,
    SaveActiveSlot,
    RestartEncounter,
    ToggleVSync,
    ToggleGlyphVision,
    ToggleBgm,
    TogglePeacefulAi,
    ToggleRecording,
    ExportTelemetrySnapshot,
    ScrollLogsOlder,
    ScrollLogsNewer,
    PurchaseUpgradeTrack(usize),
    QuitToDesktop,
}

/// Zero-allocation `64 x 26` GPU character + style grid uploaded to `MenuTex` (`RGBA32F`).
#[derive(Clone)]
pub struct MenuGridBuffer {
    pub texels: Vec<[f32; 4]>,
}

impl Default for MenuGridBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuGridBuffer {
    pub fn new() -> Self {
        Self {
            texels: vec![[b' ' as f32, FG_WHITE, BG_GLASS, 0.0]; MENU_COLS * MENU_ROWS],
        }
    }

    pub fn clear(&mut self) {
        for t in &mut self.texels {
            *t = [b' ' as f32, FG_WHITE, BG_GLASS, 0.0];
        }
    }

    pub fn fill_row_bg(&mut self, row: usize, bg: f32) {
        if row >= MENU_ROWS {
            return;
        }
        let base = row * MENU_COLS;
        for c in 0..MENU_COLS {
            self.texels[base + c][2] = bg;
        }
    }

    pub fn write_str(&mut self, row: usize, col: usize, text: &str, fg: f32) {
        if row >= MENU_ROWS || col >= MENU_COLS {
            return;
        }
        let base = row * MENU_COLS;
        for (i, b) in text.bytes().enumerate() {
            let x = col + i;
            if x >= MENU_COLS {
                break;
            }
            self.texels[base + x][0] = (b.to_ascii_uppercase()) as f32;
            self.texels[base + x][1] = fg;
        }
    }

    pub fn write_centered(&mut self, row: usize, text: &str, fg: f32) {
        let len = text.len().min(MENU_COLS);
        let col = (MENU_COLS - len) / 2;
        self.write_str(row, col, &text[..len], fg);
    }

    pub fn row_string(&self, row: usize) -> String {
        if row >= MENU_ROWS {
            return String::new();
        }
        let base = row * MENU_COLS;
        let mut s = String::with_capacity(MENU_COLS);
        for c in 0..MENU_COLS {
            s.push((self.texels[base + c][0] as u8) as char);
        }
        s
    }
}

pub struct PauseMenuState {
    pub open: bool,
    pub screen: PauseScreen,
    pub selected_row: usize,
    pub selected_campaign_stage: usize, // 0..12 sectors
    pub selected_upgrade_track: usize,  // 0..3 persistent artifact mastery tracks
    pub aim_sensitivity_scale: f32,     // 0.50 .. 2.00 (default 1.00)
    pub grid: MenuGridBuffer,
    pub gpu_dirty: bool,
}

impl Default for PauseMenuState {
    fn default() -> Self {
        Self::new()
    }
}

impl PauseMenuState {
    pub fn new() -> Self {
        Self {
            open: false,
            screen: PauseScreen::MainMenu,
            selected_row: 0,
            selected_campaign_stage: 0,
            selected_upgrade_track: 0,
            aim_sensitivity_scale: 1.00,
            grid: MenuGridBuffer::new(),
            gpu_dirty: true,
        }
    }

    pub fn open_main(&mut self) {
        self.open = true;
        self.screen = PauseScreen::MainMenu;
        self.gpu_dirty = true;
    }

    pub fn open_telemetry(&mut self) {
        self.open = true;
        self.screen = PauseScreen::TelemetryAndLogs;
        self.gpu_dirty = true;
    }

    pub fn open_upgrade_bench(&mut self) {
        self.open = true;
        self.screen = PauseScreen::ArtifactUpgradeBench;
        self.gpu_dirty = true;
    }

    pub fn open_help(&mut self, default_xbox: bool) {
        self.open = true;
        self.screen = PauseScreen::ControlsAndHelp(if default_xbox {
            HelpTab::XboxPlay
        } else {
            HelpTab::MouseKeyboardPlay
        });
        self.gpu_dirty = true;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.screen = PauseScreen::MainMenu;
        self.gpu_dirty = true;
    }

    /// Computes the pixel bounding box `(x0, y0, x1, y1)` of the centered Pause Modal for any window size.
    pub fn modal_bounds_px(win_w: u32, win_h: u32) -> (i32, i32, i32, i32) {
        let grid_w = (MENU_COLS as i32) * MENU_CELL_W;
        let grid_h = (MENU_ROWS as i32) * MENU_CELL_H;
        let box_w = grid_w + MENU_PAD_X * 2;
        let box_h = grid_h + MENU_PAD_Y * 2;
        let x0 = ((win_w as i32) - box_w) / 2;
        let y0 = ((win_h as i32) - box_h) / 2;
        (x0, y0, x0 + box_w, y0 + box_h)
    }

    /// Processes Mouse, Keyboard, and Xbox Controller navigation & returns an executed `PauseAction`.
    pub fn step_navigation(
        &mut self,
        nav: &MenuNavInput,
        win_w: u32,
        win_h: u32,
        pad_connected: bool,
        editor_slot: &mut usize,
        sfx_out: &mut Vec<SfxEvent>,
    ) -> PauseAction {
        if nav.open_upgrade_bench_direct {
            if self.open && self.screen == PauseScreen::ArtifactUpgradeBench {
                self.close();
                sfx_out.push(SfxEvent::local(SfxKind::ArenaSwitch));
                return PauseAction::ResumeGame;
            } else {
                self.open_upgrade_bench();
                sfx_out.push(SfxEvent::local(SfxKind::ArtifactUpgradeForge));
                return PauseAction::None;
            }
        }

        if nav.open_telemetry_direct {
            if self.open && self.screen == PauseScreen::TelemetryAndLogs {
                self.close();
                sfx_out.push(SfxEvent::local(SfxKind::ArenaSwitch));
                return PauseAction::ResumeGame;
            } else {
                self.open_telemetry();
                sfx_out.push(SfxEvent::local(SfxKind::RecorderToggle));
                return PauseAction::None;
            }
        }

        if nav.open_help_direct {
            if self.open && matches!(self.screen, PauseScreen::ControlsAndHelp(_)) {
                self.close();
                sfx_out.push(SfxEvent::local(SfxKind::ArenaSwitch));
                return PauseAction::ResumeGame;
            } else {
                self.open_help(pad_connected);
                sfx_out.push(SfxEvent::local(SfxKind::PickupChime));
                return PauseAction::None;
            }
        }

        if nav.toggle_pause {
            if !self.open {
                self.open_main();
                sfx_out.push(SfxEvent::local(SfxKind::ArenaSwitch));
                return PauseAction::None;
            } else {
                match self.screen {
                    PauseScreen::ControlsAndHelp(_)
                    | PauseScreen::TelemetryAndLogs
                    | PauseScreen::ArtifactUpgradeBench => {
                        self.screen = PauseScreen::MainMenu;
                        self.gpu_dirty = true;
                        sfx_out.push(SfxEvent::local(SfxKind::Footstep));
                        return PauseAction::None;
                    }
                    PauseScreen::MainMenu => {
                        self.close();
                        sfx_out.push(SfxEvent::local(SfxKind::ArenaSwitch));
                        return PauseAction::ResumeGame;
                    }
                }
            }
        }

        if !self.open {
            return PauseAction::None;
        }

        let (bx0, by0, _bx1, _by1) = Self::modal_bounds_px(win_w, win_h);
        let gx0 = bx0 + MENU_PAD_X;
        let gy0 = by0 + MENU_PAD_Y;

        match self.screen {
            PauseScreen::MainMenu => {
                if nav.back_pressed {
                    self.close();
                    sfx_out.push(SfxEvent::local(SfxKind::ArenaSwitch));
                    return PauseAction::ResumeGame;
                }
                if nav.up_pressed {
                    self.selected_row = (self.selected_row + MENU_ROW_COUNT - 1) % MENU_ROW_COUNT;
                    self.gpu_dirty = true;
                    sfx_out.push(SfxEvent::local(SfxKind::Footstep));
                }
                if nav.down_pressed {
                    self.selected_row = (self.selected_row + 1) % MENU_ROW_COUNT;
                    self.gpu_dirty = true;
                    sfx_out.push(SfxEvent::local(SfxKind::Footstep));
                }

                // Mouse hover & click hit-testing against Main Menu rows (grid rows 5, 7, 9, ..., 23 -> 2-row stride? Let's map exact grid rows 5..25!)
                // Main Menu rows sit at grid rows `5 + idx * 2`? Wait: 10 rows * 2 = 20 rows (`4..24`) -> fits inside 26 rows with luxurious spacing!!
                let mut clicked_row = false;
                if nav.mouse_moved || nav.mouse_clicked {
                    let rel_x = nav.mouse_x - gx0;
                    let rel_y = nav.mouse_y - gy0;
                    let grid_w = (MENU_COLS as i32) * MENU_CELL_W;
                    if rel_x >= 0 && rel_x < grid_w && rel_y >= 0 {
                        let gr = (rel_y / MENU_CELL_H) as usize;
                        if (4..24).contains(&gr) {
                            let idx = (gr - 4) / 2;
                            if idx < MENU_ROW_COUNT {
                                if self.selected_row != idx {
                                    self.selected_row = idx;
                                    self.gpu_dirty = true;
                                }
                                if nav.mouse_clicked {
                                    clicked_row = true;
                                }
                            }
                        }
                    }
                }

                let lr_delta: i32 = (if nav.right_pressed { 1 } else { 0 })
                    - (if nav.left_pressed { 1 } else { 0 });
                if lr_delta != 0 {
                    self.gpu_dirty = true;
                    sfx_out.push(SfxEvent::local(SfxKind::Footstep));
                    match self.selected_row {
                        1 => {
                            self.screen = PauseScreen::ControlsAndHelp(if pad_connected {
                                HelpTab::XboxPlay
                            } else {
                                HelpTab::MouseKeyboardPlay
                            });
                            return PauseAction::None;
                        }
                        2 => {
                            self.selected_campaign_stage =
                                (self.selected_campaign_stage as i32 + lr_delta).rem_euclid(12)
                                    as usize;
                            return PauseAction::None;
                        }
                        4 => {
                            *editor_slot =
                                (*editor_slot as i32 + lr_delta).rem_euclid(4) as usize;
                            return PauseAction::None;
                        }
                        5 => {
                            self.screen = PauseScreen::TelemetryAndLogs;
                            return PauseAction::None;
                        }
                        6 => {
                            self.aim_sensitivity_scale =
                                (self.aim_sensitivity_scale + (lr_delta as f32) * 0.10)
                                    .clamp(0.40, 2.20);
                            return PauseAction::None;
                        }
                        7 => return PauseAction::ToggleGlyphVision,
                        8 => return PauseAction::ToggleBgm,
                        _ => {}
                    }
                }

                if nav.alt_save_pressed && (self.selected_row == 0 || self.selected_row == 2) {
                    self.open_upgrade_bench();
                    sfx_out.push(SfxEvent::local(SfxKind::ArtifactUpgradeForge));
                    return PauseAction::None;
                }
                if nav.alt_save_pressed && self.selected_row == 4 {
                    self.gpu_dirty = true;
                    return PauseAction::SaveActiveSlot;
                }
                if nav.alt_save_pressed && (self.selected_row == 1 || self.selected_row == 5) {
                    self.gpu_dirty = true;
                    if self.selected_row == 1 {
                        self.screen = PauseScreen::TelemetryAndLogs;
                        return PauseAction::None;
                    }
                    return PauseAction::ToggleRecording;
                }

                if nav.confirm_pressed || clicked_row {
                    self.gpu_dirty = true;
                    match self.selected_row {
                        0 => {
                            self.close();
                            sfx_out.push(SfxEvent::local(SfxKind::ArenaSwitch));
                            return PauseAction::ResumeGame;
                        }
                        1 => {
                            self.screen = PauseScreen::ControlsAndHelp(if pad_connected {
                                HelpTab::XboxPlay
                            } else {
                                HelpTab::MouseKeyboardPlay
                            });
                            sfx_out.push(SfxEvent::local(SfxKind::PickupChime));
                            return PauseAction::None;
                        }
                        2 => {
                            let sel = self.selected_campaign_stage % 12;
                            self.close();
                            return match sel {
                                0 => PauseAction::LaunchPanopticonHub,
                                1..=3 => PauseAction::LaunchCampaignStage(sel - 1),
                                4 => PauseAction::LaunchBossColossus,
                                5 => PauseAction::LaunchAct2Stairwell,
                                6 => PauseAction::LaunchAct2BossMonolith,
                                7 => PauseAction::LaunchNavierFallsCity,
                                8 => PauseAction::LaunchNavierSkylineTestbed,
                                9 => PauseAction::LaunchBreachGauntlet,
                                10 => PauseAction::LaunchAct3Abyss,
                                _ => PauseAction::LaunchAct3BossSingularity,
                            };
                        }
                        3 => {
                            self.close();
                            return PauseAction::ToggleForgeEditor;
                        }
                        4 => {
                            self.close();
                            return PauseAction::LoadActiveSlot;
                        }
                        5 => {
                            self.close();
                            return PauseAction::RestartEncounter;
                        }
                        6 => {
                            self.aim_sensitivity_scale = 1.00;
                            sfx_out.push(SfxEvent::local(SfxKind::PickupChime));
                            return PauseAction::None;
                        }
                        7 => {
                            sfx_out.push(SfxEvent::local(SfxKind::Footstep));
                            return PauseAction::ToggleVSync;
                        }
                        8 => {
                            sfx_out.push(SfxEvent::local(SfxKind::Footstep));
                            return PauseAction::TogglePeacefulAi;
                        }
                        9 => {
                            return PauseAction::QuitToDesktop;
                        }
                        _ => {}
                    }
                }
            }
            PauseScreen::ArtifactUpgradeBench => {
                if nav.back_pressed {
                    self.screen = PauseScreen::MainMenu;
                    self.gpu_dirty = true;
                    sfx_out.push(SfxEvent::local(SfxKind::Footstep));
                    return PauseAction::None;
                }
                if nav.up_pressed || nav.left_pressed {
                    self.selected_upgrade_track = (self.selected_upgrade_track + 2) % 3;
                    self.gpu_dirty = true;
                    sfx_out.push(SfxEvent::local(SfxKind::Footstep));
                }
                if nav.down_pressed || nav.right_pressed {
                    self.selected_upgrade_track = (self.selected_upgrade_track + 1) % 3;
                    self.gpu_dirty = true;
                    sfx_out.push(SfxEvent::local(SfxKind::Footstep));
                }
                let mut clicked_track = false;
                if nav.mouse_moved || nav.mouse_clicked {
                    let rel_x = nav.mouse_x - gx0;
                    let rel_y = nav.mouse_y - gy0;
                    let grid_w = (MENU_COLS as i32) * MENU_CELL_W;
                    if rel_x >= 0 && rel_x < grid_w && rel_y >= 0 {
                        let gr = (rel_y / MENU_CELL_H) as usize;
                        if (8..20).contains(&gr) {
                            let tidx = ((gr - 8) / 4).min(2);
                            if self.selected_upgrade_track != tidx {
                                self.selected_upgrade_track = tidx;
                                self.gpu_dirty = true;
                            }
                            if nav.mouse_clicked {
                                clicked_track = true;
                            }
                        }
                    }
                }
                if nav.confirm_pressed || clicked_track {
                    self.gpu_dirty = true;
                    return PauseAction::PurchaseUpgradeTrack(self.selected_upgrade_track);
                }
            }
            PauseScreen::TelemetryAndLogs => {
                if nav.back_pressed {
                    self.screen = PauseScreen::MainMenu;
                    self.gpu_dirty = true;
                    sfx_out.push(SfxEvent::local(SfxKind::Footstep));
                    return PauseAction::None;
                }
                if nav.up_pressed {
                    self.gpu_dirty = true;
                    return PauseAction::ScrollLogsOlder;
                }
                if nav.down_pressed {
                    self.gpu_dirty = true;
                    return PauseAction::ScrollLogsNewer;
                }
                if nav.export_snapshot_pressed {
                    self.gpu_dirty = true;
                    return PauseAction::ExportTelemetrySnapshot;
                }
                if nav.confirm_pressed || nav.alt_save_pressed || nav.mouse_clicked {
                    self.gpu_dirty = true;
                    return PauseAction::ToggleRecording;
                }
            }
            PauseScreen::ControlsAndHelp(cur_tab) => {
                if nav.export_snapshot_pressed {
                    self.screen = PauseScreen::TelemetryAndLogs;
                    self.gpu_dirty = true;
                    sfx_out.push(SfxEvent::local(SfxKind::RecorderToggle));
                    return PauseAction::None;
                }
                if nav.back_pressed || nav.confirm_pressed {
                    self.screen = PauseScreen::MainMenu;
                    self.gpu_dirty = true;
                    sfx_out.push(SfxEvent::local(SfxKind::Footstep));
                    return PauseAction::None;
                }
                if let Some(t_i) = nav.select_tab_num {
                    self.screen = PauseScreen::ControlsAndHelp(HelpTab::from_index(t_i));
                    self.gpu_dirty = true;
                    sfx_out.push(SfxEvent::local(SfxKind::Footstep));
                    return PauseAction::None;
                }
                if nav.left_pressed {
                    self.screen = PauseScreen::ControlsAndHelp(cur_tab.cycle(-1));
                    self.gpu_dirty = true;
                    sfx_out.push(SfxEvent::local(SfxKind::Footstep));
                } else if nav.right_pressed {
                    self.screen = PauseScreen::ControlsAndHelp(cur_tab.cycle(1));
                    self.gpu_dirty = true;
                    sfx_out.push(SfxEvent::local(SfxKind::Footstep));
                }

                // Mouse click on the 4 Help Tab pills (grid row 2, 16 cols each) or bottom Back bar (row 24..25)
                if nav.mouse_clicked {
                    let rel_x = nav.mouse_x - gx0;
                    let rel_y = nav.mouse_y - gy0;
                    let grid_w = (MENU_COLS as i32) * MENU_CELL_W;
                    if rel_x >= 0 && rel_x < grid_w && rel_y >= 0 {
                        let gr = (rel_y / MENU_CELL_H) as usize;
                        let gc = (rel_x / MENU_CELL_W) as usize;
                        if (1..=3).contains(&gr) {
                            let tab_idx = (gc / 16).min(3);
                            self.screen = PauseScreen::ControlsAndHelp(HelpTab::from_index(tab_idx));
                            self.gpu_dirty = true;
                            sfx_out.push(SfxEvent::local(SfxKind::Footstep));
                        } else if gr >= 24 {
                            self.screen = PauseScreen::MainMenu;
                            self.gpu_dirty = true;
                            sfx_out.push(SfxEvent::local(SfxKind::Footstep));
                        }
                    }
                }
            }
        }

        PauseAction::None
    }

    /// Backwards-compatible wrapper mapping `vsync` bool to `FramePaceMode`.
    #[allow(clippy::too_many_arguments)]
    pub fn sync_grid(
        &mut self,
        campaign: &CampaignDirector,
        combat: &CombatArenaState,
        editor: &WorldEditorState,
        player: &PlayerState,
        glyph_mode: bool,
        vsync: bool,
        bgm_on: bool,
        pad_connected: bool,
    ) {
        let pace = if vsync {
            FramePaceMode::Vsync
        } else {
            FramePaceMode::Gsync141
        };
        self.sync_grid_with_pace(
            campaign,
            combat,
            editor,
            player,
            glyph_mode,
            pace,
            bgm_on,
            pad_connected,
        );
    }

    /// Rebuilds the `64 x 26` GPU character + style grid with 3-mode G-SYNC Frame Pacer badge!
    #[allow(clippy::too_many_arguments)]
    pub fn sync_grid_with_pace(
        &mut self,
        campaign: &CampaignDirector,
        combat: &CombatArenaState,
        editor: &WorldEditorState,
        player: &PlayerState,
        glyph_mode: bool,
        pace_mode: FramePaceMode,
        bgm_on: bool,
        pad_connected: bool,
    ) {
        let mix = if bgm_on {
            AudioMixMode::AdaptiveFull
        } else {
            AudioMixMode::CombatFocus
        };
        self.sync_grid_with_audio_mix(
            campaign,
            combat,
            editor,
            player,
            glyph_mode,
            pace_mode,
            mix,
            pad_connected,
        );
    }


    pub fn write_upgrade_bench_grid(&mut self, ws: &WorldCampaignState, pad_connected: bool) {
        self.grid.clear();
        self.grid.fill_row_bg(0, BG_HEADER);
        self.grid.fill_row_bg(1, BG_HEADER);
        self.grid.write_centered(
            0,
            "PROJECT: TURYN V2.9.1 :: PANOPTICON ARTIFACT UPGRADE FORGE",
            FG_CYAN,
        );
        let sub = format!(
            "CR:{} | CORES:{} | DOSSIERS:{}/8 | NAVIER:{}/4 | SEC:{}",
            ws.breach_credits,
            ws.astral_cores_banked,
            ws.recovered_dossier_count(),
            ws.visited_navier_district_count(),
            ws.unlocked_sector_count()
        );
        self.grid.write_centered(1, &sub, FG_GOLD);

        self.grid.fill_row_bg(3, BG_SUBPILL);
        let active_stats = format!(
            "BONUSES :: DMG:{:.0}% | MAX HP:{:.0} | 6:ASTR BOUNCES:{}",
            ws.weapon_damage_multiplier() * 100.0,
            ws.max_hp_ceiling(),
            3 + ws.extra_astrolabe_bounces()
        );
        self.grid.write_centered(3, &active_stats, FG_EMERALD);

        let tracks: [(&str, &str, [&str; 4]); 3] = [
            (
                "1. GAUSS & BALLISTIC OVERCLOCK",
                "BOOSTS ALL 6 WEAPONS & SPEEDS RAIL/CHAKRAM COOLDOWN",
                [
                    "T0: BASE CALIBRATION (100% DMG)",
                    "T1: +12% DMG & +10% CYCLE RATE",
                    "T2: +24% DMG & +18% CYCLE RATE",
                    "T3: +36% DMG & +25% CYCLE [MAX]",
                ],
            ),
            (
                "2. SOMATIC & CHRONO-SHEAR MASTERY",
                "RAISES MAX HP CEILING & BOOSTS SUIT START OVERCHARGE",
                [
                    "T0: BASE SUIT (150 MAX HP)",
                    "T1: 175 MAX HP & +15 START HP",
                    "T2: 200 MAX HP & +30 START HP",
                    "T3: 225 MAX HP & +45 START [MAX]",
                ],
            ),
            (
                "3. ASTROLABE & SINGULARITY RESONANCE",
                "ADDS 6:ASTR BOUNCES & EXPANDS SINGULARITY WHIP RADIUS",
                [
                    "T0: 3 BOUNCES | 8.5M WHIP PULL",
                    "T1: 4 BOUNCES | 10.0M WHIP PULL",
                    "T2: 5 BOUNCES | 11.5M WHIP PULL",
                    "T3: 6 BOUNCES | 13.0M WHIP [MAX]",
                ],
            ),
        ];

        for (ti, (title, desc, tier_notes)) in tracks.iter().enumerate() {
            let base_r = 6 + ti * 5;
            let sel = ti == (self.selected_upgrade_track % 3);
            let tier = (ws.upgrade_tiers[ti] as usize).min(3);
            if sel {
                self.grid.fill_row_bg(base_r, BG_SELECTED);
                self.grid.fill_row_bg(base_r + 1, BG_SELECTED);
            }
            let pips = match tier {
                0 => "[TIER 0/3 | . . .]",
                1 => "[TIER 1/3 | + . .]",
                2 => "[TIER 2/3 | + + .]",
                _ => "[TIER 3/3 | + + +]",
            };
            let cost_tag = if let Some((cr_cost, core_cost)) = ws.next_upgrade_cost(ti) {
                format!("NEXT: {}CR + {}CORE", cr_cost, core_cost)
            } else {
                "MASTERED [MAX]".to_string()
            };
            self.grid.write_str(
                base_r,
                2,
                &format!("{} {}", if sel { ">>" } else { "  " }, title),
                if sel { FG_GOLD } else { FG_WHITE },
            );
            let r_col = MENU_COLS.saturating_sub(pips.len() + 3);
            self.grid.write_str(base_r, r_col, pips, FG_CYAN);
            self.grid.write_str(base_r + 1, 5, desc, FG_SLATE);
            self.grid.write_str(base_r + 2, 5, tier_notes[tier], FG_EMERALD);
            let c_col = MENU_COLS.saturating_sub(cost_tag.len() + 3);
            let affordable = ws.can_afford_upgrade(ti);
            self.grid.write_str(
                base_r + 2,
                c_col,
                &cost_tag,
                if tier >= 3 {
                    FG_GOLD
                } else if affordable {
                    FG_CYAN
                } else {
                    FG_CRIMSON
                },
            );
        }

        self.grid.fill_row_bg(23, BG_SUBPILL);
        self.grid.write_centered(
            23,
            "LT/RMB AIR ORB = SINGULARITY WHIP | RB/Q 6:ASTR = RECALL",
            FG_GOLD,
        );
        self.grid.fill_row_bg(25, BG_SUBPILL);
        self.grid.write_centered(
            25,
            if pad_connected {
                "DPAD U/D:SELECT TRACK | A:FORGE UPGRADE | B:PAUSE | START:PLAY"
            } else {
                "W/S/CLICK:SELECT TRACK | ENTER/SPACE:FORGE UPGRADE | F6/ESC:CLOSE"
            },
            FG_EMERALD,
        );
        self.gpu_dirty = false;
    }

    /// Rebuilds the `64 x 26` GPU character + style grid with Milestone v2.2 4-mode `AudioMixMode` badge!
    #[allow(clippy::too_many_arguments)]
    pub fn sync_grid_with_audio_mix(
        &mut self,
        campaign: &CampaignDirector,
        combat: &CombatArenaState,
        editor: &WorldEditorState,
        player: &PlayerState,
        glyph_mode: bool,
        pace_mode: FramePaceMode,
        audio_mix: AudioMixMode,
        pad_connected: bool,
    ) {
        if !self.open {
            return;
        }
        self.grid.clear();

        match self.screen {
            PauseScreen::MainMenu => {
                self.grid.fill_row_bg(0, BG_HEADER);
                self.grid.fill_row_bg(1, BG_HEADER);
                self.grid.write_centered(
                    0,
                    "PROJECT: TURYN V2.9.1 :: PAUSE & PANOPTICON COMMAND DECK",
                    FG_CYAN,
                );
                let camp_badge = if campaign.completed {
                    format!("VICTORY [{}]", campaign.rank_label(combat.score, player.peak_speed_ups))
                } else if campaign.active {
                    format!("CAMPAIGN STG {}/3", campaign.current_stage + 1)
                } else {
                    "FREEPLAY / FORGE".to_string()
                };
                let hdr_sub = format!(
                    "{} | SCR:{} | KILLS:{} | PK:{:.0} UPS | {}",
                    camp_badge,
                    combat.score,
                    combat.kills,
                    player.peak_speed_ups,
                    if pad_connected { "XBOX:ON" } else { "KB+MOUSE" }
                );
                self.grid.write_centered(1, &hdr_sub, FG_EMERALD);

                let stg_names = [
                    "PANOPTICON SANCTUARY HUB",
                    "ACT1-1: SECTOR-7 CITADEL",
                    "ACT1-2: ESCHER MOLTEN ANVIL",
                    "ACT1-3: DYSON OVERLORD CORE",
                    "ACT1 BOSS: OSSUARY COLOSSUS",
                    "ACT2: FOLDING STAIRWELL",
                    "ACT2 BOSS: ESCHER MONOLITH",
                    "CITY: NAVIER FALLS II (N)",
                    "SKYLINE RELAY: NAVIER (J)",
                    "GAUNTLET: BREACH S-OMEGA",
                    "ACT3: INFINITY ABYSS (7)",
                    "ACT3 BOSS: SINGULARITY (8)",
                ];
                let rows: [(String, String); MENU_ROW_COUNT] = [
                    (
                        "RESUME GAME".to_string(),
                        if pad_connected {
                            "[A / START]".to_string()
                        } else {
                            "[ENTER / ESC]".to_string()
                        },
                    ),
                    (
                        "CONTROLS, HELP & LOGS".to_string(),
                        "[A:4 HELP TABS | X/F12:TELEM]".to_string(),
                    ),
                    (
                        "SANCTUARY HUB & SECTORS".to_string(),
                        format!("< {} >", stg_names[self.selected_campaign_stage % 12]),
                    ),
                    (
                        "3D FORGE WORLD EDITOR".to_string(),
                        if editor.active {
                            "[EXIT -> PLAY MODE]".to_string()
                        } else {
                            "[OPEN 3D FORGE (TAB/VIEW)]".to_string()
                        },
                    ),
                    (
                        "LEVEL SLOT (.OMLVL)".to_string(),
                        if pad_connected {
                            format!("< SLOT_{} : A=LOAD | X=SAVE >", editor.active_slot + 1)
                        } else {
                            format!("< SLOT_{} : ENT=LOAD | F5=SAVE >", editor.active_slot + 1)
                        },
                    ),
                    (
                        "RESTART / TELEM & REC".to_string(),
                        "[A:RESET | </>:LOGS | X/F8:REC]".to_string(),
                    ),
                    (
                        "AIM SENSITIVITY".to_string(),
                        format!("< {:.2}X (A/ENTER=1.00X) >", self.aim_sensitivity_scale),
                    ),
                    (
                        "VISION & G-SYNC PACE".to_string(),
                        format!(
                            "< {}:F3 | V:{} >",
                            if glyph_mode { "BRAILLE-GLYPH" } else { "HDR-PIXEL" },
                            pace_mode.menu_label()
                        ),
                    ),
                    (
                        "AUDIO & AI WAVES".to_string(),
                        format!(
                            "< M:{} | AI:{} >",
                            audio_mix.menu_tag(),
                            if combat.ai_enabled { "WAVES" } else { "PEACEFUL" }
                        ),
                    ),
                    (
                        "QUIT TO DESKTOP".to_string(),
                        "[CONFIRM EXIT]".to_string(),
                    ),
                ];

                for (idx, (left, right)) in rows.iter().enumerate() {
                    let gr = 4 + idx * 2;
                    let sel = idx == self.selected_row;
                    if sel {
                        self.grid.fill_row_bg(gr, BG_SELECTED);
                        self.grid.write_str(gr, 1, ">", FG_GOLD);
                    }
                    let fg_l = if idx == 9 {
                        if sel { FG_CRIMSON } else { FG_SLATE }
                    } else if sel {
                        FG_GOLD
                    } else {
                        FG_WHITE
                    };
                    let fg_r = if sel { FG_CYAN } else { FG_EMERALD };
                    self.grid.write_str(gr, 3, left, fg_l);
                    let r_col = MENU_COLS.saturating_sub(right.len() + 2);
                    self.grid.write_str(gr, r_col, right, fg_r);
                }

                self.grid.fill_row_bg(25, BG_SUBPILL);
                let foot = if pad_connected {
                    "DPAD/LS:NAV | LB/RB:ADJ | A:OK | X:SAVE | START/B:PLAY"
                } else {
                    "W/S/MOUSE:NAV | A/D:ADJ | ENT/CLK:OK | H:HELP | ESC:PLAY"
                };
                self.grid.write_centered(25, foot, FG_SLATE);
            }
            PauseScreen::ControlsAndHelp(tab) => {
                self.grid.fill_row_bg(0, BG_HEADER);
                self.grid.write_centered(
                    0,
                    "PROJECT: TURYN V2.9.1 :: CONTROLS & ENGINE REFERENCE MANUAL",
                    FG_CYAN,
                );

                // Row 2: 4 Clickable / LB-RB Selectable Tab Pills!
                self.grid.fill_row_bg(2, BG_SUBPILL);
                let tabs = [
                    (HelpTab::XboxPlay, "[1:XBOX PLAY]"),
                    (HelpTab::MouseKeyboardPlay, "[2:MOUSE+KB]"),
                    (HelpTab::ForgeEditor3D, "[3:3D FORGE]"),
                    (HelpTab::OmlvlAndTips, "[4:OMLVL+TIPS]"),
                ];
                for (i, &(t_id, lbl)) in tabs.iter().enumerate() {
                    let active = t_id == tab;
                    self.grid.write_str(
                        2,
                        1 + i * 16,
                        lbl,
                        if active { FG_GOLD } else { FG_SLATE },
                    );
                }

                let lines: &[(&str, &str)] = match tab {
                    HelpTab::XboxPlay => &[
                        ("LEFT STICK", "360 MOVE + AIR-STRAFE MOMENTUM"),
                        ("RIGHT STICK", "RADIAL DUAL-ZONE AIM + MAGNETISM"),
                        ("HOLD A BUTTON", "JUMP / AUTO-BUNNY-HOP (960+ UPS!)"),
                        ("B OR L3 (STICK)", "2-CHARGE DIRECTIONAL SPEED DASH"),
                        ("HOLD LT TRIGGER", "3D GRAPPLE HOOK (SDFS + BRIDGES)"),
                        ("LB | LT + LB", "TK CSG RIP | ASTRAL CORE YANK!"),
                        ("X BUTTON", "CHRONO-SHEAR 15% TIME DOME / SNAP"),
                        ("HOLD RT TRIGGER", "STRIP GEODESIC CAGE + CORE CRIT!"),
                        ("RB / Y BUTTON", "CSG BOMB (RB) / CYCLE WEAPON (Y)"),
                        ("DPAD LEFT | R3", "90D GRAV FOLD | DOSSIER/CORE PULL"),
                        ("DPAD UP / DOWN", "F3 VISOR+BRIDGES / SWITCH ARENA"),
                        ("TAP/HOLD VIEW", "TAP:3D FORGE | HOLD:REC .AVI+CSV"),
                        ("START (MENU)", "OPEN PAUSE, CAMPAIGN & HELP DECK"),
                    ],
                    HelpTab::MouseKeyboardPlay => &[
                        ("W A S D + MOUSE", "RAW WM_INPUT FPS LOOK & STRAFE"),
                        ("HOLD SPACEBAR", "AUTO-BUNNY-HOP + QUAKE AIR-STRAFE"),
                        ("LEFT SHIFT", "2-CHARGE DIRECTIONAL SPEED DASH"),
                        ("HOLD RMB OR E", "3D GRAPPLE HOOK + PENDULUM SWING"),
                        ("HOLD LMB", "FIRE EQUIPPED BOOMER WEAPON"),
                        ("1..6 / WHEEL", "1:RAIL 2:SHOT 3:CSG 4:GAZ 5:WRD 6:AST"),
                        ("X KEY | T KEY", "TK CSG SLAB RIP | 15% CHRONO DOME"),
                        ("Z KEY | F7 KEY", "90D GRAVITY FOLD | PANOPTICON HUB"),
                        ("F / LT ZIPLINE", "1360UPS ZIPLINE + SPC SUPER-VAULT"),
                        ("7 / 8 | N / J", "ACT3 ABYSS / BOSS | NAVIER CITY II"),
                        ("V KEY | F8 / F12", "GSYNC141-UNCAP-VSYNC | REC .AVI+CSV"),
                        ("F1 / F2 / F4", "COLOSSEUM / FORGE / DYSON ARENAS"),
                        ("F3 / F11 / H", "COGNITIVE VISOR+BRIDGES / HELP"),
                    ],
                    HelpTab::ForgeEditor3D => &[
                        ("TAB OR XBOX VIEW", "TOGGLE PLAY <-> 3D FORGE EDITOR"),
                        ("WASD+SPC/C | LS+A/L3", "6DOF FREE-FLY (+SHIFT/B 2.4X)"),
                        ("1..6 OR LB / RB", "SELECT 3D FORGE AUTHORING TOOL:"),
                        ("  TOOL 1: CSG-SCULPT", "CARVE CAVE SPHERE / ADD HOLO-BOX"),
                        ("  TOOL 2: OBJ[MESH]", "3D .OBJ GHOST + YAW & SCALE"),
                        ("  TOOL 3: AI[KIND]", "6 AI: DRONE/MANTIS/ARACHNE/WRTH"),
                        ("  TOOL 6: WORLD-SYS", "AIRLOCK/SWITCH/BULKHEAD/GRAV/PORT"),
                        ("  TOOL 5: GIZMO-DRAG", "HOLD LMB/RT DRAG, RMB/LT DELETE"),
                        ("WHEEL OR DPAD U/D", "RESIZE BRUSH OR ROTATE 15D YAW"),
                        ("[ ] OR DPAD L/R", "CYCLE .OBJ MESH / AI / SLOT 1-4"),
                        ("G KEY OR XBOX R3", "GRID SNAP (OFF / 0.5 / 1.0 / 2.0M)"),
                        ("Z / Y OR XBOX X", "64-STEP FULL WORLD UNDO / REDO"),
                        ("EXIT FORGE -> R", "PLAY-IN-EDITOR INSTANT REPLAY!"),
                    ],
                    HelpTab::OmlvlAndTips => &[
                        ("F5 / CTRL+S", "SAVE WORLD TO ACTIVE .OMLVL SLOT"),
                        ("F9 / CTRL+L", "LOAD ACTIVE .OMLVL (F6 NEXT SLOT)"),
                        ("0.5S HOT-RELOAD", "EDIT .OMLVL IN IDE -> AUTO-UPDATES"),
                        ("ASSETS/CUSTOM.OBJ", "DROP ANY .OBJ FOR LIVE MESH #4!"),
                        ("PANOPTICON HUB", "F7 OR PAUSE -> ASTROLABE PORTALS"),
                        ("ESCHER PORTALS", "SHOOT & BHOP THROUGH RAY-PORTALS!"),
                        ("SLAB+RAIL SYNERGY", "SHOOT FLYING X/LB SLAB -> 8M BLAST"),
                        ("F3 VISOR BRIDGES", "F3 SOLIDIFIES PHANTOM WALKWAYS!"),
                        ("256-CSG CULLING", "16X16 TILE-CONE BITMASK RAYMARCH"),
                        ("HYBRID DEPTH", "VS/PS D32F .OBJ + CS_5_0 3D SDF"),
                        ("48 KHZ SYNTH V2", "5-BIOME 3-STEM OST + SVF + REVRB"),
                        ("F8 RECORDER", "SAVES MPNG .AVI + .CSV + .LOG!"),
                        ("3 ACT BOSSES", "U:COLOSSUS | Y:MONOLITH | 8:SINGULR"),
                    ],
                };

                for (i, &(k, desc)) in lines.iter().take(20).enumerate() {
                    let gr = 4 + i;
                    self.grid.write_str(gr, 2, k, FG_CYAN);
                    self.grid.write_str(gr, 23, ":", FG_SLATE);
                    self.grid.write_str(gr, 25, desc, FG_WHITE);
                }

                self.grid.fill_row_bg(24, BG_SUBPILL);
                self.grid.fill_row_bg(25, BG_SUBPILL);
                self.grid.write_centered(
                    24,
                    if pad_connected {
                        "LB / RB / DPAD L-R: SWITCH HELP TAB (1..4)"
                    } else {
                        "LEFT / RIGHT / 1..4 / CLICK TAB: SWITCH HELP PAGE"
                    },
                    FG_GOLD,
                );
                self.grid.write_centered(
                    25,
                    if pad_connected {
                        "PRESS Y:LIVE TELEMETRY+LOGS | B/A:PAUSE | START:PLAY"
                    } else {
                        "PRESS F12/5:TELEMETRY+LOGS | ESC/ENTER:BACK TO PAUSE"
                    },
                    FG_EMERALD,
                );
            }
            PauseScreen::ArtifactUpgradeBench => {
                self.write_upgrade_bench_grid(&campaign.world_state, pad_connected);
            }
            PauseScreen::TelemetryAndLogs => {
                // Populated dynamically with live hardware telemetry & logs in main loop!
                self.grid.fill_row_bg(0, BG_HEADER);
                self.grid.write_centered(
                    0,
                    "PROJECT: TURYN V2.9.1 :: HARDWARE TELEMETRY, RECORDER & LOGS",
                    FG_CYAN,
                );
            }
        }

        self.gpu_dirty = false;
    }
}

// =============================================================================
// 3-Stage Vertical-Slice `.omlvl` Arena Campaign Director (`OmegaGame v1.0.0`)
// =============================================================================


// =============================================================================
// Milestone v2.3 Free-Roam Multi-District Campaign State & Persistent Streaming
// (`saves/turyn_campaign.cfg` + Per-District CSG Structural Breach Cache!)
// =============================================================================

pub const MAX_TRACKED_DISTRICTS: usize = 12;

/// Milestone v2.4 Four Interconnected Free-Roam Navier Falls Story Districts!
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum NavierSubDistrict {
    CivicGorgeAndDam = 0,
    SouthHydroHarbor = 1,
    SubterraneanMonorailSump = 2,
    BlacksiteBreachPlaza = 3,
}

impl NavierSubDistrict {
    #[inline]
    pub fn classify(pos: Vec3) -> Self {
        if pos.y < -3.65 && pos.z.abs() <= 31.0 && pos.x.abs() <= 18.0 {
            Self::SubterraneanMonorailSump
        } else if pos.z < -36.0 {
            Self::SouthHydroHarbor
        } else if pos.x.abs() >= 38.0 {
            Self::BlacksiteBreachPlaza
        } else {
            Self::CivicGorgeAndDam
        }
    }

    pub fn banner_title(self) -> &'static str {
        match self {
            Self::CivicGorgeAndDam => "D1: CIVIC GORGE & HYDRO-DAM",
            Self::SouthHydroHarbor => "D2: SOUTH HYDRO-HARBOR BASTION",
            Self::SubterraneanMonorailSump => "D3: SUBTERRANEAN MONORAIL SUMP",
            Self::BlacksiteBreachPlaza => "D4: BLACKSITE-7 BREACH PLAZA",
        }
    }
}

/// Milestone v2.5 Dynamic 3-State Navier Falls Weather System!
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavierWeatherState {
    ClearTwilight = 0,
    NeonRainSquall = 1,
    HydroElectricalStorm = 2,
}

impl NavierWeatherState {
    #[inline]
    pub fn from_u8(v: u8) -> Self {
        match v % 3 {
            0 => Self::ClearTwilight,
            1 => Self::NeonRainSquall,
            _ => Self::HydroElectricalStorm,
        }
    }

    #[inline]
    pub fn next(self) -> Self {
        Self::from_u8((self as u8) + 1)
    }

    #[inline]
    pub fn hud_title(self) -> &'static str {
        match self {
            Self::ClearTwilight => "CLEAR TWILIGHT",
            Self::NeonRainSquall => "NEON RAIN-SQUALL",
            Self::HydroElectricalStorm => "HYDRO-ELECTRICAL STORM",
        }
    }

    #[inline]
    pub fn short_tag(self) -> &'static str {
        match self {
            Self::ClearTwilight => "CLEAR",
            Self::NeonRainSquall => "SQUALL",
            Self::HydroElectricalStorm => "STORM",
        }
    }
}

#[derive(Clone, Debug)]
pub struct WorldCampaignState {
    pub active_district_id: u8,
    pub player_hp: f32,
    pub overcharge_bonus: f32,
    pub breach_credits: u32,
    pub astral_cores_banked: u32,
    pub unlocked_sectors_mask: u32,
    pub recovered_dossiers_mask: u16,
    pub upgrade_tiers: [u8; 3], // [Gauss/Ballistic, Somatic/Chrono, Astrolabe/Relic] (0..=3)
    pub visited_navier_districts_mask: u8,
    pub claimed_relic_caches_mask: u8,
    pub navier_harbor_warden_cleared: bool,
    pub navier_weather_mode: u8,
    pub navier_contract_stage: u8,
    pub navier_story_contract_cleared: bool,
    pub district_csg_caches: [Vec<CsgBrush>; MAX_TRACKED_DISTRICTS],
}

impl Default for WorldCampaignState {
    fn default() -> Self {
        Self::new()
    }
}

impl WorldCampaignState {
    pub fn new() -> Self {
        Self {
            active_district_id: 0,
            player_hp: 100.0,
            overcharge_bonus: 0.0,
            breach_credits: 600,
            astral_cores_banked: 2,
            unlocked_sectors_mask: (1 << 0) | (1 << 1) | (1 << 8),
            recovered_dossiers_mask: 0,
            upgrade_tiers: [0, 0, 0],
            visited_navier_districts_mask: 1, // D1 Civic Gorge starting zone
            claimed_relic_caches_mask: 0,
            navier_harbor_warden_cleared: false,
            navier_weather_mode: 0,
            navier_contract_stage: 0,
            navier_story_contract_cleared: false,
            district_csg_caches: std::array::from_fn(|_| Vec::new()),
        }
    }

    #[inline]
    pub fn weapon_damage_multiplier(&self) -> f32 {
        1.0 + 0.12 * (self.upgrade_tiers[0].min(3) as f32)
    }

    #[inline]
    pub fn max_hp_ceiling(&self) -> f32 {
        150.0 + 25.0 * (self.upgrade_tiers[1].min(3) as f32)
    }

    #[inline]
    pub fn starting_hp_floor(&self) -> f32 {
        100.0 + 15.0 * (self.upgrade_tiers[1].min(3) as f32)
    }

    #[inline]
    pub fn extra_astrolabe_bounces(&self) -> u8 {
        self.upgrade_tiers[2].min(3)
    }

    #[inline]
    pub fn recovered_dossier_count(&self) -> u32 {
        (self.recovered_dossiers_mask & 0x03FE).count_ones()
    }

    #[inline]
    pub fn visited_navier_district_count(&self) -> u32 {
        (self.visited_navier_districts_mask & 0x0F).count_ones()
    }

    /// Marks a Navier Falls sub-district visited; awards `+150 CR` discovery bonus on first entry!
    pub fn observe_navier_subdistrict(&mut self, sub: NavierSubDistrict) -> bool {
        let bit = 1u8 << (sub as u8);
        if (self.visited_navier_districts_mask & bit) == 0 {
            self.visited_navier_districts_mask |= bit;
            self.breach_credits = self.breach_credits.saturating_add(150);
            true
        } else {
            false
        }
    }

    /// Claims a Subterranean Relic Cache (`+350 CR + 2 Astral Cores`) once per campaign profile!
    pub fn claim_relic_cache(&mut self, cache_id: u8) -> bool {
        let bit = 1u8 << (cache_id.clamp(1, 7) - 1);
        if (self.claimed_relic_caches_mask & bit) == 0 {
            self.claimed_relic_caches_mask |= bit;
            self.breach_credits = self.breach_credits.saturating_add(350);
            self.astral_cores_banked = self.astral_cores_banked.saturating_add(2);
            true
        } else {
            false
        }
    }

    /// Records defeating the South Hydro-Harbor Leviathan Warden Mini-Boss (`+600 CR + 2 Astral Cores`)!
    pub fn record_harbor_warden_victory(&mut self) -> bool {
        if !self.navier_harbor_warden_cleared {
            self.navier_harbor_warden_cleared = true;
            self.breach_credits = self.breach_credits.saturating_add(600);
            self.astral_cores_banked = self.astral_cores_banked.saturating_add(2);
            true
        } else {
            self.breach_credits = self.breach_credits.saturating_add(200);
            false
        }
    }

    #[inline]
    pub fn weather_state(&self) -> NavierWeatherState {
        NavierWeatherState::from_u8(self.navier_weather_mode)
    }

    pub fn set_navier_weather(&mut self, w: NavierWeatherState) {
        self.navier_weather_mode = w as u8;
    }

    /// Cycles Dynamic Navier Weather (`0: Clear Twilight -> 1: Neon Rain-Squall -> 2: Hydro-Electrical Storm`)!
    pub fn cycle_navier_weather(&mut self) -> NavierWeatherState {
        let nxt = self.weather_state().next();
        self.navier_weather_mode = nxt as u8;
        nxt
    }

    /// Stage 1 of *Operation: Floodgate Breach* (D3 Sump Conduit): `+300 CR + 1 Core`, escalates weather to `NeonRainSquall`!
    pub fn record_contract_stage1_sump_conduit(&mut self) -> bool {
        if self.navier_weather_mode < (NavierWeatherState::NeonRainSquall as u8) {
            self.navier_weather_mode = NavierWeatherState::NeonRainSquall as u8;
        }
        if self.navier_contract_stage < 2 && !self.navier_story_contract_cleared {
            self.navier_contract_stage = 2;
            self.breach_credits = self.breach_credits.saturating_add(300);
            self.astral_cores_banked = self.astral_cores_banked.saturating_add(1);
            true
        } else {
            self.breach_credits = self.breach_credits.saturating_add(100);
            false
        }
    }

    /// Stage 2 of *Operation: Floodgate Breach* (D1 North Dam Twin Surge Relays): `+400 CR + 1 Core`, escalates weather to `HydroElectricalStorm`!
    pub fn record_contract_stage2_dam_relays(&mut self) -> bool {
        self.navier_weather_mode = NavierWeatherState::HydroElectricalStorm as u8;
        if self.navier_contract_stage < 3 && !self.navier_story_contract_cleared {
            self.navier_contract_stage = 3;
            self.breach_credits = self.breach_credits.saturating_add(400);
            self.astral_cores_banked = self.astral_cores_banked.saturating_add(1);
            true
        } else {
            self.breach_credits = self.breach_credits.saturating_add(125);
            false
        }
    }

    /// Stage 3 Finale of *Operation: Floodgate Breach* (D4 Breach Plaza Archon Titan): `+800 CR + 3 Astral Cores`!
    pub fn record_breach_titan_contract_victory(&mut self) -> bool {
        self.navier_contract_stage = 4;
        if !self.navier_story_contract_cleared {
            self.navier_story_contract_cleared = true;
            self.breach_credits = self.breach_credits.saturating_add(800);
            self.astral_cores_banked = self.astral_cores_banked.saturating_add(3);
            true
        } else {
            self.breach_credits = self.breach_credits.saturating_add(250);
            false
        }
    }

    #[inline]
    pub fn unlocked_sector_count(&self) -> u32 {
        self.unlocked_sectors_mask.count_ones()
    }

    pub fn next_upgrade_cost(&self, track_idx: usize) -> Option<(u32, u32)> {
        let tier = *self.upgrade_tiers.get(track_idx)?;
        match tier {
            0 => Some((450, 1)),
            1 => Some((900, 2)),
            2 => Some((1500, 3)),
            _ => None,
        }
    }

    pub fn can_afford_upgrade(&self, track_idx: usize) -> bool {
        if let Some((cr, cores)) = self.next_upgrade_cost(track_idx) {
            self.breach_credits >= cr && self.astral_cores_banked >= cores
        } else {
            false
        }
    }

    pub fn try_purchase_upgrade_track(&mut self, track_idx: usize) -> bool {
        if track_idx >= 3 {
            return false;
        }
        let (cr, cores) = match self.next_upgrade_cost(track_idx) {
            Some(v) => v,
            None => return false,
        };
        if self.breach_credits < cr || self.astral_cores_banked < cores {
            return false;
        }
        self.breach_credits -= cr;
        self.astral_cores_banked -= cores;
        self.upgrade_tiers[track_idx] += 1;
        self.overcharge_bonus = 15.0 * (self.upgrade_tiers[1].min(3) as f32);
        self.player_hp = self.player_hp.max(self.starting_hp_floor());
        true
    }

    pub fn record_dossier_discovery(&mut self, doc_id: u8) -> bool {
        let bit = 1u16 << (doc_id.clamp(1, 14));
        if (self.recovered_dossiers_mask & bit) == 0 {
            self.recovered_dossiers_mask |= bit;
            self.breach_credits = self.breach_credits.saturating_add(250);
            self.astral_cores_banked = self.astral_cores_banked.saturating_add(1);
            true
        } else {
            false
        }
    }

    /// Snapshots outgoing district CSG breaches & player HP before a portal or hub transition!
    pub fn snapshot_outgoing_district(&mut self, world: &SdfCsgWorld, combat: &CombatArenaState) {
        let did = (self.active_district_id as usize) % MAX_TRACKED_DISTRICTS;
        self.district_csg_caches[did] = world.brushes.clone();
        if combat.player_hp > 0.0 {
            self.player_hp = combat.player_hp.clamp(25.0, self.max_hp_ceiling());
        }
    }

    /// Applies persistent mastery modifiers, unlocked sector bit, carried HP, and cached CSG breaches
    /// when streaming into `new_district_id`!
    pub fn enter_district(
        &mut self,
        new_district_id: u8,
        is_hub: bool,
        world: &mut SdfCsgWorld,
        combat: &mut CombatArenaState,
    ) {
        let did = (new_district_id as usize) % MAX_TRACKED_DISTRICTS;
        self.active_district_id = did as u8;
        self.unlocked_sectors_mask |= 1u32 << (did.min(30));

        combat.weapon_damage_mult = self.weapon_damage_multiplier();
        combat.max_hp_ceiling = self.max_hp_ceiling();
        combat.extra_astrolabe_bounces = self.extra_astrolabe_bounces();

        let floor_hp = self.starting_hp_floor();
        if is_hub {
            self.player_hp = self.player_hp.max(floor_hp);
        }
        combat.player_hp = self.player_hp.max(if is_hub { floor_hp } else { 50.0 }).min(combat.max_hp_ceiling);

        if !self.district_csg_caches[did].is_empty() {
            let cached_copy = self.district_csg_caches[did].clone();
            world.restore_brushes_from_cache(&cached_copy);
        }
    }

    pub fn sync_modifiers_to_combat(&self, combat: &mut CombatArenaState) {
        combat.weapon_damage_mult = self.weapon_damage_multiplier();
        combat.max_hp_ceiling = self.max_hp_ceiling();
        combat.extra_astrolabe_bounces = self.extra_astrolabe_bounces();
        if combat.player_hp < self.starting_hp_floor() && combat.kills == 0 && combat.wave == 0 {
            combat.player_hp = self.starting_hp_floor();
        }
    }

    pub fn serialize(&self) -> String {
        format!(
            "# Project: Turyn v2.9.1 Persistent Free-Roam WorldCampaignState
             active_district_id={}
             player_hp={:.2}
             overcharge_bonus={:.2}
             breach_credits={}
             astral_cores_banked={}
             unlocked_sectors_mask={}
             recovered_dossiers_mask={}
             upgrade_tier_gauss={}
             upgrade_tier_somatic={}
             upgrade_tier_astrolabe={}
             visited_navier_districts_mask={}
             claimed_relic_caches_mask={}
             navier_harbor_warden_cleared={}
             navier_weather_mode={}
             navier_contract_stage={}
             navier_story_contract_cleared={}
",
            self.active_district_id,
            self.player_hp,
            self.overcharge_bonus,
            self.breach_credits,
            self.astral_cores_banked,
            self.unlocked_sectors_mask,
            self.recovered_dossiers_mask,
            self.upgrade_tiers[0],
            self.upgrade_tiers[1],
            self.upgrade_tiers[2],
            self.visited_navier_districts_mask,
            self.claimed_relic_caches_mask,
            if self.navier_harbor_warden_cleared { 1 } else { 0 },
            self.navier_weather_mode % 3,
            self.navier_contract_stage.min(4),
            if self.navier_story_contract_cleared { 1 } else { 0 },
        )
    }

    pub fn parse(text: &str) -> Self {
        let mut st = Self::new();
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                let key = k.trim();
                let val = v.trim();
                match key {
                    "active_district_id" => {
                        if let Ok(x) = val.parse::<u8>() {
                            st.active_district_id = x % (MAX_TRACKED_DISTRICTS as u8);
                        }
                    }
                    "player_hp" => {
                        if let Ok(x) = val.parse::<f32>() {
                            st.player_hp = x.clamp(1.0, 250.0);
                        }
                    }
                    "overcharge_bonus" => {
                        if let Ok(x) = val.parse::<f32>() {
                            st.overcharge_bonus = x.clamp(0.0, 100.0);
                        }
                    }
                    "breach_credits" => {
                        if let Ok(x) = val.parse::<u32>() {
                            st.breach_credits = x;
                        }
                    }
                    "astral_cores_banked" => {
                        if let Ok(x) = val.parse::<u32>() {
                            st.astral_cores_banked = x;
                        }
                    }
                    "unlocked_sectors_mask" => {
                        if let Ok(x) = val.parse::<u32>() {
                            st.unlocked_sectors_mask = x;
                        }
                    }
                    "recovered_dossiers_mask" => {
                        if let Ok(x) = val.parse::<u16>() {
                            st.recovered_dossiers_mask = x;
                        }
                    }
                    "upgrade_tier_gauss" => {
                        if let Ok(x) = val.parse::<u8>() {
                            st.upgrade_tiers[0] = x.min(3);
                        }
                    }
                    "upgrade_tier_somatic" => {
                        if let Ok(x) = val.parse::<u8>() {
                            st.upgrade_tiers[1] = x.min(3);
                        }
                    }
                    "upgrade_tier_astrolabe" => {
                        if let Ok(x) = val.parse::<u8>() {
                            st.upgrade_tiers[2] = x.min(3);
                        }
                    }
                    "visited_navier_districts_mask" => {
                        if let Ok(x) = val.parse::<u8>() {
                            st.visited_navier_districts_mask = x & 0x0F;
                        }
                    }
                    "claimed_relic_caches_mask" => {
                        if let Ok(x) = val.parse::<u8>() {
                            st.claimed_relic_caches_mask = x;
                        }
                    }
                    "navier_harbor_warden_cleared" => {
                        st.navier_harbor_warden_cleared = val == "1" || val.eq_ignore_ascii_case("true");
                    }
                    "navier_weather_mode" => {
                        if let Ok(x) = val.parse::<u8>() {
                            st.navier_weather_mode = x % 3;
                        }
                    }
                    "navier_contract_stage" => {
                        if let Ok(x) = val.parse::<u8>() {
                            st.navier_contract_stage = x.min(4);
                        }
                    }
                    "navier_story_contract_cleared" => {
                        st.navier_story_contract_cleared = val == "1" || val.eq_ignore_ascii_case("true");
                    }
                    _ => {}
                }
            }
        }
        st
    }

    pub fn load_or_default(path: &Path) -> Self {
        read_verified_cfg_with_backup(path)
            .map(|s| Self::parse(&s))
            .unwrap_or_else(|_| Self::new())
    }

    pub fn save_to_disk(&self, path: &Path) -> Result<(), String> {
        atomic_write_verified_cfg(path, &self.serialize())
    }
}

pub struct CampaignDirector {
    pub active: bool,
    pub current_stage: usize, // 0, 1, 2
    pub stage_transition_timer: f32,
    pub elapsed_sec: f32,
    pub completed: bool,
    pub world_state: WorldCampaignState,
}

impl Default for CampaignDirector {
    fn default() -> Self {
        Self::new()
    }
}

impl CampaignDirector {
    pub fn new() -> Self {
        Self {
            active: false,
            current_stage: 0,
            stage_transition_timer: 0.0,
            elapsed_sec: 0.0,
            completed: false,
            world_state: WorldCampaignState::new(),
        }
    }

    pub fn stage_filename(stage_idx: usize) -> &'static str {
        match stage_idx % 3 {
            0 => "campaign_1_citadel.omlvl",
            1 => "campaign_2_molten_core.omlvl",
            _ => "campaign_3_dyson_overlord.omlvl",
        }
    }

    pub fn stage_title(stage_idx: usize) -> &'static str {
        match stage_idx % 3 {
            0 => "STAGE 1: CYBER CITADEL BREACH",
            1 => "STAGE 2: MOLTEN ANVIL CORE",
            _ => "STAGE 3: DYSON OVERLORD FINALE",
        }
    }

    pub const HUB_FILENAME: &'static str = "hub_panopticon.omlvl";
    pub const BOSS_FILENAME: &'static str = "boss_sector7_colossus.omlvl";
    pub const ACT2_STAIRWELL_FILENAME: &'static str = "act2_folding_stairwell.omlvl";
    pub const ACT2_BOSS_FILENAME: &'static str = "boss_act2_escher_monolith.omlvl";
    pub const NAVIER_FALLS_FILENAME: &'static str = "navier_falls_district.omlvl";
    pub const GAUNTLET_FILENAME: &'static str = "gauntlet_breach_alpha.omlvl";
    pub const ACT3_ABYSS_FILENAME: &'static str = "act3_event_infinity_abyss.omlvl";
    pub const ACT3_BOSS_FILENAME: &'static str = "boss_act3_cognitive_singularity.omlvl";

    pub fn ensure_campaign_levels_on_disk(&self, levels_dir: &Path, meshes: &MeshWorld) {
        let _ = fs::create_dir_all(levels_dir);
        let hub_p = levels_dir.join(Self::HUB_FILENAME);
        if !hub_p.exists() {
            let _ = build_panopticon_sanctuary_hub_omlvl(meshes).save_to_file(&hub_p);
        }
        let boss_p = levels_dir.join(Self::BOSS_FILENAME);
        if !boss_p.exists() {
            let _ = build_boss_colossus_shaft_omlvl(meshes).save_to_file(&boss_p);
        }
        let act2_p = levels_dir.join(Self::ACT2_STAIRWELL_FILENAME);
        if !act2_p.exists() {
            let _ = build_act2_folding_stairwell_omlvl(meshes).save_to_file(&act2_p);
        }
        let act2_boss_p = levels_dir.join(Self::ACT2_BOSS_FILENAME);
        if !act2_boss_p.exists() {
            let _ = build_act2_boss_monolith_omlvl(meshes).save_to_file(&act2_boss_p);
        }
        let navier_p = levels_dir.join(Self::NAVIER_FALLS_FILENAME);
        if !navier_p.exists() {
            let _ = build_navier_falls_district_omlvl(meshes).save_to_file(&navier_p);
        }
        let gaunt_p = levels_dir.join(Self::GAUNTLET_FILENAME);
        if !gaunt_p.exists() {
            let _ = build_breach_gauntlet_omlvl(meshes).save_to_file(&gaunt_p);
        }
        let act3_p = levels_dir.join(Self::ACT3_ABYSS_FILENAME);
        if !act3_p.exists() {
            let _ = build_act3_event_infinity_abyss_omlvl(meshes).save_to_file(&act3_p);
        }
        let act3_boss_p = levels_dir.join(Self::ACT3_BOSS_FILENAME);
        if !act3_boss_p.exists() {
            let _ = build_act3_boss_singularity_omlvl(meshes).save_to_file(&act3_boss_p);
        }
        let docs = build_three_campaign_stages(meshes);
        for (i, doc) in docs.iter().enumerate() {
            let p = levels_dir.join(Self::stage_filename(i));
            if !p.exists() {
                let _ = doc.save_to_file(&p);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start_boss_colossus_arena(
        &mut self,
        levels_dir: &Path,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        inter: &mut InteractiveWorldState,
        editor: &mut WorldEditorState,
        player: &mut PlayerState,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        self.active = false;
        self.stage_transition_timer = 0.0;
        editor.active = false;
        combat.ai_enabled = true;
        let p = levels_dir.join(Self::BOSS_FILENAME);
        let doc = LevelDocument::load_from_file(&p)
            .unwrap_or_else(|_| build_boss_colossus_shaft_omlvl(meshes));
        doc.apply_to_world_with_interactives(world, meshes, combat, Some(inter), player, true);
        inter.is_hub_world = false;
        inter.set_banner("ACT I BOSS: SECTOR-7 POLYHEDRAL OSSUARY COLOSSUS");
        editor.pie_snapshot = Some(doc);
        editor.set_toast("BOSS: OSSUARY COLOSSUS");
        sfx_out.push(SfxEvent::local(SfxKind::BossPhaseRoar));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start_breach_gauntlet_arena(
        &mut self,
        levels_dir: &Path,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        inter: &mut InteractiveWorldState,
        editor: &mut WorldEditorState,
        player: &mut PlayerState,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        self.active = false;
        self.stage_transition_timer = 0.0;
        editor.active = false;
        combat.ai_enabled = true;
        let p = levels_dir.join(Self::GAUNTLET_FILENAME);
        let doc = LevelDocument::load_from_file(&p)
            .unwrap_or_else(|_| build_breach_gauntlet_omlvl(meshes));
        doc.apply_to_world_with_interactives(world, meshes, combat, Some(inter), player, true);
        inter.is_hub_world = false;
        inter.set_banner("CONTAINMENT BREACH GAUNTLET: SEVER 4 REALITY ANCHORS (<90S)");
        editor.pie_snapshot = Some(doc);
        editor.set_toast("GAUNTLET: BREACH ALPHA");
        sfx_out.push(SfxEvent::local(SfxKind::PortalEventWarp));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start_act2_folding_stairwell_arena(
        &mut self,
        levels_dir: &Path,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        inter: &mut InteractiveWorldState,
        editor: &mut WorldEditorState,
        player: &mut PlayerState,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        self.active = false;
        self.stage_transition_timer = 0.0;
        editor.active = false;
        combat.ai_enabled = true;
        let p = levels_dir.join(Self::ACT2_STAIRWELL_FILENAME);
        let doc = LevelDocument::load_from_file(&p)
            .unwrap_or_else(|_| build_act2_folding_stairwell_omlvl(meshes));
        doc.apply_to_world_with_interactives(world, meshes, combat, Some(inter), player, true);
        inter.is_hub_world = false;
        inter.set_banner("ACT II: THE FOLDING ESCHER STAIRWELL");
        editor.pie_snapshot = Some(doc);
        editor.set_toast("ACT II: FOLDING STAIRWELL");
        sfx_out.push(SfxEvent::local(SfxKind::GravityFoldShift));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start_act2_boss_monolith_arena(
        &mut self,
        levels_dir: &Path,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        inter: &mut InteractiveWorldState,
        editor: &mut WorldEditorState,
        player: &mut PlayerState,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        self.active = false;
        self.stage_transition_timer = 0.0;
        editor.active = false;
        combat.ai_enabled = true;
        let p = levels_dir.join(Self::ACT2_BOSS_FILENAME);
        let doc = LevelDocument::load_from_file(&p)
            .unwrap_or_else(|_| build_act2_boss_monolith_omlvl(meshes));
        doc.apply_to_world_with_interactives(world, meshes, combat, Some(inter), player, true);
        inter.is_hub_world = false;
        inter.set_banner("ACT II BOSS: THE SENTIENT ESCHER MONOLITH");
        editor.pie_snapshot = Some(doc);
        editor.set_toast("ACT II BOSS: ESCHER MONOLITH");
        sfx_out.push(SfxEvent::local(SfxKind::BossPhaseRoar));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start_navier_falls_district_arena(
        &mut self,
        levels_dir: &Path,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        inter: &mut InteractiveWorldState,
        editor: &mut WorldEditorState,
        player: &mut PlayerState,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        self.active = false;
        self.stage_transition_timer = 0.0;
        editor.active = false;
        combat.ai_enabled = true;
        self.world_state.snapshot_outgoing_district(world, combat);
        let p = levels_dir.join(Self::NAVIER_FALLS_FILENAME);
        let doc = LevelDocument::load_from_file(&p)
            .unwrap_or_else(|_| build_navier_falls_district_omlvl(meshes));
        doc.apply_to_world_with_interactives(world, meshes, combat, Some(inter), player, true);
        self.world_state.enter_district(8, false, world, combat);
        inter.is_hub_world = false;
        inter.set_banner("NAVIER FALLS II [176X168M SKYLINE, HARBOR PIER & 1360UPS ZIPLINES]");
        editor.pie_snapshot = Some(doc);
        editor.set_toast("CITY: NAVIER FALLS II");
        sfx_out.push(SfxEvent::local(SfxKind::PortalEventWarp));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start_act3_event_infinity_abyss_arena(
        &mut self,
        levels_dir: &Path,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        inter: &mut InteractiveWorldState,
        editor: &mut WorldEditorState,
        player: &mut PlayerState,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        self.active = false;
        self.stage_transition_timer = 0.0;
        editor.active = false;
        combat.ai_enabled = true;
        let p = levels_dir.join(Self::ACT3_ABYSS_FILENAME);
        let doc = LevelDocument::load_from_file(&p)
            .unwrap_or_else(|_| build_act3_event_infinity_abyss_omlvl(meshes));
        doc.apply_to_world_with_interactives(world, meshes, combat, Some(inter), player, true);
        inter.is_hub_world = false;
        inter.set_banner("ACT III: EVENT INFINITY CORE [BLACKSITE-7 SINGULARITY ABYSS]");
        editor.pie_snapshot = Some(doc);
        editor.set_toast("ACT III: EVENT INFINITY ABYSS");
        sfx_out.push(SfxEvent::local(SfxKind::PortalEventWarp));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start_act3_boss_singularity_arena(
        &mut self,
        levels_dir: &Path,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        inter: &mut InteractiveWorldState,
        editor: &mut WorldEditorState,
        player: &mut PlayerState,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        self.active = false;
        self.stage_transition_timer = 0.0;
        editor.active = false;
        combat.ai_enabled = true;
        let p = levels_dir.join(Self::ACT3_BOSS_FILENAME);
        let doc = LevelDocument::load_from_file(&p)
            .unwrap_or_else(|_| build_act3_boss_singularity_omlvl(meshes));
        doc.apply_to_world_with_interactives(world, meshes, combat, Some(inter), player, true);
        inter.is_hub_world = false;
        inter.set_banner("ACT III FINAL BOSS: THE IRIDESCENT COGNITIVE SINGULARITY");
        editor.pie_snapshot = Some(doc);
        editor.set_toast("FINAL BOSS: COGNITIVE SINGULARITY");
        sfx_out.push(SfxEvent::local(SfxKind::BossPhaseRoar));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start_panopticon_hub(
        &mut self,
        levels_dir: &Path,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        inter: &mut InteractiveWorldState,
        editor: &mut WorldEditorState,
        player: &mut PlayerState,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        self.active = false;
        self.stage_transition_timer = 0.0;
        editor.active = false;
        combat.ai_enabled = true;
        self.world_state.snapshot_outgoing_district(world, combat);
        let hub_path = levels_dir.join(Self::HUB_FILENAME);
        let doc = LevelDocument::load_from_file(&hub_path)
            .unwrap_or_else(|_| build_panopticon_sanctuary_hub_omlvl(meshes));
        doc.apply_to_world_with_interactives(world, meshes, combat, Some(inter), player, true);
        self.world_state.enter_district(0, true, world, combat);
        inter.is_hub_world = true;
        inter.set_banner("WELCOME TO THE PANOPTICON SANCTUARY HUB");
        editor.pie_snapshot = Some(doc);
        editor.set_toast("PANOPTICON SANCTUARY HUB");
        sfx_out.push(SfxEvent::local(SfxKind::PortalEventWarp));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start_stage_with_interactives(
        &mut self,
        stage_idx: usize,
        levels_dir: &Path,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        inter: &mut InteractiveWorldState,
        editor: &mut WorldEditorState,
        player: &mut PlayerState,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        let idx = stage_idx % 3;
        self.active = true;
        self.current_stage = idx;
        self.stage_transition_timer = 0.0;
        if idx == 0 {
            self.elapsed_sec = 0.0;
            self.completed = false;
        }
        editor.active = false;
        combat.ai_enabled = true;

        let disk_path = levels_dir.join(Self::stage_filename(idx));
        let doc = LevelDocument::load_from_file(&disk_path)
            .unwrap_or_else(|_| build_three_campaign_stages(meshes).remove(idx));
        doc.apply_to_world_with_interactives(world, meshes, combat, Some(inter), player, true);
        inter.set_banner(Self::stage_title(idx));
        editor.pie_snapshot = Some(doc);
        editor.set_toast(Self::stage_title(idx));
        sfx_out.push(SfxEvent::local(SfxKind::ArenaSwitch));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start_stage(
        &mut self,
        stage_idx: usize,
        levels_dir: &Path,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        editor: &mut WorldEditorState,
        player: &mut PlayerState,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        let idx = stage_idx % 3;
        self.active = true;
        self.current_stage = idx;
        self.stage_transition_timer = 0.0;
        if idx == 0 {
            self.elapsed_sec = 0.0;
            self.completed = false;
        }
        editor.active = false;
        combat.ai_enabled = true;

        let disk_path = levels_dir.join(Self::stage_filename(idx));
        let doc = LevelDocument::load_from_file(&disk_path)
            .unwrap_or_else(|_| build_three_campaign_stages(meshes).remove(idx));
        doc.apply_to_world(world, meshes, combat, player, true);
        editor.pie_snapshot = Some(doc);
        editor.set_toast(Self::stage_title(idx));
        sfx_out.push(SfxEvent::local(SfxKind::ArenaSwitch));
    }

    pub fn rank_label(&self, score: u32, peak_ups: f32) -> &'static str {
        if score >= 2200 || peak_ups >= 700.0 {
            "RANK S"
        } else if score >= 1200 || peak_ups >= 520.0 {
            "RANK A"
        } else {
            "RANK B"
        }
    }

    /// Advances the 3-stage `.omlvl` campaign when all stage enemies are eliminated!
    #[allow(clippy::too_many_arguments)]
    pub fn step_campaign(
        &mut self,
        dt: f32,
        levels_dir: &Path,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        editor: &mut WorldEditorState,
        player: &mut PlayerState,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        if !self.active || editor.active || !combat.ai_enabled || self.completed {
            return;
        }
        self.elapsed_sec += dt;

        if combat.enemies.is_empty() {
            // Keep CombatArenaState's default procedural wave spawner paused during stage transition!
            combat.wave_intermission = 0.0;
            self.stage_transition_timer += dt;
            if self.stage_transition_timer >= 1.45 {
                self.stage_transition_timer = 0.0;
                if self.current_stage + 1 < 3 {
                    let next_s = self.current_stage + 1;
                    let saved_hp = combat.player_hp.max(125.0);
                    let saved_score = combat.score + 500;
                    let saved_kills = combat.kills;
                    let saved_peak = player.peak_speed_ups;
                    let saved_wpn = combat.active_weapon;
                    self.start_stage(
                        next_s, levels_dir, world, meshes, combat, editor, player, sfx_out,
                    );
                    combat.player_hp = saved_hp;
                    combat.score = saved_score;
                    combat.kills = saved_kills;
                    combat.active_weapon = saved_wpn;
                    player.peak_speed_ups = saved_peak;
                    sfx_out.push(SfxEvent::local(SfxKind::PickupChime));
                } else {
                    self.completed = true;
                    combat.score += 1000;
                    combat.player_hp = 150.0;
                    let rk = self.rank_label(combat.score, player.peak_speed_ups);
                    editor.set_toast(format!("CAMPAIGN VICTORY! {}", rk));
                    sfx_out.push(SfxEvent::local(SfxKind::PickupChime));
                }
            }
        }
    }
}

pub fn build_three_campaign_stages(meshes: &MeshWorld) -> Vec<LevelDocument> {
    let stage1 = build_default_citadel_gauntlet_omlvl(meshes);

    let mech_name = meshes
        .templates
        .first()
        .map(|m| m.name.clone())
        .unwrap_or_else(|| "SENTINEL-MECH".to_string());
    let crate_name = meshes
        .templates
        .get(1)
        .map(|m| m.name.clone())
        .unwrap_or_else(|| "HEX-CRATE".to_string());
    let arch_name = meshes
        .templates
        .get(2)
        .map(|m| m.name.clone())
        .unwrap_or_else(|| "BOOSTER-ARCH".to_string());

    let stage2 = LevelDocument {
        title: "Stage 2 - Molten Anvil Core".to_string(),
        biome: ArenaBiome::MoltenForgeVault,
        spawn_pos: Vec3::new(0.0, 3.2, -16.5),
        spawn_yaw: 0.0,
        grid_snap: 0.5,
        brushes: vec![
            CsgBrush {
                center: Vec3::new(0.0, 2.2, -5.0),
                radius_or_half: 1.45,
                op: CsgEditOp::AddBox,
            },
            CsgBrush {
                center: Vec3::new(-4.5, 3.0, -1.5),
                radius_or_half: 1.30,
                op: CsgEditOp::AddBox,
            },
            CsgBrush {
                center: Vec3::new(4.5, 3.0, -1.5),
                radius_or_half: 1.30,
                op: CsgEditOp::AddBox,
            },
            CsgBrush {
                center: Vec3::new(0.0, 4.8, 3.2),
                radius_or_half: 2.10,
                op: CsgEditOp::SubtractSphere,
            },
        ],
        props: vec![
            SavedObjProp {
                template_name: arch_name.clone(),
                fallback_idx: 2,
                pos: Vec3::new(0.0, 1.5, -8.5),
                yaw: 0.0,
                scale: 1.0,
                tint_hue: 0.08,
            },
            SavedObjProp {
                template_name: mech_name.clone(),
                fallback_idx: 0,
                pos: Vec3::new(-3.4, 4.2, 2.8),
                yaw: 0.45,
                scale: 1.25,
                tint_hue: 0.10,
            },
            SavedObjProp {
                template_name: mech_name.clone(),
                fallback_idx: 0,
                pos: Vec3::new(3.4, 4.2, 2.8),
                yaw: -0.45,
                scale: 1.25,
                tint_hue: 0.10,
            },
            SavedObjProp {
                template_name: crate_name.clone(),
                fallback_idx: 1,
                pos: Vec3::new(-1.8, 1.5, -12.0),
                yaw: 0.25,
                scale: 0.9,
                tint_hue: 0.15,
            },
        ],
        enemies: vec![
            SavedEnemySpawn {
                kind: EnemyKind::StrikerMech,
                pos: Vec3::new(-3.5, 4.6, -1.0),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::StrikerMech,
                pos: Vec3::new(3.5, 4.6, -1.0),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::ArtilleryTurret,
                pos: Vec3::new(-5.5, 2.2, 5.5),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::ArtilleryTurret,
                pos: Vec3::new(5.5, 2.2, 5.5),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::CyberDrone,
                pos: Vec3::new(0.0, 7.2, 1.5),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::SkitterSpider,
                pos: Vec3::new(0.0, 2.2, -2.5),
                yaw: std::f32::consts::PI,
            },
        ],
        pickups: vec![
            SavedPickupSpawn {
                pos: Vec3::new(0.0, 3.9, -5.0),
                hp_bonus: 40.0,
            },
            SavedPickupSpawn {
                pos: Vec3::new(0.0, 2.2, -11.5),
                hp_bonus: 35.0,
            },
        ],
        interactives: SavedInteractives {
            doors: vec![SavedDoor {
                pos: Vec3::new(0.0, 1.5, -8.5),
                yaw: 0.0,
                scale: 0.95,
                lock: DoorLockMode::ProximityAuto,
            }],
            triggers: vec![SavedTrigger {
                pos: Vec3::new(2.2, 1.5, -13.0),
                yaw: -0.4,
                radius: 2.4,
                kind: TriggerKind::DossierTerminal(3),
            }],
            bulkheads: vec![SavedBulkhead {
                pos: Vec3::new(-13.5, 3.4, -13.5),
                yaw: 0.78,
                scale: 0.9,
                hp: 100.0,
            }],
            grav_vols: vec![SavedGravityVol {
                center: Vec3::new(-27.5, 5.2, 0.0),
                half_ext: Vec3::new(4.8, 5.5, 11.0),
                axis: GravityAxis::PosX,
            }],
            portals: vec![
                SavedPortalArch {
                    pos: Vec3::new(-13.5, 3.4, 13.5),
                    yaw: -0.78,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::PairedPortal(1),
                },
                SavedPortalArch {
                    pos: Vec3::new(13.5, 3.4, -13.5),
                    yaw: 2.35,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::PairedPortal(1),
                },
            ],
            platforms: Vec::new(),
        },
    };

    let stage3 = LevelDocument {
        title: "Stage 3 - Dyson Overlord Finale".to_string(),
        biome: ArenaBiome::InfiniteDysonTrenches,
        spawn_pos: Vec3::new(0.0, 2.5, -14.0),
        spawn_yaw: 0.0,
        grid_snap: 0.5,
        brushes: vec![
            CsgBrush {
                center: Vec3::new(-5.8, 2.4, -5.8),
                radius_or_half: 2.20,
                op: CsgEditOp::SubtractSphere,
            },
            CsgBrush {
                center: Vec3::new(5.8, 2.4, -5.8),
                radius_or_half: 2.20,
                op: CsgEditOp::SubtractSphere,
            },
            CsgBrush {
                center: Vec3::new(0.0, 1.2, -7.5),
                radius_or_half: 1.20,
                op: CsgEditOp::AddBox,
            },
        ],
        props: vec![
            SavedObjProp {
                template_name: arch_name.clone(),
                fallback_idx: 2,
                pos: Vec3::new(0.0, 0.0, -3.5),
                yaw: 0.0,
                scale: 1.15,
                tint_hue: 0.35,
            },
            SavedObjProp {
                template_name: arch_name,
                fallback_idx: 2,
                pos: Vec3::new(0.0, 0.0, 9.5),
                yaw: 0.0,
                scale: 1.20,
                tint_hue: 0.82,
            },
            SavedObjProp {
                template_name: mech_name.clone(),
                fallback_idx: 0,
                pos: Vec3::new(-4.0, 0.0, 4.0),
                yaw: 0.3,
                scale: 1.15,
                tint_hue: 0.48,
            },
            SavedObjProp {
                template_name: mech_name,
                fallback_idx: 0,
                pos: Vec3::new(4.0, 0.0, 4.0),
                yaw: -0.3,
                scale: 1.15,
                tint_hue: 0.48,
            },
            SavedObjProp {
                template_name: crate_name,
                fallback_idx: 1,
                pos: Vec3::new(2.8, 0.0, -9.0),
                yaw: 0.45,
                scale: 1.0,
                tint_hue: 0.22,
            },
        ],
        enemies: vec![
            SavedEnemySpawn {
                kind: EnemyKind::OmegaOverlord,
                pos: Vec3::new(0.0, 3.6, 8.5),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::OmegaOverlord,
                pos: Vec3::new(0.0, 4.2, 16.5),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::CyberDrone,
                pos: Vec3::new(-6.0, 5.8, 2.0),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::CyberDrone,
                pos: Vec3::new(6.0, 5.8, 2.0),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::StrikerMech,
                pos: Vec3::new(0.0, 0.5, 3.0),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::VoidWraith,
                pos: Vec3::new(-4.5, 2.4, 6.5),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::SkitterSpider,
                pos: Vec3::new(4.5, 0.5, 6.5),
                yaw: std::f32::consts::PI,
            },
        ],
        pickups: vec![
            SavedPickupSpawn {
                pos: Vec3::new(0.0, 2.6, -7.5),
                hp_bonus: 50.0,
            },
            SavedPickupSpawn {
                pos: Vec3::new(-3.2, 0.6, 0.5),
                hp_bonus: 45.0,
            },
            SavedPickupSpawn {
                pos: Vec3::new(3.2, 0.6, 0.5),
                hp_bonus: 45.0,
            },
        ],
        interactives: SavedInteractives {
            doors: vec![SavedDoor {
                pos: Vec3::new(0.0, 0.0, 21.0),
                yaw: 0.0,
                scale: 1.05,
                lock: DoorLockMode::WaveClear,
            }],
            triggers: vec![SavedTrigger {
                pos: Vec3::new(-3.2, 0.0, -10.0),
                yaw: 0.3,
                radius: 2.5,
                kind: TriggerKind::DossierTerminal(1),
            }],
            bulkheads: vec![SavedBulkhead {
                pos: Vec3::new(-5.8, 0.0, 5.8),
                yaw: 0.0,
                scale: 1.0,
                hp: 115.0,
            }],
            grav_vols: vec![SavedGravityVol {
                center: Vec3::new(9.0, 4.2, 0.0),
                half_ext: Vec3::new(3.6, 4.4, 7.5),
                axis: GravityAxis::NegY,
            }],
            portals: vec![SavedPortalArch {
                pos: Vec3::new(0.0, 0.0, 24.5),
                yaw: std::f32::consts::PI,
                up_axis: GravityAxis::PosY,
                link: PortalLinkKind::SectorTransition(0),
            }],
            platforms: Vec::new(),
        },
    };

    vec![stage1, stage2, stage3]
}

pub fn resolve_campaign_dir(base_levels_dir: &Path) -> PathBuf {
    base_levels_dir.to_path_buf()
}

/// Milestone v1.3 Central Sanctuary Hub (`levels/hub_panopticon.omlvl`):
/// Floating M.C. Escher Rotunda featuring the 3 Astrolabe Sector Portals (Sectors 1..3),
/// a Linked Non-Euclidean 90-Deg Escher Portal Loop, a 90-Deg Obsidian Wall-Walk Gallery,
/// 3 Interactive Blacksite-7 Classified Dossier Terminals, and a Switch-Gated Live CSG Firing Range!
pub fn build_panopticon_sanctuary_hub_omlvl(meshes: &MeshWorld) -> LevelDocument {
    let mech_name = meshes
        .templates
        .first()
        .map(|m| m.name.clone())
        .unwrap_or_else(|| "MECH-STATUE.OBJ".to_string());
    let crate_name = meshes
        .templates
        .get(1)
        .map(|m| m.name.clone())
        .unwrap_or_else(|| "HEX-CRATE.OBJ".to_string());
    let arch_name = meshes
        .templates
        .get(2)
        .map(|m| m.name.clone())
        .unwrap_or_else(|| "ARCH-GATE.OBJ".to_string());

    LevelDocument {
        title: "The Panopticon Sanctuary Hub".to_string(),
        biome: ArenaBiome::CyberColosseum,
        spawn_pos: Vec3::new(0.0, 2.2, -22.5),
        spawn_yaw: 0.0,
        grid_snap: 0.5,
        brushes: vec![
            // Central Astrolabe Dais & Firing Range observation window
            CsgBrush {
                center: Vec3::new(0.0, 0.6, -12.0),
                radius_or_half: 1.65,
                op: CsgEditOp::AddBox,
            },
            CsgBrush {
                center: Vec3::new(11.0, 2.6, 11.0),
                radius_or_half: 2.20,
                op: CsgEditOp::SubtractSphere,
            },
        ],
        props: vec![
            SavedObjProp {
                template_name: arch_name,
                fallback_idx: 2,
                pos: Vec3::new(0.0, 0.0, -7.2),
                yaw: 0.0,
                scale: 1.22,
                tint_hue: 0.54,
            },
            SavedObjProp {
                template_name: mech_name.clone(),
                fallback_idx: 0,
                pos: Vec3::new(-8.2, 0.0, -14.5),
                yaw: 0.48,
                scale: 1.18,
                tint_hue: 0.16,
            },
            SavedObjProp {
                template_name: mech_name,
                fallback_idx: 0,
                pos: Vec3::new(8.2, 0.0, -14.5),
                yaw: -0.48,
                scale: 1.18,
                tint_hue: 0.58,
            },
            SavedObjProp {
                template_name: crate_name.clone(),
                fallback_idx: 1,
                pos: Vec3::new(14.0, 0.0, -16.5),
                yaw: 0.25,
                scale: 0.95,
                tint_hue: 0.12,
            },
            SavedObjProp {
                template_name: crate_name,
                fallback_idx: 1,
                pos: Vec3::new(-14.0, 0.0, -16.5),
                yaw: -0.25,
                scale: 0.95,
                tint_hue: 0.66,
            },
        ],
        // Peaceful Hub by default (live Firing Range ambush trigger spawns practice targets on demand!)
        enemies: Vec::new(),
        pickups: vec![
            SavedPickupSpawn {
                pos: Vec3::new(0.0, 2.4, -12.0),
                hp_bonus: 50.0,
            },
            SavedPickupSpawn {
                pos: Vec3::new(16.0, 0.5, -8.5),
                hp_bonus: 50.0,
            },
        ],
        interactives: SavedInteractives {
            // Switch-controlled Firing Range Blast Airlock + Auto Sanctuary Inner Gate
            doors: vec![
                SavedDoor {
                    pos: Vec3::new(15.5, 0.0, -12.5),
                    yaw: 0.0,
                    scale: 1.0,
                    lock: DoorLockMode::SwitchChannel(1),
                },
                SavedDoor {
                    pos: Vec3::new(0.0, 0.0, 7.5),
                    yaw: 0.0,
                    scale: 1.0,
                    lock: DoorLockMode::ProximityAuto,
                },
            ],
            // 3 Blacksite-7 Lore Dossier Terminals + 1 Firing Range Airlock Switch + 1 Range Target Spawner!
            triggers: vec![
                SavedTrigger {
                    pos: Vec3::new(0.0, 2.25, -12.0),
                    yaw: 0.0,
                    radius: 3.2,
                    kind: TriggerKind::ArtifactUpgradeBench,
                },
                SavedTrigger {
                    pos: Vec3::new(-3.4, 0.0, -18.0),
                    yaw: 0.35,
                    radius: 2.6,
                    kind: TriggerKind::DossierTerminal(1),
                },
                SavedTrigger {
                    pos: Vec3::new(3.4, 0.0, -18.0),
                    yaw: -0.35,
                    radius: 2.6,
                    kind: TriggerKind::DossierTerminal(2),
                },
                SavedTrigger {
                    pos: Vec3::new(0.0, 0.0, 3.5),
                    yaw: std::f32::consts::PI,
                    radius: 2.6,
                    kind: TriggerKind::DossierTerminal(3),
                },
                SavedTrigger {
                    pos: Vec3::new(12.2, 0.0, -15.2),
                    yaw: -0.45,
                    radius: 2.3,
                    kind: TriggerKind::SwitchChannel(1),
                },
                SavedTrigger {
                    pos: Vec3::new(16.5, 0.0, -3.5),
                    yaw: std::f32::consts::PI,
                    radius: 3.4,
                    kind: TriggerKind::WaveAmbush(2),
                },
            ],
            // Firing Range destructible Secret Rebar Bulkhead target
            bulkheads: vec![SavedBulkhead {
                pos: Vec3::new(16.0, 0.0, -7.2),
                yaw: 0.0,
                scale: 0.95,
                hp: 100.0,
            }],
            // West Wing 90-Degree Escher Wall-Walk Stairwell Volume (+X gravity on -34m West Monolith Wall!)
            grav_vols: vec![SavedGravityVol {
                center: Vec3::new(-29.5, 5.2, -3.0),
                half_ext: Vec3::new(4.8, 5.4, 12.0),
                axis: GravityAxis::PosX,
            }],
            // 3 Astrolabe Sector Campaign Portals + 1 Linked Non-Euclidean Rotunda Flanking Portal Pair!
            portals: vec![
                SavedPortalArch {
                    pos: Vec3::new(-7.2, 0.0, 15.5),
                    yaw: std::f32::consts::PI - 0.32,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::SectorTransition(1),
                },
                SavedPortalArch {
                    pos: Vec3::new(0.0, 0.0, 18.0),
                    yaw: std::f32::consts::PI,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::SectorTransition(2),
                },
                SavedPortalArch {
                    pos: Vec3::new(7.2, 0.0, 15.5),
                    yaw: std::f32::consts::PI + 0.32,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::SectorTransition(3),
                },
                SavedPortalArch {
                    pos: Vec3::new(-12.8, 0.0, -11.5),
                    yaw: 0.25,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::PairedPortal(1),
                },
                SavedPortalArch {
                    pos: Vec3::new(-18.5, 4.45, 9.5),
                    yaw: -1.57,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::PairedPortal(1),
                },
                // Act I Boss Rift (SectorTransition 4 -> Sector 7 Polyhedral Ossuary Colossus!)
                SavedPortalArch {
                    pos: Vec3::new(-12.5, 0.0, 9.2),
                    yaw: std::f32::consts::PI - 0.65,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::SectorTransition(4),
                },
                // S-OMEGA Containment Breach Gauntlet Rift (SectorTransition 5 -> Sabotage Contract!)
                SavedPortalArch {
                    pos: Vec3::new(12.5, 0.0, 9.2),
                    yaw: std::f32::consts::PI + 0.65,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::SectorTransition(5),
                },
                // Act II Episode Rift (SectorTransition 6 -> The Folding Escher Stairwell!)
                SavedPortalArch {
                    pos: Vec3::new(17.5, 0.0, 2.5),
                    yaw: -std::f32::consts::FRAC_PI_2,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::SectorTransition(6),
                },
                // Navier Falls Hydro-Metropolis City Rift (SectorTransition 8 -> Free-Roam City Prototype!)
                SavedPortalArch {
                    pos: Vec3::new(-17.5, 0.0, 2.5),
                    yaw: std::f32::consts::FRAC_PI_2,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::SectorTransition(8),
                },
                // Act III Blacksite-7 Abyss Rift (SectorTransition 9 -> Event: Infinity Core!)
                SavedPortalArch {
                    pos: Vec3::new(-15.2, 0.0, -4.8),
                    yaw: 1.15,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::SectorTransition(9),
                },
                // Act III Final Boss Rift (SectorTransition 10 -> Iridescent Cognitive Singularity!)
                SavedPortalArch {
                    pos: Vec3::new(15.2, 0.0, -4.8),
                    yaw: -1.15,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::SectorTransition(10),
                },
            ],
            platforms: Vec::new(),
        },
    }
}


pub fn build_boss_colossus_shaft_omlvl(meshes: &MeshWorld) -> LevelDocument {
    let arch_name = meshes
        .templates
        .get(2)
        .map(|m| m.name.clone())
        .unwrap_or_else(|| "ARCH-GATE.OBJ".to_string());
    LevelDocument {
        title: "Act I Boss: Sector 7 Polyhedral Ossuary Colossus".to_string(),
        biome: ArenaBiome::MoltenForgeVault,
        spawn_pos: Vec3::new(0.0, 2.2, -20.5),
        spawn_yaw: 0.0,
        grid_snap: 0.5,
        brushes: vec![
            // Carve open the front sightline of the central forge anvil so the Colossus towers unobstructed!
            CsgBrush {
                center: Vec3::new(0.0, 2.2, -2.0),
                radius_or_half: 4.2,
                op: CsgEditOp::SubtractSphere,
            },
            CsgBrush {
                center: Vec3::new(-10.5, 3.2, 6.0),
                radius_or_half: 2.3,
                op: CsgEditOp::SubtractSphere,
            },
            CsgBrush {
                center: Vec3::new(10.5, 3.2, 6.0),
                radius_or_half: 2.3,
                op: CsgEditOp::SubtractSphere,
            },
        ],
        props: vec![SavedObjProp {
            template_name: arch_name,
            fallback_idx: 2,
            pos: Vec3::new(0.0, 0.0, 18.5),
            yaw: std::f32::consts::PI,
            scale: 1.35,
            tint_hue: 0.92,
        }],
        enemies: vec![
            SavedEnemySpawn {
                kind: EnemyKind::CyberDrone,
                pos: Vec3::new(-9.5, 3.5, 4.0),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::CyberDrone,
                pos: Vec3::new(9.5, 3.5, 4.0),
                yaw: std::f32::consts::PI,
            },
        ],
        pickups: vec![
            SavedPickupSpawn {
                pos: Vec3::new(-11.0, 1.2, -10.0),
                hp_bonus: 50.0,
            },
            SavedPickupSpawn {
                pos: Vec3::new(11.0, 1.2, -10.0),
                hp_bonus: 50.0,
            },
        ],
        interactives: SavedInteractives {
            doors: Vec::new(),
            triggers: Vec::new(),
            bulkheads: vec![
                SavedBulkhead {
                    pos: Vec3::new(-11.0, 0.0, -7.5),
                    yaw: 0.35,
                    scale: 1.0,
                    hp: 90.0,
                },
                SavedBulkhead {
                    pos: Vec3::new(11.0, 0.0, -7.5),
                    yaw: -0.35,
                    scale: 1.0,
                    hp: 90.0,
                },
            ],
            grav_vols: vec![SavedGravityVol {
                center: Vec3::new(29.5, 6.0, 6.0),
                half_ext: Vec3::new(4.8, 6.0, 14.0),
                axis: GravityAxis::NegX,
            }],
            portals: vec![
                SavedPortalArch {
                    pos: Vec3::new(-14.5, 0.0, -14.0),
                    yaw: 0.35,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::PairedPortal(1),
                },
                SavedPortalArch {
                    pos: Vec3::new(14.5, 0.0, 14.0),
                    yaw: std::f32::consts::PI + 0.35,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::PairedPortal(1),
                },
            ],
            platforms: Vec::new(),
        },
    }
}

pub fn build_breach_gauntlet_omlvl(meshes: &MeshWorld) -> LevelDocument {
    let crate_name = meshes
        .templates
        .get(1)
        .map(|m| m.name.clone())
        .unwrap_or_else(|| "HEX-CRATE.OBJ".to_string());
    LevelDocument {
        title: "Containment Breach Gauntlet: Alpha".to_string(),
        biome: ArenaBiome::CyberColosseum,
        spawn_pos: Vec3::new(0.0, 2.2, -21.5),
        spawn_yaw: 0.0,
        grid_snap: 0.5,
        brushes: vec![
            CsgBrush {
                center: Vec3::new(0.0, 0.6, 21.0),
                radius_or_half: 1.8,
                op: CsgEditOp::AddBox,
            },
        ],
        props: vec![
            SavedObjProp {
                template_name: crate_name.clone(),
                fallback_idx: 1,
                pos: Vec3::new(-8.0, 0.0, -9.0),
                yaw: 0.25,
                scale: 1.0,
                tint_hue: 0.54,
            },
            SavedObjProp {
                template_name: crate_name,
                fallback_idx: 1,
                pos: Vec3::new(8.0, 0.0, -9.0),
                yaw: -0.25,
                scale: 1.0,
                tint_hue: 0.54,
            },
        ],
        enemies: vec![
            SavedEnemySpawn {
                kind: EnemyKind::StrikerMech,
                pos: Vec3::new(-7.5, 0.5, 2.0),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::StrikerMech,
                pos: Vec3::new(7.5, 0.5, 2.0),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::CyberDrone,
                pos: Vec3::new(0.0, 3.4, 9.0),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::SkitterSpider,
                pos: Vec3::new(-4.2, 0.5, -3.5),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::VoidWraith,
                pos: Vec3::new(4.2, 1.9, 5.5),
                yaw: std::f32::consts::PI,
            },
        ],
        pickups: vec![SavedPickupSpawn {
            pos: Vec3::new(0.0, 1.4, 0.0),
            hp_bonus: 45.0,
        }],
        interactives: SavedInteractives {
            doors: Vec::new(),
            triggers: Vec::new(),
            bulkheads: vec![
                SavedBulkhead {
                    pos: Vec3::new(-13.5, 0.0, -8.5),
                    yaw: 0.0,
                    scale: 0.95,
                    hp: 80.0,
                },
                SavedBulkhead {
                    pos: Vec3::new(13.5, 0.0, -8.5),
                    yaw: 0.0,
                    scale: 0.95,
                    hp: 80.0,
                },
            ],
            grav_vols: Vec::new(),
            portals: vec![
                SavedPortalArch {
                    pos: Vec3::new(-15.0, 0.0, -14.0),
                    yaw: 0.25,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::PairedPortal(1),
                },
                SavedPortalArch {
                    pos: Vec3::new(15.0, 0.0, 10.0),
                    yaw: std::f32::consts::PI - 0.25,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::PairedPortal(1),
                },
            ],
            platforms: Vec::new(),
        },
    }
}

/// Milestone v1.7 Act II Multi-Stage Episode (`levels/act2_folding_stairwell.omlvl`):
/// Open-sky & non-Euclidean M.C. Escher Limestone Stairwell featuring ascending/inverted CSG
/// staircases, orthogonal 90-deg Wall-Walk & 180-deg Ceiling Stairwell gravity volumes, linked
/// floor-to-ceiling non-Euclidean portals, 6-archetype anomaly garrison, and North Monolith Rift!
pub fn build_act2_folding_stairwell_omlvl(meshes: &MeshWorld) -> LevelDocument {
    let mech_name = meshes
        .templates
        .first()
        .map(|m| m.name.clone())
        .unwrap_or_else(|| "MECH-STATUE.OBJ".to_string());
    let arch_name = meshes
        .templates
        .get(2)
        .map(|m| m.name.clone())
        .unwrap_or_else(|| "ARCH-GATE.OBJ".to_string());

    LevelDocument {
        title: "Act II: The Folding Escher Stairwell".to_string(),
        biome: ArenaBiome::CyberColosseum,
        spawn_pos: Vec3::new(0.0, 2.2, -23.0),
        spawn_yaw: 0.0,
        grid_snap: 0.5,
        brushes: vec![
            // Ascending floating Escher rune-limestone staircase flight (`AddBox` steps!)
            CsgBrush {
                center: Vec3::new(-4.8, 1.1, -13.0),
                radius_or_half: 1.25,
                op: CsgEditOp::AddBox,
            },
            CsgBrush {
                center: Vec3::new(-4.8, 2.5, -8.5),
                radius_or_half: 1.35,
                op: CsgEditOp::AddBox,
            },
            CsgBrush {
                center: Vec3::new(-4.8, 3.9, -4.0),
                radius_or_half: 1.35,
                op: CsgEditOp::AddBox,
            },
            // Counter-cantilevered East Escher landing flight
            CsgBrush {
                center: Vec3::new(4.8, 1.8, -10.5),
                radius_or_half: 1.35,
                op: CsgEditOp::AddBox,
            },
            CsgBrush {
                center: Vec3::new(4.8, 3.4, -5.5),
                radius_or_half: 1.40,
                op: CsgEditOp::AddBox,
            },
            // Carved central spire sightline aperture revealing the upper stairwell rift
            CsgBrush {
                center: Vec3::new(0.0, 3.4, 0.0),
                radius_or_half: 3.40,
                op: CsgEditOp::SubtractSphere,
            },
        ],
        props: vec![
            SavedObjProp {
                template_name: arch_name.clone(),
                fallback_idx: 2,
                pos: Vec3::new(0.0, 0.0, 15.5),
                yaw: std::f32::consts::PI,
                scale: 1.30,
                tint_hue: 0.48,
            },
            SavedObjProp {
                template_name: arch_name,
                fallback_idx: 2,
                pos: Vec3::new(-4.8, 4.0, 1.5),
                yaw: 0.0,
                scale: 1.05,
                tint_hue: 0.82,
            },
            SavedObjProp {
                template_name: mech_name,
                fallback_idx: 0,
                pos: Vec3::new(8.5, 0.0, 3.0),
                yaw: -0.65,
                scale: 1.22,
                tint_hue: 0.34,
            },
        ],
        enemies: vec![
            SavedEnemySpawn {
                kind: EnemyKind::VoidWraith,
                pos: Vec3::new(-4.5, 5.2, 2.0),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::VoidWraith,
                pos: Vec3::new(4.5, 5.0, 4.5),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::SkitterSpider,
                pos: Vec3::new(-6.0, 0.5, -5.0),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::SkitterSpider,
                pos: Vec3::new(6.0, 0.5, -5.0),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::ArtilleryTurret,
                pos: Vec3::new(0.0, 4.4, 11.5),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::OmegaOverlord,
                pos: Vec3::new(0.0, 4.8, 16.0),
                yaw: std::f32::consts::PI,
            },
        ],
        pickups: vec![
            SavedPickupSpawn {
                pos: Vec3::new(-4.8, 5.6, -4.0),
                hp_bonus: 45.0,
            },
            SavedPickupSpawn {
                pos: Vec3::new(4.8, 5.2, -5.5),
                hp_bonus: 45.0,
            },
            SavedPickupSpawn {
                pos: Vec3::new(0.0, 1.4, 8.5),
                hp_bonus: 50.0,
            },
        ],
        interactives: SavedInteractives {
            doors: vec![SavedDoor {
                pos: Vec3::new(0.0, 0.0, 18.5),
                yaw: 0.0,
                scale: 1.05,
                lock: DoorLockMode::ProximityAuto,
            }],
            triggers: vec![SavedTrigger {
                pos: Vec3::new(3.2, 0.0, -18.5),
                yaw: -0.35,
                radius: 2.5,
                kind: TriggerKind::DossierTerminal(2),
            }],
            bulkheads: vec![SavedBulkhead {
                pos: Vec3::new(-12.5, 0.0, -4.5),
                yaw: 0.45,
                scale: 1.0,
                hp: 95.0,
            }],
            grav_vols: vec![
                // West 90-Degree Folding Wall-Walk Gallery
                SavedGravityVol {
                    center: Vec3::new(-29.0, 5.5, 2.0),
                    half_ext: Vec3::new(4.8, 5.8, 13.5),
                    axis: GravityAxis::PosX,
                },
                // East 90-Degree Folding Wall-Walk Gallery
                SavedGravityVol {
                    center: Vec3::new(29.0, 5.5, 2.0),
                    half_ext: Vec3::new(4.8, 5.8, 13.5),
                    axis: GravityAxis::NegX,
                },
            ],
            portals: vec![
                // Non-Euclidean Floor-to-Upper-Catwalk Folding Stairwell Portal Pair!
                SavedPortalArch {
                    pos: Vec3::new(-13.5, 0.0, -13.5),
                    yaw: 0.55,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::PairedPortal(1),
                },
                SavedPortalArch {
                    pos: Vec3::new(16.5, 4.45, 8.5),
                    yaw: -1.57,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::PairedPortal(1),
                },
                // Summit Rift directly into Act II Boss: The Sentient Escher Monolith (`SectorTransition(7)`)!
                SavedPortalArch {
                    pos: Vec3::new(0.0, 0.0, 22.5),
                    yaw: std::f32::consts::PI,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::SectorTransition(7),
                },
            ],
            platforms: Vec::new(),
        },
    }
}

/// Milestone v1.7 Act II Boss Sanctum (`levels/boss_act2_escher_monolith.omlvl`):
/// Open-sky Escher Limestone Panopticon Rotunda carved open around the towering Sentient Escher
/// Monolith, flanked by 90-deg wall-walk escape galleries and non-Euclidean flanking portals!
pub fn build_act2_boss_monolith_omlvl(meshes: &MeshWorld) -> LevelDocument {
    let arch_name = meshes
        .templates
        .get(2)
        .map(|m| m.name.clone())
        .unwrap_or_else(|| "ARCH-GATE.OBJ".to_string());
    LevelDocument {
        title: "Act II Boss: The Sentient Escher Monolith".to_string(),
        biome: ArenaBiome::CyberColosseum,
        spawn_pos: Vec3::new(0.0, 2.2, -21.5),
        spawn_yaw: 0.0,
        grid_snap: 0.5,
        brushes: vec![
            // Carve open the central spire completely so the Sentient Escher Monolith dominates the skyline!
            CsgBrush {
                center: Vec3::new(0.0, 3.5, 0.0),
                radius_or_half: 4.8,
                op: CsgEditOp::SubtractSphere,
            },
            CsgBrush {
                center: Vec3::new(0.0, 7.5, 0.0),
                radius_or_half: 4.8,
                op: CsgEditOp::SubtractSphere,
            },
            // Floating Escher staircase vantage platforms for high-speed grapple & railgun duels!
            CsgBrush {
                center: Vec3::new(-9.5, 2.2, -13.5),
                radius_or_half: 1.45,
                op: CsgEditOp::AddBox,
            },
            CsgBrush {
                center: Vec3::new(9.5, 2.2, -13.5),
                radius_or_half: 1.45,
                op: CsgEditOp::AddBox,
            },
        ],
        props: vec![SavedObjProp {
            template_name: arch_name,
            fallback_idx: 2,
            pos: Vec3::new(0.0, 0.0, 17.5),
            yaw: std::f32::consts::PI,
            scale: 1.38,
            tint_hue: 0.48,
        }],
        enemies: vec![
            SavedEnemySpawn {
                kind: EnemyKind::VoidWraith,
                pos: Vec3::new(-10.0, 3.2, 1.5),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::CyberDrone,
                pos: Vec3::new(10.0, 4.0, 1.5),
                yaw: std::f32::consts::PI,
            },
        ],
        pickups: vec![
            SavedPickupSpawn {
                pos: Vec3::new(-9.5, 3.9, -13.5),
                hp_bonus: 50.0,
            },
            SavedPickupSpawn {
                pos: Vec3::new(9.5, 3.9, -13.5),
                hp_bonus: 50.0,
            },
        ],
        interactives: SavedInteractives {
            doors: Vec::new(),
            triggers: Vec::new(),
            bulkheads: Vec::new(),
            grav_vols: vec![SavedGravityVol {
                center: Vec3::new(-29.5, 5.5, -2.0),
                half_ext: Vec3::new(4.8, 5.8, 14.0),
                axis: GravityAxis::PosX,
            }],
            portals: vec![
                SavedPortalArch {
                    pos: Vec3::new(-15.5, 0.0, -15.5),
                    yaw: 0.42,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::PairedPortal(1),
                },
                SavedPortalArch {
                    pos: Vec3::new(15.5, 4.45, 11.0),
                    yaw: std::f32::consts::PI + 0.42,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::PairedPortal(1),
                },
            ],
            platforms: Vec::new(),
        },
    }
}

/// Milestone v1.8 Open-Sky Urban Free-Roam Prototype District (`levels/navier_falls_district.omlvl`):
/// Features the bioluminescent Navier Hydro-Canal Gorge & 28m North Dam Waterfall, twin avenues,
/// elevated highway overpass, stepped Art-Deco skyscrapers with sidewalk colonnades & rooftop
/// terraces, Subway-to-Rooftop Non-Euclidean Ray-Portal, Civic Dossier `LOG 04-NAVIER`, and
/// patrolling multi-verticality anomaly squads!
pub fn build_navier_falls_district_omlvl(meshes: &MeshWorld) -> LevelDocument {
    let arch_name = meshes
        .templates
        .get(2)
        .map(|m| m.name.clone())
        .unwrap_or_else(|| "ARCH-GATE.OBJ".to_string());
    let crate_name = meshes
        .templates
        .get(1)
        .map(|m| m.name.clone())
        .unwrap_or_else(|| "HEX-CRATE.OBJ".to_string());

    LevelDocument {
        title: "Navier Falls: Hydro-Metropolis Free-Roam District".to_string(),
        biome: ArenaBiome::NavierFallsCity,
        spawn_pos: Vec3::new(-9.5, 2.3, -24.0),
        spawn_yaw: 0.22,
        grid_snap: 0.5,
        brushes: Vec::new(),
        props: vec![
            SavedObjProp {
                template_name: arch_name.clone(),
                fallback_idx: 2,
                pos: Vec3::new(0.0, 0.0, -13.0),
                yaw: std::f32::consts::FRAC_PI_2,
                scale: 1.18,
                tint_hue: 0.52,
            },
            SavedObjProp {
                template_name: arch_name,
                fallback_idx: 2,
                pos: Vec3::new(0.0, 5.2, 1.0),
                yaw: 0.0,
                scale: 1.12,
                tint_hue: 0.16,
            },
            SavedObjProp {
                template_name: crate_name.clone(),
                fallback_idx: 1,
                pos: Vec3::new(-11.4, 0.0, -16.5),
                yaw: 0.30,
                scale: 1.02,
                tint_hue: 0.14,
            },
            SavedObjProp {
                template_name: crate_name,
                fallback_idx: 1,
                pos: Vec3::new(11.4, 0.0, 6.5),
                yaw: -0.35,
                scale: 1.02,
                tint_hue: 0.56,
            },
        ],
        enemies: vec![
            SavedEnemySpawn {
                kind: EnemyKind::StrikerMech,
                pos: Vec3::new(-9.6, 0.6, -8.5),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::SkitterSpider,
                pos: Vec3::new(0.4, 0.5, -12.6),
                yaw: -std::f32::consts::FRAC_PI_2,
            },
            SavedEnemySpawn {
                kind: EnemyKind::CyberDrone,
                pos: Vec3::new(2.2, 7.6, -6.0),
                yaw: std::f32::consts::PI + 0.3,
            },
            SavedEnemySpawn {
                kind: EnemyKind::ArtilleryTurret,
                pos: Vec3::new(0.0, 5.8, 1.2),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::VoidWraith,
                pos: Vec3::new(9.8, 2.2, 5.5),
                yaw: std::f32::consts::PI + 0.4,
            },
            // Milestone v1.9 Multi-Stratum Rooftop & Penthouse Skyline Squads!
            SavedEnemySpawn {
                kind: EnemyKind::SkitterSpider,
                pos: Vec3::new(-19.6, 12.1, -12.0),
                yaw: 0.0,
            },
            SavedEnemySpawn {
                kind: EnemyKind::StrikerMech,
                pos: Vec3::new(-24.2, 12.5, 0.0), // Inside Hollow Breaching Penthouse Sky-Lobby!
                yaw: std::f32::consts::FRAC_PI_2,
            },
            SavedEnemySpawn {
                kind: EnemyKind::ArtilleryTurret,
                pos: Vec3::new(2.5, 20.1, 0.0), // Guarding the 43m Cross-Gorge 19.6m Steel Skybridge!
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::VoidWraith,
                pos: Vec3::new(21.4, 21.0, 18.0), // East Penthouse Plaza Specter!
                yaw: -std::f32::consts::FRAC_PI_2,
            },
            SavedEnemySpawn {
                kind: EnemyKind::CyberDrone,
                pos: Vec3::new(-6.0, 25.5, 16.0), // Upper Canyon Skyline Air Patrol!
                yaw: std::f32::consts::PI,
            },
            // Milestone v2.0 Expansion II Outer Transit Viaducts & South Harbor Pier Garrison!
            SavedEnemySpawn {
                kind: EnemyKind::StrikerMech,
                pos: Vec3::new(-54.0, 8.9, -12.0), // West Outer Elevated Transit Viaduct!
                yaw: 0.0,
            },
            SavedEnemySpawn {
                kind: EnemyKind::ArtilleryTurret,
                pos: Vec3::new(54.0, 8.9, 12.0), // East Outer Elevated Transit Viaduct!
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::OmegaOverlord,
                pos: Vec3::new(0.0, 2.2, -59.0), // South Hydro-Harbor Spillway Pier Sentinel!
                yaw: 0.0,
            },
            // Milestone v2.4 District 3: Subterranean Monorail Sump & Under-River Relic Vault Patrols!
            SavedEnemySpawn {
                kind: EnemyKind::SkitterSpider,
                pos: Vec3::new(-14.2, -7.2, -12.0),
                yaw: 0.0,
            },
            SavedEnemySpawn {
                kind: EnemyKind::VoidWraith,
                pos: Vec3::new(4.8, -6.2, 0.0),
                yaw: -std::f32::consts::FRAC_PI_2,
            },
            // Milestone v2.4 District 4: Blacksite-7 Surface Breach Plaza Rival-Faction Crossfire Squads
            // (Blacksite Wardens [CyberDrone/OmegaOverlord] vs Ossuary Swarm [StrikerMech/SkitterSpider])!
            SavedEnemySpawn {
                kind: EnemyKind::OmegaOverlord,
                pos: Vec3::new(-54.0, 10.6, 8.5),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::SkitterSpider,
                pos: Vec3::new(-54.0, 8.9, -3.5),
                yaw: 0.0,
            },
            SavedEnemySpawn {
                kind: EnemyKind::CyberDrone,
                pos: Vec3::new(54.0, 11.4, -4.0),
                yaw: 0.0,
            },
            SavedEnemySpawn {
                kind: EnemyKind::StrikerMech,
                pos: Vec3::new(54.0, 8.9, 5.0),
                yaw: std::f32::consts::PI,
            },
        ],
        pickups: vec![
            SavedPickupSpawn {
                pos: Vec3::new(0.0, 1.2, -13.0),
                hp_bonus: 45.0,
            },
            SavedPickupSpawn {
                pos: Vec3::new(0.0, 6.4, 1.0),
                hp_bonus: 50.0,
            },
            SavedPickupSpawn {
                pos: Vec3::new(19.5, 12.6, 18.0),
                hp_bonus: 65.0,
            },
            SavedPickupSpawn {
                pos: Vec3::new(0.0, 20.6, 0.0), // Mid-Skybridge Overcharge Crystal!
                hp_bonus: 65.0,
            },
            SavedPickupSpawn {
                pos: Vec3::new(-24.2, 27.8, -18.0), // Upper Spire Helipad Overcharge Crystal!
                hp_bonus: 75.0,
            },
            SavedPickupSpawn {
                pos: Vec3::new(-54.0, 9.8, 0.0), // West Outer Transit Viaduct Crystal!
                hp_bonus: 65.0,
            },
            SavedPickupSpawn {
                pos: Vec3::new(0.0, 1.4, -64.5), // South Hydro-Harbor Lighthouse Pier Crystal!
                hp_bonus: 75.0,
            },
        ],
        interactives: SavedInteractives {
            doors: Vec::new(),
            triggers: vec![
                SavedTrigger {
                    pos: Vec3::new(6.8, 0.0, -19.5),
                    yaw: -0.35,
                    radius: 3.0,
                    kind: TriggerKind::ArtifactUpgradeBench,
                },
                SavedTrigger {
                    pos: Vec3::new(-6.8, 0.0, -19.5),
                    yaw: 0.35,
                    radius: 2.6,
                    kind: TriggerKind::DossierTerminal(4),
                },
                SavedTrigger {
                    pos: Vec3::new(-4.2, 19.6, 40.5),
                    yaw: std::f32::consts::PI,
                    radius: 2.8,
                    kind: TriggerKind::DossierTerminal(5),
                },
                SavedTrigger {
                    pos: Vec3::new(4.4, 0.0, -66.2),
                    yaw: -0.45,
                    radius: 2.8,
                    kind: TriggerKind::DossierTerminal(7),
                },
                SavedTrigger {
                    pos: Vec3::new(3.2, -7.13, 0.0),
                    yaw: -std::f32::consts::FRAC_PI_2,
                    radius: 2.8,
                    kind: TriggerKind::DossierTerminal(8),
                },
                SavedTrigger {
                    pos: Vec3::new(6.8, 19.6, 40.5),
                    yaw: std::f32::consts::PI,
                    radius: 2.8,
                    kind: TriggerKind::DossierTerminal(9),
                },
                SavedTrigger {
                    pos: Vec3::new(0.0, -7.13, 0.0),
                    yaw: 0.0,
                    radius: 2.8,
                    kind: TriggerKind::RelicCacheVault(1),
                },
            ],
            bulkheads: vec![
                SavedBulkhead {
                    pos: Vec3::new(-19.8, 0.0, -1.5),
                    yaw: 0.0,
                    scale: 1.0,
                    hp: 120.0,
                },
                SavedBulkhead {
                    pos: Vec3::new(-22.2, 12.05, 0.0), // Penthouse Sky-Lobby Secret Cache Bulkhead!
                    yaw: std::f32::consts::FRAC_PI_2,
                    scale: 0.95,
                    hp: 110.0,
                },
            ],
            grav_vols: vec![
                // 90-Degree Vertical Skyscraper Wall-Walk Volume running straight up West Tower to y=19.6m Skybridge!
                SavedGravityVol {
                    center: Vec3::new(-17.6, 10.2, 0.0),
                    half_ext: Vec3::new(2.2, 9.4, 3.2),
                    axis: GravityAxis::PosX,
                },
            ],
            portals: vec![
                // Pair 1: Bi-Directional Subway Arcade <-> East Skyscraper y=11.6m Rooftop Terrace!
                SavedPortalArch {
                    pos: Vec3::new(-16.2, 0.0, -9.5),
                    yaw: std::f32::consts::FRAC_PI_2,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::PairedPortal(1),
                },
                SavedPortalArch {
                    pos: Vec3::new(19.2, 11.6, 18.0),
                    yaw: -std::f32::consts::FRAC_PI_2 - 0.35,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::PairedPortal(1),
                },
                // Pair 2: Elevated Highway Overpass (y=5.2m) <-> West Upper Citadel Spire Helipad (y=26.8m)!
                SavedPortalArch {
                    pos: Vec3::new(8.2, 5.2, 1.0),
                    yaw: -std::f32::consts::FRAC_PI_2,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::PairedPortal(2),
                },
                SavedPortalArch {
                    pos: Vec3::new(-24.2, 26.8, -18.0),
                    yaw: 0.45,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::PairedPortal(2),
                },
                // South Pier Return Rift back to Panopticon Sanctuary Hub
                SavedPortalArch {
                    pos: Vec3::new(-15.5, 0.0, -31.5),
                    yaw: 0.0,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::SectorTransition(0),
                },
            ],
            platforms: vec![
                // 1. Central Gorge Express Monorail (`y = 8.95m` between highway overpass & skybridge — 672 UPS peak!)
                SavedMovingPlatform {
                    kind: PlatformTrajectoryKind::LinearShuttle,
                    anchor_a: Vec3::new(-6.4, 8.95, -34.0),
                    anchor_b: Vec3::new(-6.4, 8.95, 34.0),
                    speed: 21.0,
                    phase_offset: 0.35,
                    scale: 1.05,
                },
                // 2. West Outer Viaduct Mag-Shuttle (`x = -54.0m, y = 8.50m`)
                SavedMovingPlatform {
                    kind: PlatformTrajectoryKind::LinearShuttle,
                    anchor_a: Vec3::new(-54.0, 8.50, -38.0),
                    anchor_b: Vec3::new(-54.0, 8.50, 38.0),
                    speed: 19.5,
                    phase_offset: 1.75,
                    scale: 1.0,
                },
                // 3. East Sub-Gorge Hydro-Canal Skimmer (`x = 8.2m, y = 1.65m`)
                SavedMovingPlatform {
                    kind: PlatformTrajectoryKind::LinearShuttle,
                    anchor_a: Vec3::new(8.2, 1.65, -32.0),
                    anchor_b: Vec3::new(8.2, 1.65, 30.0),
                    speed: 17.5,
                    phase_offset: 3.10,
                    scale: 0.95,
                },
            ],
        },
    }
}

/// Milestone v2.0 Act III Campaign Episode (`levels/act3_event_infinity_abyss.omlvl`):
/// Subterranean Blacksite-7 Singularity Reactor Chasm (`ArenaBiome::EventInfinityAbyss`) inspired
/// by `Concept_03_Blacksite7_Iridescent_Cognitive_Hazard.png`: features the `y = -5.2m` Hawking
/// Horizon Pit, 4 Cardinal Causeways, `y = 7.6m` East/West Galleries, `y = 24.8m` 180-Deg Inverted
/// Escher Ceiling Catwalks (`GravityAxis::NegY`), Dossier #6 (`LOG 06-INFINITY`), 4 Cognitive Prism
/// Locks, and the North Rift (`SectorTransition(10)`) directly into the Final Boss!
pub fn build_act3_event_infinity_abyss_omlvl(meshes: &MeshWorld) -> LevelDocument {
    let arch_name = meshes
        .templates
        .get(2)
        .map(|m| m.name.clone())
        .unwrap_or_else(|| "ARCH-GATE.OBJ".to_string());
    let mech_name = meshes
        .templates
        .first()
        .map(|m| m.name.clone())
        .unwrap_or_else(|| "MECH-STATUE.OBJ".to_string());
    let crate_name = meshes
        .templates
        .get(1)
        .map(|m| m.name.clone())
        .unwrap_or_else(|| "HEX-CRATE.OBJ".to_string());

    LevelDocument {
        title: "Act III: Event Infinity Core (Blacksite-7 Abyss)".to_string(),
        biome: ArenaBiome::EventInfinityAbyss,
        spawn_pos: Vec3::new(0.0, 2.2, -31.5),
        spawn_yaw: 0.0,
        grid_snap: 0.5,
        brushes: vec![
            // Tactical bank-shot ricochet monolith cover blocks for Slot 6 Escher Astrolabe (`6:ASTR`)!
            CsgBrush {
                center: Vec3::new(-7.4, 1.4, -18.5),
                radius_or_half: 1.25,
                op: CsgEditOp::AddBox,
            },
            CsgBrush {
                center: Vec3::new(7.4, 1.4, -18.5),
                radius_or_half: 1.25,
                op: CsgEditOp::AddBox,
            },
        ],
        props: vec![
            SavedObjProp {
                template_name: arch_name.clone(),
                fallback_idx: 2,
                pos: Vec3::new(0.0, 0.0, -21.5),
                yaw: 0.0,
                scale: 1.25,
                tint_hue: 0.42,
            },
            SavedObjProp {
                template_name: arch_name,
                fallback_idx: 2,
                pos: Vec3::new(0.0, 0.0, 24.5),
                yaw: std::f32::consts::PI,
                scale: 1.35,
                tint_hue: 0.78,
            },
            SavedObjProp {
                template_name: mech_name.clone(),
                fallback_idx: 0,
                pos: Vec3::new(-12.5, 0.0, 0.0),
                yaw: std::f32::consts::FRAC_PI_2,
                scale: 1.22,
                tint_hue: 0.36,
            },
            SavedObjProp {
                template_name: mech_name,
                fallback_idx: 0,
                pos: Vec3::new(12.5, 0.0, 0.0),
                yaw: -std::f32::consts::FRAC_PI_2,
                scale: 1.22,
                tint_hue: 0.72,
            },
            SavedObjProp {
                template_name: crate_name,
                fallback_idx: 1,
                pos: Vec3::new(3.8, 0.0, -27.5),
                yaw: 0.35,
                scale: 1.0,
                tint_hue: 0.44,
            },
        ],
        enemies: vec![
            SavedEnemySpawn {
                kind: EnemyKind::VoidWraith,
                pos: Vec3::new(-10.8, 1.8, -10.5),
                yaw: std::f32::consts::PI - 0.35,
            },
            SavedEnemySpawn {
                kind: EnemyKind::VoidWraith,
                pos: Vec3::new(10.8, 1.8, -10.5),
                yaw: std::f32::consts::PI + 0.35,
            },
            SavedEnemySpawn {
                kind: EnemyKind::SkitterSpider,
                pos: Vec3::new(-19.5, 0.6, 0.0),
                yaw: std::f32::consts::FRAC_PI_2,
            },
            SavedEnemySpawn {
                kind: EnemyKind::StrikerMech,
                pos: Vec3::new(19.5, 0.6, 0.0),
                yaw: -std::f32::consts::FRAC_PI_2,
            },
            SavedEnemySpawn {
                kind: EnemyKind::ArtilleryTurret,
                pos: Vec3::new(-30.5, 8.2, -4.0),
                yaw: std::f32::consts::FRAC_PI_2,
            },
            SavedEnemySpawn {
                kind: EnemyKind::ArtilleryTurret,
                pos: Vec3::new(30.5, 8.2, 4.0),
                yaw: -std::f32::consts::FRAC_PI_2,
            },
            SavedEnemySpawn {
                kind: EnemyKind::CyberDrone,
                pos: Vec3::new(0.0, 9.4, 0.0),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::OmegaOverlord,
                pos: Vec3::new(0.0, 2.8, 18.5),
                yaw: std::f32::consts::PI,
            },
        ],
        pickups: vec![
            SavedPickupSpawn {
                pos: Vec3::new(0.0, 1.4, -14.5),
                hp_bonus: 55.0,
            },
            SavedPickupSpawn {
                pos: Vec3::new(-11.5, 1.4, 0.0),
                hp_bonus: 60.0,
            },
            SavedPickupSpawn {
                pos: Vec3::new(11.5, 1.4, 0.0),
                hp_bonus: 60.0,
            },
            SavedPickupSpawn {
                pos: Vec3::new(0.0, 1.6, 14.5),
                hp_bonus: 65.0,
            },
        ],
        interactives: SavedInteractives {
            doors: vec![SavedDoor {
                pos: Vec3::new(0.0, 0.0, 23.5),
                yaw: 0.0,
                scale: 1.10,
                lock: DoorLockMode::ProximityAuto,
            }],
            triggers: vec![SavedTrigger {
                pos: Vec3::new(-3.6, 0.0, -28.0),
                yaw: 0.35,
                radius: 2.7,
                kind: TriggerKind::DossierTerminal(6),
            }],
            bulkheads: vec![SavedBulkhead {
                pos: Vec3::new(-28.5, 7.6, -12.0),
                yaw: 0.0,
                scale: 1.0,
                hp: 115.0,
            }],
            grav_vols: vec![
                // Inverted 180-Deg Escher Ceiling Catwalk Volume (`y = 20..25m` -> Walk upside-down at `y = 24.8m`!)
                SavedGravityVol {
                    center: Vec3::new(-12.5, 22.4, 0.0),
                    half_ext: Vec3::new(4.2, 3.0, 28.0),
                    axis: GravityAxis::NegY,
                },
                // East Gallery 90-Deg Wall-Walk Escape Volume
                SavedGravityVol {
                    center: Vec3::new(34.5, 11.0, 0.0),
                    half_ext: Vec3::new(4.2, 5.2, 16.0),
                    axis: GravityAxis::NegX,
                },
            ],
            portals: vec![
                // Pair 1: South Causeway <-> West y=7.6m Elevated Gallery!
                SavedPortalArch {
                    pos: Vec3::new(-16.5, 0.0, -24.0),
                    yaw: 0.45,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::PairedPortal(1),
                },
                SavedPortalArch {
                    pos: Vec3::new(-30.5, 7.6, 10.0),
                    yaw: std::f32::consts::FRAC_PI_2,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::PairedPortal(1),
                },
                // North Abyss Sanctum Rift directly into Act III Final Boss (`SectorTransition(10)`)!
                SavedPortalArch {
                    pos: Vec3::new(0.0, 0.0, 31.5),
                    yaw: std::f32::consts::PI,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::SectorTransition(10),
                },
            ],
            platforms: vec![
                SavedMovingPlatform {
                    kind: PlatformTrajectoryKind::OrbitalBridge,
                    anchor_a: Vec3::new(0.0, 2.15, 0.0),
                    anchor_b: Vec3::new(9.6, 0.45, 0.0),
                    speed: 16.5,
                    phase_offset: 0.0,
                    scale: 0.92,
                },
                SavedMovingPlatform {
                    kind: PlatformTrajectoryKind::OrbitalBridge,
                    anchor_a: Vec3::new(0.0, 7.60, 0.0),
                    anchor_b: Vec3::new(13.8, 0.55, 0.0),
                    speed: 18.0,
                    phase_offset: std::f32::consts::PI,
                    scale: 0.95,
                },
            ],
        },
    }
}

/// Milestone v2.0 Act III Final Boss Sanctum (`levels/boss_act3_cognitive_singularity.omlvl`):
/// The Iridescent Cognitive Singularity (`3,400 HP`) suspended directly over the `8.2m`-radius
/// Hawking Reactor Abyss Pit in `ArenaBiome::EventInfinityAbyss`, ringed by 4 Cardinal Causeways,
/// bank-shot ricochet monolith baffles, 90-deg/180-deg Escher escape galleries, and paired portals!
pub fn build_act3_boss_singularity_omlvl(meshes: &MeshWorld) -> LevelDocument {
    let arch_name = meshes
        .templates
        .get(2)
        .map(|m| m.name.clone())
        .unwrap_or_else(|| "ARCH-GATE.OBJ".to_string());

    LevelDocument {
        title: "Act III Final Boss: The Iridescent Cognitive Singularity".to_string(),
        biome: ArenaBiome::EventInfinityAbyss,
        spawn_pos: Vec3::new(0.0, 2.2, -27.5),
        spawn_yaw: 0.0,
        grid_snap: 0.5,
        brushes: vec![
            // Angled bank-shot ricochet walls on the South/East/West causeway flanks so `6:ASTR`
            // Razor Rings can bounce around the Class-Unnamed Gaze Hazard straight into the Core!
            CsgBrush {
                center: Vec3::new(-13.8, 1.8, -13.8),
                radius_or_half: 1.45,
                op: CsgEditOp::AddBox,
            },
            CsgBrush {
                center: Vec3::new(13.8, 1.8, -13.8),
                radius_or_half: 1.45,
                op: CsgEditOp::AddBox,
            },
            CsgBrush {
                center: Vec3::new(-13.8, 1.8, 13.8),
                radius_or_half: 1.45,
                op: CsgEditOp::AddBox,
            },
            CsgBrush {
                center: Vec3::new(13.8, 1.8, 13.8),
                radius_or_half: 1.45,
                op: CsgEditOp::AddBox,
            },
        ],
        props: vec![SavedObjProp {
            template_name: arch_name,
            fallback_idx: 2,
            pos: Vec3::new(0.0, 0.0, 26.5),
            yaw: std::f32::consts::PI,
            scale: 1.42,
            tint_hue: 0.76,
        }],
        enemies: vec![
            SavedEnemySpawn {
                kind: EnemyKind::VoidWraith,
                pos: Vec3::new(-12.2, 2.0, 2.0),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::CyberDrone,
                pos: Vec3::new(12.2, 4.2, 2.0),
                yaw: std::f32::consts::PI,
            },
        ],
        pickups: vec![
            SavedPickupSpawn {
                pos: Vec3::new(-11.8, 1.4, -10.5),
                hp_bonus: 60.0,
            },
            SavedPickupSpawn {
                pos: Vec3::new(11.8, 1.4, -10.5),
                hp_bonus: 60.0,
            },
            SavedPickupSpawn {
                pos: Vec3::new(0.0, 1.4, 13.2),
                hp_bonus: 65.0,
            },
        ],
        interactives: SavedInteractives {
            doors: Vec::new(),
            triggers: Vec::new(),
            bulkheads: Vec::new(),
            grav_vols: vec![SavedGravityVol {
                center: Vec3::new(-34.5, 11.0, 0.0),
                half_ext: Vec3::new(4.2, 5.2, 18.0),
                axis: GravityAxis::PosX,
            }],
            portals: vec![
                SavedPortalArch {
                    pos: Vec3::new(-20.5, 0.0, -20.5),
                    yaw: 0.65,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::PairedPortal(1),
                },
                SavedPortalArch {
                    pos: Vec3::new(20.5, 0.0, 20.5),
                    yaw: std::f32::consts::PI + 0.65,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::PairedPortal(1),
                },
            ],
            platforms: vec![SavedMovingPlatform {
                kind: PlatformTrajectoryKind::OrbitalBridge,
                anchor_a: Vec3::new(0.0, 2.20, 0.0),
                anchor_b: Vec3::new(10.2, 0.40, 0.0),
                speed: 17.0,
                phase_offset: 0.85,
                scale: 0.92,
            }],
        },
    }
}


// =============================================================================
// Milestone v2.8.0 Crash-Safe Atomic IEEE CRC32 Save Journaling (`.tmp -> .cfg` + `.bak`)
// =============================================================================

pub fn compute_crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

pub fn verify_cfg_crc32_payload(txt: &str) -> Result<(), String> {
    let trimmed = txt.trim();
    if trimmed.is_empty() {
        return Err("Empty .cfg file".into());
    }
    const TAG: &str = "# crc32_ieee=";
    if let Some(pos) = txt.rfind(TAG) {
        let body = &txt[..pos];
        let hex_line = txt[pos + TAG.len()..].lines().next().unwrap_or("").trim();
        let hex_clean = hex_line.strip_prefix("0x").unwrap_or(hex_line);
        let expected = u32::from_str_radix(hex_clean, 16)
            .map_err(|_| format!("Malformed CRC32 footer `{}`", hex_line))?;
        let actual = compute_crc32_ieee(body.as_bytes());
        if actual != expected {
            return Err(format!(
                "CRC32 mismatch: expected 0x{:08x}, computed 0x{:08x}",
                expected, actual
            ));
        }
        return Ok(());
    }
    // Legacy pre-v2.8.0 `.cfg` files without a CRC32 footer remain readable iff they contain at least one `key=value` line.
    if txt.lines().any(|l| {
        let t = l.trim();
        !t.is_empty() && !t.starts_with('#') && t.contains('=')
    }) {
        Ok(())
    } else {
        Err("Truncated legacy .cfg file without key=value entries".into())
    }
}

pub fn atomic_write_verified_cfg(path: &Path, raw_body: &str) -> Result<(), String> {
    if let Some(par) = path.parent() {
        if !par.as_os_str().is_empty() {
            fs::create_dir_all(par).map_err(|e| format!("create_dir_all({}): {}", par.display(), e))?;
        }
    }
    let mut body = raw_body.to_string();
    if !body.ends_with('\n') {
        body.push('\n');
    }
    let crc = compute_crc32_ieee(body.as_bytes());
    let stamped = format!("{}# crc32_ieee=0x{:08x}\n", body, crc);
    verify_cfg_crc32_payload(&stamped)?;

    let tmp_path = path.with_extension("cfg.tmp");
    let bak_path = path.with_extension("cfg.bak");
    fs::write(&tmp_path, stamped.as_bytes())
        .map_err(|e| format!("Failed writing journal {}: {}", tmp_path.display(), e))?;

    let readback = fs::read_to_string(&tmp_path)
        .map_err(|e| format!("Failed verifying journal {}: {}", tmp_path.display(), e))?;
    verify_cfg_crc32_payload(&readback)?;

    if path.exists() {
        if let Ok(prev) = fs::read_to_string(path) {
            if verify_cfg_crc32_payload(&prev).is_ok() {
                let _ = fs::write(&bak_path, prev.as_bytes());
            }
        }
    }
    if fs::rename(&tmp_path, path).is_err() {
        let _ = fs::remove_file(path);
        fs::rename(&tmp_path, path)
            .map_err(|e| format!("Atomic rename {} -> {} failed: {}", tmp_path.display(), path.display(), e))?;
    }
    Ok(())
}

pub fn read_verified_cfg_with_backup(path: &Path) -> Result<String, String> {
    if let Ok(primary) = fs::read_to_string(path) {
        if verify_cfg_crc32_payload(&primary).is_ok() {
            return Ok(primary);
        }
    }
    let bak_path = path.with_extension("cfg.bak");
    if let Ok(backup) = fs::read_to_string(&bak_path) {
        if verify_cfg_crc32_payload(&backup).is_ok() {
            let _ = fs::write(path, backup.as_bytes());
            return Ok(backup);
        }
    }
    Err(format!("No valid primary or .bak configuration at {}", path.display()))
}
