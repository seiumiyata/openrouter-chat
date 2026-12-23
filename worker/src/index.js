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
  headers.set("Access-Control-Allow-Methods", "GET, POST, PATCH, PUT, DELETE, OPTIONS");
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
          tasksDb: Boolean(env.TASKS_DB),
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

    // --- Task Manager API (Cloudflare D1) ---
    if (url.pathname === "/api/tasks" || url.pathname.startsWith("/api/tasks/")) {
      if (!env.TASKS_DB) {
        return jsonResponse({ error: "TASKS_DB D1 binding is not configured" }, 500, cors);
      }
      try {
        return await handleTasksApi(request, env.TASKS_DB, url.pathname, cors);
      } catch (err) {
        return jsonResponse(
          { error: String((err && err.message) || err || "Task API error") },
          500,
          cors
        );
      }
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

// ---------------- Task Manager D1 Helpers ----------------

function normalizeTags(raw) {
  if (Array.isArray(raw)) {
    return Array.from(
      new Set(raw.map((t) => String(t).trim().replace(/^#/, "")).filter(Boolean))
    ).slice(0, 12);
  }
  if (typeof raw === "string") {
    try {
      const parsed = JSON.parse(raw);
      return normalizeTags(parsed);
    } catch {
      return [];
    }
  }
  return [];
}

function clamp1to3(val, fallback) {
  const n = Number(val);
  if (n === 1 || n === 2 || n === 3) return n;
  return fallback;
}

function normalizeDateOrNull(val) {
  if (val === null || val === undefined || val === "") return null;
  const s = String(val).trim();
  return /^\d{4}-\d{2}-\d{2}$/.test(s) ? s : null;
}

function normalizeRepeatDays(raw) {
  let arr = raw;
  if (typeof raw === "string") {
    try {
      arr = JSON.parse(raw);
    } catch {
      return [];
    }
  }
  if (!Array.isArray(arr)) return [];
  const nums = arr
    .map((x) => Number(x))
    .filter((n) => Number.isInteger(n) && n >= 0 && n <= 6);
  return Array.from(new Set(nums)).sort((a, b) => a - b);
}

function rowToTask(row) {
  return {
    id: row.id,
    title: row.title,
    status: row.status === "done" ? "done" : "todo",
    target_date: row.target_date || null,
    priority: clamp1to3(row.priority, 2),
    weight: clamp1to3(row.weight, 1),
    tags: normalizeTags(row.tags),
    repeat_days: normalizeRepeatDays(row.repeat_days),
    memo: typeof row.memo === "string" ? row.memo : "",
    sort_order: Number.isFinite(Number(row.sort_order)) ? Math.trunc(Number(row.sort_order)) : 0,
    created_at: row.created_at,
    completed_at: row.completed_at || null,
    updated_at: row.updated_at,
  };
}

async function handleTasksApi(request, db, pathname, cors) {
  const method = request.method;
  const nowIso = new Date().toISOString();

  // GET /api/tasks
  if (pathname === "/api/tasks" && method === "GET") {
    const res = await db
      .prepare("SELECT * FROM tasks ORDER BY sort_order ASC, priority ASC, created_at DESC")
      .all();
    return jsonResponse({ tasks: (res.results || []).map(rowToTask) }, 200, cors);
  }

  // POST /api/tasks (create or upsert by id for Undo / sync safety)
  if (pathname === "/api/tasks" && method === "POST") {
    const body = await request.json();
    const title = String(body.title || "").trim();
    if (!title) {
      return jsonResponse({ error: "title is required" }, 400, cors);
    }
    const id = String(body.id || crypto.randomUUID()).trim();
    const status = body.status === "done" ? "done" : "todo";
    const target_date = normalizeDateOrNull(body.target_date);
    const priority = clamp1to3(body.priority, 2);
    const weight = clamp1to3(body.weight, 1);
    const tags = normalizeTags(body.tags);
    const repeat_days = normalizeRepeatDays(body.repeat_days);
    const memo = typeof body.memo === "string" ? body.memo.slice(0, 20000) : "";
    const sort_order = Number.isFinite(Number(body.sort_order)) ? Math.trunc(Number(body.sort_order)) : 0;
    const created_at = String(body.created_at || nowIso);
    const completed_at =
      status === "done" ? String(body.completed_at || nowIso) : null;
    const updated_at = nowIso;

    const insertSql = body.onlyIfAbsent
      ? `INSERT OR IGNORE INTO tasks (id, title, status, target_date, priority, weight, tags, repeat_days, memo, sort_order, created_at, completed_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)`
      : `INSERT INTO tasks (id, title, status, target_date, priority, weight, tags, repeat_days, memo, sort_order, created_at, completed_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
         ON CONFLICT(id) DO UPDATE SET
           title = excluded.title,
           status = excluded.status,
           target_date = excluded.target_date,
           priority = excluded.priority,
           weight = excluded.weight,
           tags = excluded.tags,
           repeat_days = excluded.repeat_days,
           memo = excluded.memo,
           sort_order = excluded.sort_order,
           completed_at = excluded.completed_at,
           updated_at = excluded.updated_at`;

    await db
      .prepare(insertSql)
      .bind(
        id,
        title,
        status,
        target_date,
        priority,
        weight,
        JSON.stringify(tags),
        JSON.stringify(repeat_days),
        memo,
        sort_order,
        created_at,
        completed_at,
        updated_at
      )
      .run();

    const row = await db.prepare("SELECT * FROM tasks WHERE id = ?1").bind(id).first();
    return jsonResponse({ task: rowToTask(row) }, 201, cors);
  }

  // POST /api/tasks/reorder { orders: [{ id: string, sort_order: number }, ...] }
  if (pathname === "/api/tasks/reorder" && method === "POST") {
    const body = await request.json();
    const orders = Array.isArray(body.orders) ? body.orders : [];
    const stmts = [];
    for (const item of orders) {
      const id = String((item && item.id) || "").trim();
      const sort_order = Number(item && item.sort_order);
      if (!id || !Number.isFinite(sort_order)) continue;
      stmts.push(
        db
          .prepare("UPDATE tasks SET sort_order = ?1, updated_at = ?2 WHERE id = ?3")
          .bind(Math.trunc(sort_order), nowIso, id)
      );
    }
    for (let i = 0; i < stmts.length; i += 50) {
      await db.batch(stmts.slice(i, i + 50));
    }
    return jsonResponse({ ok: true, updated: stmts.length }, 200, cors);
  }

  // POST /api/tasks/bulk-overdue { today: "YYYY-MM-DD", action: "carry" | "return" }
  if (pathname === "/api/tasks/bulk-overdue" && method === "POST") {
    const body = await request.json();
    const today = normalizeDateOrNull(body.today);
    const action = body.action === "return" ? "return" : "carry";
    if (!today) {
      return jsonResponse({ error: "today (YYYY-MM-DD) is required" }, 400, cors);
    }
    const newDate = action === "carry" ? today : null;
    const res = await db
      .prepare(
        `UPDATE tasks
         SET target_date = ?1, updated_at = ?2
         WHERE status = 'todo' AND target_date IS NOT NULL AND target_date < ?3`
      )
      .bind(newDate, nowIso, today)
      .run();
    return jsonResponse(
      { ok: true, changes: (res.meta && res.meta.changes) || 0 },
      200,
      cors
    );
  }

  // POST /api/tasks/import { tasks: [...], mode: "merge" | "replace" }
  if (pathname === "/api/tasks/import" && method === "POST") {
    const body = await request.json();
    const items = Array.isArray(body.tasks) ? body.tasks : [];
    const mode = body.mode === "replace" ? "replace" : "merge";

    if (mode === "replace") {
      await db.prepare("DELETE FROM tasks").run();
    }

    const stmts = [];
    for (const raw of items) {
      const title = String((raw && raw.title) || "").trim();
      if (!title) continue;
      const id = String(raw.id || crypto.randomUUID()).trim();
      const status = raw.status === "done" ? "done" : "todo";
      const target_date = normalizeDateOrNull(raw.target_date);
      const priority = clamp1to3(raw.priority, 2);
      const weight = clamp1to3(raw.weight, 1);
      const tags = normalizeTags(raw.tags);
      const repeat_days = normalizeRepeatDays(raw.repeat_days);
      const memo = typeof raw.memo === "string" ? raw.memo.slice(0, 20000) : "";
      const sort_order = Number.isFinite(Number(raw.sort_order)) ? Math.trunc(Number(raw.sort_order)) : 0;
      const created_at = String(raw.created_at || nowIso);
      const completed_at =
        status === "done" ? String(raw.completed_at || nowIso) : null;
      stmts.push(
        db
          .prepare(
            `INSERT INTO tasks (id, title, status, target_date, priority, weight, tags, repeat_days, memo, sort_order, created_at, completed_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
             ON CONFLICT(id) DO UPDATE SET
               title = excluded.title,
               status = excluded.status,
               target_date = excluded.target_date,
               priority = excluded.priority,
               weight = excluded.weight,
               tags = excluded.tags,
               repeat_days = excluded.repeat_days,
               memo = excluded.memo,
               sort_order = excluded.sort_order,
               completed_at = excluded.completed_at,
               updated_at = excluded.updated_at`
          )
          .bind(
            id,
            title,
            status,
            target_date,
            priority,
            weight,
            JSON.stringify(tags),
            JSON.stringify(repeat_days),
            memo,
            sort_order,
            created_at,
            completed_at,
            nowIso
          )
      );
    }

    for (let i = 0; i < stmts.length; i += 50) {
      await db.batch(stmts.slice(i, i + 50));
    }

    const all = await db
      .prepare("SELECT * FROM tasks ORDER BY sort_order ASC, priority ASC, created_at DESC")
      .all();
    return jsonResponse(
      { ok: true, imported: stmts.length, tasks: (all.results || []).map(rowToTask) },
      200,
      cors
    );
  }

  // Item routes: /api/tasks/:id
  const idMatch = pathname.match(/^\/api\/tasks\/([^/]+)$/);
  if (idMatch) {
    const id = decodeURIComponent(idMatch[1]);

    if (method === "PATCH" || method === "PUT") {
      const existing = await db
        .prepare("SELECT * FROM tasks WHERE id = ?1")
        .bind(id)
        .first();
      if (!existing) {
        return jsonResponse({ error: "Task not found" }, 404, cors);
      }
      const body = await request.json();
      const title =
        body.title !== undefined ? String(body.title).trim() : existing.title;
      if (!title) {
        return jsonResponse({ error: "title cannot be empty" }, 400, cors);
      }
      const status =
        body.status !== undefined
          ? body.status === "done"
            ? "done"
            : "todo"
          : existing.status;
      const target_date =
        body.target_date !== undefined
          ? normalizeDateOrNull(body.target_date)
          : existing.target_date;
      const priority =
        body.priority !== undefined
          ? clamp1to3(body.priority, existing.priority)
          : existing.priority;
      const weight =
        body.weight !== undefined
          ? clamp1to3(body.weight, existing.weight)
          : existing.weight;
      const tags =
        body.tags !== undefined
          ? normalizeTags(body.tags)
          : normalizeTags(existing.tags);
      const repeat_days =
        body.repeat_days !== undefined
          ? normalizeRepeatDays(body.repeat_days)
          : normalizeRepeatDays(existing.repeat_days);
      const memo =
        body.memo !== undefined
          ? typeof body.memo === "string"
            ? body.memo.slice(0, 20000)
            : ""
          : typeof existing.memo === "string"
          ? existing.memo
          : "";
      const sort_order =
        body.sort_order !== undefined && Number.isFinite(Number(body.sort_order))
          ? Math.trunc(Number(body.sort_order))
          : Number.isFinite(Number(existing.sort_order))
          ? Math.trunc(Number(existing.sort_order))
          : 0;
      let completed_at = existing.completed_at;
      if (body.completed_at !== undefined) {
        completed_at = body.completed_at ? String(body.completed_at) : null;
      } else if (status === "done" && existing.status !== "done") {
        completed_at = nowIso;
      } else if (status === "todo") {
        completed_at = null;
      }

      await db
        .prepare(
          `UPDATE tasks
           SET title = ?1, status = ?2, target_date = ?3, priority = ?4, weight = ?5,
               tags = ?6, repeat_days = ?7, memo = ?8, sort_order = ?9, completed_at = ?10, updated_at = ?11
           WHERE id = ?12`
        )
        .bind(
          title,
          status,
          target_date,
          priority,
          weight,
          JSON.stringify(tags),
          JSON.stringify(repeat_days),
          memo,
          sort_order,
          completed_at,
          nowIso,
          id
        )
        .run();

      const updated = await db
        .prepare("SELECT * FROM tasks WHERE id = ?1")
        .bind(id)
        .first();
      return jsonResponse({ task: rowToTask(updated) }, 200, cors);
    }

    if (method === "DELETE") {
      await db.prepare("DELETE FROM tasks WHERE id = ?1").bind(id).run();
      return jsonResponse({ ok: true, id }, 200, cors);
    }
  }

  return jsonResponse({ error: "Not found" }, 404, cors);
}

