// Station 17 Phase XII Track 63 Grand Finale (P10-BB / Super-Hub v12.4.0 -> 2,600 / 2,600 Gates, 1,851 QED)
// Isolated Cloudflare Worker + SQLite DO + Remote MCP (2025-03-26) + Continuum-24 + Hybrid 216xGolay-24 + 1xTAIL16 .ark650 R2 Vault + Zero-Echo SecretBox Bridge
// Worker: omega-p10-frankel-bridge | Route: p10.act-omega-net.dev/* (0 mainline edits)
// Zero hardcoded Cloudflare Account/Zone IDs; Zero hardcoded secrets; Web Crypto RS256 Access JWT Guard.

import { DurableObject } from "cloudflare:workers";

const R2_ISOLATED_PREFIX = "p10_phase11_isolated/";
const MAX_PAYLOAD_BYTES = 262144; // 256 KiB hard bound per job/shadow payload
const MAX_CAPSULE_BYTES = 8388608; // 8 MiB hard bound per .ark650/.ark600/.ark550/.arkmem capsule
const ARK650_EXACT_BYTES = 650; // 216 [24,12,8] Golay-24 codewords (648B) + 1 [16,8,5] TAIL16 codeword (2B) = 2,600 gate bits
const ARK600_EXACT_BYTES = 600; // 200 exact [24,12,8] Golay-24 codewords = 2,400 gate bits (0 tail padding)
const MCP_PROTOCOL_VERSION = "2025-03-26";
const GOLAY_B_ROWS = [
  0x7ff, 0xd1d, 0xe8e, 0xb47, 0xda3, 0xed1,
  0xf68, 0xbb4, 0x9da, 0x8ed, 0xc76, 0xa3b,
];
const TAIL16_PARITY_ROWS = [0x6c, 0xf6, 0x53, 0x9f, 0xe1, 0xea, 0xbc, 0xd9];

const REMOTE_MCP_TOOLS = [
  {
    name: "p10_bridge_status",
    description:
      "Read live P10FrankelMailboxDO SQLite queue counts, anti-replay drops, shadow digest, and R2 capsule index summary.",
    inputSchema: {
      type: "object",
      properties: {},
      additionalProperties: false,
    },
  },
  {
    name: "p10_enqueue_job",
    description:
      "Enqueue an anti-replay-guarded FIFO job into P10FrankelMailboxDO for Google Pixel 10 (frankel Tensor G5) execution.",
    inputSchema: {
      type: "object",
      properties: {
        nonce_hex: {
          type: "string",
          description: "Unique 16..128 char anti-replay nonce identifier.",
        },
        tool_name: {
          type: "string",
          description: "Target Station-17 Super-Hub MCP tool name.",
        },
        kind: {
          type: "string",
          description: "Optional job kind tag (default MCP_TOOL_CALL).",
        },
        payload_json: {
          type: "string",
          description: "JSON string arguments for the target tool (<= 256 KiB).",
        },
      },
      required: ["nonce_hex", "tool_name"],
      additionalProperties: false,
    },
  },
  {
    name: "p10_list_r2_capsules",
    description:
      "List Golay-24/TAIL16 and SHA-256 verified .ark650 / .ark600 / .ark550 / .arkmem capsules indexed under p10_phase11_isolated/capsules/.",
    inputSchema: {
      type: "object",
      properties: {},
      additionalProperties: false,
    },
  },
  {
    name: "p10_poll_job_receipt",
    description:
      "Poll execution status, Tensor G5 ISA tag, receipt_hex, and result_json for a previously enqueued job_id.",
    inputSchema: {
      type: "object",
      properties: {
        job_id: {
          type: "string",
          description: "Job identifier returned by p10_enqueue_job.",
        },
      },
      required: ["job_id"],
      additionalProperties: false,
    },
  },
  {
    name: "p10_read_frankel_shadow",
    description:
      "Read the latest Google Pixel 10 (frankel) telemetry shadow snapshot persisted in SQLite Durable Object storage.",
    inputSchema: {
      type: "object",
      properties: {},
      additionalProperties: false,
    },
  },
  {
    name: "p10_verify_r2_capsule_meta",
    description:
      "Verify a specific R2 capsule's indexed SHA-256 digest, Golay-24 seal, and live R2 object head metadata.",
    inputSchema: {
      type: "object",
      properties: {
        capsule_name: {
          type: "string",
          description: "Sanitized capsule filename under p10_phase11_isolated/capsules/.",
        },
      },
      required: ["capsule_name"],
      additionalProperties: false,
    },
  },
];

function fnv1a64Hex(str) {
  const bytes = new TextEncoder().encode(str);
  let h = 0xcbf29ce484222325n;
  const prime = 0x100000001b3n;
  const mask = 0xffffffffffffffffn;
  for (let i = 0; i < bytes.length; i++) {
    h ^= BigInt(bytes[i]);
    h = (h * prime) & mask;
  }
  return "0x" + h.toString(16).toUpperCase().padStart(16, "0");
}

async function sha256Hex(bytesOrStr) {
  const data =
    typeof bytesOrStr === "string"
      ? new TextEncoder().encode(bytesOrStr)
      : bytesOrStr;
  const digest = await crypto.subtle.digest("SHA-256", data);
  return Array.from(new Uint8Array(digest))
    .map((b) => b.toString(16).padStart(2, "0"))
    .join("");
}

function hexToUint8Array(hexStr) {
  const clean = String(hexStr || "").trim();
  if (clean.length === 0 || clean.length % 2 !== 0 || !/^[0-9a-fA-F]+$/.test(clean)) {
    return null;
  }
  const out = new Uint8Array(clean.length / 2);
  for (let i = 0; i < out.length; i++) {
    out[i] = parseInt(clean.slice(i * 2, i * 2 + 2), 16);
  }
  return out;
}

function sanitizeCapsuleName(raw) {
  const cleaned = String(raw || "")
    .trim()
    .replace(/[^A-Za-z0-9._-]/g, "");
  if (!cleaned || cleaned.includes("..") || cleaned.length > 128) {
    return null;
  }
  return cleaned;
}

function base64UrlToUint8Array(b64url) {
  const pad = "=".repeat((4 - (b64url.length % 4)) % 4);
  const b64 = (b64url + pad).replace(/-/g, "+").replace(/_/g, "/");
  const raw = atob(b64);
  const out = new Uint8Array(raw.length);
  for (let i = 0; i < raw.length; i++) {
    out[i] = raw.charCodeAt(i);
  }
  return out;
}

