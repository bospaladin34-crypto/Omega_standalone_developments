// =============================================================================
// Station 16: OmegaGlyph v1.0.0 (Unified Suite v4.0.0)
// SPDX-License-Identifier: MIT OR BSD-3-Clause
// Zero external crates. TigerStyle pre-allocated frame arenas, lock-free scoped
// tile parallelism, 6D staggered shape-vector + Sobel tangential glyph
// quantization, ISO 2x4 Dual-TrueColor Braille, 2x2 MSE-optimal Quadrants,
// zero-division DECSET 2026 delta-ANSI emitter, crisp RGB re-rasterizer, and
// 6 procedural 3D mathematical scenes + live 512B OTRI shared-memory bridge.
// =============================================================================

pub mod font_atlas;
pub mod subpixel;
pub mod arena_render;
pub mod scenes;
pub mod codecs;
pub mod server_and_audit;
