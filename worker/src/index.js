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
          calendarDb: Boolean(env.TASKS_DB),
          larkConfigured: isLarkConfigured(env),
        },
        200,
        cors
      );
    }

    // Public OAuth callback from Lark (protected by single-use CSRF state in AUTH_KV)
    if (url.pathname === "/api/lark/oauth/callback" && request.method === "GET") {
      return await handleLarkOAuthCallback(url, env);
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

    // --- Calendar API (Cloudflare D1 + optional Lark Open Platform v4 sync) ---
    if (url.pathname === "/api/calendar/events" || url.pathname.startsWith("/api/calendar/events/")) {
      if (!env.TASKS_DB) {
        return jsonResponse({ error: "TASKS_DB D1 binding is not configured" }, 500, cors);
      }
      try {
        return await handleCalendarApi(request, env, env.TASKS_DB, url, cors);
      } catch (err) {
        return jsonResponse(
          { error: String((err && err.message) || err || "Calendar API error") },
          500,
          cors
        );
      }
    }

    // --- Lark Calendar Integration API ---
    if (
      url.pathname === "/api/lark/status" ||
      url.pathname === "/api/lark/sync" ||
      url.pathname === "/api/lark/oauth/url" ||
      url.pathname === "/api/lark/oauth/disconnect"
    ) {
      try {
        return await handleLarkApi(request, env, url, cors);
      } catch (err) {
        return jsonResponse(
          { error: String((err && err.message) || err || "Lark API error") },
          500,
          cors
        );
      }
    }

    // --- GUILD-98 Online Auto-Save API (2 slots in Cloudflare D1) ---
    if (url.pathname === "/api/guild/saves" || url.pathname.startsWith("/api/guild/saves/")) {
      if (!env.TASKS_DB) {
        return jsonResponse({ error: "TASKS_DB D1 binding is not configured" }, 500, cors);
      }
      try {
        return await handleGuildApi(request, env.TASKS_DB, url, cors);
      } catch (err) {
        return jsonResponse(
          { error: String((err && err.message) || err || "Guild API error") },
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

// ---------------- Calendar D1 + Lark Open Platform v4 Sync ----------------

function getLarkBaseUrl(env) {
  const raw = String(env.LARK_BASE_URL || "https://open.larksuite.com").trim().replace(/\/+$/, "");
  return raw || "https://open.larksuite.com";
}

function isLarkConfigured(env) {
  return Boolean(
    String(env.LARK_APP_ID || "").trim() &&
      String(env.LARK_APP_SECRET || "").trim() &&
      String(env.LARK_CALENDAR_ID || "").trim()
  );
}

function rowToEvent(row) {
  return {
    id: row.id,
    title: row.title,
    description: typeof row.description === "string" ? row.description : "",
    location: typeof row.location === "string" ? row.location : "",
    start_at: row.start_at,
    end_at: row.end_at || null,
    all_day: Boolean(row.all_day),
    color: row.color || "#58a6ff",
    lark_event_id: row.lark_event_id || null,
    lark_calendar_id: row.lark_calendar_id || null,
    source: row.source === "lark" ? "lark" : "local",
    created_at: row.created_at,
    updated_at: row.updated_at,
  };
}

function toLarkTime(val, allDay) {
  if (!val) return null;
  if (allDay) {
    const dateStr = String(val).slice(0, 10);
    if (!/^\d{4}-\d{2}-\d{2}$/.test(dateStr)) return null;
    return { date: dateStr };
  }
  const s = String(val).trim();
  // Interpret YYYY-MM-DDTHH:MM without timezone as JST (+09:00)
  const iso = /[Z+-]\d{2}:?\d{2}$|Z$/i.test(s) ? s : `${s.length === 16 ? s + ":00" : s}+09:00`;
  const ms = Date.parse(iso);
  if (!Number.isFinite(ms)) return null;
  return { timestamp: String(Math.floor(ms / 1000)) };
}

function fromLarkTime(obj) {
  if (!obj) return { value: null, allDay: false };
  if (obj.date) {
    return { value: String(obj.date), allDay: true };
  }
  if (obj.timestamp) {
    const ms = Number(obj.timestamp) * 1000;
    if (Number.isFinite(ms)) {
      // Convert to JST YYYY-MM-DDTHH:MM for consistent display with TASK-98
      const d = new Date(ms + 9 * 3600 * 1000);
      return { value: d.toISOString().slice(0, 16), allDay: false };
    }
  }
  return { value: null, allDay: false };
}

const LARK_OAUTH_KV_KEY = "lark_oauth_tokens";
const LARK_OAUTH_STATE_PREFIX = "lark_oauth_state:";
const LARK_RETURN_URL = "https://seiumiyata.github.io/openrouter-chat/calendar/";
const LARK_CALLBACK_URL = "https://openrouter-chat-proxy.00reiwa.workers.dev/api/lark/oauth/callback";

async function getLarkTenantToken(env) {
  const base = getLarkBaseUrl(env);
  const resp = await fetch(`${base}/open-apis/auth/v3/tenant_access_token/internal`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({
      app_id: String(env.LARK_APP_ID || "").trim(),
      app_secret: String(env.LARK_APP_SECRET || "").trim(),
    }),
  });
  const data = await resp.json().catch(() => ({}));
  if (!resp.ok || data.code !== 0 || !data.tenant_access_token) {
    throw new Error(`Lark auth failed: ${data.msg || resp.status}`);
  }
  return data.tenant_access_token;
}

async function getLarkAppAccessToken(env) {
  const base = getLarkBaseUrl(env);
  const resp = await fetch(`${base}/open-apis/auth/v3/app_access_token/internal`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({
      app_id: String(env.LARK_APP_ID || "").trim(),
      app_secret: String(env.LARK_APP_SECRET || "").trim(),
    }),
  });
  const data = await resp.json().catch(() => ({}));
  if (!resp.ok || data.code !== 0 || !data.app_access_token) {
    throw new Error(`Lark app token failed: ${data.msg || resp.status}`);
  }
  return data.app_access_token;
}

async function readStoredLarkOAuth(env) {
  if (!env.AUTH_KV) return null;
  const raw = await env.AUTH_KV.get(LARK_OAUTH_KV_KEY);
  if (!raw) return null;
  try {
    return JSON.parse(raw);
  } catch {
    return null;
  }
}

async function refreshLarkUserToken(env, stored) {
  if (!stored || !stored.refresh_token) return null;
  const base = getLarkBaseUrl(env);
  const appToken = await getLarkAppAccessToken(env);
  const resp = await fetch(`${base}/open-apis/authen/v1/oidc/refresh_access_token`, {
    method: "POST",
    headers: {
      Authorization: `Bearer ${appToken}`,
      "Content-Type": "application/json",
    },
    body: JSON.stringify({
      grant_type: "refresh_token",
      refresh_token: stored.refresh_token,
    }),
  });
  const data = await resp.json().catch(() => ({}));
  const d = data && data.data;
  if (!resp.ok || data.code !== 0 || !d || !d.access_token) {
    throw new Error(`Lark token refresh failed: ${data.msg || resp.status}`);
  }
  const now = Date.now();
  const updated = Object.assign({}, stored, {
    access_token: d.access_token,
    refresh_token: d.refresh_token || stored.refresh_token,
    expires_at: now + Number(d.expires_in || 7200) * 1000,
    refresh_expires_at: now + Number(d.refresh_expires_in || 2592000) * 1000,
  });
  await env.AUTH_KV.put(LARK_OAUTH_KV_KEY, JSON.stringify(updated));
  return updated;
}

async function getLarkAuthTokenAndCalendar(env) {
  const stored = await readStoredLarkOAuth(env);
  if (stored && stored.access_token && stored.calendar_id) {
    const now = Date.now();
    if (stored.expires_at && now > stored.expires_at - 120000) {
      const refreshed = await refreshLarkUserToken(env, stored);
      if (refreshed) {
        return {
          token: refreshed.access_token,
          calendarId: refreshed.calendar_id,
          mode: "user",
          summary: refreshed.calendar_summary || "個人カレンダー",
        };
      }
    }
    return {
      token: stored.access_token,
      calendarId: stored.calendar_id,
      mode: "user",
      summary: stored.calendar_summary || "個人カレンダー",
    };
  }
  // Fallback to Bot calendar
  const token = await getLarkTenantToken(env);
  return {
    token,
    calendarId: String(env.LARK_CALENDAR_ID || "").trim(),
    mode: "bot",
    summary: "Botカレンダー",
  };
}

async function handleLarkOAuthCallback(url, env) {
  const code = (url.searchParams.get("code") || "").trim();
  const state = (url.searchParams.get("state") || "").trim();
  if (!code || !state || !env.AUTH_KV) {
    return Response.redirect(`${LARK_RETURN_URL}?lark=error&reason=missing_params`, 302);
  }
  const savedState = await env.AUTH_KV.get(`${LARK_OAUTH_STATE_PREFIX}${state}`);
  if (!savedState) {
    return Response.redirect(`${LARK_RETURN_URL}?lark=error&reason=invalid_state`, 302);
  }
  await env.AUTH_KV.delete(`${LARK_OAUTH_STATE_PREFIX}${state}`);

  try {
    const base = getLarkBaseUrl(env);
    const appToken = await getLarkAppAccessToken(env);
    const tokResp = await fetch(`${base}/open-apis/authen/v1/oidc/access_token`, {
      method: "POST",
      headers: {
        Authorization: `Bearer ${appToken}`,
        "Content-Type": "application/json",
      },
      body: JSON.stringify({
        grant_type: "authorization_code",
        code,
      }),
    });
    const tokData = await tokResp.json().catch(() => ({}));
    const d = tokData && tokData.data;
    if (!tokResp.ok || tokData.code !== 0 || !d || !d.access_token) {
      return Response.redirect(
        `${LARK_RETURN_URL}?lark=error&reason=${encodeURIComponent(tokData.msg || "token_exchange")}`,
        302
      );
    }

    // Fetch the user's primary calendar ID
    let calendarId = String(env.LARK_CALENDAR_ID || "").trim();
    let calendarSummary = "個人カレンダー";
    const pResp = await fetch(`${base}/open-apis/calendar/v4/calendars/primary`, {
      headers: { Authorization: `Bearer ${d.access_token}` },
    });
    const pData = await pResp.json().catch(() => ({}));
    if (pResp.ok && pData.code === 0 && pData.data) {
      const info = pData.data.calendar || pData.data;
      if (info.calendar_id) calendarId = String(info.calendar_id);
      if (info.summary) calendarSummary = String(info.summary);
    }

    const now = Date.now();
    await env.AUTH_KV.put(
      LARK_OAUTH_KV_KEY,
      JSON.stringify({
        access_token: d.access_token,
        refresh_token: d.refresh_token || "",
        expires_at: now + Number(d.expires_in || 7200) * 1000,
        refresh_expires_at: now + Number(d.refresh_expires_in || 2592000) * 1000,
        calendar_id: calendarId,
        calendar_summary: calendarSummary,
        connected_at: new Date().toISOString(),
      })
    );
    return Response.redirect(`${LARK_RETURN_URL}?lark=connected`, 302);
  } catch (err) {
    return Response.redirect(
      `${LARK_RETURN_URL}?lark=error&reason=${encodeURIComponent(String((err && err.message) || err))}`,
      302
    );
  }
}

async function pushEventToLark(env, ev) {
  if (!isLarkConfigured(env)) return null;
  const auth = await getLarkAuthTokenAndCalendar(env);
  if (!auth.calendarId) return null;
  const token = auth.token;
  const base = getLarkBaseUrl(env);
  const calId = encodeURIComponent(auth.calendarId);
  const startTime = toLarkTime(ev.start_at, ev.all_day);
  if (!startTime) return null;
  let endTime = toLarkTime(ev.end_at || ev.start_at, ev.all_day);
  if (!endTime) endTime = startTime;
  if (!ev.all_day && Number(endTime.timestamp) <= Number(startTime.timestamp)) {
    endTime = { timestamp: String(Number(startTime.timestamp) + 3600) };
  } else if (ev.all_day && endTime.date <= startTime.date) {
    const nextDay = new Date(Date.parse(startTime.date + "T00:00:00Z") + 86400 * 1000);
    endTime = { date: nextDay.toISOString().slice(0, 10) };
  }

  const payload = {
    summary: ev.title,
    description: ev.description || "",
    start_time: startTime,
    end_time: endTime,
    location: ev.location ? { name: ev.location } : undefined,
  };

  if (ev.lark_event_id) {
    const resp = await fetch(
      `${base}/open-apis/calendar/v4/calendars/${calId}/events/${encodeURIComponent(ev.lark_event_id)}`,
      {
        method: "PATCH",
        headers: {
          Authorization: `Bearer ${token}`,
          "Content-Type": "application/json",
        },
        body: JSON.stringify(payload),
      }
    );
    const data = await resp.json().catch(() => ({}));
    if (resp.ok && data.code === 0) {
      return ev.lark_event_id;
    }
    throw new Error(`Lark update failed: ${data.msg || resp.status}`);
  } else {
    const resp = await fetch(`${base}/open-apis/calendar/v4/calendars/${calId}/events`, {
      method: "POST",
      headers: {
        Authorization: `Bearer ${token}`,
        "Content-Type": "application/json",
      },
      body: JSON.stringify(payload),
    });
    const data = await resp.json().catch(() => ({}));
    const newId = data && data.data && data.data.event && data.data.event.event_id;
    if (resp.ok && data.code === 0 && newId) {
      return String(newId);
    }
    throw new Error(`Lark create failed: ${data.msg || resp.status}`);
  }
}

async function deleteEventFromLark(env, larkEventId) {
  if (!isLarkConfigured(env) || !larkEventId) return;
  const auth = await getLarkAuthTokenAndCalendar(env);
  if (!auth.calendarId) return;
  const base = getLarkBaseUrl(env);
  const calId = encodeURIComponent(auth.calendarId);
  await fetch(
    `${base}/open-apis/calendar/v4/calendars/${calId}/events/${encodeURIComponent(larkEventId)}`,
    {
      method: "DELETE",
      headers: { Authorization: `Bearer ${auth.token}` },
    }
  );
}

async function handleCalendarApi(request, env, db, url, cors) {
  const method = request.method;
  const pathname = url.pathname;
  const nowIso = new Date().toISOString();

  // GET /api/calendar/events?from=YYYY-MM-DD&to=YYYY-MM-DD
  if (pathname === "/api/calendar/events" && method === "GET") {
    const from = (url.searchParams.get("from") || "").trim();
    const to = (url.searchParams.get("to") || "").trim();
    let res;
    if (/^\d{4}-\d{2}-\d{2}$/.test(from) && /^\d{4}-\d{2}-\d{2}$/.test(to)) {
      res = await db
        .prepare(
          "SELECT * FROM calendar_events WHERE substr(start_at,1,10) >= ?1 AND substr(start_at,1,10) <= ?2 ORDER BY start_at ASC"
        )
        .bind(from, to)
        .all();
    } else {
      res = await db
        .prepare("SELECT * FROM calendar_events ORDER BY start_at ASC")
        .all();
    }
    return jsonResponse({ events: (res.results || []).map(rowToEvent) }, 200, cors);
  }

  // POST /api/calendar/events
  if (pathname === "/api/calendar/events" && method === "POST") {
    const body = await request.json();
    const title = String(body.title || "").trim();
    const start_at = String(body.start_at || "").trim();
    if (!title || !start_at) {
      return jsonResponse({ error: "title and start_at are required" }, 400, cors);
    }
    const id = String(body.id || crypto.randomUUID()).trim();
    const description = typeof body.description === "string" ? body.description.slice(0, 10000) : "";
    const location = typeof body.location === "string" ? body.location.slice(0, 300) : "";
    const all_day = body.all_day ? 1 : 0;
    const end_at = body.end_at ? String(body.end_at).trim() : null;
    const color = /^#[0-9a-fA-F]{6}$/.test(String(body.color || "")) ? String(body.color) : "#58a6ff";
    let lark_event_id = body.lark_event_id ? String(body.lark_event_id).trim() : null;
    let lark_calendar_id = lark_event_id ? String(env.LARK_CALENDAR_ID || "").trim() || null : null;
    let larkWarning = null;

    if (body.syncToLark !== false && isLarkConfigured(env)) {
      try {
        lark_event_id = await pushEventToLark(env, {
          title,
          description,
          location,
          start_at,
          end_at,
          all_day: Boolean(all_day),
          lark_event_id,
        });
        lark_calendar_id = String(env.LARK_CALENDAR_ID || "").trim() || null;
      } catch (err) {
        larkWarning = String((err && err.message) || err);
      }
    }

    await db
      .prepare(
        `INSERT INTO calendar_events
          (id, title, description, location, start_at, end_at, all_day, color, lark_event_id, lark_calendar_id, source, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
         ON CONFLICT(id) DO UPDATE SET
           title = excluded.title,
           description = excluded.description,
           location = excluded.location,
           start_at = excluded.start_at,
           end_at = excluded.end_at,
           all_day = excluded.all_day,
           color = excluded.color,
           lark_event_id = COALESCE(excluded.lark_event_id, calendar_events.lark_event_id),
           lark_calendar_id = COALESCE(excluded.lark_calendar_id, calendar_events.lark_calendar_id),
           updated_at = excluded.updated_at`
      )
      .bind(
        id,
        title,
        description,
        location,
        start_at,
        end_at,
        all_day,
        color,
        lark_event_id,
        lark_calendar_id,
        body.source === "lark" ? "lark" : "local",
        String(body.created_at || nowIso),
        nowIso
      )
      .run();

    const row = await db.prepare("SELECT * FROM calendar_events WHERE id = ?1").bind(id).first();
    return jsonResponse({ event: rowToEvent(row), larkWarning }, 201, cors);
  }

  // Item routes: /api/calendar/events/:id
  const idMatch = pathname.match(/^\/api\/calendar\/events\/([^/]+)$/);
  if (idMatch) {
    const id = decodeURIComponent(idMatch[1]);

    if (method === "PATCH" || method === "PUT") {
      const existing = await db.prepare("SELECT * FROM calendar_events WHERE id = ?1").bind(id).first();
      if (!existing) {
        return jsonResponse({ error: "Event not found" }, 404, cors);
      }
      const body = await request.json();
      const title = body.title !== undefined ? String(body.title).trim() : existing.title;
      if (!title) return jsonResponse({ error: "title cannot be empty" }, 400, cors);
      const description =
        body.description !== undefined
          ? String(body.description || "").slice(0, 10000)
          : existing.description;
      const location =
        body.location !== undefined
          ? String(body.location || "").slice(0, 300)
          : existing.location;
      const start_at = body.start_at !== undefined ? String(body.start_at).trim() : existing.start_at;
      const end_at = body.end_at !== undefined ? (body.end_at ? String(body.end_at).trim() : null) : existing.end_at;
      const all_day = body.all_day !== undefined ? (body.all_day ? 1 : 0) : existing.all_day;
      const color =
        body.color !== undefined && /^#[0-9a-fA-F]{6}$/.test(String(body.color))
          ? String(body.color)
          : existing.color;
      let lark_event_id = existing.lark_event_id || null;
      let larkWarning = null;

      if (body.syncToLark !== false && isLarkConfigured(env)) {
        try {
          lark_event_id = await pushEventToLark(env, {
            title,
            description,
            location,
            start_at,
            end_at,
            all_day: Boolean(all_day),
            lark_event_id,
          });
        } catch (err) {
          larkWarning = String((err && err.message) || err);
        }
      }

      await db
        .prepare(
          `UPDATE calendar_events
           SET title = ?1, description = ?2, location = ?3, start_at = ?4, end_at = ?5,
               all_day = ?6, color = ?7, lark_event_id = ?8, updated_at = ?9
           WHERE id = ?10`
        )
        .bind(title, description, location, start_at, end_at, all_day, color, lark_event_id, nowIso, id)
        .run();

      const updated = await db.prepare("SELECT * FROM calendar_events WHERE id = ?1").bind(id).first();
      return jsonResponse({ event: rowToEvent(updated), larkWarning }, 200, cors);
    }

    if (method === "DELETE") {
      const existing = await db.prepare("SELECT * FROM calendar_events WHERE id = ?1").bind(id).first();
      if (existing && existing.lark_event_id && isLarkConfigured(env)) {
        try {
          await deleteEventFromLark(env, existing.lark_event_id);
        } catch {
          // Best-effort remote delete
        }
      }
      await db.prepare("DELETE FROM calendar_events WHERE id = ?1").bind(id).run();
      return jsonResponse({ ok: true, id }, 200, cors);
    }
  }

  return jsonResponse({ error: "Not found" }, 404, cors);
}

async function handleLarkApi(request, env, url, cors) {
  const pathname = url.pathname;

  if (pathname === "/api/lark/status" && request.method === "GET") {
    const stored = await readStoredLarkOAuth(env);
    const userConnected = Boolean(stored && stored.access_token && stored.calendar_id);
    return jsonResponse(
      {
        configured: isLarkConfigured(env),
        userConnected,
        calendarSummary: userConnected ? stored.calendar_summary || "個人カレンダー" : null,
        redirectUri: LARK_CALLBACK_URL,
        hasAppId: Boolean(String(env.LARK_APP_ID || "").trim()),
        hasAppSecret: Boolean(String(env.LARK_APP_SECRET || "").trim()),
        hasCalendarId: Boolean(String(env.LARK_CALENDAR_ID || "").trim()),
        baseUrl: getLarkBaseUrl(env),
      },
      200,
      cors
    );
  }

  if (pathname === "/api/lark/oauth/url" && request.method === "GET") {
    const appId = String(env.LARK_APP_ID || "").trim();
    if (!appId || !String(env.LARK_APP_SECRET || "").trim()) {
      return jsonResponse({ error: "LARK_APP_ID / LARK_APP_SECRET が未設定です" }, 400, cors);
    }
    if (!env.AUTH_KV) {
      return jsonResponse({ error: "AUTH_KV is not configured" }, 500, cors);
    }
    const state = crypto.randomUUID().replace(/-/g, "");
    await env.AUTH_KV.put(`${LARK_OAUTH_STATE_PREFIX}${state}`, "1", { expirationTtl: 600 });
    const base = getLarkBaseUrl(env);
    const params = new URLSearchParams({
      app_id: appId,
      redirect_uri: LARK_CALLBACK_URL,
      scope: "calendar:calendar offline_access",
      state,
    });
    return jsonResponse(
      { url: `${base}/open-apis/authen/v1/authorize?${params.toString()}`, redirectUri: LARK_CALLBACK_URL },
      200,
      cors
    );
  }

  if (pathname === "/api/lark/oauth/disconnect" && request.method === "POST") {
    if (env.AUTH_KV) {
      await env.AUTH_KV.delete(LARK_OAUTH_KV_KEY);
    }
    return jsonResponse({ ok: true }, 200, cors);
  }

  if (pathname === "/api/lark/sync" && request.method === "POST") {
    if (!isLarkConfigured(env)) {
      return jsonResponse(
        {
          ok: false,
          error: "Lark API secrets are not configured (LARK_APP_ID, LARK_APP_SECRET, LARK_CALENDAR_ID)",
        },
        400,
        cors
      );
    }
    if (!env.TASKS_DB) {
      return jsonResponse({ error: "TASKS_DB D1 binding is not configured" }, 500, cors);
    }

    const auth = await getLarkAuthTokenAndCalendar(env);
    const token = auth.token;
    const base = getLarkBaseUrl(env);
    const calIdRaw = auth.calendarId;
    const calId = encodeURIComponent(calIdRaw);
    const nowSec = Math.floor(Date.now() / 1000);
    const startSec = nowSec - 30 * 86400; // past 30 days
    const endSec = nowSec + 120 * 86400;  // next 120 days

    const listResp = await fetch(
      `${base}/open-apis/calendar/v4/calendars/${calId}/events?start_time=${startSec}&end_time=${endSec}&page_size=200`,
      { headers: { Authorization: `Bearer ${token}` } }
    );
    const listData = await listResp.json().catch(() => ({}));
    if (!listResp.ok || listData.code !== 0) {
      return jsonResponse(
        { ok: false, error: `Lark list failed: ${listData.msg || listResp.status}` },
        502,
        cors
      );
    }

    const items = (listData.data && Array.isArray(listData.data.items) && listData.data.items) || [];
    const nowIso = new Date().toISOString();
    let pulled = 0;
    for (const item of items) {
      if (!item || item.status === "cancelled" || !item.event_id) continue;
      const st = fromLarkTime(item.start_time);
      const en = fromLarkTime(item.end_time);
      if (!st.value) continue;
      const id = `lark-${item.event_id}`;
      const title = String(item.summary || "(無題)").trim();
      const description = String(item.description || "");
      const location = (item.location && item.location.name) ? String(item.location.name) : "";
      await env.TASKS_DB
        .prepare(
          `INSERT INTO calendar_events
            (id, title, description, location, start_at, end_at, all_day, color, lark_event_id, lark_calendar_id, source, created_at, updated_at)
           VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'lark', ?11, ?12)
           ON CONFLICT(id) DO UPDATE SET
             title = excluded.title,
             description = excluded.description,
             location = excluded.location,
             start_at = excluded.start_at,
             end_at = excluded.end_at,
             all_day = excluded.all_day,
             updated_at = excluded.updated_at`
        )
        .bind(
          id,
          title,
          description,
          location,
          st.value,
          en.value,
          st.allDay ? 1 : 0,
          "#a371f7",
          String(item.event_id),
          calIdRaw,
          nowIso,
          nowIso
        )
        .run();
      pulled++;
    }

    // Push local-only events (not yet linked to Lark)
    const unsynced = await env.TASKS_DB
      .prepare("SELECT * FROM calendar_events WHERE lark_event_id IS NULL ORDER BY start_at ASC LIMIT 50")
      .all();
    let pushed = 0;
    for (const row of unsynced.results || []) {
      try {
        const larkId = await pushEventToLark(env, rowToEvent(row));
        if (larkId) {
          await env.TASKS_DB
            .prepare("UPDATE calendar_events SET lark_event_id = ?1, lark_calendar_id = ?2, updated_at = ?3 WHERE id = ?4")
            .bind(larkId, calIdRaw, nowIso, row.id)
            .run();
          pushed++;
        }
      } catch {
        // Continue syncing remaining events
      }
    }

    const all = await env.TASKS_DB.prepare("SELECT * FROM calendar_events ORDER BY start_at ASC").all();
    return jsonResponse(
      { ok: true, mode: auth.mode, calendarSummary: auth.summary, pulled, pushed, events: (all.results || []).map(rowToEvent) },
      200,
      cors
    );
  }

  return jsonResponse({ error: "Not found" }, 404, cors);
}

async function handleGuildApi(request, db, url, cors) {
  const pathname = url.pathname;
  const method = request.method;

  await db
    .prepare(
      `CREATE TABLE IF NOT EXISTS guild_saves (
        slot INTEGER PRIMARY KEY CHECK (slot IN (1, 2)),
        guild_name TEXT NOT NULL DEFAULT '',
        year INTEGER NOT NULL DEFAULT 1,
        month INTEGER NOT NULL DEFAULT 1,
        cash INTEGER NOT NULL DEFAULT 0,
        rank INTEGER NOT NULL DEFAULT 12,
        data TEXT NOT NULL,
        updated_at TEXT NOT NULL
      )`
    )
    .run();

  if (pathname === "/api/guild/saves" && method === "GET") {
    const res = await db
      .prepare("SELECT slot, guild_name, year, month, cash, rank, data, updated_at FROM guild_saves ORDER BY slot ASC")
      .all();
    const slots = { 1: null, 2: null };
    for (const row of res.results || []) {
      let parsed = null;
      try {
        parsed = JSON.parse(row.data);
      } catch {
        parsed = null;
      }
      slots[row.slot] = {
        slot: row.slot,
        guild_name: row.guild_name,
        year: row.year,
        month: row.month,
        cash: row.cash,
        rank: row.rank,
        data: parsed,
        updated_at: row.updated_at,
      };
    }
    return jsonResponse({ slots }, 200, cors);
  }

  const m = pathname.match(/^\/api\/guild\/saves\/(1|2)$/);
  if (m) {
    const slot = Number(m[1]);
    if (method === "PUT") {
      const body = await request.json();
      if (!body || typeof body.data !== "object" || body.data === null) {
        return jsonResponse({ error: "Invalid save payload" }, 400, cors);
      }
      const dataStr = JSON.stringify(body.data);
      if (dataStr.length > 900_000) {
        return jsonResponse({ error: "Save data too large" }, 413, cors);
      }
      const guildName = String(body.guild_name || "").slice(0, 60);
      const year = Number.isFinite(Number(body.year)) ? Math.max(1, Math.floor(Number(body.year))) : 1;
      const month = Number.isFinite(Number(body.month)) ? Math.min(12, Math.max(1, Math.floor(Number(body.month)))) : 1;
      const cash = Number.isFinite(Number(body.cash)) ? Math.round(Number(body.cash)) : 0;
      const rank = Number.isFinite(Number(body.rank)) ? Math.max(1, Math.floor(Number(body.rank))) : 12;
      const nowIso = new Date().toISOString();

      await db
        .prepare(
          `INSERT INTO guild_saves (slot, guild_name, year, month, cash, rank, data, updated_at)
           VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
           ON CONFLICT(slot) DO UPDATE SET
             guild_name = excluded.guild_name,
             year = excluded.year,
             month = excluded.month,
             cash = excluded.cash,
             rank = excluded.rank,
             data = excluded.data,
             updated_at = excluded.updated_at`
        )
        .bind(slot, guildName, year, month, cash, rank, dataStr, nowIso)
        .run();

      return jsonResponse({ ok: true, slot, updated_at: nowIso }, 200, cors);
    }

    if (method === "DELETE") {
      await db.prepare("DELETE FROM guild_saves WHERE slot = ?1").bind(slot).run();
      return jsonResponse({ ok: true, slot }, 200, cors);
    }
  }

  return jsonResponse({ error: "Not found" }, 404, cors);
}
