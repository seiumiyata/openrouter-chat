(() => {
  'use strict';

  const DEFAULT_PROXY_URL = 'https://openrouter-chat-proxy.00reiwa.workers.dev';
  const LS_TASKS_KEY = 'task98_tasks_cache_v1';
  const LS_PROXY_KEY = 'openrouter_proxy_url';
  const LS_TOKEN_KEY = 'openrouter_proxy_token';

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
      saveCache();
      setSyncBadge('ok', 'D1同期済');
      render();
      if (showMsg) showToast(`クラウド同期完了 (${state.tasks.length}件)`);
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

  async function pushUpsert(task) {
    if (state.offlineMode || !state.token) return;
    setSyncBadge('syncing', '保存中…');
    try {
      await apiFetch('/api/tasks', {
        method: 'POST',
        body: JSON.stringify(task),
      });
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
      list = state.tasks.filter((t) => t.status === 'todo' && t.target_date === today);
    } else {
      list = state.tasks.filter((t) => t.status === 'todo');
      if (state.filterWaiting) {
        list = list.filter((t) => !t.target_date);
      }
      if (state.filterTag) {
        list = list.filter((t) => (t.tags || []).includes(state.filterTag));
      }
    }
    return list.sort(
      (a, b) =>
        a.priority - b.priority ||
        b.weight - a.weight ||
        (b.created_at || '').localeCompare(a.created_at || '')
    );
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
    const task = {
      id: uuid(),
      title: parsed.title,
      status: 'todo',
      target_date: state.view === 'today' ? todayStr() : null,
      priority: parsed.priority,
      weight: parsed.weight,
      tags: parsed.tags,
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
    wrap.innerHTML = list
      .map((t) => {
        const sel = t.id === state.selectedId ? 'selected' : '';
        const isToday = t.target_date === today;
        const isOver = t.target_date && t.target_date < today;
        const pLabel = `!${t.priority}`;
        const wLabel = `w${t.weight}`;
        const tagsHtml = (t.tags || [])
          .map((tag) => `<span class="pill tag">#${escapeHtml(tag)}</span>`)
          .join('');
        const dateHtml = isOver
          ? `<span class="pill overdue">${escapeHtml(t.target_date)} 期限超過</span>`
          : isToday && isMaster
          ? `<span class="pill today">Today</span>`
          : t.target_date && isMaster
          ? `<span class="pill">${escapeHtml(t.target_date)}</span>`
          : '';
        return `
          <div class="task-row ${sel} ${isOver ? 'overdue' : ''}" data-id="${escapeHtml(t.id)}" role="listitem">
            <button type="button" class="check-btn" data-action="done" title="完了 (Space / x)" aria-label="完了">✓</button>
            <div class="task-body" data-action="edit">
              <div class="task-title">${escapeHtml(t.title)}</div>
              <div class="task-meta">${dateHtml}${tagsHtml}</div>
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
    $('edit-tags-input').value = (t.tags || []).join(' ');
    $('edit-priority').value = String(t.priority);
    $('edit-weight').value = String(t.weight);
    $('edit-date').value = t.target_date || '';
    $('edit-modal').classList.remove('hidden');
    setTimeout(() => $('edit-title-input').focus(), 20);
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
      !$('help-modal').classList.contains('hidden')
    );
  }

  // ---------- Export / Import ----------

  function exportJson() {
    const blob = new Blob([JSON.stringify({ version: 1, tasks: state.tasks }, null, 2)], {
      type: 'application/json',
    });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `task98-backup-${todayStr()}.json`;
    document.body.appendChild(a);
    a.click();
    a.remove();
    URL.revokeObjectURL(url);
    showToast('JSONをエクスポートしました');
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

  // ---------- Event Bindings ----------

  function setView(v) {
    state.view = v;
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
      const tags = $('edit-tags-input')
        .value.replace(/[,、\u3000]/g, ' ')
        .split(/\s+/)
        .map((s) => s.trim().replace(/^#/, ''))
        .filter(Boolean);
      const priority = Number($('edit-priority').value) || 2;
      const weight = Number($('edit-weight').value) || 1;
      const target_date = $('edit-date').value || null;
      t.title = title;
      t.tags = Array.from(new Set(tags));
      t.priority = priority;
      t.weight = weight;
      t.target_date = target_date;
      t.updated_at = new Date().toISOString();
      state.undoStack.push({ type: 'update', prev });
      saveCache();
      closeEditModal();
      render();
      pushPatch(t.id, { title: t.title, tags: t.tags, priority, weight, target_date });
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
    $('btn-export').addEventListener('click', exportJson);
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

    // PC Keyboard shortcuts
    document.addEventListener('keydown', (e) => {
      const tag = (document.activeElement && document.activeElement.tagName) || '';
      const isInputFocused = tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT';

      if (e.key === 'Escape') {
        if (!$('edit-modal').classList.contains('hidden')) return closeEditModal();
        if (!$('overdue-modal').classList.contains('hidden')) return closeOverdueModal();
        if (!$('help-modal').classList.contains('hidden')) {
          return $('help-modal').classList.add('hidden');
        }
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
      if (e.key === 'z' || e.key === 'Z') {
        e.preventDefault();
        return undoLast();
      }
      if (e.key === 'r' || e.key === 'R') {
        e.preventDefault();
        return openOverdueModal();
      }
      if (e.key === 'n' || e.key === 'a') {
        if (state.view === 'log') setView('today');
        e.preventDefault();
        return $('add-input').focus();
      }

      if (state.view === 'log') return;

      if (e.key === 'j' || e.key === 'ArrowDown') {
        e.preventDefault();
        return moveSelection(1);
      }
      if (e.key === 'k' || e.key === 'ArrowUp') {
        e.preventDefault();
        return moveSelection(-1);
      }
      if (!state.selectedId) return;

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
  }

  // ---------- Init ----------

  async function init() {
    if ('serviceWorker' in navigator) {
      navigator.serviceWorker.register('./sw.js').catch(() => {});
    }
    state.proxyUrl = (localStorage.getItem(LS_PROXY_KEY) || DEFAULT_PROXY_URL).trim();
    state.token = (localStorage.getItem(LS_TOKEN_KEY) || '').trim();
    loadCache();
    bindEvents();
    render();

    if (state.token) {
      await syncFromCloud(false);
    } else {
      openLoginOverlay();
    }
  }

  init();
})();