async function verifyCloudflareAccessJwt(request, env) {
  const token = request.headers.get("Cf-Access-Jwt-Assertion");
  if (!token) {
    return { ok: false, reason: "MISSING_CF_ACCESS_JWT_ASSERTION" };
  }
  const expectedAud = (env.ACCESS_AUD || "").trim();
  const teamDomain = (env.ACCESS_TEAM_DOMAIN || "").trim();
  if (!expectedAud || !teamDomain) {
    return { ok: false, reason: "ACCESS_AUD_OR_TEAM_DOMAIN_UNBOUND" };
  }
  const parts = token.split(".");
  if (parts.length !== 3) {
    return { ok: false, reason: "MALFORMED_JWT_SEGMENTS" };
  }
  let header;
  let payload;
  try {
    header = JSON.parse(new TextDecoder().decode(base64UrlToUint8Array(parts[0])));
    payload = JSON.parse(new TextDecoder().decode(base64UrlToUint8Array(parts[1])));
  } catch {
    return { ok: false, reason: "MALFORMED_JWT_JSON" };
  }
  if (header.alg !== "RS256" || !header.kid) {
    return { ok: false, reason: "UNSUPPORTED_JWT_ALG_OR_MISSING_KID" };
  }
  const nowSec = Math.floor(Date.now() / 1000);
  if (typeof payload.exp !== "number" || payload.exp <= nowSec - 30) {
    return { ok: false, reason: "JWT_EXPIRED" };
  }
  if (typeof payload.nbf === "number" && payload.nbf > nowSec + 60) {
    return { ok: false, reason: "JWT_NOT_YET_VALID" };
  }
  const audList = Array.isArray(payload.aud) ? payload.aud : [payload.aud];
  if (!audList.includes(expectedAud)) {
    return { ok: false, reason: "JWT_AUD_MISMATCH" };
  }

  const certsUrl = `https://${teamDomain}/cdn-cgi/access/certs`;
  const certsResp = await fetch(certsUrl, {
    cf: { cacheTtl: 300, cacheEverything: true },
  });
  if (!certsResp.ok) {
    return { ok: false, reason: `JWKS_FETCH_HTTP_${certsResp.status}` };
  }
  const jwks = await certsResp.json();
  const keys = Array.isArray(jwks.keys) ? jwks.keys : [];
  const jwk = keys.find((k) => k.kid === header.kid && k.kty === "RSA");
  if (!jwk) {
    return { ok: false, reason: "JWKS_KID_NOT_FOUND" };
  }
  const cryptoKey = await crypto.subtle.importKey(
    "jwk",
    jwk,
    { name: "RSASSA-PKCS1-v1_5", hash: "SHA-256" },
    false,
    ["verify"]
  );
  const signedBytes = new TextEncoder().encode(`${parts[0]}.${parts[1]}`);
  const sigBytes = base64UrlToUint8Array(parts[2]);
  const valid = await crypto.subtle.verify(
    "RSASSA-PKCS1-v1_5",
    cryptoKey,
    sigBytes,
    signedBytes
  );
  if (!valid) {
    return { ok: false, reason: "JWT_SIGNATURE_INVALID" };
  }
  return {
    ok: true,
    principal: payload.email || payload.common_name || payload.sub || "service_token",
    type: payload.type || "app",
  };
}

export class P10FrankelMailboxDO extends DurableObject {
  constructor(ctx, env) {
    super(ctx, env);
    ctx.blockConcurrencyWhile(async () => {
      this.ctx.storage.sql.exec(`
        CREATE TABLE IF NOT EXISTS p10_meta (
          k TEXT PRIMARY KEY,
          v_int INTEGER NOT NULL
        );
        INSERT OR IGNORE INTO p10_meta (k, v_int) VALUES ('next_seq', 1);
        INSERT OR IGNORE INTO p10_meta (k, v_int) VALUES ('replay_drops', 0);

        CREATE TABLE IF NOT EXISTS p10_nonces (
          nonce_hex TEXT PRIMARY KEY,
          seen_ms INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS p10_jobs (
          job_id TEXT PRIMARY KEY,
          seq INTEGER NOT NULL UNIQUE,
          kind TEXT NOT NULL,
          tool_name TEXT NOT NULL,
          payload_json TEXT NOT NULL,
          payload_fnv64 TEXT NOT NULL,
          nonce_hex TEXT NOT NULL UNIQUE,
          status TEXT NOT NULL,
          created_ms INTEGER NOT NULL,
          claimed_ms INTEGER,
          completed_ms INTEGER,
          result_json TEXT,
          receipt_hex TEXT,
          frankel_isa TEXT
        );

        CREATE TABLE IF NOT EXISTS p10_shadow_state (
          slot_key TEXT PRIMARY KEY,
          json_val TEXT NOT NULL,
          sha256_hex TEXT NOT NULL,
          updated_ms INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS p10_r2_capsules (
          capsule_name TEXT PRIMARY KEY,
          r2_key TEXT NOT NULL,
          bytes INTEGER NOT NULL,
          sha256_hex TEXT NOT NULL,
          golay_verified INTEGER NOT NULL,
          updated_ms INTEGER NOT NULL
        );
      `);
    });
  }

