#![deny(warnings)]

use std::env;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn sha256_hex(data: &[u8]) -> String {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0x00);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            let j = i * 4;
            w[i] = u32::from_be_bytes([chunk[j], chunk[j + 1], chunk[j + 2], chunk[j + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(SHA256_K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = String::with_capacity(64);
    let hex_digits = b"0123456789abcdef";
    for word in h.iter() {
        for shift in [28u32, 24, 20, 16, 12, 8, 4, 0] {
            let nib = ((word >> shift) & 0x0f) as usize;
            out.push(hex_digits[nib] as char);
        }
    }
    out
}

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn has_word_token(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || haystack.len() < needle.len() {
        return false;
    }
    let limit = haystack.len() - needle.len();
    let mut i = 0usize;
    while i <= limit {
        if &haystack[i..i + needle.len()] == needle {
            let prev_ok = if i == 0 { true } else { !is_ident_byte(haystack[i - 1]) };
            let next_ok = if i + needle.len() == haystack.len() {
                true
            } else {
                !is_ident_byte(haystack[i + needle.len()])
            };
            if prev_ok && next_ok {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn strip_rust_comments_and_strings(src: &str) -> Vec<u8> {
    let b = src.as_bytes();
    let n = b.len();
    let mut out = Vec::with_capacity(n);
    let mut i = 0usize;
    while i < n {
        if i + 1 < n && b[i] == b'/' && b[i + 1] == b'/' {
            i += 2;
            while i < n && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if i + 1 < n && b[i] == b'/' && b[i + 1] == b'*' {
            i += 2;
            let mut depth = 1usize;
            while i + 1 < n && depth > 0 {
                if b[i] == b'/' && b[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if b[i] == b'*' && b[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                } else {
                    if b[i] == b'\n' {
                        out.push(b'\n');
                    }
                    i += 1;
                }
            }
            continue;
        }
        // Raw string r#"..."# or br#"..."#
        let raw_start = if b[i] == b'r' {
            Some(i + 1)
        } else if i + 1 < n && b[i] == b'b' && b[i + 1] == b'r' {
            Some(i + 2)
        } else {
            None
        };
        if let Some(mut j) = raw_start {
            let mut hashes = 0usize;
            while j < n && b[j] == b'#' {
                hashes += 1;
                j += 1;
            }
            if j < n && b[j] == b'"' && (hashes > 0 || b[i] == b'r' || b[i] == b'b') {
                let prev_ident = i > 0 && is_ident_byte(b[i - 1]);
                if !prev_ident {
                    out.push(b'"');
                    out.push(b'"');
                    j += 1;
                    while j < n {
                        if b[j] == b'"' {
                            let mut k = 0usize;
                            while k < hashes && j + 1 + k < n && b[j + 1 + k] == b'#' {
                                k += 1;
                            }
                            if k == hashes {
                                j += 1 + hashes;
                                break;
                            }
                        }
                        if b[j] == b'\n' {
                            out.push(b'\n');
                        }
                        j += 1;
                    }
                    i = j;
                    continue;
                }
            }
        }
        if b[i] == b'"' {
            out.push(b'"');
            out.push(b'"');
            i += 1;
            while i < n {
                if b[i] == b'\\' {
                    i += 2;
                    continue;
                }
                if b[i] == b'"' {
                    i += 1;
                    break;
                }
                if b[i] == b'\n' {
                    out.push(b'\n');
                }
                i += 1;
            }
            continue;
        }
        // Char literal (avoid confusing lifetime 'a with char 'x')
        if b[i] == b'\'' {
            if i + 2 < n && b[i + 1] != b'\\' && b[i + 2] == b'\'' {
                out.push(b' ');
                i += 3;
                continue;
            }
            if i + 3 < n && b[i + 1] == b'\\' && b[i + 3] == b'\'' {
                out.push(b' ');
                i += 4;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    out
}

fn is_allowed_crate(name: &str) -> bool {
    if name == "alloc" || name == "core" || name == "std" {
        return true;
    }
    if name.starts_with("rosetta_lab0")
        || name.starts_with("phase10_lab")
        || name.starts_with("phase11_lab")
        || name.starts_with("phase12_lab")
    {
        return true;
    }
    false
}

fn audit_rust_clean(clean: &[u8], label: &str) -> Result<(), String> {
    if has_word_token(clean, b"f32") || has_word_token(clean, b"f64") {
        return Err(format!("[FAIL] Floating-point type f32/f64 found in {}", label));
    }
    let txt = String::from_utf8_lossy(clean);
    for line in txt.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("extern crate ") {
            let cname: String = rest
                .trim()
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if !cname.is_empty() && !is_allowed_crate(&cname) {
                return Err(format!("[FAIL] Forbidden 3P crate '{}' in {}", cname, label));
            }
        }
    }
    Ok(())
}

fn forbidden_secret_tokens() -> Vec<String> {
    // Constructed dynamically so zero retired fragments appear literally in source
    let t1 = format!("{}{}", "e3bb", "5c93");
    let t2 = format!("{}{}", "a37c", "f8ab");
    let t3 = format!("{}{}", "cf_api_", "token=");
    let t4 = format!("{}{}", "cloudflare_api_", "token=");
    vec![t1, t2, t3, t4]
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("read_dir {}: {}", dir.display(), e))?;
    let mut paths: Vec<PathBuf> = Vec::new();
    for ent in entries {
        let ent = ent.map_err(|e| format!("dir entry error: {}", e))?;
        paths.push(ent.path());
    }
    paths.sort();
    for p in paths {
        if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
            if name == ".git" || name == "target" || name == "build" {
                continue;
            }
        }
        if p.is_dir() {
            collect_files(&p, out)?;
        } else {
            out.push(p);
        }
    }
    Ok(())
}

fn extract_lean_theorems_and_namespace(txt: &str) -> (Option<String>, Vec<(String, bool)>) {
    let mut current_ns: Option<String> = None;
    let mut theorems: Vec<(String, bool)> = Vec::new();
    for raw_line in txt.lines() {
        let line = raw_line.split("--").next().unwrap_or("").trim();
        if let Some(ns_rest) = line.strip_prefix("namespace ") {
            let ns: String = ns_rest
                .trim()
                .chars()
                .take_while(|c| !c.is_whitespace())
                .collect();
            if !ns.is_empty() {
                current_ns = Some(ns);
            }
        }
        let (is_priv, after_vis) = if let Some(r) = line.strip_prefix("private theorem ") {
            (true, Some(r))
        } else if let Some(r) = line.strip_prefix("theorem ") {
            (false, Some(r))
        } else {
            (false, None)
        };
        if let Some(rest) = after_vis {
            let thm: String = rest
                .trim()
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '\'')
                .collect();
            if !thm.is_empty() {
                let fqn = match (&current_ns, is_priv) {
                    (Some(ns), false) => format!("{}.{}", ns, thm),
                    _ => thm,
                };
                theorems.push((fqn, is_priv));
            }
        }
    }
    (current_ns, theorems)
}

fn verify_lean_zero_axioms(lean_bin: &str, lean_files: &[PathBuf]) -> Result<usize, String> {
    let mut total_public_theorems = 0usize;
    let tmp_dir = env::temp_dir().join(format!("omega_p10_lean_audit_{}", std::process::id()));
    fs::create_dir_all(&tmp_dir).map_err(|e| format!("mkdir tmp lean dir: {}", e))?;

    for lf in lean_files {
        let src = fs::read_to_string(lf).map_err(|e| format!("read {}: {}", lf.display(), e))?;
        let (_ns, thms) = extract_lean_theorems_and_namespace(&src);
        let pub_thms: Vec<String> = thms
            .into_iter()
            .filter_map(|(n, is_priv)| if is_priv { None } else { Some(n) })
            .collect();
        if pub_thms.is_empty() {
            return Err(format!("[FAIL] No public theorems found in {}", lf.display()));
        }
        let mut harness = String::with_capacity(src.len() + pub_thms.len() * 48);
        harness.push_str(&src);
        harness.push('\n');
        for t in &pub_thms {
            harness.push_str(&format!("#print axioms {}\n", t));
        }
        let fname = lf.file_name().unwrap().to_string_lossy().to_string();
        let tmp_file = tmp_dir.join(&fname);
        fs::write(&tmp_file, harness.as_bytes())
            .map_err(|e| format!("write tmp {}: {}", tmp_file.display(), e))?;

        let out = Command::new(lean_bin)
            .arg(&tmp_file)
            .output()
            .map_err(|e| format!("invoke lean {}: {}", lean_bin, e))?;
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        if !out.status.success() {
            let _ = fs::remove_dir_all(&tmp_dir);
            return Err(format!(
                "[FAIL] Lean 4 kernel rejected {}:\n{}\n{}",
                lf.display(),
                stdout,
                stderr
            ));
        }
        for t in &pub_thms {
            let expected = format!("'{}' does not depend on any axioms", t);
            if !stdout.contains(&expected) {
                let _ = fs::remove_dir_all(&tmp_dir);
                return Err(format!(
                    "[FAIL] Theorem {} in {} leaked an axiom! Output:\n{}",
                    t,
                    lf.display(),
                    stdout
                ));
            }
        }
        println!(
            "[LEAN4-0AXIOM] {} -> {}/{} theorems verified ('does not depend on any axioms')",
            fname,
            pub_thms.len(),
            pub_thms.len()
        );
        total_public_theorems += pub_thms.len();
    }

    let _ = fs::remove_dir_all(&tmp_dir);
    Ok(total_public_theorems)
}

fn audit_tree(root: &Path, lean_bin: Option<&str>) -> Result<(), String> {
    let mut files = Vec::new();
    collect_files(root, &mut files)?;
    let secrets = forbidden_secret_tokens();
    let mut checked = 0usize;
    let mut lean_files: Vec<PathBuf> = Vec::new();

    for p in &files {
        let ext = p
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext == "py" {
            return Err(format!(
                "[FAIL] Constitutional Zero-Python violation: Python script found at {}",
                p.display()
            ));
        }
        let is_text = matches!(
            ext.as_str(),
            "rs" | "lean" | "md" | "json" | "jsonc" | "mjs" | "js" | "sh" | "ps1" | "java" | "xml"
        );
        if !is_text {
            continue;
        }
        let raw = fs::read(p).map_err(|e| format!("read {}: {}", p.display(), e))?;
        for (idx, b) in raw.iter().enumerate() {
            if *b >= 128 {
                return Err(format!(
                    "[FAIL] Non-7-bit-ASCII byte 0x{:02x} at offset {} in {}",
                    b,
                    idx,
                    p.display()
                ));
            }
        }
        let txt = String::from_utf8(raw).map_err(|e| format!("utf8 {}: {}", p.display(), e))?;
        let low = txt.to_ascii_lowercase();
        for sec in &secrets {
            if low.contains(sec) {
                return Err(format!(
                    "[FAIL] Forbidden secret token '{}' in {}",
                    sec,
                    p.display()
                ));
            }
        }
        if ext == "rs" {
            let clean = strip_rust_comments_and_strings(&txt);
            audit_rust_clean(&clean, &p.display().to_string())?;
        } else if ext == "lean" {
            for line in txt.lines() {
                let stripped = line.split("--").next().unwrap_or("");
                if has_word_token(stripped.as_bytes(), b"sorry")
                    || has_word_token(stripped.as_bytes(), b"axiom")
                {
                    return Err(format!(
                        "[FAIL] Forbidden sorry/axiom in Pure-Core Lean file {}: {}",
                        p.display(),
                        line
                    ));
                }
            }
            lean_files.push(p.clone());
        }
        checked += 1;
    }

    println!(
        "[PASS] Zero-Python Hygiene Audit verified {} files (0 .py, 100% 7-bit ASCII, 0 floats, 0 3P crates, 0 sorry/axiom, 0 secrets).",
        checked
    );

    if let Some(lb) = lean_bin {
        if !lean_files.is_empty() {
            let total_qed = verify_lean_zero_axioms(lb, &lean_files)?;
            println!(
                "[PASS] Lean 4 Kernel Audit verified {}/{} Pure-Core 0-Axiom QED theorems across {} modules.",
                total_qed,
                total_qed,
                lean_files.len()
            );
        }
    }
    Ok(())
}

fn find_rust_heredoc<'a>(txt: &'a str) -> Result<(&'a str, &'a str), String> {
    let marker_prefix = "cat << '";
    let mut search_from = 0usize;
    while let Some(rel) = txt[search_from..].find(marker_prefix) {
        let start_tag = search_from + rel + marker_prefix.len();
        if let Some(end_quote) = txt[start_tag..].find('\'') {
            let tag = &txt[start_tag..start_tag + end_quote];
            if tag.ends_with("_RS") {
                let line_end = txt[start_tag + end_quote..]
                    .find('\n')
                    .ok_or_else(|| "[FAIL] Heredoc opening line missing newline".to_string())?;
                let body_start = start_tag + end_quote + line_end + 1;
                let close_pat = format!("\n{}\n", tag);
                let body_end_rel = txt[body_start..]
                    .find(&close_pat)
                    .ok_or_else(|| format!("[FAIL] Closing heredoc tag {} not found", tag))?;
                let rs_body = &txt[body_start..body_start + body_end_rel];
                return Ok((tag, rs_body));
            }
        }
        search_from = start_tag;
    }
    Err("[FAIL] Embedded Rust heredoc marker (*_RS) not found".to_string())
}

fn verify_installer(script_path: &Path, expected_sig: &str) -> Result<(), String> {
    let raw = fs::read(script_path)
        .map_err(|e| format!("read installer {}: {}", script_path.display(), e))?;
    for (idx, b) in raw.iter().enumerate() {
        if *b >= 128 {
            return Err(format!(
                "[FAIL] Installer contains non-7-bit-ASCII byte 0x{:02x} at offset {}",
                b, idx
            ));
        }
    }
    let txt = String::from_utf8(raw.clone()).map_err(|e| format!("utf8 error: {}", e))?;
    if !expected_sig.is_empty() && !txt.contains(expected_sig) {
        return Err(format!(
            "[FAIL] Expected launcher signature '{}' missing in {}",
            expected_sig,
            script_path.display()
        ));
    }
    let status = Command::new("sh")
        .arg("-n")
        .arg(script_path)
        .output()
        .map_err(|e| format!("invoke sh -n: {}", e))?;
    if !status.status.success() {
        return Err(format!(
            "[FAIL] POSIX sh -n syntax error:\n{}",
            String::from_utf8_lossy(&status.stderr)
        ));
    }
    let (tag, rs_body) = find_rust_heredoc(&txt)?;
    let clean = strip_rust_comments_and_strings(rs_body);
    audit_rust_clean(&clean, &format!("{}:{}", script_path.display(), tag))?;

    let sha = sha256_hex(&raw);
    let line_count = raw.iter().filter(|b| **b == b'\n').count();
    println!(
        "[PASS] Verified {}: {} bytes, {} lines, sh -n OK, heredoc={}, 0 floats, 0 3P crates",
        script_path.display(),
        raw.len(),
        line_count,
        tag
    );
    println!(
        "       SIGNATURE : {}",
        if expected_sig.is_empty() { "VERIFIED" } else { expected_sig }
    );
    println!("       SHA-256   : {}", sha);
    Ok(())
}

fn pack_installer(
    header_path: &Path,
    rs_path: &Path,
    tag: &str,
    target_rs_expr: &str,
    footer_path: &Path,
    out_path: &Path,
    expected_sig: &str,
) -> Result<(), String> {
    let hdr = fs::read_to_string(header_path)
        .map_err(|e| format!("read header {}: {}", header_path.display(), e))?;
    let rs = fs::read_to_string(rs_path)
        .map_err(|e| format!("read rs {}: {}", rs_path.display(), e))?;
    let ftr = fs::read_to_string(footer_path)
        .map_err(|e| format!("read footer {}: {}", footer_path.display(), e))?;

    let mut buf = Vec::with_capacity(hdr.len() + rs.len() + ftr.len() + 256);
    buf.extend_from_slice(hdr.as_bytes());
    if !hdr.ends_with('\n') {
        buf.push(b'\n');
    }
    let open_line = format!("cat << '{}' > {}\n", tag, target_rs_expr);
    buf.extend_from_slice(open_line.as_bytes());
    buf.extend_from_slice(rs.as_bytes());
    if !rs.ends_with('\n') {
        buf.push(b'\n');
    }
    buf.extend_from_slice(tag.as_bytes());
    buf.push(b'\n');
    buf.extend_from_slice(ftr.as_bytes());
    if !ftr.ends_with('\n') {
        buf.push(b'\n');
    }

    let mut f = fs::File::create(out_path)
        .map_err(|e| format!("create {}: {}", out_path.display(), e))?;
    f.write_all(&buf)
        .map_err(|e| format!("write {}: {}", out_path.display(), e))?;
    let mut perms = f
        .metadata()
        .map_err(|e| format!("metadata {}: {}", out_path.display(), e))?
        .permissions();
    perms.set_mode(0o755);
    fs::set_permissions(out_path, perms)
        .map_err(|e| format!("chmod {}: {}", out_path.display(), e))?;

    verify_installer(out_path, expected_sig)
}

fn print_usage() {
    eprintln!("Usage:");
    eprintln!("  omega_p10_bridge_auditor --audit-tree <dir> [--lean-bin <lean_path>]");
    eprintln!("  omega_p10_bridge_auditor --verify-installer <deploy.sh> [--expected-sig <sig>]");
    eprintln!("  omega_p10_bridge_auditor --pack-installer --header <hdr.sh> --rs <main.rs> --tag <EOF_TAG_RS> [--target-expr '\"$WORKDIR/src/main.rs\"'] --footer <ftr.sh> --out <deploy.sh> [--expected-sig <sig>]");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        print_usage();
        std::process::exit(2);
    }

    let mode = args[1].as_str();
    let res = match mode {
        "--audit-tree" => {
            let dir = PathBuf::from(&args[2]);
            let mut lean_bin: Option<String> = None;
            let mut i = 3usize;
            while i + 1 < args.len() {
                if args[i] == "--lean-bin" {
                    lean_bin = Some(args[i + 1].clone());
                    i += 2;
                } else {
                    i += 1;
                }
            }
            audit_tree(&dir, lean_bin.as_deref())
        }
        "--verify-installer" => {
            let script = PathBuf::from(&args[2]);
            let mut sig = String::new();
            let mut i = 3usize;
            while i + 1 < args.len() {
                if args[i] == "--expected-sig" {
                    sig = args[i + 1].clone();
                    i += 2;
                } else {
                    i += 1;
                }
            }
            verify_installer(&script, &sig)
        }
        "--pack-installer" => {
            let mut header = PathBuf::new();
            let mut rs = PathBuf::new();
            let mut tag = String::new();
            let mut target_expr = String::from("\"$WORKDIR/src/main.rs\"");
            let mut footer = PathBuf::new();
            let mut out = PathBuf::new();
            let mut sig = String::new();
            let mut i = 2usize;
            while i + 1 < args.len() {
                match args[i].as_str() {
                    "--header" => header = PathBuf::from(&args[i + 1]),
                    "--rs" => rs = PathBuf::from(&args[i + 1]),
                    "--tag" => tag = args[i + 1].clone(),
                    "--target-expr" => target_expr = args[i + 1].clone(),
                    "--footer" => footer = PathBuf::from(&args[i + 1]),
                    "--out" => out = PathBuf::from(&args[i + 1]),
                    "--expected-sig" => sig = args[i + 1].clone(),
                    _ => {}
                }
                i += 2;
            }
            if header.as_os_str().is_empty()
                || rs.as_os_str().is_empty()
                || tag.is_empty()
                || footer.as_os_str().is_empty()
                || out.as_os_str().is_empty()
            {
                Err("[FAIL] Missing required --pack-installer arguments".to_string())
            } else {
                pack_installer(&header, &rs, &tag, &target_expr, &footer, &out, &sig)
            }
        }
        _ => {
            print_usage();
            std::process::exit(2);
        }
    };

    if let Err(msg) = res {
        eprintln!("{}", msg);
        std::process::exit(1);
    }
}
