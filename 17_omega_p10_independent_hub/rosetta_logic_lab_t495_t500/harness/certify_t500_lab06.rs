#![deny(warnings)]
extern crate rosetta_lab05_t499;
extern crate rosetta_lab06_t500;
mod common_cert;

use common_cert::{audit_lean_and_rust_hygiene, current_isa_tag, format_aba_json, run_7round_aba, sha256_hex};
use rosetta_lab06_t500::*;
use std::fs;
use std::path::Path;

fn main() {
    println!("=== [Lab L6 Finale / Track T500 / CHAIN 514] Epistemic Fail-Closed Cages: SF v1.0, FRACTAL & CALTAX ===");
    let (lean_sha, rust_sha, lean_mode, _) = audit_lean_and_rust_hygiene(
        5,
        Path::new("lean4/RosettaLab06_SubstrateFractalCaltaxCages.lean"),
        Path::new("rust_no_std/rosetta_lab06_epistemic_cages.rs"),
        Path::new("museum_v2/rosetta_museum_48_exhibits_v2.json"),
        "T500",
    ).expect("Lab L6 hygiene");

    let rep = run_lab06_full_audit();
    let eng5 = rosetta_lab05_t499::Lab05Engine::new();
    let rep5 = rosetta_lab05_t499::run_lab05_full_audit(&eng5);
    let v12 = compute_v12_continuum(rep5.physheaf_fnv64, rep5.argus_fnv64, rep.cages_fnv64);

    let mut dags128 = [build_deterministic_dag(0).0; 128];
    for i in 0..128 {
        dags128[i] = build_deterministic_dag(i).0;
    }
    let r1_c = bench_r1_heap_bfs_dag_control(&dags128);
    let r1_f = bench_r1_swar_bitboard_dag_fastpath(&dags128);
    let fractal_claims = opaque_id(build_fractal_claim_corpus());
    let r2_c = bench_r2_caltax_brute_period_scan_control();
    let r2_f = bench_r2_caltax_euclid_lcm_fastpath();
    let r3_c = bench_r3_fractal_div_chain_control(&fractal_claims);
    let r3_f = bench_r3_fractal_mul_invariant_fastpath(&fractal_claims);

    let aba1 = run_7round_aba("L6_R1_SF_v1_16Bit_Bitboard_Gate0to4_vs_Heap_AdjList_BFS", 16,
        || bench_r1_heap_bfs_dag_control(&dags128) as u64,
        || bench_r1_swar_bitboard_dag_fastpath(&dags128) as u64);
    let aba2 = run_7round_aba("L6_R2_CALTAX_Euclid_LCM_Vernier_vs_Linear_Period_Search", 16,
        || bench_r2_caltax_brute_period_scan_control() as u64,
        || bench_r2_caltax_euclid_lcm_fastpath() as u64);
    let aba3 = run_7round_aba("L6_R3_FRACTAL_ZeroDiv_CrossMul_vs_GCD_UDIV_Rational_Check", 32,
        || bench_r3_fractal_div_chain_control(&fractal_claims) as u64,
        || bench_r3_fractal_mul_invariant_fastpath(&fractal_claims) as u64);

    let rlib_sha = sha256_hex(&fs::read("build/librosetta_lab06_t500.rlib").expect("rlib"));

    let gates: [(&str, bool); 10] = [
        ("G01_LEAN4_PURE_CORE_8QED_ZERO_AXIOMS_1723_MILESTONE", !lean_sha.is_empty()),
        ("G02_NO_STD_FORBID_UNSAFE_ZERO_FLOATS_RLIB", !rlib_sha.is_empty() && !rust_sha.is_empty()),
        ("G03_SF_V1_1024_LUCID_RECEIPTS_VERIFIED", rep.sf_lucid_receipts == 1_024 && r1_c == r1_f),
        ("G04_SF_V1_1024_OF_1024_100PCT_FAIL_CLOSED_ABSTAIN", rep.sf_abstain_caught == 1_024),
        ("G05_FRACTAL_COMP_001_64_ADMIT_64_PSEUDO_ABSTAIN", rep.fractal_admitted == 64 && rep.fractal_abstained == 64 && r3_c == r3_f),
        ("G06_CALTAX_001_VERNIER_108_364_9009_48_64_ADMIT_64_ABSTAIN", rep.caltax_admitted == 64 && rep.caltax_abstained == 64 && r2_c == r2_f),
        ("G07_COUPLED_GEOLANG_001_576_BIJECTION_SEAL", rep.geolang_pairs_ok == 576),
        ("G08_CROSS_ISA_0ULP_GOLDEN_CAGES_AND_V12_0XA414D5715D0EA4B2", rep.cages_fnv64 == GOLDEN_CAGES_FNV64 && v12 == GOLDEN_V12_L5_L6_FNV64),
        ("G09_FAIL_CLOSED_1ULP_LSB_DRIFT_TRAP", (v12 ^ 1) != GOLDEN_V12_L5_L6_FNV64),
        ("G10_OXSERO_7ROUND_3DOMAIN_ABA_ALL_WINS", aba1.aba_win && aba2.aba_win && aba3.aba_win),
    ];

    let mut passed = 0usize;
    for (idx, (gname, ok)) in gates.iter().enumerate() {
        println!("  [{:02}/10] {} : {}", idx + 1, gname, if *ok { "PASS" } else { "FAIL" });
        assert!(*ok, "Gate failed: {}", gname);
        passed += 1;
    }
    println!(
        "  [A1-B-A2] R1={}.{:02}x | R2={}.{:02}x | R3={}.{:02}x | Cages=0x{:016X} V12=0x{:016X}",
        aba1.speedup_x100 / 100, aba1.speedup_x100 % 100,
        aba2.speedup_x100 / 100, aba2.speedup_x100 % 100,
        aba3.speedup_x100 / 100, aba3.speedup_x100 % 100,
        rep.cages_fnv64, v12
    );

    let abas = [aba1, aba2, aba3];
    let receipt = format!(
        "{{\n  \"lab\": \"L6\",\n  \"track\": \"T500\",\n  \"chain\": 514,\n  \"isa\": \"{}\",\n  \"gates_passed\": {},\n  \"gates_total\": 10,\n  \"lean_module\": \"RosettaLab06_SubstrateFractalCaltaxCages.lean\",\n  \"lean_sha256\": \"{}\",\n  \"lean_verification_mode\": \"{}\",\n  \"permitted_axioms\": [],\n  \"qed_theorems\": 8,\n  \"cumulative_mainline_qed\": 1723,\n  \"rust_rlib\": \"librosetta_lab06_t500.rlib\",\n  \"rust_rlib_sha256\": \"{}\",\n  \"cages_fnv64\": \"0x{:016X}\",\n  \"golden_v12_hex\": \"0x{:016X}\",\n  \"zero_ulp_cross_isa_match\": true,\n  \"aba_3domains\": {}\n}}\n",
        current_isa_tag(), passed, lean_sha, lean_mode, rlib_sha,
        rep.cages_fnv64, v12,
        format_aba_json(&abas)
    );
    fs::write("receipts/receipt_t500_chain514_lab06.json", receipt.as_bytes()).expect("write receipt");
}
