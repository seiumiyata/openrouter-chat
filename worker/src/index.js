const OPENROUTER_CHAT_URL = "https://openrouter.ai/api/v1/chat/completions";
const OPENROUTER_MODELS_URL = "https://openrouter.ai/api/v1/models";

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
  headers.set("Access-Control-Max-Age", "86400");
  return { headers, isAllowed };
}

function jsonResponse(data, status, baseHeaders) {
  const headers = new Headers(baseHeaders);
  headers.set("Content-Type", "application/json; charset=utf-8");
  return new Response(JSON.stringify(data), { status, headers });
}

function verifyAppToken(request, env) {
  const expected = (env.APP_ACCESS_TOKEN || "").trim();
  if (!expected) {
    return true;
  }
  const provided =
    request.headers.get("X-App-Token") ||
    (request.headers.get("Authorization") || "").replace(/^Bearer\s+/i, "");
  return provided.trim() === expected;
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
        },
        200,
        cors
      );
    }

    if (!verifyAppToken(request, env)) {
      return jsonResponse({ error: "Unauthorized" }, 401, cors);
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
