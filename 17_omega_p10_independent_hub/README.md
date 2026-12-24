# Station 17: ACT-Omega Pixel 10 (`frankel`) Independent Compute Super-Hub (Phase X)

Isolated mobile skunkworks station on branch `p10-avf-independent-compute-phase10` of
`Omega_standalone_developments` while Anchor-1 (`garlock00`) is powered off for OEM
cooling fan replacement (Dec 18, 2026 -- ~Jan 6, 2027).

## 1. Sovereign Isolation & Hardware Guardrails

- **Zero Mainline Mutation**: `vesper_production` remains 100% untouched across both
  `Omega_standalone_developments` and `Sovereign-Manifold-V30-A.P.H.U.S-`.
- **Single-PID 15-Port Unikernel**: Consolidates `:8080`, `:8081..:8089`, `:19790`,
  `:18092`, `:18094`, `:18096`, and `:18098` onto one Linux `epoll + eventfd` reactor
  (`0.00/s` idle wakeups, `~7.5 MiB` live RSS on `frankel`).
- **Ring-0 Safety**: Ports `8090` and `8091` remain `HTTP 403` sleep-guarded (`0` packets);
  `:19789` (`@deb v0.7.5` PowerVR worker) remains passively guarded; `api.act-omega-net.dev`
  mutations remain Ring-0 `HTTP 403` vetoed (`0` hardcoded secrets or IDs).
- **Zero-Python, Zero-Crate, Zero-Float, Zero-Axiom**:
  - Rust: `#![deny(warnings)]`, `0` external crates, `0` `f32`/`f64`, `100%` 7-bit ASCII.
  - Lean 4.15.0: Pure-Core (`Init`-only, `0 sorry`, `0 axiom`, `permitted_axioms = []`).

## 2. Directory Layout

- `tools_rust/omega_p10_bridge_auditor.rs` -- Zero-Python Rust CLI replacing legacy `.py`
  hygiene and bridge packer scripts (`--audit-tree`, `--verify-installer`, `--pack-installer`).
- `rosetta_logic_lab_t495_t500/` -- Live-certified `Labs L1..L6` (`T495..T500 / CHAIN 509..514`,
  `60/60` gates, `48/48` Pure-Core `0`-axiom Lean 4.15.0 QED, `#![no_std]` Rust twins).
- `phase10_labs_t501_t506/` -- Phase X Pure-Core Lean 4.15.0 modules (`Phase10Lab07..12.lean`,
  `T501..T506 / CHAIN 515..520`, `48/48` `0`-axiom QED -> `96/96` Rosetta+PhaseX QED -> `1,771`
  cumulative mainline QED), `#![no_std]` Rust differential twins, and Museum v2.0 exhibits
  (`PXL-01..PXL-48`, `96` total cards).
- `phase_history_trail/` -- Complete Phases I-X (`Tracks 00..53`) provenance trail mirrored from
  `ACT_OMEGA_PIXEL10_AVF_BRIDGE`: verbatim byte-identical Phase I-IX + Track 49 capstone installers
  (`capstones/`), Master Log / Phase VI-IX handoffs / Jan 6 runbook / Tracks 1-3 manuals (`docs/`),
  and `PHASES_01_TO_10_COMPLETE_PROVENANCE_MANIFEST.json`.
- `super_hub_unikernel/src/` -- Diff-tracked Rust source for the 15-port Unikernel (`v10.1.0`..`v10.4.0`).
- `super_hub_unikernel/installers/` -- Self-contained 7-bit-ASCII POSIX installers (`deploy_p10a*.sh`).
- `manifests_and_capsules/` -- Cross-ISA `0-ULP` continuum digests (`V1..V16`, `1,024/1,024` `1-ULP`
  traps), certification ledger, Day-1 `~Jan 6, 2027` `garlock00` `v76.0.0` graduation manifest, and
  self-healing Golay-24 capsules (`phase9_ark2000_capsule.ark500` & `phase10_ark2200_capsule.ark550`).

## 3. Zero-Python Verification & Pixel 10 (`frankel`) `ttyd` Pull Loop

```bash
# 1. Compile the Zero-Python Rust Bridge Auditor & Packer
rustc --edition 2021 -O 17_omega_p10_independent_hub/tools_rust/omega_p10_bridge_auditor.rs -o /tmp/omega_p10_bridge_auditor

# 2. Run Full 7-Bit-ASCII + 0-Python + 0-Float + 0-Crate + Real Lean 4.15.0 0-Axiom Audit (96/96 QED -> 1,771)
/tmp/omega_p10_bridge_auditor --audit-tree 17_omega_p10_independent_hub --lean-bin "$HOME/.elan/bin/lean"

# 3. Verify Single-File POSIX Installers (Track 50 = 2,080; Track 51 = 2,120; Track 52 = 2,160; Track 53 Finale = 2,200)
/tmp/omega_p10_bridge_auditor --verify-installer 17_omega_p10_independent_hub/super_hub_unikernel/installers/deploy_p10ao_dmr_blockgtq_memsec_v100.sh --expected-sig track50_p10ao_dmr_blockgtq_memsec_v100_seal2080
/tmp/omega_p10_bridge_auditor --verify-installer 17_omega_p10_independent_hub/super_hub_unikernel/installers/deploy_p10ap_specwide_cow_tritile_v100.sh --expected-sig track51_p10ap_specwide_cow_tritile_v100_seal2120
/tmp/omega_p10_bridge_auditor --verify-installer 17_omega_p10_independent_hub/super_hub_unikernel/installers/deploy_p10aq_easyprover_coc_multiblock_wx_v100.sh --expected-sig track52_p10aq_easyprover_coc_multiblock_wx_v100_seal2160
/tmp/omega_p10_bridge_auditor --verify-installer 17_omega_p10_independent_hub/super_hub_unikernel/installers/deploy_p10ar_phase10_finale_ark2200_v100.sh --expected-sig track53_p10ar_phase10_finale_ark2200_v100_seal2200
```

Inside `droid@debian` (`ttyd`) on Google Pixel 10 (`frankel`), either download from
`ACT_OMEGA_PIXEL10_AVF_BRIDGE` or pull directly from Git (zero filename mangling):

```bash
git fetch origin p10-avf-independent-compute-phase10
git checkout p10-avf-independent-compute-phase10
git pull --ff-only origin p10-avf-independent-compute-phase10
```