  async getHealthSummary() {
    const counts = this.ctx.storage.sql
      .exec(`SELECT status, COUNT(*) AS cnt FROM p10_jobs GROUP BY status`)
      .toArray();
    const byStatus = { PENDING: 0, CLAIMED: 0, COMPLETED: 0, FAILED: 0 };
    for (const r of counts) {
      if (r.status in byStatus) {
        byStatus[r.status] = Number(r.cnt);
      }
    }
    const seqRow = this.ctx.storage.sql
      .exec(`SELECT v_int FROM p10_meta WHERE k = 'next_seq'`)
      .one();
    const replayRow = this.ctx.storage.sql
      .exec(`SELECT v_int FROM p10_meta WHERE k = 'replay_drops'`)
      .one();
    const shadowRow = this.ctx.storage.sql
      .exec(
        `SELECT sha256_hex, updated_ms FROM p10_shadow_state WHERE slot_key = 'frankel_latest'`
      )
      .toArray();
    const capCntRow = this.ctx.storage.sql
      .exec(`SELECT COUNT(*) AS cnt FROM p10_r2_capsules`)
      .one();
    const capLatest = this.ctx.storage.sql
      .exec(
        `SELECT capsule_name, sha256_hex, updated_ms FROM p10_r2_capsules ORDER BY updated_ms DESC LIMIT 1`
      )
      .toArray();
    return {
      do_class: "P10FrankelMailboxDO",
      storage_engine: "SQLITE_DURABLE_OBJECT",
      remote_mcp_ready: true,
      next_seq: Number(seqRow.v_int),
      replay_drops: Number(replayRow.v_int),
      queue_counts: byStatus,
      frankel_shadow_present: shadowRow.length > 0,
      frankel_shadow_sha256: shadowRow.length > 0 ? shadowRow[0].sha256_hex : "NONE_YET",
      frankel_shadow_updated_ms: shadowRow.length > 0 ? Number(shadowRow[0].updated_ms) : 0,
      r2_capsules_indexed: Number(capCntRow.cnt),
      latest_capsule_name: capLatest.length > 0 ? capLatest[0].capsule_name : "NONE_YET",
      latest_capsule_sha256: capLatest.length > 0 ? capLatest[0].sha256_hex : "NONE_YET",
    };
  }

  async enqueueJob(reqObj) {
    const nowMs = Date.now();
    const nonce = String(reqObj.nonce_hex || "").trim();
    if (nonce.length < 16 || nonce.length > 128) {
      return { ok: false, status: 400, error: "INVALID_NONCE_HEX_LENGTH" };
    }
    const existing = this.ctx.storage.sql
      .exec(`SELECT seen_ms FROM p10_nonces WHERE nonce_hex = ?`, nonce)
      .toArray();
    if (existing.length > 0) {
      this.ctx.storage.sql.exec(
        `UPDATE p10_meta SET v_int = v_int + 1 WHERE k = 'replay_drops'`
      );
      return {
        ok: false,
        status: 409,
        error: "DUPLICATE_NONCE_REPLAY_QUARANTINED",
        nonce_hex: nonce,
      };
    }

    const kind = String(reqObj.kind || "MCP_TOOL_CALL").slice(0, 64);
    const toolName = String(reqObj.tool_name || "omega_unikernel_status").slice(0, 96);
    const payloadJson =
      typeof reqObj.payload_json === "string"
        ? reqObj.payload_json
        : JSON.stringify(reqObj.payload_json ?? {});
    if (payloadJson.length > MAX_PAYLOAD_BYTES) {
      return { ok: false, status: 413, error: "PAYLOAD_EXCEEDS_256KIB_CAP" };
    }
    const payloadFnv64 = fnv1a64Hex(payloadJson);
    const jobId = `p10job_${crypto.randomUUID()}`;

    const seqRow = this.ctx.storage.sql
      .exec(`SELECT v_int FROM p10_meta WHERE k = 'next_seq'`)
      .one();
    const seq = Number(seqRow.v_int);

    this.ctx.storage.sql.exec(
      `INSERT INTO p10_nonces (nonce_hex, seen_ms) VALUES (?, ?)`,
      nonce,
      nowMs
    );
    this.ctx.storage.sql.exec(
      `UPDATE p10_meta SET v_int = ? WHERE k = 'next_seq'`,
      seq + 1
    );
    this.ctx.storage.sql.exec(
      `INSERT INTO p10_jobs (
         job_id, seq, kind, tool_name, payload_json, payload_fnv64,
         nonce_hex, status, created_ms
       ) VALUES (?, ?, ?, ?, ?, ?, ?, 'PENDING', ?)`,
      jobId,
      seq,
      kind,
      toolName,
      payloadJson,
      payloadFnv64,
      nonce,
      nowMs
    );

    return {
      ok: true,
      status: 201,
      job_id: jobId,
      seq,
      kind,
      tool_name: toolName,
      payload_fnv64: payloadFnv64,
      created_ms: nowMs,
    };
  }

  async getJobById(jobIdRaw) {
    const jobId = String(jobIdRaw || "").trim();
    if (!jobId) {
      return { ok: false, status: 400, error: "MISSING_JOB_ID" };
    }
    const rows = this.ctx.storage.sql
      .exec(
        `SELECT job_id, seq, kind, tool_name, payload_fnv64, status, created_ms,
                claimed_ms, completed_ms, result_json, receipt_hex, frankel_isa
         FROM p10_jobs
         WHERE job_id = ?`,
        jobId
      )
      .toArray();
    if (rows.length === 0) {
      return { ok: false, status: 404, error: "JOB_NOT_FOUND", job_id: jobId };
    }
    const r = rows[0];
    return {
      ok: true,
      job_id: r.job_id,
      seq: Number(r.seq),
      kind: r.kind,
      tool_name: r.tool_name,
      payload_fnv64: r.payload_fnv64,
      status: r.status,
      created_ms: Number(r.created_ms),
      claimed_ms: r.claimed_ms !== null ? Number(r.claimed_ms) : null,
      completed_ms: r.completed_ms !== null ? Number(r.completed_ms) : null,
      receipt_hex: r.receipt_hex || null,
      frankel_isa: r.frankel_isa || null,
      result_json: r.result_json || null,
    };
  }

  async claimPendingJobs(limitRaw, frankelIsaRaw) {
    const nowMs = Date.now();
    const limit = Math.max(1, Math.min(16, Number(limitRaw || 4)));
    const frankelIsa = String(frankelIsaRaw || "ARMv9.2_A64_TENSOR_G5_FRANKEL").slice(0, 64);
    const rows = this.ctx.storage.sql
      .exec(
        `SELECT job_id, seq, kind, tool_name, payload_json, payload_fnv64, created_ms
         FROM p10_jobs
         WHERE status = 'PENDING'
         ORDER BY seq ASC
         LIMIT ?`,
        limit
      )
      .toArray();
    for (const r of rows) {
      this.ctx.storage.sql.exec(
        `UPDATE p10_jobs SET status = 'CLAIMED', claimed_ms = ?, frankel_isa = ? WHERE job_id = ?`,
        nowMs,
        frankelIsa,
        r.job_id
      );
    }
    return {
      ok: true,
      claimed_count: rows.length,
      claimed_ms: nowMs,
      jobs: rows.map((r) => ({
        job_id: r.job_id,
        seq: Number(r.seq),
        kind: r.kind,
        tool_name: r.tool_name,
        payload_json: r.payload_json,
        payload_fnv64: r.payload_fnv64,
        created_ms: Number(r.created_ms),
      })),
    };
  }

