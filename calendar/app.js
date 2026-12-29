(() => {
  'use strict';

  const DEFAULT_PROXY_URL = 'https://openrouter-chat-proxy.00reiwa.workers.dev';
  const LS_PROXY_KEY = 'openrouter_proxy_url';
  const LS_TOKEN_KEY = 'openrouter_proxy_token';
  const LS_EVENTS_KEY = 'cal98_events_cache_v1';
  const LS_TASKS_KEY = 'task98_tasks_cache_v1';
  const LS_THEME_KEY = 'ui98_theme';
  const WEEKDAYS = ['日', '月', '火', '水', '木', '金', '土'];

  const state = {
    proxyUrl: DEFAULT_PROXY_URL,
    token: '',
    offlineMode: false,
    view: 'month', // 'month' | 'week' | 'agenda'
    theme: 'pc98', // 'pc98' | 'modern'
    anchor: new Date(),
    cursorDate: '',
    events: [],
    tasks: [],
    showTasks: true,
    editingId: null,
    selectedColor: '#58a6ff',
    larkStatus: { configured: false, baseUrl: 'https://open.larksuite.com' },
  };

  const $ = (id) => document.getElementById(id);

  function pad(n) {
    return String(n).padStart(2, '0');
  }

  function fmtDate(d) {
    return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
  }

  function todayStr() {
    return fmtDate(new Date());
  }

  function escapeHtml(s) {
    return String(s == null ? '' : s)
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;');
  }

  function eventDate(ev) {
    return String(ev.start_at || '').slice(0, 10);
  }

  function eventTimeLabel(ev) {
    if (ev.all_day) return '終日';
    const s = String(ev.start_at || '');
    return s.length >= 16 ? s.slice(11, 16) : '';
  }

  let toastTimer = 0;
  function showToast(msg) {
    const el = $('toast');
    el.textContent = msg;
    el.classList.remove('hidden');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => el.classList.add('hidden'), 2800);
  }

  function setSyncBadge(cls, text) {
    const el = $('sync-badge');
    el.className = `sync-badge ${cls}`;
    el.textContent = text;
  }

  function updateLarkBadge() {
    const el = $('lark-badge');
    if (state.larkStatus.userConnected) {
      el.className = 'sync-badge lark-on';
      el.textContent = 'Lark個人連携中';
    } else if (state.larkStatus.configured) {
      el.className = 'sync-badge lark-off';
      el.textContent = 'Lark未ログイン';
    } else {
      el.className = 'sync-badge lark-off';
      el.textContent = 'Lark未設定';
    }
  }

  function saveCache() {
    try {
      localStorage.setItem(LS_EVENTS_KEY, JSON.stringify(state.events));
    } catch {}
  }

  function loadCache() {
    try {
      const rawEv = localStorage.getItem(LS_EVENTS_KEY);
      state.events = rawEv ? JSON.parse(rawEv) : [];
    } catch {
      state.events = [];
    }
    try {
      const rawTasks = localStorage.getItem(LS_TASKS_KEY);
      state.tasks = rawTasks ? JSON.parse(rawTasks) : [];
    } catch {
      state.tasks = [];
    }
  }

  async function apiFetch(path, opts = {}) {
    const headers = Object.assign(
      { 'Content-Type': 'application/json' },
      opts.headers || {}
    );
    if (state.token) {
      headers['X-App-Token'] = state.token;
    }
    const resp = await fetch(`${state.proxyUrl}${path}`, Object.assign({}, opts, { headers }));
    if (resp.status === 401) {
      const err = new Error('パスコードが一致しません');
      err.status = 401;
      throw err;
    }
    const data = await resp.json().catch(() => ({}));
    if (!resp.ok) {
      throw new Error(data.error || `HTTP ${resp.status}`);
    }
    return data;
  }

  async function syncAll(showMsg = false) {
    if (state.offlineMode || !state.token) {
      setSyncBadge('offline', 'ローカル');
      return;
    }
    setSyncBadge('syncing', '同期中…');
    try {
      const [evData, taskData, larkData] = await Promise.all([
        apiFetch('/api/calendar/events', { method: 'GET' }),
        apiFetch('/api/tasks', { method: 'GET' }).catch(() => ({ tasks: state.tasks })),
        apiFetch('/api/lark/status', { method: 'GET' }).catch(() => state.larkStatus),
      ]);
      state.events = Array.isArray(evData.events) ? evData.events : [];
      state.tasks = Array.isArray(taskData.tasks) ? taskData.tasks : state.tasks;
      state.larkStatus = larkData || state.larkStatus;
      saveCache();
      setSyncBadge('ok', 'D1同期済');
      updateLarkBadge();
      render();
      if (showMsg) showToast(`同期完了 (予定 ${state.events.length}件)`);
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

  async function syncLarkNow() {
    if (state.offlineMode || !state.token) {
      showToast('Lark同期にはログインが必要です');
      return;
    }
    if (!state.larkStatus.configured) {
      openLarkModal();
      return;
    }
    showToast('Lark カレンダーと双方向同期中…');
    try {
      const data = await apiFetch('/api/lark/sync', { method: 'POST' });
      if (Array.isArray(data.events)) {
        state.events = data.events;
        saveCache();
        render();
      }
      showToast(`Lark同期完了 (受信 ${data.pulled || 0} / 送信 ${data.pushed || 0})`);
    } catch (err) {
      showToast(`Lark同期失敗: ${err.message}`);
    }
  }

  function itemsForDate(dateStr) {
    const out = [];
    for (const ev of state.events) {
      if (eventDate(ev) === dateStr) {
        out.push({ kind: 'event', sort: ev.all_day ? '00:00' : (eventTimeLabel(ev) || '00:00'), data: ev });
      }
    }
    if (state.showTasks) {
      for (const t of state.tasks) {
        if (t.target_date === dateStr) {
          out.push({ kind: 'task', sort: '99:99', data: t });
        }
      }
    }
    out.sort((a, b) => a.sort.localeCompare(b.sort));
    return out;
  }

  function setView(v) {
    state.view = v;
    document.querySelectorAll('.tab-btn, .btab-btn').forEach((btn) => {
      btn.classList.toggle('active', btn.dataset.view === v);
    });
    $('view-month').classList.toggle('hidden', v !== 'month');
    $('view-week').classList.toggle('hidden', v !== 'week');
    $('view-agenda').classList.toggle('hidden', v !== 'agenda');
    render();
  }

  function shiftPeriod(dir) {
    const d = new Date(state.anchor);
    if (state.view === 'month') {
      d.setMonth(d.getMonth() + dir);
    } else if (state.view === 'week') {
      d.setDate(d.getDate() + dir * 7);
    } else {
      d.setDate(d.getDate() + dir * 14);
    }
    state.anchor = d;
    render();
  }

  function render() {
    const y = state.anchor.getFullYear();
    const m = state.anchor.getMonth() + 1;
    if (state.view === 'month') {
      $('period-label').textContent = `${y}年 ${m}月`;
      renderMonth();
    } else if (state.view === 'week') {
      const start = getWeekStart(state.anchor);
      const end = new Date(start);
      end.setDate(end.getDate() + 6);
      $('period-label').textContent = `${fmtDate(start)} 〜 ${end.getMonth() + 1}/${end.getDate()}`;
      renderWeek(start);
    } else {
      $('period-label').textContent = `${y}年 ${m}月 以降の予定`;
      renderAgenda();
    }
  }

  function getWeekStart(date) {
    const d = new Date(date.getFullYear(), date.getMonth(), date.getDate());
    d.setDate(d.getDate() - d.getDay());
    return d;
  }

  function renderMonth() {
    const y = state.anchor.getFullYear();
    const m = state.anchor.getMonth();
    const first = new Date(y, m, 1);
    const start = new Date(first);
    start.setDate(1 - first.getDay());
    const today = todayStr();

    const cells = [];
    for (let i = 0; i < 42; i++) {
      const d = new Date(start);
      d.setDate(start.getDate() + i);
      const ds = fmtDate(d);
      const other = d.getMonth() !== m ? 'other-month' : '';
      const isToday = ds === today ? 'today' : '';
      const isCursor = ds === state.cursorDate ? 'cursor' : '';
      const items = itemsForDate(ds);
      const visible = items.slice(0, 3);
      const chips = visible
        .map((it) => {
          if (it.kind === 'task') {
            const done = it.data.status === 'done' ? 'done' : '';
            return `<div class="event-chip task-chip ${done}" data-task="${escapeHtml(it.data.id)}" title="TASK-98: ${escapeHtml(it.data.title)}">✓ ${escapeHtml(it.data.title)}</div>`;
          }
          const ev = it.data;
          const time = eventTimeLabel(ev);
          const larkCls = ev.source === 'lark' || ev.lark_event_id ? 'lark-chip' : '';
          const fullLabel = `${time && !ev.all_day ? time + ' ' : ''}${ev.title}`;
          return `<div class="event-chip ${larkCls}" style="background:${escapeHtml(ev.color || '#58a6ff')}33;border-left-color:${escapeHtml(ev.color || '#58a6ff')}" data-event="${escapeHtml(ev.id)}" title="${escapeHtml(fullLabel)}">${escapeHtml(fullLabel)}</div>`;
        })
        .join('');
      const more = items.length > 3 ? `<div class="more-chip">+${items.length - 3}件</div>` : '';
      cells.push(`<div class="day-cell ${other} ${isToday} ${isCursor}" data-date="${ds}"><span class="day-num">${d.getDate()}</span>${chips}${more}</div>`);
    }
    $('month-grid').innerHTML = cells.join('');
  }

  function renderWeek(start) {
    const today = todayStr();
    const cols = [];
    for (let i = 0; i < 7; i++) {
      const d = new Date(start);
      d.setDate(start.getDate() + i);
      const ds = fmtDate(d);
      const isToday = ds === today ? 'today' : '';
      const isCursor = ds === state.cursorDate ? 'cursor' : '';
      const items = itemsForDate(ds);
      const cards = items
        .map((it) => {
          if (it.kind === 'task') {
            const done = it.data.status === 'done' ? 'done' : '';
            return `<div class="week-card ${done}" style="border-left-color:#3fb950" data-task="${escapeHtml(it.data.id)}"><div class="wc-time">TASK-98</div><div>✓ ${escapeHtml(it.data.title)}</div></div>`;
          }
          const ev = it.data;
          const tm = eventTimeLabel(ev);
          return `<div class="week-card" style="border-left-color:${escapeHtml(ev.color || '#58a6ff')}" data-event="${escapeHtml(ev.id)}"><div class="wc-time">${escapeHtml(tm)}${ev.source === 'lark' ? ' · Lark' : ''}</div><div>${escapeHtml(ev.title)}</div></div>`;
        })
        .join('');
      cols.push(`<div class="week-col ${isToday} ${isCursor}"><div class="week-col-head" data-date="${ds}"><span>${d.getMonth() + 1}/${d.getDate()} (${WEEKDAYS[d.getDay()]})</span><span>＋</span></div>${cards}</div>`);
    }
    $('week-grid').innerHTML = cols.join('');
  }

  function renderAgenda() {
    const start = fmtDate(new Date(state.anchor.getFullYear(), state.anchor.getMonth(), state.anchor.getDate()));
    const dates = new Set();
    for (const ev of state.events) {
      const ds = eventDate(ev);
      if (ds >= start) dates.add(ds);
    }
    if (state.showTasks) {
      for (const t of state.tasks) {
        if (t.target_date && t.target_date >= start) dates.add(t.target_date);
      }
    }
    const sorted = Array.from(dates).sort();
    if (!sorted.length) {
      $('agenda-list').innerHTML = '<div class="status-box muted">この期間以降の予定はありません。「＋ 予定」または <code>n</code> キーで追加できます。</div>';
      return;
    }
    $('agenda-list').innerHTML = sorted
      .map((ds) => {
        const d = new Date(ds + 'T00:00:00');
        const items = itemsForDate(ds);
        const rows = items
          .map((it) => {
            if (it.kind === 'task') {
              const done = it.data.status === 'done' ? 'done' : '';
              return `<div class="agenda-row" data-task="${escapeHtml(it.data.id)}">
                <div class="agenda-time">タスク</div>
                <span class="agenda-dot" style="background:#3fb950"></span>
                <div class="agenda-body"><div class="agenda-title ${done}">✓ ${escapeHtml(it.data.title)}</div></div>
                <span class="src-pill task">TASK-98</span>
              </div>`;
            }
            const ev = it.data;
            const isLark = ev.source === 'lark' || ev.lark_event_id;
            return `<div class="agenda-row" data-event="${escapeHtml(ev.id)}">
              <div class="agenda-time">${escapeHtml(eventTimeLabel(ev) || '終日')}</div>
              <span class="agenda-dot" style="background:${escapeHtml(ev.color || '#58a6ff')}"></span>
              <div class="agenda-body">
                <div class="agenda-title">${escapeHtml(ev.title)}</div>
                ${ev.location ? `<div class="agenda-meta">📍 ${escapeHtml(ev.location)}</div>` : ''}
              </div>
              ${isLark ? '<span class="src-pill lark">Lark</span>' : ''}
            </div>`;
          })
          .join('');
        const isCursor = ds === state.cursorDate ? 'cursor' : '';
        return `<div class="agenda-day ${isCursor}" data-date="${ds}"><div class="agenda-day-head"><span>${ds} (${WEEKDAYS[d.getDay()]})</span><span class="muted">${items.length}件</span></div>${rows}</div>`;
      })
      .join('');
  }

  function setColor(color) {
    state.selectedColor = color;
    document.querySelectorAll('.color-dot').forEach((b) => {
      b.classList.toggle('active', b.dataset.color === color);
    });
  }

  function openEventModal(ev = null, dateStr = null) {
    state.editingId = ev ? ev.id : null;
    $('event-modal-title').textContent = ev ? '予定を編集' : '予定を追加';
    $('ev-title').value = ev ? ev.title : '';
    const baseDate = dateStr || todayStr();
    if (ev) {
      $('ev-allday').checked = Boolean(ev.all_day);
      $('ev-start').value = ev.all_day ? `${eventDate(ev)}T09:00` : (ev.start_at || '').slice(0, 16);
      $('ev-end').value = ev.end_at ? (ev.all_day ? `${String(ev.end_at).slice(0, 10)}T10:00` : String(ev.end_at).slice(0, 16)) : '';
      $('ev-location').value = ev.location || '';
      $('ev-desc').value = ev.description || '';
      setColor(ev.color || '#58a6ff');
      $('ev-meta').textContent = ev.lark_event_id ? `Lark同期済み (ID: ${ev.lark_event_id})` : 'ローカル/D1保存';
      $('ev-delete').classList.remove('hidden');
    } else {
      $('ev-allday').checked = false;
      $('ev-start').value = `${baseDate}T10:00`;
      $('ev-end').value = `${baseDate}T11:00`;
      $('ev-location').value = '';
      $('ev-desc').value = '';
      setColor('#58a6ff');
      $('ev-meta').textContent = state.larkStatus.configured ? '保存時にLarkカレンダーへも自動送信します' : '保存先はCloudflare D1（Lark未設定）';
      $('ev-delete').classList.add('hidden');
    }
    $('ev-lark').checked = state.larkStatus.configured;
    $('event-modal').classList.remove('hidden');
    setTimeout(() => $('ev-title').focus(), 20);
  }

  function closeEventModal() {
    state.editingId = null;
    $('event-modal').classList.add('hidden');
  }

  function openLoginOverlay(errMsg = '') {
    $('login-error').textContent = errMsg;
    $('login-error').classList.toggle('hidden', !errMsg);
    $('login-overlay').classList.remove('hidden');
    setTimeout(() => $('login-token').focus(), 20);
  }

  function openLarkModal() {
    const s = state.larkStatus;
    if (s.userConnected) {
      $('lark-status-detail').innerHTML = `<strong style="color:#7ee787">● 個人カレンダー連携済み</strong><br/>カレンダー: <code>${escapeHtml(s.calendarSummary || '個人カレンダー')}</code>`;
      $('lark-oauth-login').textContent = '再認証';
      $('lark-oauth-disconnect').classList.remove('hidden');
    } else if (s.configured) {
      $('lark-status-detail').innerHTML = `<strong style="color:#d29922">● アプリ設定済（未ログイン）</strong><br/>下の「Larkでログイン」を押して、ご本人のカレンダーを連携してください。`;
      $('lark-oauth-login').textContent = 'Larkでログイン';
      $('lark-oauth-disconnect').classList.add('hidden');
    } else {
      $('lark-status-detail').innerHTML = `<strong style="color:#ff8b85">● Worker Secrets 未設定</strong>`;
      $('lark-oauth-login').textContent = 'Larkでログイン';
      $('lark-oauth-disconnect').classList.add('hidden');
    }
    $('lark-modal').classList.remove('hidden');
  }

  async function startLarkOAuth() {
    if (state.offlineMode || !state.token) {
      showToast('先にパスコードでログインしてください');
      return;
    }
    try {
      const data = await apiFetch('/api/lark/oauth/url', { method: 'GET' });
      if (data.url) {
        window.location.href = data.url;
      }
    } catch (err) {
      showToast(`OAuth開始エラー: ${err.message}`);
    }
  }

  async function disconnectLarkOAuth() {
    try {
      await apiFetch('/api/lark/oauth/disconnect', { method: 'POST' });
      state.larkStatus = Object.assign({}, state.larkStatus, { userConnected: false, calendarSummary: null });
      updateLarkBadge();
      openLarkModal();
      showToast('Lark個人連携を解除しました');
    } catch (err) {
      showToast(`解除エラー: ${err.message}`);
    }
  }

  async function saveEventFromForm(e) {
    e.preventDefault();
    const title = $('ev-title').value.trim();
    if (!title) return;
    const allDay = $('ev-allday').checked;
    const startRaw = $('ev-start').value;
    const endRaw = $('ev-end').value;
    const start_at = allDay ? startRaw.slice(0, 10) : startRaw;
    const end_at = endRaw ? (allDay ? endRaw.slice(0, 10) : endRaw) : null;
    const payload = {
      title,
      start_at,
      end_at,
      all_day: allDay,
      location: $('ev-location').value.trim(),
      description: $('ev-desc').value,
      color: state.selectedColor,
      syncToLark: $('ev-lark').checked,
    };

    const editingId = state.editingId;
    if (state.offlineMode || !state.token) {
      if (editingId) {
        const idx = state.events.findIndex((x) => x.id === editingId);
        if (idx >= 0) state.events[idx] = Object.assign({}, state.events[idx], payload);
      } else {
        state.events.push(Object.assign({ id: crypto.randomUUID(), source: 'local' }, payload));
      }
      saveCache();
      closeEventModal();
      render();
      showToast('ローカルに保存しました');
      return;
    }

    try {
      const data = editingId
        ? await apiFetch(`/api/calendar/events/${encodeURIComponent(editingId)}`, {
            method: 'PATCH',
            body: JSON.stringify(payload),
          })
        : await apiFetch('/api/calendar/events', {
            method: 'POST',
            body: JSON.stringify(payload),
          });
      if (data.event) {
        const idx = state.events.findIndex((x) => x.id === data.event.id);
        if (idx >= 0) state.events[idx] = data.event;
        else state.events.push(data.event);
        saveCache();
      }
      closeEventModal();
      render();
      showToast(data.larkWarning ? `D1保存済 (Lark警告: ${data.larkWarning})` : '予定を保存しました');
    } catch (err) {
      showToast(`保存エラー: ${err.message}`);
    }
  }

  async function deleteEditingEvent() {
    const id = state.editingId;
    if (!id) return;
    if (!state.offlineMode && state.token) {
      try {
        await apiFetch(`/api/calendar/events/${encodeURIComponent(id)}`, { method: 'DELETE' });
      } catch (err) {
        showToast(`削除エラー: ${err.message}`);
        return;
      }
    }
    state.events = state.events.filter((x) => x.id !== id);
    saveCache();
    closeEventModal();
    render();
    showToast('予定を削除しました');
  }

  function handleListClick(e) {
    const taskEl = e.target.closest('[data-task]');
    if (taskEl) {
      window.location.href = '../tasks/';
      return;
    }
    const evEl = e.target.closest('[data-event]');
    if (evEl) {
      const ev = state.events.find((x) => x.id === evEl.dataset.event);
      if (ev) openEventModal(ev);
      return;
    }
    const dayEl = e.target.closest('[data-date]');
    if (dayEl) {
      openEventModal(null, dayEl.dataset.date);
    }
  }

  function applyTheme(theme) {
    state.theme = theme === 'modern' ? 'modern' : 'pc98';
    document.body.classList.toggle('theme-pc98', state.theme === 'pc98');
    const btn = $('btn-theme');
    if (btn) btn.textContent = state.theme === 'pc98' ? 'PC98' : 'STD';
    try { localStorage.setItem(LS_THEME_KEY, state.theme); } catch {}
  }

  function toggleTheme() {
    applyTheme(state.theme === 'pc98' ? 'modern' : 'pc98');
    showToast(state.theme === 'pc98' ? 'テーマ: PC-98 モード' : 'テーマ: モダン表示');
  }

  function anyModalOpen() {
    return (
      !$('event-modal').classList.contains('hidden') ||
      !$('lark-modal').classList.contains('hidden') ||
      !$('help-modal').classList.contains('hidden') ||
      !$('login-overlay').classList.contains('hidden')
    );
  }

  function moveCursorDays(delta) {
    const base = state.cursorDate || todayStr();
    const d = new Date(`${base}T00:00:00`);
    d.setDate(d.getDate() + delta);
    state.cursorDate = fmtDate(d);
    if (state.view === 'month') {
      if (d.getMonth() !== state.anchor.getMonth() || d.getFullYear() !== state.anchor.getFullYear()) {
        state.anchor = new Date(d.getFullYear(), d.getMonth(), 1);
      }
    } else if (state.view === 'week') {
      const ws = getWeekStart(state.anchor);
      const we = new Date(ws);
      we.setDate(we.getDate() + 6);
      if (d < ws || d > we) {
        state.anchor = new Date(d);
      }
    }
    render();
  }

  function moveAgendaCursor(dir) {
    const start = fmtDate(new Date(state.anchor.getFullYear(), state.anchor.getMonth(), state.anchor.getDate()));
    const dates = new Set();
    for (const ev of state.events) {
      const ds = eventDate(ev);
      if (ds >= start) dates.add(ds);
    }
    if (state.showTasks) {
      for (const t of state.tasks) {
        if (t.target_date && t.target_date >= start) dates.add(t.target_date);
      }
    }
    const sorted = Array.from(dates).sort();
    if (!sorted.length) return;
    const idx = sorted.indexOf(state.cursorDate);
    const nextIdx = idx < 0 ? 0 : Math.max(0, Math.min(sorted.length - 1, idx + dir));
    state.cursorDate = sorted[nextIdx];
    render();
  }

  function openCursorDate() {
    const ds = state.cursorDate || todayStr();
    const ev = state.events.find((x) => eventDate(x) === ds);
    if (ev) {
      openEventModal(ev);
    } else {
      openEventModal(null, ds);
    }
  }

  async function deleteCursorEvent() {
    const ds = state.cursorDate || todayStr();
    const ev = state.events.find((x) => eventDate(x) === ds);
    if (!ev) {
      showToast('この日に削除できる予定はありません');
      return;
    }
    if (!window.confirm(`「${ev.title}」を削除しますか？`)) return;
    state.editingId = ev.id;
    await deleteEditingEvent();
  }

  function bindEvents() {
    document.querySelectorAll('.tab-btn, .btab-btn').forEach((btn) => {
      btn.addEventListener('click', () => setView(btn.dataset.view));
    });
    $('btn-prev').addEventListener('click', () => shiftPeriod(-1));
    $('btn-next').addEventListener('click', () => shiftPeriod(1));
    $('btn-today').addEventListener('click', () => {
      state.anchor = new Date();
      state.cursorDate = todayStr();
      render();
    });
    $('btn-new').addEventListener('click', () => openEventModal(null, state.cursorDate || todayStr()));
    $('btn-theme').addEventListener('click', toggleTheme);
    $('btn-sync').addEventListener('click', () => syncAll(true));
    $('btn-lark-sync').addEventListener('click', syncLarkNow);
    $('btn-lark-setup').addEventListener('click', openLarkModal);
    $('lark-modal-close').addEventListener('click', () => $('lark-modal').classList.add('hidden'));
    $('help-close').addEventListener('click', () => $('help-modal').classList.add('hidden'));
    $('lark-modal-sync').addEventListener('click', syncLarkNow);
    $('lark-oauth-login').addEventListener('click', startLarkOAuth);
    $('lark-oauth-disconnect').addEventListener('click', disconnectLarkOAuth);
    $('toggle-tasks').addEventListener('change', (e) => { state.showTasks = e.target.checked; render(); });
    $('month-grid').addEventListener('click', handleListClick);
    $('week-grid').addEventListener('click', handleListClick);
    $('agenda-list').addEventListener('click', handleListClick);
    $('event-form').addEventListener('submit', saveEventFromForm);
    $('ev-cancel').addEventListener('click', closeEventModal);
    $('ev-delete').addEventListener('click', deleteEditingEvent);
    $('color-picker').addEventListener('click', (e) => {
      const btn = e.target.closest('[data-color]');
      if (btn) setColor(btn.dataset.color);
    });
    $('login-form').addEventListener('submit', async (e) => {
      e.preventDefault();
      const tok = $('login-token').value.trim();
      if (!tok) return;
      state.token = tok;
      state.offlineMode = false;
      localStorage.setItem(LS_TOKEN_KEY, tok);
      $('login-overlay').classList.add('hidden');
      await syncAll(true);
    });
    $('login-offline-btn').addEventListener('click', () => {
      state.offlineMode = true;
      $('login-overlay').classList.add('hidden');
      setSyncBadge('offline', 'ローカル');
    });

    document.addEventListener('keydown', (e) => {
      const inInput = ['INPUT', 'TEXTAREA', 'SELECT'].includes((document.activeElement || {}).tagName);
      if (e.key === 'Escape') {
        closeEventModal();
        $('lark-modal').classList.add('hidden');
        $('help-modal').classList.add('hidden');
        return;
      }
      if (inInput || anyModalOpen()) return;
      if (e.key === '?') { e.preventDefault(); $('help-modal').classList.remove('hidden'); }
      else if (e.key === 'Tab') {
        e.preventDefault();
        const order = ['month', 'week', 'agenda'];
        setView(order[(order.indexOf(state.view) + 1) % order.length]);
      } else if (e.key === 'ArrowLeft' || e.key === 'h') { e.preventDefault(); if (state.view !== 'agenda') moveCursorDays(-1); }
      else if (e.key === 'ArrowRight' || e.key === 'l') { e.preventDefault(); if (state.view !== 'agenda') moveCursorDays(1); }
      else if (e.key === 'ArrowUp' || e.key === 'k') {
        e.preventDefault();
        if (state.view === 'agenda') moveAgendaCursor(-1);
        else moveCursorDays(-7);
      } else if (e.key === 'ArrowDown' || e.key === 'j') {
        e.preventDefault();
        if (state.view === 'agenda') moveAgendaCursor(1);
        else moveCursorDays(7);
      } else if (e.key === 'Enter') { e.preventDefault(); openCursorDate(); }
      else if (e.key === 'n') { e.preventDefault(); openEventModal(null, state.cursorDate || todayStr()); }
      else if (e.key === 'd') { e.preventDefault(); deleteCursorEvent(); }
      else if (e.key === '[' || e.key === 'PageUp') { e.preventDefault(); shiftPeriod(-1); }
      else if (e.key === ']' || e.key === 'PageDown') { e.preventDefault(); shiftPeriod(1); }
      else if (e.key === 't') { state.anchor = new Date(); state.cursorDate = todayStr(); render(); }
      else if (e.key === 'm') setView('month');
      else if (e.key === 'w') setView('week');
      else if (e.key === 'a') setView('agenda');
      else if (e.key === 'v' || e.key === 'V') toggleTheme();
      else if (e.key === 's') syncLarkNow();
    });
  }

  async function init() {
    if ('serviceWorker' in navigator) {
      navigator.serviceWorker.register('./sw.js').catch(() => {});
    }
    const savedTheme = localStorage.getItem(LS_THEME_KEY) || 'pc98';
    applyTheme(savedTheme);
    state.cursorDate = todayStr();
    state.proxyUrl = (localStorage.getItem(LS_PROXY_KEY) || DEFAULT_PROXY_URL).trim();
    state.token = (localStorage.getItem(LS_TOKEN_KEY) || '').trim();
    loadCache();
    bindEvents();
    render();

    const params = new URLSearchParams(window.location.search);
    const larkResult = params.get('lark');
    if (larkResult) {
      window.history.replaceState({}, '', window.location.pathname);
    }

    if (state.token) {
      await syncAll(false);
      if (larkResult === 'connected') {
        showToast('Lark個人カレンダーの連携が完了しました！');
        await syncLarkNow();
      } else if (larkResult === 'error') {
        showToast(`Lark連携エラー: ${params.get('reason') || 'unknown'}`);
      }
    } else {
      openLoginOverlay();
    }
  }

  init();
})();
