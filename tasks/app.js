(() => {
  'use strict';

  const DEFAULT_PROXY_URL = 'https://openrouter-chat-proxy.00reiwa.workers.dev';
  const LS_TASKS_KEY = 'task98_tasks_cache_v1';
  const LS_PROXY_KEY = 'openrouter_proxy_url';
  const LS_TOKEN_KEY = 'openrouter_proxy_token';
  const LS_AI_SUGGEST_KEY = 'task98_ai_suggest_enabled';
  const AI_MODEL = 'deepseek/deepseek-v4.1-flash-1214';
  const AI_FALLBACK_MODEL = 'openrouter/free';
  const WEEKDAY_LABELS = ['日', '月', '火', '水', '木', '金', '土'];

  const state = {
    tasks: [],
    view: 'today', // 'today' | 'master' | 'log'
    selectedId: null,
    filterWaiting: false,
    filterTag: null,
    statsDays: 7,
    statsDateFilter: null,
    undoStack: [], // { type: 'delete'|'update', task: obj, prev?: obj }
    proxyUrl: DEFAULT_PROXY_URL,
    token: '',
    offlineMode: false,
    editingId: null,
    toastTimer: null,
    aiSuggestEnabled: false,
    aiSuggestTimer: null,
    aiSuggestResult: null,
    aiPlanItems: [],
    aiBreakdownItems: [],
    aiExtractItems: [],
  };

  // ---------- Helpers ----------

  function $(id) {
    return document.getElementById(id);
  }

  function todayStr() {
    const d = new Date();
    const y = d.getFullYear();
    const m = String(d.getMonth() + 1).padStart(2, '0');
    const day = String(d.getDate()).padStart(2, '0');
    return `${y}-${m}-${day}`;
  }

  function dateStrDaysAgo(n) {
    const d = new Date();
    d.setDate(d.getDate() - n);
    const y = d.getFullYear();
    const m = String(d.getMonth() + 1).padStart(2, '0');
    const day = String(d.getDate()).padStart(2, '0');
    return `${y}-${m}-${day}`;
  }

  function isoToLocalDate(iso) {
    if (!iso) return null;
    const d = new Date(iso);
    if (Number.isNaN(d.getTime())) return null;
    const y = d.getFullYear();
    const m = String(d.getMonth() + 1).padStart(2, '0');
    const day = String(d.getDate()).padStart(2, '0');
    return `${y}-${m}-${day}`;
  }

  function isoToLocalTime(iso) {
    if (!iso) return '';
    const d = new Date(iso);
    if (Number.isNaN(d.getTime())) return '';
    return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
  }

  function uuid() {
    if (crypto && crypto.randomUUID) return crypto.randomUUID();
    return 't-' + Date.now() + '-' + Math.random().toString(16).slice(2);
  }

  function escapeHtml(s) {
    return String(s || '')
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;');
  }

  function parseInlineTask(raw) {
    const tokens = raw.replace(/\u3000/g, ' ').trim().split(/\s+/).filter(Boolean);
    const titleParts = [];
    const tags = [];
    let priority = 2;
    let weight = 1;

    for (const tok of tokens) {
      if (/^#[0-9A-Za-z_\-\u3040-\u9fff]+$/.test(tok)) {
        const tag = tok.slice(1).trim();
        if (tag && !tags.includes(tag)) tags.push(tag);
      } else if (/^![123]$/.test(tok)) {
        priority = Number(tok[1]);
      } else if (/^[wW][123]$/.test(tok)) {
        weight = Number(tok[1]);
      } else {
        titleParts.push(tok);
      }
    }
    return {
      title: titleParts.join(' ').trim(),
      tags,
      priority,
      weight,
    };
  }

  function saveCache() {
    try {
      localStorage.setItem(LS_TASKS_KEY, JSON.stringify(state.tasks));
    } catch {
      // ignore storage quota errors
    }
  }

  function loadCache() {
    try {
      const raw = localStorage.getItem(LS_TASKS_KEY);
      if (raw) {
        const arr = JSON.parse(raw);
        if (Array.isArray(arr)) state.tasks = arr;
      }
    } catch {
      state.tasks = [];
    }
  }

  function setSyncBadge(kind, text) {
    const el = $('sync-badge');
    el.className = `sync-badge ${kind}`;
    el.textContent = text;
  }

  function showToast(msg, canUndo = false) {
    const toast = $('toast');
    $('toast-msg').textContent = msg;
    const undoBtn = $('toast-undo');
    undoBtn.classList.toggle('hidden', !canUndo);
    toast.classList.remove('hidden');
    clearTimeout(state.toastTimer);
    state.toastTimer = setTimeout(() => toast.classList.add('hidden'), 4200);
  }

  // ---------- Cloud API (Cloudflare D1 via Worker) ----------

  function apiHeaders() {
    const h = { 'Content-Type': 'application/json' };
    if (state.token) {
      h['X-App-Token'] = encodeURIComponent(state.token);
    }
    return h;
  }

  async function apiFetch(path, options = {}) {
    const url = state.proxyUrl.replace(/\/+$/, '') + path;
    const resp = await fetch(url, {
      ...options,
      headers: { ...apiHeaders(), ...(options.headers || {}) },
    });
    if (resp.status === 401) {
      const data = await resp.json().catch(() => ({}));
      const err = new Error(data.hint ? `認証エラー（ヒント: ${data.hint}）` : 'パスコードが違います');
      err.status = 401;
      err.data = data;
      throw err;
    }
    if (!resp.ok) {
      const data = await resp.json().catch(() => ({}));
      throw new Error(data.error || `HTTP ${resp.status}`);
    }
    return resp.json();
  }

  async function syncFromCloud(showMsg = false) {
    if (state.offlineMode || !state.token) {
      setSyncBadge('offline', 'ローカル');
      return;
    }
    setSyncBadge('syncing', '同期中…');
    try {
      const data = await apiFetch('/api/tasks', { method: 'GET' });
      state.tasks = Array.isArray(data.tasks) ? data.tasks : [];
      const spawned = ensureRecurringToday();
      saveCache();
      setSyncBadge('ok', 'D1同期済');
      render();
      if (spawned > 0) {
        showToast(`定期タスク ${spawned}件を今日のリストに追加しました`);
      } else if (showMsg) {
        showToast(`クラウド同期完了 (${state.tasks.length}件)`);
      }
    } catch (err) {
      if (err.status === 401) {
        setSyncBadge('err', '未認証');
        openLoginOverlay(err.message);
      } else {
        setSyncBadge('err', 'オフライン');
        if (showMsg) showToast(`同期エラー: ${err.message}`);
      }
    }
  }

  async function pushUpsert(task, opts = {}) {
    if (state.offlineMode || !state.token) return;
    setSyncBadge('syncing', '保存中…');
    try {
      const payload = opts.onlyIfAbsent ? { ...task, onlyIfAbsent: true } : task;
      const data = await apiFetch('/api/tasks', {
        method: 'POST',
        body: JSON.stringify(payload),
      });
      if (opts.onlyIfAbsent && data && data.task) {
        const idx = state.tasks.findIndex((x) => x.id === data.task.id);
        if (idx >= 0) {
          state.tasks[idx] = data.task;
          saveCache();
          render();
        }
      }
      setSyncBadge('ok', 'D1同期済');
    } catch {
      setSyncBadge('err', '未同期');
    }
  }

  async function pushPatch(id, patch) {
    if (state.offlineMode || !state.token) return;
    setSyncBadge('syncing', '保存中…');
    try {
      await apiFetch(`/api/tasks/${encodeURIComponent(id)}`, {
        method: 'PATCH',
        body: JSON.stringify(patch),
      });
      setSyncBadge('ok', 'D1同期済');
    } catch {
      setSyncBadge('err', '未同期');
    }
  }

  async function pushDelete(id) {
    if (state.offlineMode || !state.token) return;
    setSyncBadge('syncing', '削除中…');
    try {
      await apiFetch(`/api/tasks/${encodeURIComponent(id)}`, {
        method: 'DELETE',
      });
      setSyncBadge('ok', 'D1同期済');
    } catch {
      setSyncBadge('err', '未同期');
    }
  }

  // ---------- Filtering / Sorting ----------

  function getOverdueTasks() {
    const today = todayStr();
    return state.tasks
      .filter((t) => t.status === 'todo' && t.target_date && t.target_date < today)
      .sort((a, b) => (a.target_date || '').localeCompare(b.target_date || '') || a.priority - b.priority);
  }

  function getVisibleListTasks() {
    const today = todayStr();
    let list;
    if (state.view === 'today') {
      list = state.tasks.filter(
        (t) =>
          (t.status === 'todo' && t.target_date === today) ||
          (t.status === 'done' &&
            (t.target_date === today || isoToLocalDate(t.completed_at) === today))
      );
    } else {
      list = state.tasks.filter(
        (t) =>
          t.status === 'todo' ||
          (Array.isArray(t.repeat_days) && t.repeat_days.length > 0)
      );
      if (state.filterWaiting) {
        list = list.filter(
          (t) => !t.target_date || (Array.isArray(t.repeat_days) && t.repeat_days.length > 0)
        );
      }
      if (state.filterTag) {
        list = list.filter((t) => (t.tags || []).includes(state.filterTag));
      }
    }
    return list.sort((a, b) => {
      if (state.view === 'today') {
        const ad = a.status === 'done' ? 1 : 0;
        const bd = b.status === 'done' ? 1 : 0;
        if (ad !== bd) return ad - bd;
        if (ad === 1) {
          return (b.completed_at || '').localeCompare(a.completed_at || '');
        }
      } else {
        const ar = Array.isArray(a.repeat_days) && a.repeat_days.length > 0 ? 1 : 0;
        const br = Array.isArray(b.repeat_days) && b.repeat_days.length > 0 ? 1 : 0;
        if (ar !== br) return ar - br;
      }
      const ao = Number.isFinite(Number(a.sort_order)) ? Number(a.sort_order) : 0;
      const bo = Number.isFinite(Number(b.sort_order)) ? Number(b.sort_order) : 0;
      return (
        ao - bo ||
        a.priority - b.priority ||
        b.weight - a.weight ||
        (b.created_at || '').localeCompare(a.created_at || '')
      );
    });
  }

  function getAllTodoTags() {
    const set = new Set();
    for (const t of state.tasks) {
      if (t.status === 'todo') {
        for (const tag of t.tags || []) set.add(tag);
      }
    }
    return Array.from(set).sort();
  }

  function ensureSelection(list) {
    if (!list.length) {
      state.selectedId = null;
      return;
    }
    if (!state.selectedId || !list.some((t) => t.id === state.selectedId)) {
      state.selectedId = list[0].id;
    }
  }

  // ---------- Task Actions ----------

  function addTaskFromInput(raw) {
    const parsed = parseInlineTask(raw);
    if (!parsed.title) return false;
    const now = new Date().toISOString();
    const minOrder = state.tasks.reduce(
      (min, t) => Math.min(min, Number.isFinite(Number(t.sort_order)) ? Number(t.sort_order) : 0),
      0
    );
    const task = {
      id: uuid(),
      title: parsed.title,
      status: 'todo',
      target_date: state.view === 'today' ? todayStr() : null,
      priority: parsed.priority,
      weight: parsed.weight,
      tags: parsed.tags,
      repeat_days: [],
      memo: '',
      sort_order: minOrder - 1,
      created_at: now,
      completed_at: null,
      updated_at: now,
    };
    state.tasks.unshift(task);
    state.selectedId = task.id;
    saveCache();
    render();
    pushUpsert(task);
    return true;
  }

  function toggleDone(id) {
    const t = state.tasks.find((x) => x.id === id);
    if (!t) return;
    const prev = { ...t, tags: [...(t.tags || [])] };
    const nowDone = t.status !== 'done';
    t.status = nowDone ? 'done' : 'todo';
    t.completed_at = nowDone ? new Date().toISOString() : null;
    t.updated_at = new Date().toISOString();
    state.undoStack.push({ type: 'update', prev });
    saveCache();
    render();
    pushPatch(t.id, { status: t.status, completed_at: t.completed_at });
    showToast(nowDone ? `完了: ${t.title}` : `未完了に戻しました: ${t.title}`, true);
  }

  function toggleToday(id) {
    const t = state.tasks.find((x) => x.id === id);
    if (!t) return;
    const prev = { ...t, tags: [...(t.tags || [])] };
    const today = todayStr();
    t.target_date = t.target_date === today ? null : today;
    t.updated_at = new Date().toISOString();
    state.undoStack.push({ type: 'update', prev });
    saveCache();
    render();
    pushPatch(t.id, { target_date: t.target_date });
    showToast(t.target_date ? 'Todayへ移動しました' : 'Masterへ戻しました', true);
  }

  function setPriority(id, p) {
    const t = state.tasks.find((x) => x.id === id);
    if (!t || t.priority === p) return;
    const prev = { ...t, tags: [...(t.tags || [])] };
    t.priority = p;
    t.updated_at = new Date().toISOString();
    state.undoStack.push({ type: 'update', prev });
    saveCache();
    render();
    pushPatch(t.id, { priority: p });
  }

  function cycleWeight(id) {
    const t = state.tasks.find((x) => x.id === id);
    if (!t) return;
    const prev = { ...t, tags: [...(t.tags || [])] };
    t.weight = t.weight >= 3 ? 1 : t.weight + 1;
    t.updated_at = new Date().toISOString();
    state.undoStack.push({ type: 'update', prev });
    saveCache();
    render();
    pushPatch(t.id, { weight: t.weight });
  }

  function deleteTask(id) {
    const idx = state.tasks.findIndex((x) => x.id === id);
    if (idx === -1) return;
    const [removed] = state.tasks.splice(idx, 1);
    state.undoStack.push({ type: 'delete', task: { ...removed, tags: [...(removed.tags || [])] } });
    saveCache();
    render();
    pushDelete(removed.id);
    showToast(`削除しました: ${removed.title}`, true);
  }

  function undoLast() {
    const item = state.undoStack.pop();
    if (!item) return;
    if (item.type === 'delete') {
      state.tasks.unshift(item.task);
      state.selectedId = item.task.id;
      saveCache();
      render();
      pushUpsert(item.task);
      showToast(`復元しました: ${item.task.title}`, false);
    } else if (item.type === 'update') {
      const idx = state.tasks.findIndex((x) => x.id === item.prev.id);
      if (idx !== -1) {
        state.tasks[idx] = item.prev;
      } else {
        state.tasks.unshift(item.prev);
      }
      state.selectedId = item.prev.id;
      saveCache();
      render();
      pushUpsert(item.prev);
      showToast('直前の操作を取り消しました', false);
    }
  }

  async function bulkOverdue(action) {
    const today = todayStr();
    const newDate = action === 'carry' ? today : null;
    let count = 0;
    for (const t of state.tasks) {
      if (t.status === 'todo' && t.target_date && t.target_date < today) {
        t.target_date = newDate;
        t.updated_at = new Date().toISOString();
        count++;
      }
    }
    if (!count) return;
    saveCache();
    closeOverdueModal();
    render();
    showToast(
      action === 'carry'
        ? `${count}件を今日へ繰り越しました`
        : `${count}件をMasterへ戻しました`
    );
    if (!state.offlineMode && state.token) {
      try {
        await apiFetch('/api/tasks/bulk-overdue', {
          method: 'POST',
          body: JSON.stringify({ today, action }),
        });
        setSyncBadge('ok', 'D1同期済');
      } catch {
        setSyncBadge('err', '未同期');
      }
    }
  }

  // ---------- Rendering ----------

  function render() {
    const today = todayStr();
    const todayCount = state.tasks.filter((t) => t.status === 'todo' && t.target_date === today).length;
    const masterCount = state.tasks.filter((t) => t.status === 'todo').length;
    $('badge-today').textContent = String(todayCount);
    $('badge-master').textContent = String(masterCount);

    document.querySelectorAll('.tab-btn, .btab-btn').forEach((btn) => {
      btn.classList.toggle('active', btn.dataset.view === state.view);
    });

    // Overdue banner
    const overdue = getOverdueTasks();
    const banner = $('overdue-banner');
    if (state.view === 'today' && overdue.length > 0) {
      banner.classList.remove('hidden');
      $('overdue-count').textContent = String(overdue.length);
    } else {
      banner.classList.add('hidden');
    }

    const isLog = state.view === 'log';
    $('add-form').classList.toggle('hidden', isLog);
    $('view-list').classList.toggle('hidden', isLog);
    $('view-log').classList.toggle('hidden', !isLog);

    if (isLog) {
      renderLog();
    } else {
      renderTaskList();
    }
  }

  function renderTaskList() {
    const isMaster = state.view === 'master';
    $('master-filters').classList.toggle('hidden', !isMaster);

    if (isMaster) {
      $('filter-waiting').checked = state.filterWaiting;
      const chipWrap = $('tag-filter-chips');
      const tags = getAllTodoTags();
      chipWrap.innerHTML = tags
        .map(
          (tag) =>
            `<button type="button" class="tag-chip ${state.filterTag === tag ? 'active' : ''}" data-tag="${escapeHtml(tag)}">#${escapeHtml(tag)}</button>`
        )
        .join('');
    }

    const list = getVisibleListTasks();
    ensureSelection(list);
    const today = todayStr();
    const wrap = $('task-list');
    const empty = $('empty-state');

    if (!list.length) {
      wrap.innerHTML = '';
      empty.classList.remove('hidden');
      empty.textContent =
        state.view === 'today'
          ? '今日のタスクはありません。上の入力欄（または n / a キー）から追加するか、Master から送りましょう。'
          : '該当する未完了タスクはありません。';
      return;
    }

    empty.classList.add('hidden');
    const doneCount = list.filter((t) => t.status === 'done').length;
    const repeatCount = isMaster
      ? list.filter((t) => Array.isArray(t.repeat_days) && t.repeat_days.length > 0).length
      : 0;
    let doneHeaderShown = false;
    let repeatHeaderShown = false;
    wrap.innerHTML = list
      .map((t) => {
        const isRepeat = Array.isArray(t.repeat_days) && t.repeat_days.length > 0;
        const isDone = t.status === 'done' && !(isMaster && isRepeat);
        let dividerHtml = '';
        if (isMaster && isRepeat && !repeatHeaderShown) {
          repeatHeaderShown = true;
          dividerHtml = `<div class="done-divider">↻ 定期タスク（常時表示・クリックで設定編集） (${repeatCount}件)</div>`;
        } else if (isDone && !doneHeaderShown && !isMaster) {
          doneHeaderShown = true;
          dividerHtml = `<div class="done-divider">完了済み (${doneCount}件)</div>`;
        }
        const sel = t.id === state.selectedId ? 'selected' : '';
        const isToday = t.target_date === today;
        const isOver = !isDone && !isRepeat && t.target_date && t.target_date < today;
        const pLabel = `!${t.priority}`;
        const wLabel = `w${t.weight}`;
        const tagsHtml = (t.tags || [])
          .map((tag) => `<span class="pill tag">#${escapeHtml(tag)}</span>`)
          .join('');
        const repeatHtml = isRepeat
          ? `<span class="pill repeat">↻ 毎${t.repeat_days.map((d) => WEEKDAY_LABELS[d] || '').join('')}</span>`
          : '';
        const memoText = typeof t.memo === 'string' ? t.memo.trim() : '';
        const memoBadgeHtml = memoText ? `<span class="pill memo">📝 メモ</span>` : '';
        const memoFirstLine = memoText ? memoText.split(/\r?\n/)[0].trim() : '';
        const memoPreviewHtml = memoFirstLine
          ? `<div class="task-memo-preview">${escapeHtml(memoFirstLine)}</div>`
          : '';
        const doneTimeHtml =
          isDone && t.completed_at
            ? `<span class="pill done-time">✓ ${escapeHtml(isoToLocalTime(t.completed_at))}</span>`
            : '';
        const dateHtml = isOver
          ? `<span class="pill overdue">${escapeHtml(t.target_date)} 期限超過</span>`
          : isToday && isMaster && !isRepeat
          ? `<span class="pill today">Today</span>`
          : t.target_date && isMaster && !isRepeat
          ? `<span class="pill">${escapeHtml(t.target_date)}</span>`
          : '';
        const handleHtml = isDone || (isMaster && isRepeat)
          ? `<span class="drag-handle" style="visibility:hidden" aria-hidden="true">⋮⋮</span>`
          : `<span class="drag-handle" data-action="drag" title="ドラッグで順番入替 (PC: Shift+↑↓)" aria-label="順番入替">⋮⋮</span>`;
        const checkBtnHtml =
          isMaster && isRepeat
            ? `<button type="button" class="check-btn" data-action="edit" title="定期タスクを編集 (e)" aria-label="定期タスクを編集">↻</button>`
            : `<button type="button" class="check-btn ${isDone ? 'checked' : ''}" data-action="done" title="${isDone ? '未完了に戻す (Space / x)' : '完了 (Space / x)'}" aria-label="${isDone ? '未完了に戻す' : '完了'}">✓</button>`;
        return `${dividerHtml}
          <div class="task-row ${sel} ${isOver ? 'overdue' : ''} ${isDone ? 'done' : ''}" data-id="${escapeHtml(t.id)}" role="listitem">
            ${handleHtml}
            ${checkBtnHtml}
            <div class="task-body" data-action="edit">
              <div class="task-title">${escapeHtml(t.title)}</div>
              ${memoPreviewHtml}
              <div class="task-meta">${doneTimeHtml}${dateHtml}${repeatHtml}${memoBadgeHtml}${tagsHtml}</div>
            </div>
            <div class="task-controls">
              <button type="button" class="mini-btn p${t.priority}" data-action="prio" title="優先度変更 (1/2/3)">${pLabel}</button>
              <button type="button" class="mini-btn" data-action="weight" title="重さ変更 (w)">${wLabel}</button>
              <button type="button" class="mini-btn ${isToday ? 'today-on' : ''}" data-action="today" title="Today切替 (t)">${isToday ? '今日' : '→今日'}</button>
              <button type="button" class="mini-btn danger" data-action="del" title="削除 (d)">×</button>
            </div>
          </div>`;
      })
      .join('');
  }

  function renderLog() {
    document.querySelectorAll('.seg-btn').forEach((btn) => {
      btn.classList.toggle('active', Number(btn.dataset.days) === state.statsDays);
    });

    const days = [];
    for (let i = state.statsDays - 1; i >= 0; i--) {
      days.push(dateStrDaysAgo(i));
    }
    const daySet = new Set(days);
    const doneInRange = state.tasks.filter((t) => {
      if (t.status !== 'done' || !t.completed_at) return false;
      const d = isoToLocalDate(t.completed_at);
      return d && daySet.has(d);
    });

    const countByDay = {};
    const weightByDay = {};
    for (const d of days) {
      countByDay[d] = 0;
      weightByDay[d] = 0;
    }
    let totalWeight = 0;
    for (const t of doneInRange) {
      const d = isoToLocalDate(t.completed_at);
      if (d) {
        countByDay[d] += 1;
        weightByDay[d] += t.weight || 1;
        totalWeight += t.weight || 1;
      }
    }

    $('stats-summary').innerHTML = `完了 <strong>${doneInRange.length}</strong> 件 / 重さ合計 <strong>${totalWeight}</strong> pt`;

    const maxVal = Math.max(
      1,
      ...days.map((d) => Math.max(countByDay[d], weightByDay[d]))
    );
    $('bar-chart').innerHTML = days
      .map((d) => {
        const c = countByDay[d];
        const w = weightByDay[d];
        const ch = c ? Math.max(6, Math.round((c / maxVal) * 100)) : 2;
        const wh = w ? Math.max(6, Math.round((w / maxVal) * 100)) : 2;
        const label = d.slice(5); // MM-DD
        const active = state.statsDateFilter === d ? 'active' : '';
        return `
          <div class="bar-col ${active}" data-date="${d}" title="${d}: ${c}件 / ${w}pt">
            <div class="bar-val">${c || w ? `${c}/${w}` : ''}</div>
            <div class="bar-track">
              <div class="bar-fill-count" style="height:${ch}%"></div>
              <div class="bar-fill-weight" style="height:${wh}%"></div>
            </div>
            <div class="bar-date">${label}</div>
          </div>`;
      })
      .join('');

    // Timeline
    const filtered = (
      state.statsDateFilter
        ? doneInRange.filter((t) => isoToLocalDate(t.completed_at) === state.statsDateFilter)
        : doneInRange
    ).sort((a, b) => (b.completed_at || '').localeCompare(a.completed_at || ''));

    $('timeline-title').textContent = state.statsDateFilter
      ? `${state.statsDateFilter} の完了タスク (${filtered.length}件)`
      : `タイムライン (${filtered.length}件)`;
    $('timeline-clear-date').classList.toggle('hidden', !state.statsDateFilter);

    $('timeline-list').innerHTML = filtered.length
      ? filtered
          .map((t) => {
            const ds = isoToLocalDate(t.completed_at) || '';
            const tm = isoToLocalTime(t.completed_at) || '';
            const tags = (t.tags || []).map((x) => `#${escapeHtml(x)}`).join(' ');
            return `
              <div class="timeline-item">
                <div>
                  <div>${escapeHtml(t.title)}</div>
                  <div class="muted small">w${t.weight} ${tags ? `・ ${tags}` : ''}</div>
                </div>
                <div class="timeline-time">${ds.slice(5)} ${tm}</div>
              </div>`;
          })
          .join('')
      : '<div class="muted small">この期間の完了タスクはありません。</div>';

    // Tag stats
    const tagMap = new Map();
    for (const t of doneInRange) {
      const tags = t.tags && t.tags.length ? t.tags : ['(タグなし)'];
      for (const tag of tags) {
        const cur = tagMap.get(tag) || { count: 0, weight: 0 };
        cur.count += 1;
        cur.weight += t.weight || 1;
        tagMap.set(tag, cur);
      }
    }
    const sortedTags = Array.from(tagMap.entries()).sort(
      (a, b) => b[1].weight - a[1].weight || b[1].count - a[1].count
    );
    $('tag-stats').innerHTML = sortedTags.length
      ? sortedTags
          .map(
            ([tag, st]) => `
              <div class="tag-stat-row">
                <span>${tag === '(タグなし)' ? tag : `#${escapeHtml(tag)}`}</span>
                <span class="muted">${st.count}件 / ${st.weight}pt</span>
              </div>`
          )
          .join('')
      : '<div class="muted small">データがありません。</div>';

    renderRepeatSuggestions();
  }

  // ---------- Modals ----------

  function openLoginOverlay(errMsg = '') {
    $('login-overlay').classList.remove('hidden');
    const errEl = $('login-error');
    if (errMsg) {
      errEl.textContent = errMsg;
      errEl.classList.remove('hidden');
    } else {
      errEl.classList.add('hidden');
    }
    setTimeout(() => $('login-token').focus(), 20);
  }

  function closeLoginOverlay() {
    $('login-overlay').classList.add('hidden');
  }

  function openEditModal(id) {
    const t = state.tasks.find((x) => x.id === id);
    if (!t) return;
    state.editingId = t.id;
    $('edit-title-input').value = t.title;
    $('edit-memo-input').value = typeof t.memo === 'string' ? t.memo : '';
    $('edit-tags-input').value = (t.tags || []).join(' ');
    $('edit-priority').value = String(t.priority);
    $('edit-weight').value = String(t.weight);
    $('edit-date').value = t.target_date || '';
    const rset = new Set(Array.isArray(t.repeat_days) ? t.repeat_days : []);
    document.querySelectorAll('#edit-repeat-days input[type="checkbox"]').forEach((cb) => {
      cb.checked = rset.has(Number(cb.value));
    });
    $('edit-modal').classList.remove('hidden');
    setTimeout(() => {
      const memoEl = $('edit-memo-input');
      if (memoEl) {
        memoEl.focus();
        const len = memoEl.value.length;
        try { memoEl.setSelectionRange(len, len); } catch {}
      }
    }, 20);
  }

  function closeEditModal() {
    state.editingId = null;
    $('edit-modal').classList.add('hidden');
  }

  function openOverdueModal() {
    const overdue = getOverdueTasks();
    if (!overdue.length) {
      showToast('期限超過の未完了タスクはありません');
      return;
    }
    $('overdue-modal-desc').textContent = `昨日以前の未完了タスクが ${overdue.length} 件あります。`;
    $('overdue-preview-list').innerHTML = overdue
      .map((t) => `<li>[${escapeHtml(t.target_date)}] ${escapeHtml(t.title)}</li>`)
      .join('');
    $('overdue-modal').classList.remove('hidden');
  }

  function closeOverdueModal() {
    $('overdue-modal').classList.add('hidden');
  }

  function anyModalOpen() {
    return (
      !$('login-overlay').classList.contains('hidden') ||
      !$('edit-modal').classList.contains('hidden') ||
      !$('overdue-modal').classList.contains('hidden') ||
      !$('help-modal').classList.contains('hidden') ||
      !$('ai-plan-modal').classList.contains('hidden') ||
      !$('ai-breakdown-modal').classList.contains('hidden') ||
      !$('ai-extract-modal').classList.contains('hidden') ||
      !$('export-modal').classList.contains('hidden')
    );
  }

  // ---------- Export / Import ----------

  function downloadBlob(content, filename, mimeType) {
    const blob = new Blob([content], { type: mimeType });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = filename;
    document.body.appendChild(a);
    a.click();
    a.remove();
    URL.revokeObjectURL(url);
  }

  function getExportScope() {
    return ($('export-scope') && $('export-scope').value) || 'all';
  }

  function getExportTasks(scope = getExportScope()) {
    const today = todayStr();
    let list;
    if (scope === 'today') {
      list = state.tasks.filter(
        (t) =>
          (t.status === 'todo' && t.target_date === today) ||
          (t.status === 'done' && (t.target_date === today || isoToLocalDate(t.completed_at) === today))
      );
    } else if (scope === 'master') {
      list = state.tasks.filter((t) => t.status === 'todo');
    } else if (scope === 'done') {
      list = state.tasks.filter((t) => t.status === 'done');
    } else {
      list = [...state.tasks];
    }
    return list.sort((a, b) => {
      const ad = a.status === 'done' ? 1 : 0;
      const bd = b.status === 'done' ? 1 : 0;
      if (ad !== bd) return ad - bd;
      return a.priority - b.priority || (b.created_at || '').localeCompare(a.created_at || '');
    });
  }

  function updateExportCountNote() {
    const el = $('export-count-note');
    if (!el) return;
    const list = getExportTasks();
    el.textContent = `対象件数: ${list.length} 件`;
  }

  function openExportModal() {
    if ($('export-scope')) {
      $('export-scope').value =
        state.view === 'today' ? 'today' : state.view === 'master' ? 'master' : state.view === 'log' ? 'done' : 'all';
    }
    updateExportCountNote();
    $('export-modal').classList.remove('hidden');
  }

  function formatRepeat(t) {
    return Array.isArray(t.repeat_days) && t.repeat_days.length
      ? '毎' + t.repeat_days.map((d) => WEEKDAY_LABELS[d] || '').join('')
      : '';
  }

  function csvCell(v) {
    const s = String(v == null ? '' : v);
    return `"${s.replace(/"/g, '""')}"`;
  }

  function exportCsv() {
    const scope = getExportScope();
    const list = getExportTasks(scope);
    const header = ['状態', 'タイトル', 'メモ', '優先度', '重さ', '予定日', 'タグ', '毎週繰り返し', '作成日時', '完了日時'];
    const rows = list.map((t) => [
      t.status === 'done' ? '完了' : '未完了',
      t.title,
      typeof t.memo === 'string' ? t.memo : '',
      t.priority,
      t.weight,
      t.target_date || '',
      (t.tags || []).map((x) => `#${x}`).join(' '),
      formatRepeat(t),
      t.created_at ? `${isoToLocalDate(t.created_at)} ${isoToLocalTime(t.created_at)}` : '',
      t.completed_at ? `${isoToLocalDate(t.completed_at)} ${isoToLocalTime(t.completed_at)}` : '',
    ]);
    const csv = '\uFEFF' + [header, ...rows].map((r) => r.map(csvCell).join(',')).join('\r\n');
    downloadBlob(csv, `task98-${scope}-${todayStr()}.csv`, 'text/csv;charset=utf-8;');
    showToast(`CSV を出力しました (${list.length}件)`);
  }

  function exportExcel() {
    const scope = getExportScope();
    const list = getExportTasks(scope);
    const rowsHtml = list
      .map((t) => {
        const isDone = t.status === 'done';
        const strike = isDone ? ' style="text-decoration:line-through;color:#666;"' : '';
        const memoHtml = escapeHtml(typeof t.memo === 'string' ? t.memo : '').replace(/\r?\n/g, '<br/>');
        return `<tr>
          <td>${isDone ? '完了' : '未完了'}</td>
          <td${strike}>${escapeHtml(t.title)}</td>
          <td>${memoHtml}</td>
          <td>!${t.priority}</td>
          <td>w${t.weight}</td>
          <td>${escapeHtml(t.target_date || '')}</td>
          <td>${escapeHtml((t.tags || []).map((x) => '#' + x).join(' '))}</td>
          <td>${escapeHtml(formatRepeat(t))}</td>
          <td>${escapeHtml(t.created_at ? `${isoToLocalDate(t.created_at)} ${isoToLocalTime(t.created_at)}` : '')}</td>
          <td>${escapeHtml(t.completed_at ? `${isoToLocalDate(t.completed_at)} ${isoToLocalTime(t.completed_at)}` : '')}</td>
        </tr>`;
      })
      .join('');
    const html = `<!doctype html>
<html xmlns:o="urn:schemas-microsoft-com:office:office" xmlns:x="urn:schemas-microsoft-com:office:excel">
<head><meta charset="utf-8" /></head>
<body>
<table border="1" cellspacing="0" cellpadding="6" style="border-collapse:collapse;font-family:sans-serif;font-size:11pt;">
  <thead>
    <tr style="background:#0d1117;color:#ffffff;font-weight:bold;">
      <th>状態</th><th>タイトル</th><th>メモ</th><th>優先度</th><th>重さ</th><th>予定日</th><th>タグ</th><th>毎週繰り返し</th><th>作成日時</th><th>完了日時</th>
    </tr>
  </thead>
  <tbody>${rowsHtml}</tbody>
</table>
</body></html>`;
    downloadBlob('\uFEFF' + html, `task98-${scope}-${todayStr()}.xls`, 'application/vnd.ms-excel;charset=utf-8;');
    showToast(`Excel (.xls) を出力しました (${list.length}件)`);
  }

  function buildMarkdown(scope = getExportScope()) {
    const list = getExportTasks(scope);
    const titleMap = {
      all: 'TASK-98 全タスクリスト',
      today: `TASK-98 Today (${todayStr()})`,
      master: 'TASK-98 Master（未完了）',
      done: 'TASK-98 完了ログ',
    };
    const todos = list.filter((t) => t.status !== 'done');
    const dones = list.filter((t) => t.status === 'done');
    const fmt = (t) => {
      const box = t.status === 'done' ? '[x]' : '[ ]';
      const meta = [
        `!${t.priority}`,
        `w${t.weight}`,
        t.target_date ? t.target_date : '',
        formatRepeat(t),
        ...(t.tags || []).map((x) => `#${x}`),
        t.completed_at ? `完了:${isoToLocalDate(t.completed_at)} ${isoToLocalTime(t.completed_at)}` : '',
      ]
        .filter(Boolean)
        .join(' ');
      const line = `- ${box} ${t.title} _(${meta})_`;
      const memoText = typeof t.memo === 'string' ? t.memo.trim() : '';
      if (!memoText) return line;
      const memoLines = memoText.split(/\r?\n/).map((l) => `  > ${l}`);
      return [line, ...memoLines].join('\n');
    };
    const lines = [`# ${titleMap[scope] || 'TASK-98'}`, ''];
    if (todos.length) {
      lines.push(`## 未完了 (${todos.length}件)`, ...todos.map(fmt), '');
    }
    if (dones.length) {
      lines.push(`## 完了済み (${dones.length}件)`, ...dones.map(fmt), '');
    }
    if (!todos.length && !dones.length) {
      lines.push('_該当するタスクはありません。_', '');
    }
    return { text: lines.join('\n'), count: list.length };
  }

  function exportMarkdown() {
    const scope = getExportScope();
    const { text, count } = buildMarkdown(scope);
    downloadBlob(text, `task98-${scope}-${todayStr()}.md`, 'text/markdown;charset=utf-8;');
    showToast(`Markdown を出力しました (${count}件)`);
  }

  async function copyMarkdown() {
    const { text, count } = buildMarkdown();
    try {
      await navigator.clipboard.writeText(text);
      showToast(`Markdown をクリップボードにコピーしました (${count}件)`);
    } catch {
      exportMarkdown();
    }
  }

  function exportJson() {
    const scope = getExportScope();
    const list = scope === 'all' ? state.tasks : getExportTasks(scope);
    downloadBlob(
      JSON.stringify({ version: 1, tasks: list }, null, 2),
      `task98-${scope}-${todayStr()}.json`,
      'application/json'
    );
    showToast(`JSON をエクスポートしました (${list.length}件)`);
  }

  async function importJsonFile(file) {
    try {
      const text = await file.text();
      const parsed = JSON.parse(text);
      const items = Array.isArray(parsed) ? parsed : parsed.tasks;
      if (!Array.isArray(items)) {
        throw new Error('JSON形式が不正です');
      }
      if (!state.offlineMode && state.token) {
        const res = await apiFetch('/api/tasks/import', {
          method: 'POST',
          body: JSON.stringify({ tasks: items, mode: 'merge' }),
        });
        state.tasks = res.tasks || [];
      } else {
        const byId = new Map(state.tasks.map((t) => [t.id, t]));
        for (const t of items) {
          if (t && t.title) byId.set(t.id || uuid(), t);
        }
        state.tasks = Array.from(byId.values());
      }
      saveCache();
      render();
      showToast(`${items.length}件をインポートしました`);
    } catch (err) {
      showToast(`インポート失敗: ${err.message}`);
    }
  }

  // ---------- Weekly Recurring Tasks ----------

  function ensureRecurringToday() {
    const today = todayStr();
    const dow = new Date().getDay();
    const templates = state.tasks.filter(
      (t) => Array.isArray(t.repeat_days) && t.repeat_days.includes(dow)
    );
    const seen = new Set();
    let spawned = 0;

    for (const tpl of templates) {
      if (seen.has(tpl.title)) continue;
      seen.add(tpl.title);
      const instanceId = `rec-${tpl.id}-${today}`;
      // Skip if today's instance already exists (by deterministic id, target_date, or completed today).
      const existsToday = state.tasks.some(
        (x) =>
          x.id === instanceId ||
          (x.title === tpl.title &&
            (x.target_date === today ||
              (x.status === 'done' && isoToLocalDate(x.completed_at) === today)))
      );
      if (existsToday) continue;

      const now = new Date().toISOString();
      const instance = {
        id: instanceId,
        title: tpl.title,
        status: 'todo',
        target_date: today,
        priority: tpl.priority,
        weight: tpl.weight,
        tags: [...(tpl.tags || [])],
        repeat_days: [],
        memo: typeof tpl.memo === 'string' ? tpl.memo : '',
        sort_order: Number.isFinite(Number(tpl.sort_order)) ? Number(tpl.sort_order) : 0,
        created_at: now,
        completed_at: null,
        updated_at: now,
      };
      state.tasks.unshift(instance);
      pushUpsert(instance, { onlyIfAbsent: true });
      spawned++;
    }
    return spawned;
  }

  function detectWeeklyCandidates() {
    const buckets = new Map();
    const existingRepeat = new Set(
      state.tasks
        .filter((t) => Array.isArray(t.repeat_days) && t.repeat_days.length > 0)
        .map((t) => t.title)
    );
    for (const t of state.tasks) {
      if (t.status !== 'done' || !t.completed_at) continue;
      if (existingRepeat.has(t.title)) continue;
      const d = new Date(t.completed_at);
      if (Number.isNaN(d.getTime())) continue;
      const dow = d.getDay();
      const key = `${t.title}||${dow}`;
      const cur = buckets.get(key) || { title: t.title, dow, count: 0, weight: t.weight || 1 };
      cur.count += 1;
      buckets.set(key, cur);
    }
    return Array.from(buckets.values())
      .filter((x) => x.count >= 2)
      .sort((a, b) => b.count - a.count)
      .slice(0, 8);
  }

  function renderRepeatSuggestions() {
    const wrap = $('repeat-suggestions');
    const cands = detectWeeklyCandidates();
    if (!cands.length) {
      wrap.innerHTML =
        '<div class="muted small">まだ自動検出された毎週タスク候補はありません（タスク編集画面から曜日を手動で指定することもできます）。</div>';
      return;
    }
    wrap.innerHTML = cands
      .map(
        (c) => `
          <div class="tag-stat-row">
            <span>↻ 毎${WEEKDAY_LABELS[c.dow]}曜: ${escapeHtml(c.title)} <span class="muted small">(${c.count}回完了)</span></span>
            <button type="button" class="btn small primary" data-repeat-title="${escapeHtml(c.title)}" data-repeat-day="${c.dow}" data-repeat-weight="${c.weight}">定期登録</button>
          </div>`
      )
      .join('');
  }

  function registerWeeklyTask(title, dow, weight) {
    const now = new Date().toISOString();
    const todayDow = new Date().getDay();
    const tpl = {
      id: uuid(),
      title,
      status: 'todo',
      target_date: null,
      priority: 2,
      weight,
      tags: ['定期'],
      repeat_days: [dow],
      created_at: now,
      completed_at: null,
      updated_at: now,
    };
    state.tasks.unshift(tpl);
    pushUpsert(tpl);
    if (dow === todayDow) ensureRecurringToday();
    saveCache();
    render();
    showToast(`毎${WEEKDAY_LABELS[dow]}曜の定期タスクに登録しました: ${title}`);
  }

  // ---------- AI Assistant (OpenRouter via Worker Proxy) ----------

  async function callAi(messages, maxTokens = 1200) {
    if (state.offlineMode || !state.token) {
      throw new Error('AI機能を使うにはログインしてください');
    }
    const models = [AI_MODEL, AI_FALLBACK_MODEL];
    let lastErr = null;
    for (const model of models) {
      try {
        const res = await apiFetch('/api/chat', {
          method: 'POST',
          body: JSON.stringify({
            model,
            messages,
            stream: false,
            temperature: 0.4,
            max_tokens: maxTokens,
            reasoning: { enabled: false },
          }),
        });
        const txt = res && res.choices && res.choices[0] && res.choices[0].message && res.choices[0].message.content;
        if (txt && txt.trim()) return txt.trim();
      } catch (err) {
        lastErr = err;
      }
    }
    throw lastErr || new Error('AI応答の取得に失敗しました');
  }

  function parseJsonLoose(raw) {
    const stripped = String(raw || '')
      .replace(/^```(?:json)?\s*/i, '')
      .replace(/\s*```$/i, '')
      .trim();
    const objM = stripped.match(/\{[\s\S]*\}/);
    const arrM = stripped.match(/\[[\s\S]*\]/);
    const cand = objM && (!arrM || objM.index <= arrM.index) ? objM[0] : arrM ? arrM[0] : stripped;
    return JSON.parse(cand);
  }

  // 1) Daily Plan (g)
  async function runAiPlan() {
    const today = todayStr();
    const pool = state.tasks.filter((t) => t.status === 'todo' && t.target_date !== today);
    if (!pool.length) {
      return showToast('Master や期限超過の候補タスクがありません');
    }
    const recentDone = state.tasks.filter((t) => {
      if (t.status !== 'done' || !t.completed_at) return false;
      const d = isoToLocalDate(t.completed_at);
      return d && d >= dateStrDaysAgo(6);
    });
    const avgWeight = Math.max(
      3,
      Math.round(recentDone.reduce((a, b) => a + (b.weight || 1), 0) / 7)
    );
    $('ai-plan-summary').textContent = 'AIが今日のキャパと優先度から候補を選んでいます...';
    $('ai-plan-list').innerHTML = '';
    $('ai-plan-modal').classList.remove('hidden');

    const candidateText = pool
      .slice(0, 40)
      .map((t) => `- id:${t.id} | ${t.title} | !${t.priority} w${t.weight} ${t.target_date || '待機'}`)
      .join('\n');

    try {
      const raw = await callAi([
        { role: 'system', content: 'You output only valid JSON objects for Japanese task planning.' },
        {
          role: 'user',
          content: `直近7日の平均消化ポイント: ${avgWeight}pt/日\n未完了候補タスク:\n${candidateText}\n\n今日のキャパに収まるおすすめ3〜5件を選び、JSONで返してください:\n{"summary":"ひとこと","items":[{"id":"タスクid","reason":"短い理由"}]}`,
        },
      ]);
      const data = parseJsonLoose(raw);
      const validIds = new Set(pool.map((t) => t.id));
      state.aiPlanItems = (Array.isArray(data.items) ? data.items : []).filter((it) => validIds.has(it.id));
      $('ai-plan-summary').textContent = data.summary || `おすすめ ${state.aiPlanItems.length}件（目安 ${avgWeight}pt/日）`;
      $('ai-plan-list').innerHTML = state.aiPlanItems.length
        ? state.aiPlanItems
            .map((it) => {
              const t = pool.find((x) => x.id === it.id);
              return `
                <label class="ai-check-item">
                  <input type="checkbox" checked data-plan-id="${escapeHtml(it.id)}" />
                  <div class="ai-check-body">
                    <div>${escapeHtml(t ? t.title : it.id)} <span class="muted small">!${t ? t.priority : 2} w${t ? t.weight : 1}</span></div>
                    <div class="ai-check-reason">${escapeHtml(it.reason || '')}</div>
                  </div>
                </label>`;
            })
            .join('')
        : '<div class="muted small">適切な提案が見つかりませんでした。</div>';
    } catch (err) {
      $('ai-plan-summary').textContent = `エラー: ${err.message}`;
    }
  }

  function applyAiPlan() {
    const today = todayStr();
    const ids = Array.from(document.querySelectorAll('#ai-plan-list input:checked')).map((el) => el.dataset.planId);
    let count = 0;
    for (const id of ids) {
      const t = state.tasks.find((x) => x.id === id);
      if (t) {
        t.target_date = today;
        t.updated_at = new Date().toISOString();
        pushPatch(t.id, { target_date: today });
        count++;
      }
    }
    saveCache();
    $('ai-plan-modal').classList.add('hidden');
    render();
    if (count) showToast(`${count}件をTodayへ追加しました`);
  }

  // 2) Breakdown (b)
  async function runAiBreakdown() {
    const t = state.tasks.find((x) => x.id === state.selectedId);
    if (!t) return showToast('分解するタスクを選択してください');
    $('ai-breakdown-target').textContent = `対象: 「${t.title}」を分解中...`;
    $('ai-breakdown-list').innerHTML = '';
    $('ai-breakdown-modal').classList.remove('hidden');

    try {
      const raw = await callAi([
        { role: 'system', content: 'You output only valid JSON arrays of concise Japanese subtasks.' },
        {
          role: 'user',
          content: `次のタスクを15〜30分で終わる具体的な小タスク 3〜6件 に分解してください。\nタスク: ${t.title}\nJSON配列のみで返してください:\n[{"title":"サブタスク名","weight":1}]`,
        },
      ]);
      const arr = parseJsonLoose(raw);
      state.aiBreakdownItems = (Array.isArray(arr) ? arr : []).filter((x) => x && x.title);
      $('ai-breakdown-target').textContent = `対象: 「${t.title}」（チェックした項目を追加します）`;
      $('ai-breakdown-list').innerHTML = state.aiBreakdownItems
        .map(
          (it, idx) => `
            <label class="ai-check-item">
              <input type="checkbox" checked data-bd-idx="${idx}" />
              <div class="ai-check-body">${escapeHtml(it.title)} <span class="muted small">w${it.weight || 1}</span></div>
            </label>`
        )
        .join('');
    } catch (err) {
      $('ai-breakdown-target').textContent = `エラー: ${err.message}`;
    }
  }

  function applyAiBreakdown() {
    const parent = state.tasks.find((x) => x.id === state.selectedId);
    const idxs = Array.from(document.querySelectorAll('#ai-breakdown-list input:checked')).map((el) =>
      Number(el.dataset.bdIdx)
    );
    const now = new Date().toISOString();
    let count = 0;
    for (const i of idxs) {
      const it = state.aiBreakdownItems[i];
      if (!it) continue;
      const task = {
        id: uuid(),
        title: String(it.title).trim(),
        status: 'todo',
        target_date: parent ? parent.target_date : state.view === 'today' ? todayStr() : null,
        priority: parent ? parent.priority : 2,
        weight: it.weight === 2 || it.weight === 3 ? it.weight : 1,
        tags: parent ? [...(parent.tags || [])] : [],
        repeat_days: [],
        created_at: now,
        completed_at: null,
        updated_at: now,
      };
      state.tasks.unshift(task);
      pushUpsert(task);
      count++;
    }
    saveCache();
    $('ai-breakdown-modal').classList.add('hidden');
    render();
    if (count) showToast(`サブタスク ${count}件を追加しました`);
  }

  // 3) Extract from messy notes (i)
  function openAiExtract() {
    $('ai-extract-list').innerHTML = '';
    $('ai-extract-apply-row').classList.add('hidden');
    $('ai-extract-modal').classList.remove('hidden');
    setTimeout(() => $('ai-extract-input').focus(), 20);
  }

  async function runAiExtract() {
    const memo = $('ai-extract-input').value.trim();
    if (!memo) return;
    $('ai-extract-list').innerHTML = '<div class="muted small">AIがタスクを抽出中...</div>';
    $('ai-extract-apply-row').classList.add('hidden');

    try {
      const raw = await callAi([
        { role: 'system', content: 'You output only valid JSON arrays of extracted Japanese tasks.' },
        {
          role: 'user',
          content: `今日の日付: ${todayStr()}\n以下のメモからやるべきタスクを抽出してください。\nメモ:\n${memo}\n\nJSON配列のみで返してください:\n[{"title":"タスク名","tags":["タグ"],"priority":2,"weight":1,"target_date":"YYYY-MM-DD または null"}]`,
        },
      ]);
      const arr = parseJsonLoose(raw);
      state.aiExtractItems = (Array.isArray(arr) ? arr : []).filter((x) => x && x.title);
      if (!state.aiExtractItems.length) {
        $('ai-extract-list').innerHTML = '<div class="muted small">タスクが見つかりませんでした。</div>';
        return;
      }
      $('ai-extract-list').innerHTML = state.aiExtractItems
        .map(
          (it, idx) => `
            <label class="ai-check-item">
              <input type="checkbox" checked data-ex-idx="${idx}" />
              <div class="ai-check-body">
                <div>${escapeHtml(it.title)}</div>
                <div class="ai-check-reason">!${it.priority || 2} w${it.weight || 1} ${it.target_date || '待機'} ${(it.tags || []).map((x) => '#' + x).join(' ')}</div>
              </div>
            </label>`
        )
        .join('');
      $('ai-extract-apply-row').classList.remove('hidden');
    } catch (err) {
      $('ai-extract-list').innerHTML = `<div class="error-text">エラー: ${escapeHtml(err.message)}</div>`;
    }
  }

  function applyAiExtract() {
    const idxs = Array.from(document.querySelectorAll('#ai-extract-list input:checked')).map((el) =>
      Number(el.dataset.exIdx)
    );
    const now = new Date().toISOString();
    let count = 0;
    for (const i of idxs) {
      const it = state.aiExtractItems[i];
      if (!it) continue;
      const task = {
        id: uuid(),
        title: String(it.title).trim(),
        status: 'todo',
        target_date: /^\d{4}-\d{2}-\d{2}$/.test(String(it.target_date || ''))
          ? String(it.target_date)
          : state.view === 'today'
          ? todayStr()
          : null,
        priority: it.priority === 1 || it.priority === 3 ? it.priority : 2,
        weight: it.weight === 2 || it.weight === 3 ? it.weight : 1,
        tags: Array.isArray(it.tags) ? it.tags.map((s) => String(s).replace(/^#/, '').trim()).filter(Boolean) : [],
        repeat_days: [],
        created_at: now,
        completed_at: null,
        updated_at: now,
      };
      state.tasks.unshift(task);
      pushUpsert(task);
      count++;
    }
    saveCache();
    $('ai-extract-input').value = '';
    $('ai-extract-modal').classList.add('hidden');
    render();
    if (count) showToast(`${count}件のタスクを登録しました`);
  }

  // 4) Weekly / Period Review Report
  async function runAiReview() {
    const out = $('ai-review-output');
    const since = dateStrDaysAgo(state.statsDays - 1);
    const done = state.tasks.filter((t) => {
      if (t.status !== 'done' || !t.completed_at) return false;
      const d = isoToLocalDate(t.completed_at);
      return d && d >= since;
    });
    if (!done.length) {
      out.textContent = 'この期間の完了タスクがないため、レポートを生成できません。';
      return;
    }
    out.textContent = 'AIがふりかえりレポートを作成中...';
    const summary = done
      .slice(0, 80)
      .map((t) => `- ${isoToLocalDate(t.completed_at)} | ${t.title} (w${t.weight}, ${(t.tags || []).join(',')})`)
      .join('\n');
    try {
      const text = await callAi([
        { role: 'system', content: '簡潔で前向きな日本語の振り返りコーチです。マークダウン記号は使わず、3〜6行で返してください。' },
        {
          role: 'user',
          content: `直近${state.statsDays}日間の完了タスク（${done.length}件）:\n${summary}\n\n「良かった点」「傾向・詰まりやすい点」「来週の軽い改善案1つ」を短くまとめてください。`,
        },
      ], 600);
      out.textContent = text;
    } catch (err) {
      out.textContent = `エラー: ${err.message}`;
    }
  }

  // 5) Opt-in Live Autocomplete (tags / priority / weight)
  function scheduleAiSuggest() {
    clearTimeout(state.aiSuggestTimer);
    if (!state.aiSuggestEnabled || state.offlineMode || !state.token) return;
    const raw = $('add-input').value.trim();
    if (raw.length < 4 || /#[0-9A-Za-z_\-\u3040-\u9fff]+|![123]|[wW][123]/.test(raw)) {
      $('ai-suggest-bar').classList.add('hidden');
      return;
    }
    state.aiSuggestTimer = setTimeout(async () => {
      try {
        const knownTags = getAllTodoTags().slice(0, 12).join(', ');
        const rawRes = await callAi([
          { role: 'system', content: 'Output only JSON: {"tags":[],"priority":2,"weight":1}' },
          {
            role: 'user',
            content: `タスク名: ${raw}\n既存タグ候補: ${knownTags || 'なし'}\n適切なタグ(最大2個)・優先度(1-3)・重さ(1-3)をJSONで推定してください。`,
          },
        ], 120);
        const data = parseJsonLoose(rawRes);
        if ($('add-input').value.trim() !== raw) return;
        const tags = Array.isArray(data.tags) ? data.tags.slice(0, 2).map((s) => String(s).replace(/^#/, '').trim()).filter(Boolean) : [];
        const p = data.priority === 1 || data.priority === 3 ? data.priority : 2;
        const w = data.weight === 2 || data.weight === 3 ? data.weight : 1;
        state.aiSuggestResult = { tags, priority: p, weight: w };
        const label = [...tags.map((x) => `#${x}`), `!${p}`, `w${w}`].join(' ');
        $('ai-suggest-text').textContent = `✦ 補完候補: ${label}`;
        $('ai-suggest-bar').classList.remove('hidden');
      } catch {
        // stay silent on autocomplete errors
      }
    }, 850);
  }

  function applyAiSuggest() {
    if (!state.aiSuggestResult) return;
    const input = $('add-input');
    const s = state.aiSuggestResult;
    const suffix = [...s.tags.map((x) => `#${x}`), `!${s.priority}`, `w${s.weight}`].join(' ');
    input.value = `${input.value.trim()} ${suffix}`.trim();
    state.aiSuggestResult = null;
    $('ai-suggest-bar').classList.add('hidden');
    input.focus();
  }

  // ---------- Event Bindings ----------

  function setView(v) {
    state.view = v;
    if (v === 'today') {
      const spawned = ensureRecurringToday();
      if (spawned > 0) {
        saveCache();
        showToast(`定期タスク ${spawned}件を今日のリストに追加しました`);
      }
    }
    render();
  }

  function moveSelection(delta) {
    const list = getVisibleListTasks();
    if (!list.length) return;
    let idx = list.findIndex((t) => t.id === state.selectedId);
    if (idx === -1) idx = 0;
    else idx = (idx + delta + list.length) % list.length;
    state.selectedId = list[idx].id;
    renderTaskList();
    const el = document.querySelector(`.task-row[data-id="${CSS.escape(state.selectedId)}"]`);
    if (el) el.scrollIntoView({ block: 'nearest' });
  }

  async function pushReorder(orders) {
    if (state.offlineMode || !state.token || !orders.length) return;
    setSyncBadge('syncing', '保存中…');
    try {
      await apiFetch('/api/tasks/reorder', {
        method: 'POST',
        body: JSON.stringify({ orders }),
      });
      setSyncBadge('ok', 'D1同期済');
    } catch {
      setSyncBadge('err', '未同期');
    }
  }

  function applyTodoOrder(orderedIds) {
    const now = new Date().toISOString();
    const orders = [];
    orderedIds.forEach((id, idx) => {
      const t = state.tasks.find((x) => x.id === id);
      if (t) {
        t.sort_order = (idx + 1) * 10;
        t.updated_at = now;
        orders.push({ id: t.id, sort_order: t.sort_order });
      }
    });
    saveCache();
    renderTaskList();
    pushReorder(orders);
  }

  function moveTaskOrder(id, delta) {
    const todos = getVisibleListTasks().filter((t) => t.status === 'todo');
    const idx = todos.findIndex((t) => t.id === id);
    if (idx === -1) return;
    const nextIdx = idx + delta;
    if (nextIdx < 0 || nextIdx >= todos.length) return;
    const ids = todos.map((t) => t.id);
    const [moved] = ids.splice(idx, 1);
    ids.splice(nextIdx, 0, moved);
    state.selectedId = id;
    applyTodoOrder(ids);
    const el = document.querySelector(`.task-row[data-id="${CSS.escape(id)}"]`);
    if (el) el.scrollIntoView({ block: 'nearest' });
  }

  function sortByPriority() {
    const todos = getVisibleListTasks().filter((t) => t.status === 'todo');
    if (todos.length < 2) return;
    const sorted = [...todos].sort(
      (a, b) =>
        a.priority - b.priority ||
        b.weight - a.weight ||
        (b.created_at || '').localeCompare(a.created_at || '')
    );
    applyTodoOrder(sorted.map((t) => t.id));
    showToast('優先度順に整列しました');
  }

  function bindDragReorder() {
    const wrap = $('task-list');
    let draggingId = null;
    let dropTargetId = null;
    let dropAfter = false;

    const clearMarkers = () => {
      wrap.querySelectorAll('.task-row').forEach((row) => {
        row.classList.remove('dragging', 'drag-over-top', 'drag-over-bottom');
      });
    };

    wrap.addEventListener('pointerdown', (e) => {
      const handle = e.target.closest('.drag-handle[data-action="drag"]');
      if (!handle) return;
      const row = handle.closest('.task-row');
      if (!row || row.classList.contains('done')) return;
      e.preventDefault();
      draggingId = row.dataset.id;
      dropTargetId = null;
      row.classList.add('dragging');
      handle.setPointerCapture(e.pointerId);
    });

    wrap.addEventListener('pointermove', (e) => {
      if (!draggingId) return;
      e.preventDefault();
      const el = document.elementFromPoint(e.clientX, e.clientY);
      const targetRow = el && el.closest ? el.closest('.task-row:not(.done)') : null;
      wrap.querySelectorAll('.drag-over-top, .drag-over-bottom').forEach((r) => {
        r.classList.remove('drag-over-top', 'drag-over-bottom');
      });
      if (!targetRow || targetRow.dataset.id === draggingId) {
        dropTargetId = null;
        return;
      }
      const rect = targetRow.getBoundingClientRect();
      dropAfter = e.clientY > rect.top + rect.height / 2;
      dropTargetId = targetRow.dataset.id;
      targetRow.classList.add(dropAfter ? 'drag-over-bottom' : 'drag-over-top');
    });

    const finishDrag = () => {
      if (!draggingId) return;
      const srcId = draggingId;
      const dstId = dropTargetId;
      const after = dropAfter;
      draggingId = null;
      dropTargetId = null;
      clearMarkers();
      if (!dstId || srcId === dstId) return;
      const todos = getVisibleListTasks().filter((t) => t.status === 'todo');
      const ids = todos.map((t) => t.id);
      const fromIdx = ids.indexOf(srcId);
      if (fromIdx === -1) return;
      ids.splice(fromIdx, 1);
      let toIdx = ids.indexOf(dstId);
      if (toIdx === -1) return;
      if (after) toIdx += 1;
      ids.splice(toIdx, 0, srcId);
      state.selectedId = srcId;
      applyTodoOrder(ids);
    };

    wrap.addEventListener('pointerup', finishDrag);
    wrap.addEventListener('pointercancel', finishDrag);
  }

  function bindEvents() {
    // View tabs (desktop + mobile)
    document.querySelectorAll('[data-view]').forEach((btn) => {
      btn.addEventListener('click', () => setView(btn.dataset.view));
    });

    // Quick add continuous input
    $('add-form').addEventListener('submit', (e) => {
      e.preventDefault();
      const input = $('add-input');
      if (addTaskFromInput(input.value)) {
        input.value = '';
        input.focus();
      }
    });

    // Task list clicks
    $('task-list').addEventListener('click', (e) => {
      const row = e.target.closest('.task-row');
      if (!row) return;
      const id = row.dataset.id;
      state.selectedId = id;
      const btn = e.target.closest('[data-action]');
      const action = btn ? btn.dataset.action : '';
      if (action === 'done') return toggleDone(id);
      if (action === 'today') return toggleToday(id);
      if (action === 'prio') {
        const t = state.tasks.find((x) => x.id === id);
        if (t) setPriority(id, t.priority >= 3 ? 1 : t.priority + 1);
        return;
      }
      if (action === 'weight') return cycleWeight(id);
      if (action === 'del') return deleteTask(id);
      if (action === 'edit') return openEditModal(id);
      renderTaskList();
    });

    // Master filters
    $('filter-waiting').addEventListener('change', (e) => {
      state.filterWaiting = e.target.checked;
      renderTaskList();
    });
    $('tag-filter-chips').addEventListener('click', (e) => {
      const btn = e.target.closest('[data-tag]');
      if (!btn) return;
      const tag = btn.dataset.tag;
      state.filterTag = state.filterTag === tag ? null : tag;
      renderTaskList();
    });

    // Overdue banner & modal
    $('btn-overdue-carry').addEventListener('click', () => bulkOverdue('carry'));
    $('btn-overdue-return').addEventListener('click', () => bulkOverdue('return'));
    $('btn-overdue-modal').addEventListener('click', openOverdueModal);
    $('overdue-modal-carry').addEventListener('click', () => bulkOverdue('carry'));
    $('overdue-modal-return').addEventListener('click', () => bulkOverdue('return'));
    $('overdue-modal-close').addEventListener('click', closeOverdueModal);

    // Edit modal
    $('edit-form').addEventListener('submit', (e) => {
      e.preventDefault();
      const t = state.tasks.find((x) => x.id === state.editingId);
      if (!t) return closeEditModal();
      const prev = { ...t, tags: [...(t.tags || [])] };
      const title = $('edit-title-input').value.trim();
      if (!title) return;
      const memo = $('edit-memo-input').value;
      const tags = $('edit-tags-input')
        .value.replace(/[,、\u3000]/g, ' ')
        .split(/\s+/)
        .map((s) => s.trim().replace(/^#/, ''))
        .filter(Boolean);
      const priority = Number($('edit-priority').value) || 2;
      const weight = Number($('edit-weight').value) || 1;
      const target_date = $('edit-date').value || null;
      const repeat_days = Array.from(
        document.querySelectorAll('#edit-repeat-days input[type="checkbox"]:checked')
      ).map((cb) => Number(cb.value));
      t.title = title;
      t.memo = memo;
      t.tags = Array.from(new Set(tags));
      t.priority = priority;
      t.weight = weight;
      t.target_date = target_date;
      t.repeat_days = repeat_days;
      t.updated_at = new Date().toISOString();
      state.undoStack.push({ type: 'update', prev });
      saveCache();
      closeEditModal();
      render();
      pushPatch(t.id, { title: t.title, memo, tags: t.tags, priority, weight, target_date, repeat_days });
    });
    $('edit-cancel').addEventListener('click', closeEditModal);

    // Log / Stats controls
    document.querySelectorAll('.seg-btn').forEach((btn) => {
      btn.addEventListener('click', () => {
        state.statsDays = Number(btn.dataset.days);
        state.statsDateFilter = null;
        renderLog();
      });
    });
    $('bar-chart').addEventListener('click', (e) => {
      const col = e.target.closest('.bar-col');
      if (!col) return;
      const d = col.dataset.date;
      state.statsDateFilter = state.statsDateFilter === d ? null : d;
      renderLog();
    });
    $('timeline-clear-date').addEventListener('click', () => {
      state.statsDateFilter = null;
      renderLog();
    });

    // Top bar actions
    $('btn-sync').addEventListener('click', () => syncFromCloud(true));
    $('btn-export').addEventListener('click', openExportModal);
    $('export-scope').addEventListener('change', updateExportCountNote);
    $('exp-excel').addEventListener('click', exportExcel);
    $('exp-csv').addEventListener('click', exportCsv);
    $('exp-md').addEventListener('click', exportMarkdown);
    $('exp-md-copy').addEventListener('click', copyMarkdown);
    $('exp-json').addEventListener('click', exportJson);
    $('export-close').addEventListener('click', () => $('export-modal').classList.add('hidden'));
    $('btn-import').addEventListener('click', () => $('import-file').click());
    $('import-file').addEventListener('change', (e) => {
      const file = e.target.files && e.target.files[0];
      if (file) importJsonFile(file);
      e.target.value = '';
    });
    $('btn-help').addEventListener('click', () => $('help-modal').classList.remove('hidden'));
    $('help-close').addEventListener('click', () => $('help-modal').classList.add('hidden'));
    $('toast-undo').addEventListener('click', undoLast);

    // Login form
    $('login-form').addEventListener('submit', async (e) => {
      e.preventDefault();
      const tok = $('login-token').value.trim();
      if (!tok) return;
      state.token = tok;
      state.offlineMode = false;
      try {
        await apiFetch('/api/auth', { method: 'GET' });
        localStorage.setItem(LS_TOKEN_KEY, tok);
        closeLoginOverlay();
        await syncFromCloud(true);
      } catch (err) {
        const el = $('login-error');
        el.textContent = err.message;
        el.classList.remove('hidden');
      }
    });
    $('login-offline-btn').addEventListener('click', () => {
      state.offlineMode = true;
      closeLoginOverlay();
      setSyncBadge('offline', 'ローカル');
      render();
    });

    // AI toolbar & modals
    $('btn-ai-plan').addEventListener('click', runAiPlan);
    $('ai-plan-apply').addEventListener('click', applyAiPlan);
    $('ai-plan-close').addEventListener('click', () => $('ai-plan-modal').classList.add('hidden'));

    $('btn-ai-breakdown').addEventListener('click', runAiBreakdown);
    $('ai-breakdown-apply').addEventListener('click', applyAiBreakdown);
    $('ai-breakdown-close').addEventListener('click', () => $('ai-breakdown-modal').classList.add('hidden'));

    bindDragReorder();
    $('btn-sort-priority').addEventListener('click', sortByPriority);
    $('btn-ai-extract').addEventListener('click', openAiExtract);
    $('ai-extract-run').addEventListener('click', runAiExtract);
    $('ai-extract-apply').addEventListener('click', applyAiExtract);
    $('ai-extract-close').addEventListener('click', () => $('ai-extract-modal').classList.add('hidden'));

    $('btn-ai-review').addEventListener('click', runAiReview);

    $('toggle-ai-suggest').addEventListener('change', (e) => {
      state.aiSuggestEnabled = e.target.checked;
      localStorage.setItem(LS_AI_SUGGEST_KEY, state.aiSuggestEnabled ? '1' : '0');
      if (!state.aiSuggestEnabled) $('ai-suggest-bar').classList.add('hidden');
    });
    $('add-input').addEventListener('input', () => scheduleAiSuggest());
    $('ai-suggest-apply').addEventListener('click', applyAiSuggest);
    $('ai-suggest-dismiss').addEventListener('click', () => {
      state.aiSuggestResult = null;
      $('ai-suggest-bar').classList.add('hidden');
    });

    $('repeat-suggestions').addEventListener('click', (e) => {
      const btn = e.target.closest('[data-repeat-title]');
      if (!btn) return;
      registerWeeklyTask(
        btn.dataset.repeatTitle,
        Number(btn.dataset.repeatDay),
        Number(btn.dataset.repeatWeight) || 1
      );
    });

    // PC Keyboard shortcuts
    document.addEventListener('keydown', (e) => {
      if (e.key === 'F1') { e.preventDefault(); window.location.href = '../?screen=help'; return; }
      if (e.key === 'F2') { e.preventDefault(); window.location.href = '../?screen=chat'; return; }
      if (e.key === 'F3') { e.preventDefault(); window.location.href = '../?screen=bbs'; return; }
      if (e.key === 'F4') { e.preventDefault(); window.location.href = '../?screen=settings'; return; }
      if (e.key === 'F5') { e.preventDefault(); window.location.href = '../?screen=games'; return; }

      const tag = (document.activeElement && document.activeElement.tagName) || '';
      const isInputFocused = tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT';

      if (e.key === 'Escape') {
        if (!$('edit-modal').classList.contains('hidden')) return closeEditModal();
        if (!$('overdue-modal').classList.contains('hidden')) return closeOverdueModal();
        if (!$('help-modal').classList.contains('hidden')) return $('help-modal').classList.add('hidden');
        if (!$('ai-plan-modal').classList.contains('hidden')) return $('ai-plan-modal').classList.add('hidden');
        if (!$('ai-breakdown-modal').classList.contains('hidden')) return $('ai-breakdown-modal').classList.add('hidden');
        if (!$('ai-extract-modal').classList.contains('hidden')) return $('ai-extract-modal').classList.add('hidden');
        if (!$('export-modal').classList.contains('hidden')) return $('export-modal').classList.add('hidden');
        if (isInputFocused) {
          document.activeElement.blur();
        }
        return;
      }

      if (anyModalOpen() || isInputFocused) return;

      if (e.key === 'Tab') {
        e.preventDefault();
        const order = ['today', 'master', 'log'];
        const next = order[(order.indexOf(state.view) + 1) % order.length];
        return setView(next);
      }
      if (e.key === '?') {
        e.preventDefault();
        return $('help-modal').classList.remove('hidden');
      }
      if (e.key === 'v' || e.key === 'V') {
        e.preventDefault();
        return toggleTheme();
      }
      if (e.key === 'z' || e.key === 'Z') {
        e.preventDefault();
        return undoLast();
      }
      if (e.key === 'r' || e.key === 'R') {
        e.preventDefault();
        return openOverdueModal();
      }
      if (e.key === 'g' || e.key === 'G') {
        e.preventDefault();
        return runAiPlan();
      }
      if (e.key === 'i' || e.key === 'I') {
        e.preventDefault();
        return openAiExtract();
      }
      if (e.key === 'n' || e.key === 'a') {
        if (state.view === 'log') setView('today');
        e.preventDefault();
        return $('add-input').focus();
      }

      if (state.view === 'log') return;

      if (e.key === 'J' || (e.shiftKey && e.key === 'ArrowDown')) {
        e.preventDefault();
        return state.selectedId && moveTaskOrder(state.selectedId, 1);
      }
      if (e.key === 'K' || (e.shiftKey && e.key === 'ArrowUp')) {
        e.preventDefault();
        return state.selectedId && moveTaskOrder(state.selectedId, -1);
      }
      if (e.key === 'j' || e.key === 'ArrowDown') {
        e.preventDefault();
        return moveSelection(1);
      }
      if (e.key === 'k' || e.key === 'ArrowUp') {
        e.preventDefault();
        return moveSelection(-1);
      }
      if (!state.selectedId) return;

      if (e.key === 'b' || e.key === 'B') {
        e.preventDefault();
        return runAiBreakdown();
      }
      if (e.key === ' ' || e.key === 'x') {
        e.preventDefault();
        return toggleDone(state.selectedId);
      }
      if (e.key === 't') {
        e.preventDefault();
        return toggleToday(state.selectedId);
      }
      if (e.key === '1' || e.key === '2' || e.key === '3') {
        e.preventDefault();
        return setPriority(state.selectedId, Number(e.key));
      }
      if (e.key === 'w') {
        e.preventDefault();
        return cycleWeight(state.selectedId);
      }
      if (e.key === 'e') {
        e.preventDefault();
        return openEditModal(state.selectedId);
      }
      if (e.key === 'd' || e.key === 'Backspace') {
        e.preventDefault();
        return deleteTask(state.selectedId);
      }
    });
    const themeBtn = $('btn-theme');
    if (themeBtn) themeBtn.addEventListener('click', toggleTheme);
  }

  const LS_THEME_KEY = 'ui98_theme';
  function applyTheme(theme) {
    const mode = theme === 'modern' ? 'modern' : 'pc98';
    document.body.classList.toggle('theme-pc98', mode === 'pc98');
    const btn = $('btn-theme');
    if (btn) btn.textContent = mode === 'pc98' ? 'PC98' : 'STD';
    try { localStorage.setItem(LS_THEME_KEY, mode); } catch {}
  }

  function toggleTheme() {
    const next = document.body.classList.contains('theme-pc98') ? 'modern' : 'pc98';
    applyTheme(next);
    showToast(next === 'pc98' ? 'テーマ: PC-98 モード' : 'テーマ: モダン表示');
  }

  // ---------- Init ----------

  async function init() {
    if ('serviceWorker' in navigator) {
      navigator.serviceWorker.register('./sw.js').catch(() => {});
    }
    applyTheme(localStorage.getItem(LS_THEME_KEY) || 'pc98');
    state.proxyUrl = (localStorage.getItem(LS_PROXY_KEY) || DEFAULT_PROXY_URL).trim();
    state.token = (localStorage.getItem(LS_TOKEN_KEY) || '').trim();
    state.aiSuggestEnabled = localStorage.getItem(LS_AI_SUGGEST_KEY) === '1';
    $('toggle-ai-suggest').checked = state.aiSuggestEnabled;
    loadCache();
    bindEvents();
    render();

    if (state.token) {
      await syncFromCloud(false);
    } else {
      ensureRecurringToday();
      render();
      openLoginOverlay();
    }
  }

  init();
})();