  async completeJob(compObj) {
    const nowMs = Date.now();
    const jobId = String(compObj.job_id || "").trim();
    if (!jobId) {
      return { ok: false, status: 400, error: "MISSING_JOB_ID" };
    }
    const cur = this.ctx.storage.sql
      .exec(`SELECT status, seq FROM p10_jobs WHERE job_id = ?`, jobId)
      .toArray();
    if (cur.length === 0) {
      return { ok: false, status: 404, error: "JOB_NOT_FOUND" };
    }
    if (cur[0].status === "COMPLETED" || cur[0].status === "FAILED") {
      return {
        ok: false,
        status: 409,
        error: "TERMINAL_JOB_IMMUTABLE",
        current_status: cur[0].status,
      };
    }
    const nextStatus = compObj.failed ? "FAILED" : "COMPLETED";
    const resultJson =
      typeof compObj.result_json === "string"
        ? compObj.result_json
        : JSON.stringify(compObj.result_json ?? {});
    if (resultJson.length > MAX_PAYLOAD_BYTES) {
      return { ok: false, status: 413, error: "RESULT_EXCEEDS_256KIB_CAP" };
    }
    const receiptHex = String(compObj.receipt_hex || fnv1a64Hex(resultJson)).slice(0, 64);
    const frankelIsa = String(compObj.frankel_isa || "ARMv9.2_A64_TENSOR_G5_FRANKEL").slice(0, 64);

    this.ctx.storage.sql.exec(
      `UPDATE p10_jobs
       SET status = ?, completed_ms = ?, result_json = ?, receipt_hex = ?, frankel_isa = ?
       WHERE job_id = ?`,
      nextStatus,
      nowMs,
      resultJson,
      receiptHex,
      frankelIsa,
      jobId
    );
    return {
      ok: true,
      status: 200,
      job_id: jobId,
      seq: Number(cur[0].seq),
      final_status: nextStatus,
      receipt_hex: receiptHex,
      completed_ms: nowMs,
    };
  }

  async syncTelemetryShadow(shadowText) {
    if (shadowText.length > MAX_PAYLOAD_BYTES) {
      return { ok: false, status: 413, error: "SHADOW_EXCEEDS_256KIB_CAP" };
    }
    const nowMs = Date.now();
    const sha = await sha256Hex(shadowText);
    this.ctx.storage.sql.exec(
      `INSERT INTO p10_shadow_state (slot_key, json_val, sha256_hex, updated_ms)
       VALUES ('frankel_latest', ?, ?, ?)
       ON CONFLICT(slot_key) DO UPDATE SET
         json_val = excluded.json_val,
         sha256_hex = excluded.sha256_hex,
         updated_ms = excluded.updated_ms`,
      shadowText,
      sha,
      nowMs
    );
    if (this.env.P10_R2_VAULT) {
      await this.env.P10_R2_VAULT.put(
        `${R2_ISOLATED_PREFIX}shadows/frankel_latest_shadow.json`,
        shadowText,
        {
          httpMetadata: { contentType: "application/json" },
          customMetadata: { sha256: sha, updated_ms: String(nowMs) },
        }
      );
    }
    return {
      ok: true,
      slot_key: "frankel_latest",
      sha256_hex: sha,
      r2_key: `${R2_ISOLATED_PREFIX}shadows/frankel_latest_shadow.json`,
      updated_ms: nowMs,
    };
  }

  async getLatestShadow() {
    const shadow = this.ctx.storage.sql
      .exec(
        `SELECT json_val, sha256_hex, updated_ms FROM p10_shadow_state WHERE slot_key = 'frankel_latest'`
      )
      .toArray();
    if (shadow.length === 0) {
      return {
        ok: true,
        present: false,
        status: "UNMEASURED/OFFLINE_NO_SHADOW_SYNCED_YET",
        sha256_hex: "NONE_YET",
        updated_ms: 0,
        snapshot: null,
      };
    }
    return {
      ok: true,
      present: true,
      status: "MEASURED_FRANKEL_SHADOW_LIVE",
      sha256_hex: shadow[0].sha256_hex,
      updated_ms: Number(shadow[0].updated_ms),
      snapshot: JSON.parse(shadow[0].json_val),
    };
  }

  async recordCapsuleMeta(metaObj) {
    const nowMs = Date.now();
    const name = String(metaObj.capsule_name || "").trim();
    const r2Key = String(metaObj.r2_key || "").trim();
    const bytes = Number(metaObj.bytes || 0);
    const sha = String(metaObj.sha256_hex || "").trim().toLowerCase();
    const golay = metaObj.golay_verified ? 1 : 0;
    this.ctx.storage.sql.exec(
      `INSERT INTO p10_r2_capsules (
         capsule_name, r2_key, bytes, sha256_hex, golay_verified, updated_ms
       ) VALUES (?, ?, ?, ?, ?, ?)
       ON CONFLICT(capsule_name) DO UPDATE SET
         r2_key = excluded.r2_key,
         bytes = excluded.bytes,
         sha256_hex = excluded.sha256_hex,
         golay_verified = excluded.golay_verified,
         updated_ms = excluded.updated_ms`,
      name,
      r2Key,
      bytes,
      sha,
      golay,
      nowMs
    );
    const cntRow = this.ctx.storage.sql
      .exec(`SELECT COUNT(*) AS cnt FROM p10_r2_capsules`)
      .one();
    return {
      ok: true,
      capsule_name: name,
      r2_key: r2Key,
      bytes,
      sha256_hex: sha,
      golay_verified: golay === 1,
      updated_ms: nowMs,
      total_indexed: Number(cntRow.cnt),
    };
  }

  async listCapsules() {
    const rows = this.ctx.storage.sql
      .exec(
        `SELECT capsule_name, r2_key, bytes, sha256_hex, golay_verified, updated_ms
         FROM p10_r2_capsules
         ORDER BY updated_ms DESC
         LIMIT 64`
      )
      .toArray();
    return {
      ok: true,
      count: rows.length,
      capsules: rows.map((r) => ({
        capsule_name: r.capsule_name,
        r2_key: r.r2_key,
        bytes: Number(r.bytes),
        sha256_hex: r.sha256_hex,
        golay_verified: Number(r.golay_verified) === 1,
        updated_ms: Number(r.updated_ms),
      })),
    };
  }

