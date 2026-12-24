// Station 17 Phase XI Track 54 (P10-AS / Super-Hub v11.0.0 -> 2,240 / 2,240 Gates)
// Isolated Cloudflare Worker + SQLite Durable Object Bridge: omega-p10-frankel-bridge
// Route: p10.act-omega-net.dev/* (specific route overriding *.act-omega-net.dev/* with 0 mainline edits)
// Zero hardcoded Cloudflare Account/Zone IDs; Zero hardcoded secrets; Web Crypto RS256 Access JWT Guard.

import { DurableObject } from "cloudflare:workers";

const R2_ISOLATED_PREFIX = "p10_phase11_isolated/";
const MAX_PAYLOAD_BYTES = 262144; // 256 KiB hard bound per job/shadow payload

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
      `);
    });
  }

  async getHealthSummary() {
    const counts = this.ctx.storage.sql
      .exec(
        `SELECT status, COUNT(*) AS cnt FROM p10_jobs GROUP BY status`
      )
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
    return {
      do_class: "P10FrankelMailboxDO",
      storage_engine: "SQLITE_DURABLE_OBJECT",
      next_seq: Number(seqRow.v_int),
      replay_drops: Number(replayRow.v_int),
      queue_counts: byStatus,
      frankel_shadow_present: shadowRow.length > 0,
      frankel_shadow_sha256: shadowRow.length > 0 ? shadowRow[0].sha256_hex : "NONE_YET",
      frankel_shadow_updated_ms: shadowRow.length > 0 ? Number(shadowRow[0].updated_ms) : 0,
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
    const shadow = this.ctx.storage.sql
      .exec(
        `SELECT json_val, sha256_hex, updated_ms FROM p10_shadow_state WHERE slot_key = 'frankel_latest'`
      )
      .toArray();
    return {
      ok: true,
      summary,
      recent_jobs: recentJobs,
      latest_shadow:
        shadow.length > 0
          ? {
              sha256_hex: shadow[0].sha256_hex,
              updated_ms: Number(shadow[0].updated_ms),
              snapshot: JSON.parse(shadow[0].json_val),
            }
          : null,
    };
  }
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
          })
        );
        return Response.json({
          ok: true,
          worker: "omega-p10-frankel-bridge",
          phase: "Phase XI Track 54 (P10-AS)",
          super_hub_target: "11.0.0",
          cumulative_gates_target: 2240,
          isolated_hostname: "p10.act-omega-net.dev",
          isolated_r2_prefix: R2_ISOLATED_PREFIX,
          mainline_vesper_untouched: true,
          auth_gate: "CLOUDFLARE_ZERO_TRUST_ACCESS_RS256_JWT",
          durable_object: doSummary,
        });
      }

      // 2. All /api/* routes enforce BOTH Cloudflare Edge Access + In-Worker RS256 JWT Verification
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

      if (request.method === "PUT" && url.pathname.startsWith("/api/v1/p10/capsule/")) {
        const name = url.pathname
          .slice("/api/v1/p10/capsule/".length)
          .replace(/[^A-Za-z0-9._-]/g, "");
        if (!name || name.includes("..")) {
          return Response.json({ ok: false, error: "INVALID_CAPSULE_NAME" }, { status: 400 });
        }
        const buf = await request.arrayBuffer();
        if (buf.byteLength > 8 * 1024 * 1024) {
          return Response.json({ ok: false, error: "CAPSULE_EXCEEDS_8MIB_CAP" }, { status: 413 });
        }
        const sha = await sha256Hex(buf);
        const r2Key = `${R2_ISOLATED_PREFIX}capsules/${name}`;
        await env.P10_R2_VAULT.put(r2Key, buf, {
          customMetadata: { sha256: sha, principal: auth.principal },
        });
        ctx.waitUntil(
          Promise.resolve().then(() =>
            console.log(
              JSON.stringify({
                event: "p10_capsule_archived",
                r2_key: r2Key,
                bytes: buf.byteLength,
                sha256: sha,
              })
            )
          )
        );
        return Response.json({
          ok: true,
          r2_key: r2Key,
          bytes: buf.byteLength,
          sha256: sha,
        });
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
