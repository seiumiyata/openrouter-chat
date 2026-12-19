const OPENROUTER_CHAT_URL = "https://openrouter.ai/api/v1/chat/completions";
const OPENROUTER_MODELS_URL = "https://openrouter.ai/api/v1/models";

// Brute-force protection settings (persisted in Cloudflare KV when AUTH_KV is bound)
const MAX_FAILED_ATTEMPTS = 5;
const LOCKOUT_SEC = 15 * 60; // 15 minutes
const WINDOW_SEC = 15 * 60; // Reset failure counter after 15 minutes of inactivity
const HINT_AFTER_FAILS = 2;
const FAIL_DELAY_MS = 600;

// In-memory fallback only if AUTH_KV is not configured
const fallbackFailedByIp = new Map();

function getAllowedOrigins(env) {
  return String(env.ALLOWED_ORIGINS || "")
    .split(",")
    .map((s) => s.trim())
    .filter(Boolean);
}

function corsHeaders(request, env) {
  const origin = request.headers.get("Origin") || "";
  const allowed = getAllowedOrigins(env);
  const isAllowed = !origin || allowed.includes("*") || allowed.includes(origin);

  const headers = new Headers();
  if (isAllowed && origin) {
    headers.set("Access-Control-Allow-Origin", origin);
    headers.set("Vary", "Origin");
  }
  headers.set("Access-Control-Allow-Methods", "GET, POST, OPTIONS");
  headers.set(
    "Access-Control-Allow-Headers",
    "Content-Type, Authorization, X-App-Token"
  );
  headers.set("Access-Control-Expose-Headers", "Retry-After");
  headers.set("Access-Control-Max-Age", "86400");
  return { headers, isAllowed };
}

function jsonResponse(data, status, baseHeaders, extraHeaders = {}) {
  const headers = new Headers(baseHeaders);
  headers.set("Content-Type", "application/json; charset=utf-8");
  for (const [k, v] of Object.entries(extraHeaders)) {
    headers.set(k, v);
  }
  return new Response(JSON.stringify(data), { status, headers });
}

function getClientIp(request) {
  return (
    request.headers.get("CF-Connecting-IP") ||
    (request.headers.get("X-Forwarded-For") || "").split(",")[0].trim() ||
    "unknown"
  );
}

function kvKey(ip) {
  return `auth_fail:${ip}`;
}

function timingSafeEqualStr(a, b) {
  const enc = new TextEncoder();
  const ab = enc.encode(a);
  const bb = enc.encode(b);
  const len = Math.max(ab.length, bb.length);
  let diff = ab.length ^ bb.length;
  for (let i = 0; i < len; i++) {
    diff |= (ab[i] || 0) ^ (bb[i] || 0);
  }
  return diff === 0;
}

async function getIpState(env, ip, now) {
  let entry = null;
  if (env.AUTH_KV) {
    const raw = await env.AUTH_KV.get(kvKey(ip));
    if (raw) {
      try {
        entry = JSON.parse(raw);
      } catch {
        entry = null;
      }
    }
  } else {
    entry = fallbackFailedByIp.get(ip) || null;
  }
  if (!entry) return null;
  if (entry.lockUntil && now >= entry.lockUntil) {
    await clearFailures(env, ip);
    return null;
  }
  if (!entry.lockUntil && now - entry.lastFail > WINDOW_SEC * 1000) {
    await clearFailures(env, ip);
    return null;
  }
  return entry;
}

async function recordFailure(env, ip, now) {
  const current = (await getIpState(env, ip, now)) || {
    count: 0,
    lastFail: now,
    lockUntil: 0,
  };
  current.count += 1;
  current.lastFail = now;
  const locked = current.count >= MAX_FAILED_ATTEMPTS;
  if (locked) {
    current.lockUntil = now + LOCKOUT_SEC * 1000;
  }
  if (env.AUTH_KV) {
    await env.AUTH_KV.put(kvKey(ip), JSON.stringify(current), {
      expirationTtl: locked ? LOCKOUT_SEC : WINDOW_SEC,
    });
  } else {
    fallbackFailedByIp.set(ip, current);
  }
  return current;
}

async function clearFailures(env, ip) {
  if (env.AUTH_KV) {
    await env.AUTH_KV.delete(kvKey(ip));
  } else {
    fallbackFailedByIp.delete(ip);
  }
}

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function extractAppToken(request) {
  const raw =
    request.headers.get("X-App-Token") ||
    (request.headers.get("Authorization") || "").replace(/^Bearer\s+/i, "");
  const trimmed = raw.trim();
  try {
    return decodeURIComponent(trimmed);
  } catch {
    return trimmed;
  }
}