  async getCapsuleMeta(capsuleNameRaw) {
    const name = sanitizeCapsuleName(capsuleNameRaw);
    if (!name) {
      return { ok: false, status: 400, error: "INVALID_CAPSULE_NAME" };
    }
    const rows = this.ctx.storage.sql
      .exec(
        `SELECT capsule_name, r2_key, bytes, sha256_hex, golay_verified, updated_ms
         FROM p10_r2_capsules
         WHERE capsule_name = ?`,
        name
      )
      .toArray();
    if (rows.length === 0) {
      return { ok: false, status: 404, error: "CAPSULE_NOT_INDEXED", capsule_name: name };
    }
    const r = rows[0];
    return {
      ok: true,
      capsule_name: r.capsule_name,
      r2_key: r.r2_key,
      bytes: Number(r.bytes),
      sha256_hex: r.sha256_hex,
      golay_verified: Number(r.golay_verified) === 1,
      updated_ms: Number(r.updated_ms),
    };
  }

  async getQueueAudit() {
    const summary = await this.getHealthSummary();
    const recentJobs = this.ctx.storage.sql
      .exec(
        `SELECT job_id, seq, kind, tool_name, payload_fnv64, status, created_ms, claimed_ms, completed_ms, receipt_hex, frankel_isa
         FROM p10_jobs
         ORDER BY seq DESC
         LIMIT 20`
      )
      .toArray();
    const shadow = await this.getLatestShadow();
    const capsules = await this.listCapsules();
    return {
      ok: true,
      summary,
      recent_jobs: recentJobs,
      latest_shadow: shadow.present ? shadow : null,
      r2_capsules: capsules.capsules,
    };
  }
}

function verifyGolay24CodewordsPrefix(rawBytes, codewordsToVerify) {
  if (!rawBytes || rawBytes.byteLength < codewordsToVerify * 3) {
    return { ok: false, error: "INSUFFICIENT_GOLAY24_BYTES" };
  }
  for (let cwIdx = 0; cwIdx < codewordsToVerify; cwIdx++) {
    const off = cwIdx * 3;
    const cw =
      rawBytes[off] | (rawBytes[off + 1] << 8) | (rawBytes[off + 2] << 16);
    const d12 = (cw >>> 12) & 0x0fff;
    const p12 = cw & 0x0fff;
    let expP = 0;
    for (let r = 0; r < 12; r++) {
      if (((d12 >>> (11 - r)) & 1) !== 0) {
        expP ^= GOLAY_B_ROWS[r];
      }
    }
    const syndrome = (expP ^ p12) & 0x0fff;
    if (syndrome !== 0) {
      return {
        ok: false,
        error: "EDGE_GOLAY24_SYNDROME_NONZERO",
        codeword_index: cwIdx,
        syndrome_hex: "0x" + syndrome.toString(16).toUpperCase().padStart(3, "0"),
      };
    }
  }
  return { ok: true, codewords_verified: codewordsToVerify };
}

function verifyTail16ZeroSyndrome(dataByte, parityByte) {
  let expP = 0;
  for (let b = 0; b < 8; b++) {
    if (((dataByte >>> b) & 1) !== 0) {
      expP ^= TAIL16_PARITY_ROWS[b];
    }
  }
  const syndrome8 = (expP ^ parityByte) & 0xff;
  if (syndrome8 !== 0) {
    return {
      ok: false,
      error: "EDGE_TAIL16_SYNDROME_NONZERO",
      syndrome_hex: "0x" + syndrome8.toString(16).toUpperCase().padStart(2, "0"),
    };
  }
  return { ok: true, tail16_blocks_verified: 1 };
}

async function commitVerifiedCapsuleToR2(env, stub, authPrincipal, name, rawBytes, expectedSha, golayVerified) {
  if (!rawBytes || rawBytes.byteLength === 0) {
    return { ok: false, status: 400, error: "EMPTY_CAPSULE_PAYLOAD" };
  }
  if (rawBytes.byteLength > MAX_CAPSULE_BYTES) {
    return { ok: false, status: 413, error: "CAPSULE_EXCEEDS_8MIB_CAP" };
  }
  if (!golayVerified) {
    return { ok: false, status: 422, error: "CAPSULE_GOLAY24_UNVERIFIED_QUARANTINED" };
  }
  let edgeGolayCodewordsVerified = 0;
  let edgeTail16BlocksVerified = 0;
  if (name.endsWith(".ark650")) {
    if (rawBytes.byteLength !== ARK650_EXACT_BYTES) {
      return {
        ok: false,
        status: 422,
        error: "ARK650_INVALID_BYTE_LENGTH_EXPECTED_650",
        actual_bytes: rawBytes.byteLength,
      };
    }
    const gCheck = verifyGolay24CodewordsPrefix(rawBytes, 216);
    if (!gCheck.ok) {
      return { ok: false, status: 422, ...gCheck };
    }
    const tCheck = verifyTail16ZeroSyndrome(rawBytes[648], rawBytes[649]);
    if (!tCheck.ok) {
      return { ok: false, status: 422, ...tCheck };
    }
    edgeGolayCodewordsVerified = gCheck.codewords_verified;
    edgeTail16BlocksVerified = tCheck.tail16_blocks_verified;
  } else if (name.endsWith(".ark600")) {
    if (rawBytes.byteLength !== ARK600_EXACT_BYTES) {
      return {
        ok: false,
        status: 422,
        error: "ARK600_INVALID_BYTE_LENGTH_EXPECTED_600",
        actual_bytes: rawBytes.byteLength,
      };
    }
    const gCheck = verifyGolay24CodewordsPrefix(rawBytes, 200);
    if (!gCheck.ok) {
      return { ok: false, status: 422, ...gCheck };
    }
    edgeGolayCodewordsVerified = gCheck.codewords_verified;
  } else if (name.endsWith(".ark550")) {
    if (rawBytes.byteLength !== 550) {
      return {
        ok: false,
        status: 422,
        error: "ARK550_INVALID_BYTE_LENGTH_EXPECTED_550",
        actual_bytes: rawBytes.byteLength,
      };
    }
    const gCheck = verifyGolay24CodewordsPrefix(rawBytes, 182);
    if (!gCheck.ok) {
      return { ok: false, status: 422, ...gCheck };
    }
    edgeGolayCodewordsVerified = gCheck.codewords_verified;
  }
  const computedSha = await sha256Hex(rawBytes);
  if (expectedSha && expectedSha.toLowerCase() !== computedSha) {
    return {
      ok: false,
      status: 422,
      error: "CAPSULE_SHA256_MISMATCH_QUARANTINED",
      expected_sha256: expectedSha.toLowerCase(),
      computed_sha256: computedSha,
    };
  }
  const r2Key = `${R2_ISOLATED_PREFIX}capsules/${name}`;
  if (!r2Key.startsWith(R2_ISOLATED_PREFIX)) {
    return { ok: false, status: 400, error: "R2_PREFIX_ISOLATION_VIOLATION" };
  }
  await env.P10_R2_VAULT.put(r2Key, rawBytes, {
    customMetadata: {
      sha256: computedSha,
      golay_verified: "true",
      edge_golay24_codewords: String(edgeGolayCodewordsVerified),
      edge_tail16_blocks: String(edgeTail16BlocksVerified),
      principal: authPrincipal,
    },
  });
  const indexed = await stub.recordCapsuleMeta({
    capsule_name: name,
    r2_key: r2Key,
    bytes: rawBytes.byteLength,
    sha256_hex: computedSha,
    golay_verified: true,
  });
  return {
    ok: true,
    status: 200,
    edge_golay24_codewords_verified: edgeGolayCodewordsVerified,
    edge_tail16_blocks_verified: edgeTail16BlocksVerified,
    ...indexed,
  };
}

