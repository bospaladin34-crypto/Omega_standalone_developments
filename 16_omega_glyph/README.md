# Station 16: OmegaGlyph v1.0.0 (Unified Suite v4.0.0)

Zero-crate Rust Edge-Aware ASCII, ISO 2x4 Dual-TrueColor Braille, Optimal 2x2 Quadrant Mosaic, and 24-bit TrueColor image/video rendering and procedural 3D mathematical scene engine (`:19796`).

## Quick Commands

```bash
# Run all 4 Cargo unit tests + 12-vector deterministic & chaos stress suite
cargo test --release
cargo run --release -- --stress-test

# Run interleaved A-B-A roofline throughput benchmark (160x45 = 1280x720 subpixels)
cargo run --release -- bench --cols 160 --rows 45 --rounds 7

# Render any image (PNG, JPG, PPM, BMP) to crisp high-res TrueColor PNG / HTML / SVG / ANSI
cargo run --release -- render-image --in input.jpg --out out.png --mode hybrid-edge --cols 160 --scale 2

# Render procedural 3D scene (dark-astral, penrose-monolith, hopf-torus, e8-voronoi, poincare-portal, otri-live, tour)
cargo run --release -- render-scene --scene dark-astral --out astral.png --mode edge-ascii --cols 150 --rows 44 --scale 2
cargo run --release -- render-scene --scene tour --out tour.mp4 --cols 150 --rows 44 --frames 120 --fps 30

# Launch live DECSET-2026 tear-free terminal animation or :19796 interactive Web Studio
cargo run --release -- play --scene dark-astral --mode hybrid-edge --cols 110 --rows 32 --fps 30
cargo run --release -- serve --port 19796
```
