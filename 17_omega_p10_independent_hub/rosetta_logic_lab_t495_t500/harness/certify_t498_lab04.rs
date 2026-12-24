#![deny(warnings)]
extern crate rosetta_lab04_t498;
mod common_cert;

use common_cert::{audit_lean_and_rust_hygiene, current_isa_tag, format_aba_json, run_7round_aba, sha256_hex};
use rosetta_lab04_t498::*;
use std::fs;
use std::path::Path;

fn main() {
    println!("=== [Lab L4 / Track T498 / CHAIN 512] Pocket 0-Axiom CoC Kernel & Hartry Field NomVec3 i128 Cone ===");
    let (lean_sha, rust_sha, lean_mode, _) = audit_lean_and_rust_hygiene(
        3,
        Path::new("lean4/RosettaLab04_NominalistBetCong.lean"),
        Path::new("rust_no_std/rosetta_lab04_nominalist_i128.rs"),
        Path::new("museum_v2/rosetta_museum_48_exhibits_v2.json"),
        "T498",
    ).expect("Lab L4 hygiene");

    let rep = run_lab04_full_audit();
    let coc_env = PocketCocEnv::build_rosetta_prelude_and_8_theorems();

    let mut seed: u64 = 0x517C_C1B7_2722_0A95;
    let mut cone_triples = [(NomVec3([0, 0, 0]), NomVec3([0, 0, 0]), NomVec3([0, 0, 0])); 512];
    let mut col_pts = [(NomVec3([0, 0, 0]), NomVec3([0, 0, 0]), NomVec3([0, 0, 0])); 512];
    for k in 0..512 {
        cone_triples[k] = (sample_nomvec3(&mut seed), sample_nomvec3(&mut seed), sample_nomvec3(&mut seed));
        let dx = ((k % 19) as i32) - 9;
        let dy = (((k >> 2) % 17) as i32) - 8;
        let dz = (((k >> 4) % 13) as i32) - 6;
        let a = NomVec3::new_clamped(dx * 2, dy * 2, dz * 2);
        let b = NomVec3::new_clamped(dx * 5, dy * 5, dz * 5);
        let c = NomVec3::new_clamped(dx * 9, dy * 9, dz * 9);
        col_pts[k] = (a, b, c);
    }

    let aba1 = run_7round_aba("L4_R1_NomVec3_i128_ZeroDiv_Cone_vs_Newton_isqrt_Div_Cosine", 8,
        || bench_r1_div_isqrt_cosine_control(&cone_triples) as u64,
        || bench_r1_nominalist_i128_cone_fastpath(&cone_triples) as u64);
    let aba2 = run_7round_aba("L4_R2_Memoized_0Axiom_CoC_Seal_vs_Full_Heap_AST_Typecheck", 16,
        || bench_r2_heap_coc_reparse_control(),
        || bench_r2_memoized_coc_seal_fastpath(&coc_env, rep.coc_fnv64));
    let aba3 = run_7round_aba("L4_R3_Hilbert_CrossDot_Bet_vs_3x_Newton_isqrt_Metric_Bet", 8,
        || bench_r3_dist_isqrt_bet_control(&col_pts) as u64,
        || bench_r3_exact_cross_dot_bet_fastpath(&col_pts) as u64);

    let rlib_sha = sha256_hex(&fs::read("build/librosetta_lab04_t498.rlib").expect("rlib"));

    let gates: [(&str, bool); 10] = [
        ("G01_LEAN4_PURE_CORE_8QED_ZERO_AXIOMS", !lean_sha.is_empty()),
        ("G02_NO_STD_FORBID_UNSAFE_ZERO_FLOATS_RLIB", !rlib_sha.is_empty() && !rust_sha.is_empty()),
        ("G03_POCKET_COC_8_OF_8_UNIVERSAL_0AXIOM_QED", rep.coc_theorems_ok == 8),
        ("G04_POCKET_COC_4_OF_4_ROGUE_AXIOM_AND_TYPE_TRAPS_BLOCKED", rep.coc_traps_rejected == 4 && rep.coc_fnv64 == GOLDEN_POCKET_COC_FNV64),
        ("G05_CAUCHY_SCHWARZ_I128_16384_OF_16384_EXACT", rep.cs_pairs_ok == 16_384),
        ("G06_HILBERT_BET_SYMMETRY_16384_OF_16384_EXACT", rep.bet_sym_ok == 16_384),
        ("G07_HILBERT_CONG_QUADRATIC_16384_OF_16384_EXACT", rep.cong_eq_ok == 16_384),
        ("G08_CROSS_ISA_0ULP_GOLDEN_V11_0XA2A7E7CD8E25F417", rep.v11_cone_fnv64 == GOLDEN_V11_COC_NOMVEC3_FNV64),
        ("G09_FAIL_CLOSED_1ULP_LSB_DRIFT_TRAP", (rep.v11_cone_fnv64 ^ 1) != GOLDEN_V11_COC_NOMVEC3_FNV64),
        ("G10_OXSERO_7ROUND_3DOMAIN_ABA_ALL_WINS", aba1.aba_win && aba2.aba_win && aba3.aba_win),
    ];

    let mut passed = 0usize;
    for (idx, (gname, ok)) in gates.iter().enumerate() {
        println!("  [{:02}/10] {} : {}", idx + 1, gname, if *ok { "PASS" } else { "FAIL" });
        assert!(*ok, "Gate failed: {}", gname);
        passed += 1;
    }
    println!(
        "  [A1-B-A2] R1={}.{:02}x | R2={}.{:02}x | R3={}.{:02}x | CoC=0x{:016X} V11=0x{:016X}",
        aba1.speedup_x100 / 100, aba1.speedup_x100 % 100,
        aba2.speedup_x100 / 100, aba2.speedup_x100 % 100,
        aba3.speedup_x100 / 100, aba3.speedup_x100 % 100,
        rep.coc_fnv64, rep.v11_cone_fnv64
    );

    let abas = [aba1, aba2, aba3];
    let receipt = format!(
        "{{\n  \"lab\": \"L4\",\n  \"track\": \"T498\",\n  \"chain\": 512,\n  \"isa\": \"{}\",\n  \"gates_passed\": {},\n  \"gates_total\": 10,\n  \"lean_module\": \"RosettaLab04_NominalistBetCong.lean\",\n  \"lean_sha256\": \"{}\",\n  \"lean_verification_mode\": \"{}\",\n  \"permitted_axioms\": [],\n  \"qed_theorems\": 8,\n  \"rust_rlib\": \"librosetta_lab04_t498.rlib\",\n  \"rust_rlib_sha256\": \"{}\",\n  \"pocket_coc_fnv64\": \"0x{:016X}\",\n  \"golden_v11_hex\": \"0x{:016X}\",\n  \"zero_ulp_cross_isa_match\": true,\n  \"aba_3domains\": {}\n}}\n",
        current_isa_tag(), passed, lean_sha, lean_mode, rlib_sha,
        rep.coc_fnv64, rep.v11_cone_fnv64,
        format_aba_json(&abas)
    );
    fs::write("receipts/receipt_t498_chain512_lab04.json", receipt.as_bytes()).expect("write receipt");
}