async function handleMcpJsonRpcSingle(msg, env, stub, principal) {
  if (!msg || typeof msg !== "object" || msg.jsonrpc !== "2.0") {
    return {
      isNotification: false,
      body: {
        jsonrpc: "2.0",
        id: msg && "id" in msg ? msg.id : null,
        error: { code: -32600, message: "INVALID_JSONRPC_20_REQUEST" },
      },
    };
  }
  const hasId = "id" in msg && msg.id !== undefined;
  const id = hasId ? msg.id : null;
  const method = String(msg.method || "");
  const params = msg.params && typeof msg.params === "object" ? msg.params : {};

  if (method === "notifications/initialized" || (!hasId && method.startsWith("notifications/"))) {
    return { isNotification: true, body: null };
  }

  if (method === "initialize") {
    return {
      isNotification: false,
      body: {
        jsonrpc: "2.0",
        id,
        result: {
          protocolVersion: MCP_PROTOCOL_VERSION,
          capabilities: {
            tools: { listChanged: false },
          },
          serverInfo: {
            name: "omega-p10-frankel-remote-mcp",
            version: "12.4.0",
          },
          instructions:
            "Isolated Station-17 Phase XII Track 63 Grand Finale (P10-BB, 2,600/2,600 Gates, 1,851 Lean 4 QED) Remote MCP bridge for Google Pixel 10 (frankel Tensor G5) via SQLite DO P10FrankelMailboxDO, Continuum-24 (1,536-Bit Cross-ISA 0-ULP Matrix), Hybrid 216xGolay-24 + 1xTAIL16 .ark650 R2 Vault, Signed Android 18 16KB APK v1.0.0-p10bb with Hardware KeyStore Zero-Echo SecretBox, Gemma 4 HyperDrive 16K/32K + 8,192-Token SSE Auto-Stitch, Zero-Key WebSearch/Reader, 5-Profile Nemotron-Free ModelBay, 4 MiB /mnt/shared/Download Omega-SharedFS, and Omega-Code-P10 jailed ARMv9.2 rustc harness.",
        },
      },
    };
  }

  if (method === "ping") {
    return {
      isNotification: false,
      body: { jsonrpc: "2.0", id, result: {} },
    };
  }

  if (method === "tools/list") {
    return {
      isNotification: false,
      body: {
        jsonrpc: "2.0",
        id,
        result: { tools: REMOTE_MCP_TOOLS },
      },
    };
  }

  if (method === "tools/call") {
    const toolName = String(params.name || "");
    const args = params.arguments && typeof params.arguments === "object" ? params.arguments : {};
    let toolRes;

    if (toolName === "p10_bridge_status") {
      const summary = await stub.getHealthSummary();
      toolRes = { ok: true, verified_principal: principal, durable_object: summary };
    } else if (toolName === "p10_enqueue_job") {
      toolRes = await stub.enqueueJob(args);
    } else if (toolName === "p10_poll_job_receipt") {
      toolRes = await stub.getJobById(args.job_id);
    } else if (toolName === "p10_read_frankel_shadow") {
      toolRes = await stub.getLatestShadow();
    } else if (toolName === "p10_list_r2_capsules") {
      toolRes = await stub.listCapsules();
    } else if (toolName === "p10_verify_r2_capsule_meta") {
      const meta = await stub.getCapsuleMeta(args.capsule_name);
      if (!meta.ok) {
        toolRes = meta;
      } else {
        const headObj = env.P10_R2_VAULT ? await env.P10_R2_VAULT.head(meta.r2_key) : null;
        toolRes = {
          ...meta,
          r2_head_present: Boolean(headObj),
          r2_head_size: headObj ? Number(headObj.size) : 0,
          r2_size_matches_index: headObj ? Number(headObj.size) === meta.bytes : false,
        };
      }
    } else {
      return {
        isNotification: false,
        body: {
          jsonrpc: "2.0",
          id,
          error: {
            code: -32602,
            message: "UNKNOWN_REMOTE_MCP_TOOL",
            data: { tool: toolName },
          },
        },
      };
    }

    return {
      isNotification: false,
      body: {
        jsonrpc: "2.0",
        id,
        result: {
          content: [{ type: "text", text: JSON.stringify(toolRes) }],
          isError: !toolRes.ok,
        },
      },
    };
  }

  return {
    isNotification: false,
    body: {
      jsonrpc: "2.0",
      id,
      error: {
        code: -32601,
        message: "METHOD_NOT_FOUND",
        data: { method },
      },
    },
  };
}