export default {
  async fetch(request, env) {
    const { headers: cors, isAllowed } = corsHeaders(request, env);
    const url = new URL(request.url);

    if (request.method === "OPTIONS") {
      return new Response(null, { status: isAllowed ? 204 : 403, headers: cors });
    }

    if (!isAllowed) {
      return jsonResponse({ error: "Origin not allowed" }, 403, cors);
    }

    if (url.pathname === "/api/health" && request.method === "GET") {
      return jsonResponse(
        {
          ok: true,
          hasKey: Boolean((env.OPENROUTER_API_KEY || "").trim()),
          tokenRequired: Boolean((env.APP_ACCESS_TOKEN || "").trim()),
          globalRateLimit: Boolean(env.AUTH_KV),
        },
        200,
        cors
      );
    }

    const expected = (env.APP_ACCESS_TOKEN || "").trim();
    if (expected) {
      const now = Date.now();
      const ip = getClientIp(request);
      const state = await getIpState(env, ip, now);

      if (state && state.lockUntil && now < state.lockUntil) {
        const retryAfterSec = Math.ceil((state.lockUntil - now) / 1000);
        return jsonResponse(
          {
            error: "Too many failed attempts. Temporarily locked.",
            retryAfterSeconds: retryAfterSec,
          },
          429,
          cors,
          { "Retry-After": String(retryAfterSec) }
        );
      }

      const provided = extractAppToken(request);
      if (!provided || !timingSafeEqualStr(provided, expected)) {
        const updated = await recordFailure(env, ip, now);
        await sleep(FAIL_DELAY_MS);

        if (updated.lockUntil && now < updated.lockUntil) {
          const retryAfterSec = Math.ceil((updated.lockUntil - now) / 1000);
          return jsonResponse(
            {
              error: "Too many failed attempts. Temporarily locked.",
              retryAfterSeconds: retryAfterSec,
            },
            429,
            cors,
            { "Retry-After": String(retryAfterSec) }
          );
        }

        const payload = {
          error: "Unauthorized",
          attemptsRemaining: Math.max(0, MAX_FAILED_ATTEMPTS - updated.count),
        };
        if (updated.count >= HINT_AFTER_FAILS) {
          payload.hint = "いつもの";
        }
        return jsonResponse(payload, 401, cors);
      }

      await clearFailures(env, ip);
    }

    // Lightweight login verification endpoint (does not call OpenRouter)
    if (url.pathname === "/api/auth" && (request.method === "GET" || request.method === "POST")) {
      return jsonResponse({ ok: true }, 200, cors);
    }

    const apiKey = (env.OPENROUTER_API_KEY || "").trim();
    if (!apiKey) {
      return jsonResponse(
        { error: "Server missing OPENROUTER_API_KEY secret" },
        500,
        cors
      );
    }

    // GET /api/models -> OpenRouter models list
    if (url.pathname === "/api/models" && request.method === "GET") {
      const upstream = await fetch(OPENROUTER_MODELS_URL, {
        method: "GET",
        headers: {
          Authorization: `Bearer ${apiKey}`,
        },
      });
      const respHeaders = new Headers(cors);
      respHeaders.set(
        "Content-Type",
        upstream.headers.get("Content-Type") || "application/json; charset=utf-8"
      );
      return new Response(upstream.body, {
        status: upstream.status,
        headers: respHeaders,
      });
    }

    // POST /api/chat -> OpenRouter chat completions (SSE streaming pass-through)
    if (url.pathname === "/api/chat" && request.method === "POST") {
      const bodyText = await request.text();
      const upstream = await fetch(OPENROUTER_CHAT_URL, {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          Authorization: `Bearer ${apiKey}`,
          "HTTP-Referer": "https://seiumiyata.github.io/openrouter-chat/",
          "X-Title": "openrouter-chat-pc98-wasm",
        },
        body: bodyText,
      });

      const respHeaders = new Headers(cors);
      respHeaders.set(
        "Content-Type",
        upstream.headers.get("Content-Type") || "text/event-stream; charset=utf-8"
      );
      respHeaders.set("Cache-Control", "no-cache");
      return new Response(upstream.body, {
        status: upstream.status,
        headers: respHeaders,
      });
    }

    return jsonResponse({ error: "Not found" }, 404, cors);
  },
};