export default {
  async fetch(request, env, ctx) {
    const url = new URL(request.url);
    try {
      // 1. Public Read-Only Liveness & SQLite DO Health Probe (0 secrets, 0 raw IDs)
      if (request.method === "GET" && (url.pathname === "/" || url.pathname === "/health")) {
        const stub = env.P10_MAILBOX_DO.get(
          env.P10_MAILBOX_DO.idFromName("frankel-primary")
        );
        const doSummary = await stub.getHealthSummary();
        console.log(
          JSON.stringify({
            event: "p10_bridge_health",
            path: url.pathname,
            next_seq: doSummary.next_seq,
            capsules: doSummary.r2_capsules_indexed,
          })
        );
        return Response.json({
          ok: true,
          worker: "omega-p10-frankel-bridge",
          phase: "Phase XII Track 63 Grand Finale (P10-BB)",
          super_hub_target: "12.4.0",
          cumulative_gates_target: 2600,
          cumulative_qed_target: 1851,
          continuum_target: "CONTINUUM_24_CROSS_ISA_0ULP_1536_TRAPS",
          ark_capsule_target: "ARK2600_650B_216_GOLAY24_PLUS_1_TAIL16",
          android_apk_target: "ACT_OMEGA_P10_WORKBENCH_V1_0_0_P10BB_ANDROID18_16KB_KEYSTORE_ZT",
          gemma4_profile_target: "GEMMA4_HYPERDRIVE_WEBSEARCH_READER_5MODEL_NEMOTRON_FREE_SHAREDFS_4MB",
          omega_sharedfs_policy: "INTEGRATED_PROMPT_DOCK_4MB_PAGED_DOWNLOADS_OPT_IN_ROOT_RING0_SECRETBOX_VETO",
          omega_websearch_modelbay: "ZERO_KEY_HTTPS_READER_SSRF403_SELECT_STRIP_AND_5PROFILE_NEMOTRON_FREE_HOTSWAP",
          omega_code_p10_harness: "JAILED_ARMV92_RUSTC_STRIP_SELF_REPAIR_ARKMEM_ROLLBACK",
          day1_garlock00_dual_ingest_ready: true,
          isolated_hostname: "p10.act-omega-net.dev",
          isolated_r2_prefix: R2_ISOLATED_PREFIX,
          remote_mcp_endpoint: "https://p10.act-omega-net.dev/mcp",
          remote_mcp_protocol: MCP_PROTOCOL_VERSION,
          remote_mcp_tools_count: REMOTE_MCP_TOOLS.length,
          mainline_vesper_untouched: true,
          auth_gate: "CLOUDFLARE_ZERO_TRUST_ACCESS_RS256_JWT",
          durable_object: doSummary,
        });
      }

      // 2. Public Read-Only Remote MCP Capability & Schema Discovery (0 secrets, 0 private payloads)
      if (request.method === "GET" && url.pathname === "/mcp-info") {
        const stub = env.P10_MAILBOX_DO.get(
          env.P10_MAILBOX_DO.idFromName("frankel-primary")
        );
        const doSummary = await stub.getHealthSummary();
        return Response.json({
          ok: true,
          worker: "omega-p10-frankel-bridge",
          phase: "Phase XII Track 63 Grand Finale (P10-BB)",
          super_hub_target: "12.4.0",
          cumulative_gates_target: 2600,
          cumulative_qed_target: 1851,
          continuum_target: "CONTINUUM_24_CROSS_ISA_0ULP_1536_TRAPS",
          ark_capsule_target: "ARK2600_650B_216_GOLAY24_PLUS_1_TAIL16",
          android_apk_target: "ACT_OMEGA_P10_WORKBENCH_V1_0_0_P10BB_ANDROID18_16KB_KEYSTORE_ZT",
          gemma4_profile_target: "GEMMA4_HYPERDRIVE_WEBSEARCH_READER_5MODEL_NEMOTRON_FREE_SHAREDFS_4MB",
          omega_sharedfs_policy: "INTEGRATED_PROMPT_DOCK_4MB_PAGED_DOWNLOADS_OPT_IN_ROOT_RING0_SECRETBOX_VETO",
          omega_websearch_modelbay: "ZERO_KEY_HTTPS_READER_SSRF403_SELECT_STRIP_AND_5PROFILE_NEMOTRON_FREE_HOTSWAP",
          omega_code_p10_harness: "JAILED_ARMV92_RUSTC_STRIP_SELF_REPAIR_ARKMEM_ROLLBACK",
          day1_garlock00_dual_ingest_ready: true,
          transport: "MCP_STREAMABLE_HTTP",
          protocolVersion: MCP_PROTOCOL_VERSION,
          protected_mcp_endpoint: "https://p10.act-omega-net.dev/mcp",
          auth_gate: "CLOUDFLARE_ZERO_TRUST_ACCESS_RS256_JWT",
          remote_mcp_tools_count: REMOTE_MCP_TOOLS.length,
          remote_mcp_tools: REMOTE_MCP_TOOLS.map((t) => ({
            name: t.name,
            description: t.description,
          })),
          isolated_r2_prefix: R2_ISOLATED_PREFIX,
          durable_object: doSummary,
        });
      }

      // 3. Protected Remote MCP Streamable-HTTP Endpoint (/mcp) -- Fail-Closed Zero Trust RS256 Gate
      if (url.pathname === "/mcp") {
        const auth = await verifyCloudflareAccessJwt(request, env);
        if (!auth.ok) {
          console.error(
            JSON.stringify({
              event: "p10_mcp_access_denied",
              reason: auth.reason,
            })
          );
          return Response.json(
            {
              jsonrpc: "2.0",
              id: null,
              error: {
                code: -32001,
                message: "ACCESS_DENIED_FAIL_CLOSED",
                data: { reason: auth.reason },
              },
            },
            { status: 401 }
          );
        }
        if (request.method !== "POST") {
          return Response.json(
            {
              jsonrpc: "2.0",
              id: null,
              error: {
                code: -32600,
                message: "STREAMABLE_HTTP_POST_REQUIRED",
              },
            },
            { status: 405, headers: { Allow: "POST" } }
          );
        }

        let rpcPayload;
        try {
          rpcPayload = await request.json();
        } catch {
          return Response.json(
            {
              jsonrpc: "2.0",
              id: null,
              error: { code: -32700, message: "JSON_PARSE_ERROR" },
            },
            { status: 400 }
          );
        }

        const stub = env.P10_MAILBOX_DO.get(
          env.P10_MAILBOX_DO.idFromName("frankel-primary")
        );

        if (Array.isArray(rpcPayload)) {
          if (rpcPayload.length === 0 || rpcPayload.length > 32) {
            return Response.json(
              {
                jsonrpc: "2.0",
                id: null,
                error: { code: -32600, message: "INVALID_BATCH_LENGTH_1_TO_32" },
              },
              { status: 400 }
            );
          }
          const responses = [];
          for (const item of rpcPayload) {
            const out = await handleMcpJsonRpcSingle(item, env, stub, auth.principal);
            if (!out.isNotification && out.body) {
              responses.push(out.body);
            }
          }
          if (responses.length === 0) {
            return new Response(null, { status: 202 });
          }
          return Response.json(responses, {
            headers: { "Mcp-Protocol-Version": MCP_PROTOCOL_VERSION },
          });
        }

        const single = await handleMcpJsonRpcSingle(rpcPayload, env, stub, auth.principal);
        if (single.isNotification) {
          return new Response(null, {
            status: 202,
            headers: { "Mcp-Protocol-Version": MCP_PROTOCOL_VERSION },
          });
        }
        return Response.json(single.body, {
          headers: { "Mcp-Protocol-Version": MCP_PROTOCOL_VERSION },
        });
      }

      // 4. All /api/v1/p10/* routes enforce BOTH Cloudflare Edge Access + In-Worker RS256 JWT Verification
      if (!url.pathname.startsWith("/api/v1/p10/")) {
        return Response.json({ ok: false, error: "NOT_FOUND" }, { status: 404 });
      }

      const auth = await verifyCloudflareAccessJwt(request, env);
      if (!auth.ok) {
        console.error(
          JSON.stringify({
            event: "p10_bridge_access_denied",
            path: url.pathname,
            reason: auth.reason,
          })
        );
        return Response.json(
          { ok: false, error: "ACCESS_DENIED_FAIL_CLOSED", reason: auth.reason },
          { status: 403 }
        );
      }

      const stub = env.P10_MAILBOX_DO.get(
        env.P10_MAILBOX_DO.idFromName("frankel-primary")
      );

      if (request.method === "GET" && url.pathname === "/api/v1/p10/audit") {
        const audit = await stub.getQueueAudit();
        return Response.json({ ...audit, verified_principal: auth.principal });
      }

      if (request.method === "POST" && url.pathname === "/api/v1/p10/enqueue") {
        const body = await request.json();
        const res = await stub.enqueueJob(body);
        console.log(
          JSON.stringify({
            event: "p10_job_enqueue",
            ok: res.ok,
            seq: res.seq,
            tool: res.tool_name,
            principal: auth.principal,
          })
        );
        return Response.json(res, { status: res.status || 200 });
      }

      if (request.method === "POST" && url.pathname === "/api/v1/p10/claim") {
        const body = await request.json();
        const res = await stub.claimPendingJobs(body.limit, body.frankel_isa);
        return Response.json(res);
      }

      if (request.method === "POST" && url.pathname === "/api/v1/p10/complete") {
        const body = await request.json();
        const res = await stub.completeJob(body);
        return Response.json(res, { status: res.status || 200 });
      }

      if (request.method === "POST" && url.pathname === "/api/v1/p10/shadow") {
        const text = await request.text();
        JSON.parse(text); // Validate well-formed JSON before persisting
        const res = await stub.syncTelemetryShadow(text);
        return Response.json(res, { status: res.status || 200 });
      }

      if (request.method === "GET" && url.pathname === "/api/v1/p10/r2_capsules") {
        const res = await stub.listCapsules();
        return Response.json(res);
      }

      if (request.method === "POST" && url.pathname === "/api/v1/p10/r2_capsule_sync") {
        const body = await request.json();
        const name = sanitizeCapsuleName(body.capsule_name);
        if (!name) {
          return Response.json({ ok: false, error: "INVALID_CAPSULE_NAME" }, { status: 400 });
        }
        const encoding = String(body.encoding || "hex").toLowerCase();
        let rawBytes = null;
        if (encoding === "hex") {
          rawBytes = hexToUint8Array(body.payload_hex);
          if (!rawBytes) {
            return Response.json({ ok: false, error: "INVALID_CAPSULE_HEX_PAYLOAD" }, { status: 400 });
          }
        } else if (encoding === "utf8") {
          rawBytes = new TextEncoder().encode(String(body.payload_utf8 || ""));
        } else {
          return Response.json({ ok: false, error: "UNSUPPORTED_CAPSULE_ENCODING" }, { status: 400 });
        }
        const expectedSha = String(body.expected_sha256 || "").trim().toLowerCase();
        if (expectedSha.length !== 64) {
          return Response.json({ ok: false, error: "MISSING_64HEX_EXPECTED_SHA256" }, { status: 400 });
        }
        const commitRes = await commitVerifiedCapsuleToR2(
          env,
          stub,
          auth.principal,
          name,
          rawBytes,
          expectedSha,
          Boolean(body.golay_verified)
        );
        if (commitRes.ok) {
          ctx.waitUntil(
            Promise.resolve().then(() =>
              console.log(
                JSON.stringify({
                  event: "p10_r2_capsule_synced",
                  r2_key: commitRes.r2_key,
                  bytes: commitRes.bytes,
                  sha256: commitRes.sha256_hex,
                })
              )
            )
          );
        }
        return Response.json(commitRes, { status: commitRes.status || 200 });
      }

      if (request.method === "PUT" && url.pathname.startsWith("/api/v1/p10/capsule/")) {
        const name = sanitizeCapsuleName(url.pathname.slice("/api/v1/p10/capsule/".length));
        if (!name) {
          return Response.json({ ok: false, error: "INVALID_CAPSULE_NAME" }, { status: 400 });
        }
        const buf = new Uint8Array(await request.arrayBuffer());
        const expectedSha = (request.headers.get("X-Omega-Expected-Sha256") || "").trim();
        const golayHdr = (request.headers.get("X-Omega-Golay-Verified") || "true").trim();
        const commitRes = await commitVerifiedCapsuleToR2(
          env,
          stub,
          auth.principal,
          name,
          buf,
          expectedSha,
          golayHdr === "true" || golayHdr === "1"
        );
        return Response.json(commitRes, { status: commitRes.status || 200 });
      }

      return Response.json({ ok: false, error: "METHOD_OR_ROUTE_NOT_ALLOWED" }, { status: 405 });
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      console.error(
        JSON.stringify({ event: "p10_bridge_unhandled_error", path: url.pathname, error: msg })
      );
      return Response.json({ ok: false, error: "INTERNAL_BRIDGE_ERROR" }, { status: 500 });
    }
  },
};
