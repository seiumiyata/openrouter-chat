(() => {
  'use strict';

  const D = window.GUILD_DATA;
  const E = window.GUILD_ENGINE;
  const SFX = window.GUILD_AUDIO;
  const DEFAULT_PROXY_URL = 'https://openrouter-chat-proxy.00reiwa.workers.dev';
  const LS_PROXY_KEY = 'openrouter_proxy_url';
  const LS_TOKEN_KEY = 'openrouter_proxy_token';
  const LS_THEME_KEY = 'ui98_theme';
  const LS_FALLBACK_PREFIX = 'guild98_slot_cache_';

  const $ = (id) => document.getElementById(id);
  const esc = (s) =>
    String(s == null ? '' : s)
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;');
  const yen = (n) => `¥${Math.round(Number(n) || 0).toLocaleString('ja-JP')}`;
  const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));
  const pick = (arr) => arr[Math.floor(Math.random() * arr.length)];
  const rand = (lo, hi) => lo + Math.floor(Math.random() * (hi - lo + 1));

  const runtime = {
    proxyUrl: DEFAULT_PROXY_URL,
    token: '',
    theme: 'modern',
    slots: { 1: null, 2: null },
    activeSlot: null,
    creatingSlot: null,
    state: null,
    tab: 'overview',
    selectedMemberId: null,
    selectedQuestId: null,
    saveTimer: 0,
    saving: false,
    trnyTimer: 0,
    trnySpeed: 1,
    trnyLines: [],
    trnyIdx: 0,
    trnyDoneCb: null,
    opSkipped: false,
    opTimer: 0,
  };

  let toastTimer = 0;
  function showToast(msg) {
    const el = $('toast');
    el.textContent = msg;
    el.classList.remove('hidden');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => el.classList.add('hidden'), 2600);
  }

  function applyTheme(t) {
    runtime.theme = t === 'pc98' ? 'pc98' : 'modern';
    document.body.classList.toggle('theme-pc98', runtime.theme === 'pc98');
    document.body.classList.toggle('theme-modern', runtime.theme !== 'pc98');
    $('btn-theme').textContent = runtime.theme === 'pc98' ? 'PC98' : 'STD';
    try { localStorage.setItem(LS_THEME_KEY, runtime.theme); } catch {}
  }

  // --- Cloud Auto-Save API (Cloudflare D1, 2 slots, auto-save only) ---
  async function apiFetch(path, opts = {}) {
    const headers = Object.assign({ 'Content-Type': 'application/json' }, opts.headers || {});
    if (runtime.token) headers['X-App-Token'] = runtime.token;
    const resp = await fetch(`${runtime.proxyUrl}${path}`, Object.assign({}, opts, { headers }));
    if (resp.status === 401) {
      const err = new Error('パスコードが一致しません');
      err.status = 401;
      throw err;
    }
    const data = await resp.json().catch(() => ({}));
    if (!resp.ok) throw new Error(data.error || `HTTP ${resp.status}`);
    return data;
  }

  function setCloudBadge(id, cls, text) {
    const el = $(id);
    if (!el) return;
    el.className = `sync-badge ${cls}`;
    el.textContent = text;
  }

  async function loadCloudSlots() {
    if (!runtime.token) {
      setCloudBadge('slots-cloud-badge', 'warn', '未認証（要ログイン）');
      renderSlots();
      return;
    }
    setCloudBadge('slots-cloud-badge', 'saving', '☁ 読込中...');
    try {
      const res = await apiFetch('/api/guild/saves', { method: 'GET' });
      runtime.slots = {
        1: (res.slots && res.slots[1]) || null,
        2: (res.slots && res.slots[2]) || null,
      };
      setCloudBadge('slots-cloud-badge', 'online', '☁ D1同期済');
    } catch (err) {
      if (err.status === 401) {
        $('login-overlay').classList.remove('hidden');
        $('login-error').textContent = 'パスコードを再入力してください。';
        $('login-error').classList.remove('hidden');
      } else {
        setCloudBadge('slots-cloud-badge', 'warn', 'オフラインキャッシュ');
        for (const s of [1, 2]) {
          try {
            const raw = localStorage.getItem(LS_FALLBACK_PREFIX + s);
            if (raw) runtime.slots[s] = JSON.parse(raw);
          } catch {}
        }
      }
    }
    renderSlots();
  }

  function scheduleAutoSave(immediate = false) {
    if (!runtime.activeSlot || !runtime.state) return;
    const slot = runtime.activeSlot;
    const payload = {
      slot,
      guild_name: runtime.state.guild.name,
      year: runtime.state.meta.year,
      month: runtime.state.meta.month,
      cash: runtime.state.finance.cash,
      rank: runtime.state.guild.rank,
      data: runtime.state,
      updated_at: new Date().toISOString(),
    };
    runtime.slots[slot] = payload;
    try { localStorage.setItem(LS_FALLBACK_PREFIX + slot, JSON.stringify(payload)); } catch {}

    clearTimeout(runtime.saveTimer);
    if (immediate) {
      flushAutoSave(payload);
    } else {
      runtime.saveTimer = setTimeout(() => flushAutoSave(payload), 350);
    }
  }

  async function flushAutoSave(payload) {
    if (!runtime.token) {
      setCloudBadge('hud-save-badge', 'warn', '未認証');
      return;
    }
    setCloudBadge('hud-save-badge', 'saving', '☁ 保存中...');
    try {
      const res = await apiFetch(`/api/guild/saves/${payload.slot}`, {
        method: 'PUT',
        body: JSON.stringify(payload),
      });
      if (res.updated_at && runtime.slots[payload.slot]) {
        runtime.slots[payload.slot].updated_at = res.updated_at;
      }
      setCloudBadge('hud-save-badge', 'online', '☁ 保存済');
    } catch {
      setCloudBadge('hud-save-badge', 'warn', '☁ 再試行待ち');
    }
  }

  async function deleteCloudSlot(slot) {
    if (!window.confirm(`Slot ${slot} のセーブデータを完全に削除しますか？`)) return;
    try {
      if (runtime.token) {
        await apiFetch(`/api/guild/saves/${slot}`, { method: 'DELETE' });
      }
      runtime.slots[slot] = null;
      try { localStorage.removeItem(LS_FALLBACK_PREFIX + slot); } catch {}
      showToast(`Slot ${slot} を削除しました`);
      renderSlots();
    } catch (err) {
      showToast(`削除失敗: ${err.message}`);
    }
  }

  // --- Scene & Transition Engine ---
  function showScene(id) {
    for (const s of ['scene-opening', 'scene-title', 'scene-slots', 'scene-game']) {
      $(s).classList.toggle('hidden', s !== id);
    }
  }

  async function playTransition(eyebrow, title, sub, durationMs = 620) {
    const cur = $('scene-transition');
    $('tr-eyebrow').textContent = eyebrow || '';
    $('tr-title').textContent = title || '';
    $('tr-sub').textContent = sub || '';
    cur.classList.remove('hidden');
    requestAnimationFrame(() => cur.classList.add('show'));
    await new Promise((r) => setTimeout(r, durationMs));
    cur.classList.remove('show');
    await new Promise((r) => setTimeout(r, 280));
    cur.classList.add('hidden');
  }

  function initOpeningParticles() {
    const box = $('op-particles');
    if (!box) return;
    box.innerHTML = '';
    for (let i = 0; i < 28; i++) {
      const d = document.createElement('div');
      d.className = 'op-dot';
      d.style.left = `${Math.random() * 100}%`;
      d.style.animationDuration = `${6 + Math.random() * 8}s`;
      d.style.animationDelay = `${Math.random() * 5}s`;
      d.style.opacity = `${0.3 + Math.random() * 0.6}`;
      box.appendChild(d);
    }
  }

  function finishOpening() {
    if (runtime.opSkipped) return;
    runtime.opSkipped = true;
    clearTimeout(runtime.opTimer);
    showScene('scene-title');
  }

  // --- Engine Wrappers (delegated to guild/engine.js) ---
  function createNewGameState(guildName) {
    return E.createNewGameState(guildName);
  }

  function addLog(msg) {
    const s = runtime.state;
    if (!s) return;
    E.addLog(s, msg);
  }

  function econLabel(e) {
    return e === 'boom' ? '好況 (+20%)' : e === 'recession' ? '不況 (-16%)' : e === 'special' ? '特需 (+30%)' : '平常';
  }

  function activeMembers(s) {
    return E.activeMembers(s);
  }

  function monthlyFixedCost(s) {
    return E.monthlyFixedCost(s);
  }

  function forecastCashflow(s) {
    return E.forecastCashflow(s);
  }

  function estRange(val, revealed) {
    if (revealed >= 2) return `${val}`;
    const spread = revealed === 1 ? 8 : 18;
    const lo = clamp(Math.round((val - spread * 0.5) / 5) * 5, 0, 100);
    const hi = clamp(Math.round((val + spread * 0.5) / 5) * 5, 0, 100);
    return `${lo}〜${hi}`;
  }

  function calcAuditPower(s) {
    return E.calcAuditPower(s);
  }

  function checkAchievements(s) {
    const before = new Set(s.achievements || []);
    E.checkAchievements(s);
    for (const id of s.achievements || []) {
      if (!before.has(id)) {
        const info = D.ACHIEVEMENTS.find((a) => a.id === id);
        if (info) showToast(`🏆 実績解除: ${info.name}`);
      }
    }
  }

  // --- Actions ---
  function toggleAssign(questId, memberId) {
    const s = runtime.state;
    const q = s.quests.find((x) => x.id === questId);
    const m = s.members.find((x) => x.id === memberId);
    if (!q || !m || m.status !== 'ACTIVE') return;
    if (q.assignedIds.includes(memberId)) {
      q.assignedIds = q.assignedIds.filter((id) => id !== memberId);
    } else {
      // Remove from other quests first
      for (const oq of s.quests) {
        oq.assignedIds = oq.assignedIds.filter((id) => id !== memberId);
      }
      if (q.assignedIds.length >= 3) {
        showToast('1案件に最大3名まで配置できます');
        return;
      }
      q.assignedIds.push(memberId);
    }
    scheduleAutoSave();
    renderGame();
  }

  function memberAction(memberId, action) {
    const s = runtime.state;
    const m = s.members.find((x) => x.id === memberId);
    if (!m || m.status === 'DEAD' || m.status === 'QUIT') return;
    if (action === 'interview') {
      const fee = E.hasSkill(s, 'org_1') ? 0 : 30000;
      if (s.finance.cash < fee) return showToast('資金不足（調査費 ¥30,000）');
      s.finance.cash -= fee;
      m.revealed = Math.min(2, m.revealed + 1);
      addLog(`${m.name} と面談・監査を実施。内部特性と裏の事情がより判明。`);
      showToast(`${m.name} の特性がより判明しました`);
    } else if (action === 'raise') {
      if (m.contract !== 'FULL_TIME') return;
      const bump = 15000;
      m.salary += bump;
      m.hidden.loyalty = clamp(m.hidden.loyalty + 14, 0, 100);
      m.hidden.stress = clamp(m.hidden.stress - 8, 0, 100);
      addLog(`${m.name} を昇給（+¥15,000/月）。忠誠心が上昇！`);
      showToast(`${m.name} を昇給しました`);
    } else if (action === 'rest') {
      if (s.finance.cash < 20000) return showToast('資金不足（休養手当 ¥20,000）');
      s.finance.cash -= 20000;
      m.hidden.stress = clamp(m.hidden.stress - 32, 0, 100);
      m.hidden.loyalty = clamp(m.hidden.loyalty + 6, 0, 100);
      for (const q of s.quests) q.assignedIds = q.assignedIds.filter((id) => id !== m.id);
      addLog(`${m.name} に特別休暇を付与（ストレス大幅軽減）。`);
      showToast(`${m.name} が休養しました`);
    } else if (action === 'convert') {
      if (m.contract === 'FULL_TIME') return;
      const bonus = 120000;
      if (s.finance.cash < bonus) return showToast(`資金不足（登用支度金 ${yen(bonus)}）`);
      s.finance.cash -= bonus;
      m.contract = 'FULL_TIME';
      m.hidden.loyalty = clamp(m.hidden.loyalty + 16, 0, 100);
      s.stats.convertedFT += 1;
      addLog(`${m.name} をフリーランスから専属社員へ登用した！`);
      showToast(`${m.name} が専属になりました！`);
    } else if (action === 'row') {
      m.row = m.row === 'FRONT' ? 'BACK' : 'FRONT';
    } else if (action === 'squad') {
      m.inSquad = !m.inSquad;
    } else if (action === 'dismiss') {
      if (s.members.filter((x) => x.status === 'ACTIVE').length <= 1) {
        return showToast('最後の1名は解雇できません');
      }
      const sev = m.contract === 'FULL_TIME' ? m.salary * 1 : 0;
      if (!window.confirm(`${m.name} を解雇しますか？${sev ? `（退職金 ${yen(sev)}）` : ''}`)) return;
      s.finance.cash -= sev;
      if (m.contract === 'FULL_TIME') s.guild.reputation = clamp(s.guild.reputation - 4, 0, 100);
      for (const q of s.quests) q.assignedIds = q.assignedIds.filter((id) => id !== m.id);
      s.members = s.members.filter((x) => x.id !== m.id);
      runtime.selectedMemberId = s.members[0] ? s.members[0].id : null;
      addLog(`${m.name} と契約を終了した${sev ? `（退職金 ${yen(sev)}）` : ''}。`);
    }
    checkAchievements(s);
    scheduleAutoSave(true);
    renderGame();
  }

  function hireRecruit(id) {
    const s = runtime.state;
    const idx = s.recruits.findIndex((r) => r.id === id);
    if (idx < 0) return;
    if (E.aliveMembers(s).length >= 28) {
      return showToast('在籍上限は28名です');
    }
    const r = s.recruits[idx];
    const baseSignFee = r.contract === 'FULL_TIME' ? 80000 : 20000;
    const signFee = E.hasSkill(s, 'fin_1') ? Math.round(baseSignFee * 0.8) : baseSignFee;
    if (s.finance.cash < signFee) return showToast(`資金不足（契約金 ${yen(signFee)}）`);
    s.finance.cash -= signFee;
    s.recruits.splice(idx, 1);
    s.members.push(r);
    runtime.selectedMemberId = r.id;
    addLog(`${r.name}（${r.contract === 'FULL_TIME' ? '専属' : 'フリー'}）を採用した！（契約金 ${yen(signFee)}）`);
    showToast(`${r.name} が加入しました！`);
    scheduleAutoSave(true);
    renderGame();
  }

  function upgradeFacility(id) {
    const s = runtime.state;
    const f = D.FACILITIES.find((x) => x.id === id);
    if (!f) return;
    const lv = s.facilities[id] || 1;
    if (lv >= f.maxLv) return;
    const cost = f.baseCost + (lv - 1) * f.costStep;
    if (s.finance.cash < cost) return showToast(`資金不足（${yen(cost)}）`);
    s.finance.cash -= cost;
    s.facilities[id] = lv + 1;
    addLog(`設備「${f.name}」を Lv.${lv + 1} に増築した！（${yen(cost)}）`);
    showToast(`${f.name} が Lv.${lv + 1} になりました`);
    checkAchievements(s);
    scheduleAutoSave(true);
    renderGame();
  }

  function borrow(amount) {
    const s = runtime.state;
    if (s.finance.debt + amount > 4000000) return showToast('借入上限は ¥4,000,000 です');
    s.finance.cash += amount;
    s.finance.debt += amount;
    s.guild.reputation = clamp(s.guild.reputation - 2, 0, 100);
    addLog(`短期融資 ${yen(amount)} を実行（月利 ${(s.finance.interestRate * 100).toFixed(1)}%）。`);
    scheduleAutoSave(true);
    renderGame();
  }

  function repay(amount) {
    const s = runtime.state;
    const pay = Math.min(amount, s.finance.debt, Math.max(0, s.finance.cash));
    if (pay <= 0) return showToast('返済できる金額がありません');
    s.finance.cash -= pay;
    s.finance.debt -= pay;
    addLog(`借入金 ${yen(pay)} を返済した。`);
    scheduleAutoSave(true);
    renderGame();
  }

  // --- Monthly Turn Processing (delegated to guild/engine.js) ---
  async function advanceMonth() {
    const s = runtime.state;
    if (!s || s.meta.gameOver) return;

    const beforeAch = new Set(s.achievements || []);
    const res = E.advanceMonthCore(s);
    for (const id of s.achievements || []) {
      if (!beforeAch.has(id)) {
        const info = D.ACHIEVEMENTS.find((a) => a.id === id);
        if (info) showToast(`🏆 実績解除: ${info.name}`);
      }
    }
    scheduleAutoSave(true);

    if (res.gameOver) {
      showEnding(true);
      return;
    }

    const wasJune = res.tournament === 'SUMMER';
    const wasDec = res.tournament === 'CROWN';

    if (wasJune || wasDec) {
      await playTransition(
        wasDec ? 'DECEMBER · GRAND FINAL' : 'JUNE · SUMMER CUP',
        wasDec ? '王座決定戦' : '夏季杯 開幕',
        `出場部門: ${(D.DIVISIONS.find((d) => d.id === s.selectedDivision) || D.DIVISIONS[0]).name}`,
        650
      );
      runTournament(res.tournament, () => {
        if (wasDec && res.prevYear === 5 && !s.meta.endingShown) {
          s.meta.endingShown = true;
          scheduleAutoSave(true);
          showEnding(false);
        } else {
          renderGame();
          if (s.pendingRingi) openRingiModal();
        }
      });
      return;
    }

    await playTransition(
      `YEAR ${s.meta.year}`,
      `${s.meta.month}月`,
      `${E.getCompanyPhase(s).name} / 景気: ${econLabel(s.economy)} / 現金: ${yen(s.finance.cash)}`,
      380
    );
    showMonthModal(res.prevYear, res.prevMonth, res);
    renderGame();
  }

  function openRingiModal() {
    const s = runtime.state;
    const ev = s && s.pendingRingi;
    if (!ev) return;
    if (SFX) SFX.ringi();
    $('ringi-modal-tag').textContent = `稟議・決裁 · ${ev.tag}`;
    $('ringi-modal-title').textContent = ev.title;
    $('ringi-modal-body').textContent = ev.body;
    $('ringi-modal-options').innerHTML = ev.options
      .map((o) => `<button type="button" class="ringi-opt" data-ringi-opt="${esc(o.id)}"><strong>${esc(o.label)}</strong><span>${esc(o.sub)}</span></button>`)
      .join('');
    $('modal-ringi').classList.remove('hidden');
  }

  function showMonthModal(y, m, resOrLines) {
    const isObj = resOrLines && !Array.isArray(resOrLines);
    const lines = isObj ? resOrLines.lines || [] : (resOrLines || []);
    const hasCrit = isObj && resOrLines.hasCritical;
    const lvUp = isObj && resOrLines.leveledUp;
    const relic = isObj && resOrLines.droppedRelic;

    if (SFX) {
      if (lvUp) SFX.levelup();
      else if (hasCrit || relic) SFX.critical();
      else if (isObj && resOrLines.profit >= 0) SFX.success();
      else SFX.turn();
    }

    $('month-modal-title').textContent = `Y${y} M${m} 月次決算レポート`;
    const fxParts = [];
    if (hasCrit) fxParts.push('★ 大成功（CRITICAL）達成！');
    if (relic) fxParts.push(`${relic.icon} 戦利品「${relic.name}」獲得！`);
    if (lvUp) fxParts.push(`♛ マスター Lv.${runtime.state.master.level} 昇格（SP +1）！`);
    const banner = fxParts.length
      ? `<div class="month-fx-banner"><img src="./assets/fx_critical.webp" alt="" /><div class="month-fx-banner-in">${esc(fxParts.join('  /  '))}</div></div>`
      : '';

    $('month-modal-body').innerHTML =
      banner +
      lines
        .map((l, idx) => `<div class="mr-line ${l.cls}" style="animation-delay:${Math.min(idx * 65, 520)}ms">${esc(l.text)}</div>`)
        .join('');
    $('modal-month').classList.remove('hidden');
  }

  // --- Multi-Division Tournament Engine (delegated to guild/engine.js) ---
  function runTournament(kind, onDone) {
    const s = runtime.state;
    const beforeAch = new Set(s.achievements || []);
    const res = E.runTournamentCore(s, kind);
    for (const id of s.achievements || []) {
      if (!beforeAch.has(id)) {
        const info = D.ACHIEVEMENTS.find((a) => a.id === id);
        if (info) showToast(`🏆 実績解除: ${info.name}`);
      }
    }
    const { outcomeMsg, pHp, eHp, logs, rival, div } = res;
    scheduleAutoSave(true);

    // Animate tournament modal
    $('trny-eyebrow').textContent = kind === 'CROWN' ? 'DECEMBER · CROWN CUP' : 'JUNE · SUMMER CUP';
    $('trny-title').textContent = `${kind === 'CROWN' ? '王座決定戦' : '夏季杯'} — ${div.short}`;
    $('trny-bars').innerHTML = `
      <div class="trny-side">
        <div class="kpi-label">${esc(s.guild.name)}（自軍）</div>
        <div class="bar-track" style="margin-top:6px;height:12px"><div id="tb-p" class="bar-fill green" style="width:100%"></div></div>
      </div>
      <div class="trny-side">
        <div class="kpi-label">${esc(rival.name)}（敵）</div>
        <div class="bar-track" style="margin-top:6px;height:12px"><div id="tb-e" class="bar-fill red" style="width:100%"></div></div>
      </div>`;
    const logEl = $('trny-log');
    logEl.innerHTML = '';
    $('trny-result').classList.add('hidden');
    $('btn-trny-close').classList.add('hidden');
    $('modal-tournament').classList.remove('hidden');

    runtime.trnyLines = logs;
    runtime.trnyIdx = 0;
    runtime.trnyDoneCb = () => {
      $('tb-p').style.width = `${pHp}%`;
      $('tb-e').style.width = `${eHp}%`;
      $('trny-result').textContent = outcomeMsg;
      $('trny-result').classList.remove('hidden');
      $('btn-trny-close').classList.remove('hidden');
      addLog(`${kind === 'CROWN' ? '王座決定戦' : '夏季杯'}(${div.short}): ${outcomeMsg}`);
      scheduleAutoSave(true);
      runtime.trnyDoneCb = onDone;
    };

    const step = () => {
      if (runtime.trnyIdx >= runtime.trnyLines.length) {
        if (runtime.trnyDoneCb) runtime.trnyDoneCb();
        return;
      }
      const line = document.createElement('div');
      line.textContent = runtime.trnyLines[runtime.trnyIdx++];
      logEl.appendChild(line);
      logEl.scrollTop = logEl.scrollHeight;
      runtime.trnyTimer = setTimeout(step, Math.round(520 / runtime.trnySpeed));
    };
    clearTimeout(runtime.trnyTimer);
    step();
  }

  function showEnding(isGameOver) {
    const s = runtime.state;
    const ev = E.evaluateEnding(s, isGameOver);
    $('ending-eyebrow').textContent = isGameOver ? 'BANKRUPTCY · GAME OVER' : `YEAR 5 · FINAL EVALUATION (SCORE ${ev.score})`;
    $('ending-title').textContent = isGameOver ? 'ギルド破産…' : `${s.guild.name} 5年次決算`;
    $('ending-rank-badge').textContent = ev.rank;
    const titleEl = $('ending-leader-title');
    if (titleEl) titleEl.textContent = `称号: ${ev.title}`;
    $('ending-summary').innerHTML = `
      <div>最終ランク: <strong>${s.guild.rank}位</strong> / 現金: <strong class="mono">${yen(s.finance.cash)}</strong> / 借入: <strong class="mono">${yen(s.finance.debt)}</strong></div>
      <div>完遂案件: <strong>${s.stats.questsCleared}件</strong>（うちS級 ${s.stats.sQuestCleared}件） / 不正摘発: <strong>${s.stats.fraudCaught}回</strong> / 虚偽報告看破: <strong>${s.stats.liesCaught || 0}回</strong></div>
      <div>大会優勝: 夏季杯 <strong>${s.stats.summerWins}回</strong> / 王座決定戦 <strong>${s.stats.crownWins}回</strong> / 稟議決裁: <strong>${s.stats.ringiResolved || 0}件</strong></div>
      <div>ロスト（殉職）: <strong>${s.stats.losses}名</strong> / 実績達成: <strong>${s.achievements.length}/${D.ACHIEVEMENTS.length}</strong></div>`;
    $('btn-ending-continue').classList.toggle('hidden', isGameOver);
    $('modal-ending').classList.remove('hidden');
    scheduleAutoSave(true);
  }

  // --- Rendering ---
  function renderSlots() {
    const grid = $('slots-grid');
    grid.innerHTML = [1, 2]
      .map((slot) => {
        const sv = runtime.slots[slot];
        if (!sv || !sv.data) {
          return `
            <div class="slot-card">
              <div class="slot-tag"><span>SLOT ${slot}</span><span>EMPTY</span></div>
              <div class="slot-empty-body">
                <div style="font-size:28px;opacity:0.4">＋</div>
                <div>空きスロット（オンライン自動保存）</div>
              </div>
              <div class="slot-actions">
                <button class="btn primary" style="flex:1" data-slot-new="${slot}">新規ギルド設立</button>
              </div>
            </div>`;
        }
        const portraits = ((sv.data.members || []).filter((m) => m.status !== 'DEAD').slice(0, 4))
          .map((m) => `<img src="./assets/${esc(m.portrait)}.webp" alt="${esc(m.name)}" />`)
          .join('');
        const upd = sv.updated_at ? String(sv.updated_at).replace('T', ' ').slice(0, 16) : '';
        return `
          <div class="slot-card">
            <div class="slot-tag"><span>SLOT ${slot}</span><span class="mono">${esc(upd)}</span></div>
            <div class="slot-guild-name">${esc(sv.guild_name || '名無しのギルド')}</div>
            <div class="slot-stats mono">
              <div><div class="slot-stat-k">年月</div><div class="slot-stat-v">Y${sv.year} M${sv.month}</div></div>
              <div><div class="slot-stat-k">ランク</div><div class="slot-stat-v">${sv.rank}位</div></div>
              <div><div class="slot-stat-k">現金</div><div class="slot-stat-v">${yen(sv.cash)}</div></div>
            </div>
            <div class="slot-portraits">${portraits}</div>
            <div class="slot-actions">
              <button class="btn primary strong" style="flex:1" data-slot-load="${slot}">続きから ▶</button>
              <button class="btn danger" data-slot-del="${slot}">削除</button>
            </div>
          </div>`;
      })
      .join('');
  }

  function renderGame() {
    const s = runtime.state;
    if (!s) return;
    const phase = E.getCompanyPhase(s);
    const town = (D.TOWN_SCENES && D.TOWN_SCENES[s.economy]) || { bg: './assets/bg_office.webp' };

    // Topbar HUD
    $('hud-date').textContent = `Y${s.meta.year} M${s.meta.month}${s.meta.year > 5 ? ' (継続)' : ''}`;
    const phaseEl = $('hud-phase');
    if (phaseEl) phaseEl.textContent = `P${phase.id}: ${phase.name}`;
    $('hud-econ').textContent = `景気: ${econLabel(s.economy)}`;
    $('hud-rank').textContent = `ランク ${s.guild.rank}位`;
    const comboEl = $('hud-combo');
    if (comboEl) {
      const c = s.combo || 0;
      comboEl.classList.toggle('hidden', c < 2);
      comboEl.textContent = `🔥 ${c}連勝`;
    }
    $('hud-cash').textContent = yen(s.finance.cash);
    $('hud-cash').className = `hud-val mono ${s.finance.cash >= 0 ? 'pos' : 'neg'}`;
    const cf = forecastCashflow(s);
    $('hud-cf').textContent = `${cf >= 0 ? '+' : ''}${yen(cf)}`;
    $('hud-cf').className = `hud-val mono ${cf >= 0 ? 'pos' : 'neg'}`;
    $('hud-debt').textContent = yen(s.finance.debt);
    $('nav-quest-badge').textContent = String(s.quests.filter((q) => !q.assignedIds.length).length);
    const spBadge = $('nav-sp-badge');
    if (spBadge) {
      const sp = (s.master && s.master.sp) || 0;
      spBadge.classList.toggle('hidden', sp <= 0);
      spBadge.textContent = `SP${sp}`;
    }
    const ringiBadge = $('nav-ringi-badge');
    if (ringiBadge) ringiBadge.classList.toggle('hidden', !s.pendingRingi);

    // Dynamic atmospheric backdrop
    const bgMap = {
      overview: s.finance.cash < 300000 ? './assets/bg_crisis.webp' : town.bg,
      quests: './assets/bg_market.webp',
      members: './assets/bg_office.webp',
      master: './assets/bg_master_hall.webp',
      org: phase.id >= 3 ? './assets/bg_master_hall.webp' : './assets/bg_office.webp',
      tournament: './assets/bg_arena.webp',
      finance: './assets/bg_market.webp',
      ach: './assets/bg_office.webp',
    };
    $('stage-bg').style.backgroundImage = `url('${bgMap[runtime.tab] || './assets/bg_office.webp'}')`;

    document.querySelectorAll('.nav-btn[data-tab]').forEach((b) => {
      b.classList.toggle('active', b.dataset.tab === runtime.tab);
    });

    const stage = $('main-stage');
    if (runtime.tab === 'overview') stage.innerHTML = renderOverview(s);
    else if (runtime.tab === 'quests') stage.innerHTML = renderQuests(s);
    else if (runtime.tab === 'members') stage.innerHTML = renderMembers(s);
    else if (runtime.tab === 'master') stage.innerHTML = renderMaster(s);
    else if (runtime.tab === 'org') stage.innerHTML = renderOrg(s);
    else if (runtime.tab === 'tournament') stage.innerHTML = renderTournament(s);
    else if (runtime.tab === 'finance') stage.innerHTML = renderFinance(s);
    else if (runtime.tab === 'ach') stage.innerHTML = renderAch(s);

    renderInspector(s);
  }

  function renderOverview(s) {
    const ms = D.MILESTONES[Math.min(4, s.meta.year - 1)];
    const fc = monthlyFixedCost(s);
    const recvSum = s.finance.receivables.reduce((a, r) => a + r.amount, 0);
    const nextTourney =
      s.meta.month <= 6
        ? `6月 夏季杯（あと${6 - s.meta.month}ヶ月）`
        : `12月 王座決定戦（あと${12 - s.meta.month}ヶ月）`;
    const hist = s.finance.history.slice(-10);
    const maxAbs = Math.max(100000, ...hist.map((h) => Math.abs(h.profit)));
    const chart = hist.length
      ? `<div class="mini-chart">${hist
          .map((h) => {
            const pct = Math.max(8, Math.round((Math.abs(h.profit) / maxAbs) * 100));
            return `<div class="chart-col"><div class="chart-bar ${h.profit < 0 ? 'neg' : ''}" style="height:${pct}%" title="${h.label}: ${yen(h.profit)}"></div><div class="chart-lbl">${h.label}</div></div>`;
          })
          .join('')}</div>`
      : '<div class="muted">まだ決算履歴がありません。「次の月へ ▶」で最初の月次決算が進みます。</div>';

    const brief = E.getAdvisorBrief(s);
    const town = (D.TOWN_SCENES && D.TOWN_SCENES[s.economy]) || D.TOWN_SCENES.normal;
    return `
      <div class="town-banner">
        <div class="town-banner-bg" style="background-image:url('${town.bg}')"></div>
        <div class="town-banner-shade"></div>
        <div class="town-banner-text">
          <div class="town-banner-k">Y${s.meta.year} M${s.meta.month} · ${esc(town.label)}</div>
          <div class="town-banner-p">${esc(town.text)}</div>
        </div>
      </div>
      <div class="advisor-banner ${brief.tone || 'ok'}">
        <img src="./assets/advisor_secretary.webp" alt="セシリア・クロフォード" />
        <div class="advisor-banner-body">
          <div class="advisor-banner-k">首席参謀セシリア · ${esc(brief.tag)}</div>
          <div class="advisor-banner-t">${esc(brief.title)}</div>
          <div class="advisor-banner-m">${esc(brief.message)}</div>
        </div>
        <button type="button" class="btn small primary" data-open-advisor="live">相談 (G)</button>
      </div>
      <div class="panel">
        <h3><span>${esc(s.guild.name)} — ${ms.title}</span><span class="pill ok">${nextTourney}</span></h3>
        <div class="kpi-grid">
          <div class="kpi"><div class="kpi-label">現金残高</div><div class="kpi-val mono">${yen(s.finance.cash)}</div><div class="kpi-sub">売掛金: ${yen(recvSum)}</div></div>
          <div class="kpi"><div class="kpi-label">月次固定費</div><div class="kpi-val mono">${yen(fc.total)}</div><div class="kpi-sub">監査力: ${Math.round(calcAuditPower(s))}%</div></div>
          <div class="kpi"><div class="kpi-label">在籍メンバー</div><div class="kpi-val">${activeMembers(s).length}名</div><div class="kpi-sub">ロスト累計: ${s.stats.losses}名</div></div>
          <div class="kpi"><div class="kpi-label">実績達成</div><div class="kpi-val">${s.achievements.length}/${D.ACHIEVEMENTS.length}</div><div class="kpi-sub">評判: ${s.guild.reputation}</div></div>
        </div>
      </div>
      <div class="panel">
        <h3><span>年次目標（Year ${ms.year}）</span><span class="pill ${ms.check(s) ? 'ok' : 'warn'}">${ms.check(s) ? '達成済！' : '挑戦中'}</span></h3>
        <div style="font-size:13px">${esc(ms.targetText)}</div>
      </div>
      <div class="panel">
        <h3>月次損益推移（直近）</h3>
        ${chart}
      </div>
      <div class="panel">
        <h3>最新ログ</h3>
        ${s.logs.slice(0, 6).map((l) => `<div style="font-size:12px;padding:3px 0;border-bottom:1px solid rgba(255,255,255,0.04)">${esc(l)}</div>`).join('')}
      </div>`;
  }

  function renderQuests(s) {
    return `
      <div class="panel">
        <h3><span>今月の主要案件（${s.quests.length}件）</span><span class="muted">カード選択 → 右で配置 / ダブルクリックで自動最適配置</span></h3>
        <div class="quest-grid">
          ${s.quests
            .map((q) => {
              const sel = runtime.selectedQuestId === q.id ? 'selected' : '';
              const est = E.estimateQuestChance(s, q, q.assignedIds, false);
              const cls = est.chance >= 75 ? 'hi' : est.chance >= 45 ? 'mid' : 'lo';
              const chanceBar = q.assignedIds.length
                ? `<div class="chance-box">
                    <div class="chance-head"><span>推定成功率</span><span class="chance-val mono ${cls}">${est.chance}%</span></div>
                    <div class="chance-track"><div class="chance-fill ${cls}" style="width:${est.chance}%"></div></div>
                    <div class="chance-break"><span>大成功 ${est.critChance}%</span>${est.missingGate ? '<span style="color:#ff8e88">⚠ S級武勇65+未達</span>' : ''}${est.hiddenWarning ? '<span style="color:#f4d275">◎ 千里眼: 隠れリスク検知</span>' : ''}</div>
                  </div>`
                : `<div class="chance-box"><div class="chance-head"><span class="muted">未配置</span><span class="muted">${D.DEPT_PERKS[q.type] || ''}</span></div></div>`;
              return `
                <div class="quest-card ${sel}" data-pick-quest="${q.id}">
                  <img class="quest-thumb" src="${D.QUEST_THUMBS[q.type]}" alt="${esc(q.type)}" />
                  <div class="quest-body">
                    <div class="quest-title">${esc(q.title)}</div>
                    <div class="quest-meta">
                      <span class="pill ${q.type}">${D.STAT_LABELS[q.type]}</span>
                      ${q.isSRank ? '<span class="pill srank">S級</span>' : ''}
                      <span class="mono">報酬 ${yen(q.reward)}</span>
                      <span>難度 ${q.diffShown}</span>
                      <span>信用 ${q.clientGrade}</span>
                      <span>${q.delay === 0 ? '即時' : `${q.delay}ヶ月後入金`}</span>
                    </div>
                    ${chanceBar}
                    <div style="margin-top:6px;font-size:11px;color:${q.assignedIds.length ? '#7ee787' : '#8b949e'}">
                      配置: ${q.assignedIds.length ? q.assignedIds.map((id) => esc((s.members.find((m) => m.id === id) || {}).name || '')).join(', ') : 'なし'}
                    </div>
                  </div>
                </div>`;
            })
            .join('')}
        </div>
      </div>`;
  }

  function renderMembers(s) {
    return `
      <div class="panel">
        <h3><span>在籍メンバー（${E.aliveMembers(s).length}名 / 上限28名）</span><span class="muted">選択 → 右で面談・昇給・休養・登用</span></h3>
        <div class="member-grid">
          ${s.members
            .map((m) => {
              const sel = runtime.selectedMemberId === m.id ? 'selected' : '';
              const stTag = m.status === 'DEAD' ? '<span class="pill danger">殉職</span>' : m.status === 'QUIT' ? '<span class="pill danger">移籍</span>' : m.status === 'INJURED' ? `<span class="pill warn">負傷${m.recoverMonths}M</span>` : `<span class="pill ${m.contract === 'FULL_TIME' ? 'ok' : 'warn'}">${m.contract === 'FULL_TIME' ? '専属' : 'フリー'}</span>`;
              const isMgr = E.DEPT_IDS.find((d) => s.managers && s.managers[d] === m.id);
              const mgrTag = isMgr ? `<span class="pill srank">${D.STAT_LABELS[isMgr]}部長</span>` : '';
              return `
                <div class="member-card ${sel} ${m.status === 'DEAD' || m.status === 'QUIT' ? 'dead' : ''}" data-pick-member="${m.id}">
                  <img class="member-avatar" src="./assets/${esc(m.portrait)}.webp" alt="${esc(m.name)}" />
                  <div class="member-info">
                    <div class="member-name"><span>${esc(m.name)}</span><span>${mgrTag} ${stTag}</span></div>
                    <div class="member-role">${esc(m.roleLabel)} · ${m.gender === 'F' ? '♀' : '♂'} ${m.age}歳 · 統率${m.leadership || 50} · ${m.contract === 'FULL_TIME' ? `${yen(m.salary)}/月` : '成果報酬'}</div>
                    <div class="mini-stats mono">
                      <span>武:${m.stats.combat}</span><span>探:${m.stats.explore}</span>
                      <span>魔:${m.stats.magic}</span><span>交:${m.stats.negotiate}</span>
                    </div>
                  </div>
                </div>`;
            })
            .join('')}
        </div>
      </div>
      <div class="panel">
        <h3><span>今月の応募・スカウト候補</span><span class="muted">毎月入れ替わり（面接推定値）</span></h3>
        <div class="member-grid">
          ${s.recruits
            .map((r) => {
              const st = r.interviewStats || r.stats;
              return `
              <div class="member-card">
                <img class="member-avatar" src="./assets/${esc(r.portrait)}.webp" alt="${esc(r.name)}" />
                <div class="member-info">
                  <div class="member-name"><span>${esc(r.name)}</span><span class="pill">${r.contract === 'FULL_TIME' ? '専属' : 'フリー'}</span></div>
                  <div class="member-role">${esc(r.roleLabel)} · ${r.gender === 'F' ? '♀' : '♂'} ${r.age}歳 · 統率${r.leadership || 50}</div>
                  <div class="mini-stats mono">
                    <span>武:${st.combat}?</span><span>探:${st.explore}?</span>
                    <span>魔:${st.magic}?</span><span>交:${st.negotiate}?</span>
                  </div>
                  <button class="btn small primary" style="margin-top:6px" data-hire="${r.id}">採用 (${yen(r.contract === 'FULL_TIME' ? 80000 : 20000)})</button>
                </div>
              </div>`;
            })
            .join('')}
        </div>
      </div>`;
  }

  function renderMaster(s) {
    const ms = s.master || { level: 1, exp: 0, nextExp: 100, sp: 0, skills: [] };
    const expPct = Math.min(100, Math.round((ms.exp / Math.max(1, ms.nextExp)) * 100));
    return `
      <div class="master-hero">
        <div class="master-hero-bg" style="background-image:url('./assets/bg_master_hall.webp')"></div>
        <div class="master-hero-in">
          <div>
            <div class="op-eyebrow">GUILD MASTER PROGRESSION</div>
            <h3 style="margin:2px 0 4px;font-size:20px">代表 Lv.${ms.level} <span class="pill srank">SP ${ms.sp}</span></h3>
            <div class="muted" style="font-size:11px">月次決算・案件完遂・大成功・稟議決裁でEXPを獲得し、3系統スキルを解放できます。</div>
          </div>
          <div style="min-width:180px">
            <div style="display:flex;justify-content:space-between;font-size:10px" class="mono"><span>EXP</span><span>${ms.exp} / ${ms.nextExp}</span></div>
            <div class="bar-track" style="height:10px;margin-top:4px"><div class="bar-fill gold" style="width:${expPct}%"></div></div>
          </div>
        </div>
      </div>
      <div class="skill-branches">
        ${D.SKILL_BRANCHES.map((br) => {
          const nodes = D.MASTER_SKILLS.filter((sk) => sk.branch === br.id).sort((a, b) => a.tier - b.tier);
          return `
            <div class="skill-col">
              <div class="skill-col-head" style="color:${br.color}">${esc(br.name)}</div>
              ${nodes
                .map((sk) => {
                  const unlocked = ms.skills.includes(sk.id);
                  const reqOk = !sk.req || ms.skills.includes(sk.req);
                  const canBuy = !unlocked && reqOk && ms.sp > 0;
                  const cls = unlocked ? 'unlocked' : canBuy ? 'ready' : 'locked';
                  const tag = unlocked ? '習得済' : canBuy ? 'SP 1で解放' : !reqOk ? '前提未解放' : 'SP不足';
                  return `
                    <button type="button" class="skill-node ${cls}" ${unlocked || !canBuy ? 'disabled' : ''} data-unlock-skill="${sk.id}">
                      <div class="skill-node-t"><span>${sk.icon} ${esc(sk.name)}</span><span class="pill ${unlocked ? 'ok' : canBuy ? 'srank' : ''}">${tag}</span></div>
                      <div class="skill-node-d">${esc(sk.desc)}</div>
                    </button>`;
                })
                .join('')}
            </div>`;
        }).join('')}
      </div>`;
  }

  function renderOrg(s) {
    const phase = E.getCompanyPhase(s);
    const active = activeMembers(s);
    const ringiBlock = s.pendingRingi
      ? `<div class="panel ringi-card">
          <h3><span>⚡ 未決裁の稟議: ${esc(s.pendingRingi.title)}</span><span class="pill warn">${esc(s.pendingRingi.tag)}</span></h3>
          <div class="muted" style="font-size:12px">${esc(s.pendingRingi.body)}</div>
          <div class="ringi-opts">
            ${s.pendingRingi.options.map((o) => `<button type="button" class="ringi-opt" data-ringi-opt="${esc(o.id)}"><strong>${esc(o.label)}</strong><span>${esc(o.sub)}</span></button>`).join('')}
          </div>
        </div>`
      : `<div class="panel"><h3><span>稟議・決裁ボックス</span><span class="pill ok">未決裁なし</span></h3><div class="muted" style="font-size:12px">現在、経営判断を待つ稟議はありません。月を進めるとコンプライアンス・幹部人事・大型投資などの稟議が上がります。</div></div>`;

    const acquired = s.acquiredRivals || [];
    const councilBlock = phase.id >= 3
      ? `<div class="panel" style="border-color:rgba(210,153,34,0.65);background:linear-gradient(135deg,rgba(48,36,14,0.72),rgba(18,22,32,0.92))">
          <h3><span>♛ 評議会・戦略予算（Phase 3 専用）</span><span class="pill srank">総長特権 解放中</span></h3>
          <div class="div-grid">
            ${D.COUNCIL_BUDGETS.map(
              (b) => `
              <div class="div-card ${(s.councilBudget || 'austerity') === b.id ? 'active' : ''}" data-pick-budget="${b.id}">
                <div class="div-card-title">${esc(b.name)} <span class="mono muted">${b.cost ? `${yen(b.cost)}/月` : '¥0'}</span></div>
                <div class="div-card-desc">${esc(b.desc)}</div>
              </div>`
            ).join('')}
          </div>
        </div>
        <div class="panel" style="border-color:rgba(88,166,255,0.45)">
          <h3><span>🏛 ライバルギルド買収・M&A（傘下 ${acquired.length}/${s.rivals.length}社）</span><span class="muted">買収すると毎月配当を獲得</span></h3>
          <div class="mgr-grid">
            ${s.rivals
              .slice()
              .sort((a, b) => b.rank - a.rank)
              .map((r) => {
                const owned = acquired.includes(r.id);
                const cost = E.getRivalBuyoutCost(r);
                const divAmt = Math.round((120000 + r.power * 3800) / 10000) * 10000;
                return `
                  <div class="mgr-card" style="${owned ? 'border-color:var(--gold);opacity:0.88' : ''}">
                    <div class="mgr-head">
                      <span>${r.rank}位 ${esc(r.name)}</span>
                      <span class="pill ${owned ? 'ok' : r.specialty}">${owned ? '傘下済' : D.STAT_LABELS[r.specialty] || r.specialty}</span>
                    </div>
                    <div class="muted" style="font-size:10px">戦力 ${r.power} / 配当 +${yen(divAmt)}/月</div>
                    <button class="btn small ${owned ? 'ghost' : 'primary'}" ${owned ? 'disabled' : ''} data-buyout-rival="${r.id}">${owned ? '吸収合併済' : `買収 ${yen(cost)}`}</button>
                  </div>`;
              })
              .join('')}
          </div>
        </div>`
      : `<div class="panel"><h3><span>♛ 評議会モード（Phase 3 / 15名で解放）</span><span class="pill warn">あと ${Math.max(0, 15 - E.aliveMembers(s).length)}名</span></h3><div class="muted" style="font-size:12px">在籍15名に到達すると「評議会」が開かれ、<b>部門戦略予算（緊縮〜総力戦）</b>と<b>ライバルギルドの買収・傘下化（M&A）</b>が解放されます。</div></div>`;

    return `
      ${ringiBlock}
      ${councilBlock}
      <div class="panel">
        <h3><span>組織フェイズ: Phase ${phase.id} — ${esc(phase.name)}</span><span class="pill ok">在籍 ${E.aliveMembers(s).length}/28名</span></h3>
        <div class="muted" style="font-size:12px">${esc(phase.desc)}</div>
      </div>
      <div class="panel">
        <h3>ギルド経営方針（EXECUTIVE POLICY）</h3>
        <div class="div-grid">
          ${D.EXEC_POLICIES.map(
            (p) => `
            <div class="div-card ${s.execPolicy === p.id ? 'active' : ''}" data-pick-policy="${p.id}">
              <div class="div-card-title">${esc(p.name)}</div>
              <div class="div-card-desc">${esc(p.desc)}</div>
            </div>`
          ).join('')}
        </div>
      </div>
      <div class="panel">
        <h3><span>幹部任命（統率50以上で任命可）</span><span class="muted">70+で成功率+10% / 85+で大成功解放</span></h3>
        <div class="mgr-grid">
          ${E.DEPT_IDS.map((dept) => {
            const title = D.DEPT_TITLES[dept] || `${D.STAT_LABELS[dept]}長`;
            const curId = s.managers ? s.managers[dept] : null;
            const mgr = curId ? s.members.find((m) => m.id === curId && m.status === 'ACTIVE') : null;
            const lt = mgr ? E.getLeadershipTier(mgr.leadership) : null;
            return `
              <div class="mgr-card">
                <div class="mgr-head">
                  <span class="pill ${dept}">${esc(title)}（${D.STAT_LABELS[dept]}）</span>
                  <span class="muted" style="font-size:11px">${mgr ? `${lt.label} / 統率${mgr.leadership}` : '空席'}</span>
                </div>
                <div class="muted" style="font-size:10px">${esc(D.DEPT_PERKS[dept] || '')}</div>
                <div class="mgr-body">
                  ${mgr ? `<img src="./assets/${esc(mgr.portrait)}.webp" alt="${esc(mgr.name)}" /><div><div style="font-weight:800;font-size:12px">${esc(mgr.name)}</div><div class="muted" style="font-size:10px">委譲枠 ${lt.maxDelegate}名 / 補正+${lt.bonusPct}% · 忠誠 ${estRange(mgr.hidden.loyalty, mgr.revealed)} / 倫理 ${estRange(mgr.hidden.ethics, mgr.revealed)}</div></div>` : '<div class="muted" style="font-size:11px">幹部が未任命です（統率50以上の人材を選択）</div>'}
                </div>
                <select data-set-mgr="${dept}">
                  <option value="">（空席にする）</option>
                  ${active
                    .slice()
                    .sort((a, b) => (b.leadership || 0) - (a.leadership || 0))
                    .map((m) => {
                      const t = E.getLeadershipTier(m.leadership);
                      return `<option value="${m.id}" ${curId === m.id ? 'selected' : ''}>${t.canAppoint ? '' : '× '}${esc(m.name)}（統率${m.leadership || 50}・${t.label} / ${m.age}歳）</option>`;
                    })
                    .join('')}
                </select>
              </div>`;
          }).join('')}
        </div>
      </div>`;
  }

  function renderTournament(s) {
    const standings = [
      ...s.rivals.map((r) => ({ name: r.name, rank: r.rank, power: r.power, spec: r.specialty, isPlayer: false })),
      { name: `${s.guild.name}（自軍）`, rank: s.guild.rank, power: '-', spec: s.selectedDivision, isPlayer: true },
    ].sort((a, b) => a.rank - b.rank || (b.isPlayer ? -1 : 1));
    return `
      <div class="panel">
        <h3><span>出場部門の選択（6月 夏季杯 / 12月 王座決定戦）</span><span class="pill ok">育成方針に合わせて選択可</span></h3>
        <div class="div-grid">
          ${D.DIVISIONS.map(
            (d) => `
            <div class="div-card ${s.selectedDivision === d.id ? 'active' : ''}" data-pick-div="${d.id}">
              <div class="div-card-title">${esc(d.name)}</div>
              <div class="div-card-desc">${esc(d.desc)}</div>
            </div>`
          ).join('')}
        </div>
      </div>
      <div class="panel">
        <h3>作戦方針（TACTICS）</h3>
        <div class="div-grid">
          ${D.TACTICS.map(
            (t) => `
            <div class="div-card ${s.tactic === t.id ? 'active' : ''}" data-pick-tactic="${t.id}">
              <div class="div-card-title">${esc(t.name)}</div>
              <div class="div-card-desc">${esc(t.desc)}</div>
            </div>`
          ).join('')}
        </div>
      </div>
      <div class="panel">
        <h3>ギルド序列・ライバル一覧</h3>
        <table class="data-table">
          <thead><tr><th>順位</th><th>ギルド名</th><th>得意部門</th><th>推定戦力</th></tr></thead>
          <tbody>
            ${standings
              .map(
                (r) => `<tr class="${r.isPlayer ? 'is-player' : ''}"><td class="mono">${r.rank}位</td><td>${esc(r.name)}</td><td><span class="pill ${r.spec}">${D.STAT_LABELS[r.spec] || r.spec}</span></td><td class="mono">${r.power}</td></tr>`
              )
              .join('')}
          </tbody>
        </table>
      </div>`;
  }

  function renderFinance(s) {
    const fc = monthlyFixedCost(s);
    return `
      <div class="panel">
        <h3><span>財務・キャッシュフロー</span><span class="mono">月利 ${(s.finance.interestRate * 100).toFixed(1)}%</span></h3>
        <div class="kpi-grid">
          <div class="kpi"><div class="kpi-label">現金</div><div class="kpi-val mono">${yen(s.finance.cash)}</div></div>
          <div class="kpi"><div class="kpi-label">借入金</div><div class="kpi-val mono">${yen(s.finance.debt)}</div></div>
          <div class="kpi"><div class="kpi-label">給与計</div><div class="kpi-val mono">${yen(fc.salaries)}</div></div>
          <div class="kpi"><div class="kpi-label">設備維持費</div><div class="kpi-val mono">${yen(fc.upkeep)}</div><div class="kpi-sub">間接管理費: ${yen(fc.overhead || 0)}</div></div>
        </div>
        <div style="display:flex;flex-wrap:wrap;gap:8px;margin-top:12px">
          <button class="btn" data-borrow="500000">＋ 融資 ¥500,000</button>
          <button class="btn" data-borrow="1000000">＋ 融資 ¥1,000,000</button>
          <button class="btn primary" data-repay="500000">返済 ¥500,000</button>
          <button class="btn primary" data-repay="4000000">全額返済</button>
        </div>
      </div>
      <div class="panel">
        <h3>売掛金（回収予定）</h3>
        ${
          s.finance.receivables.length
            ? `<table class="data-table"><thead><tr><th>案件</th><th>入金予定</th><th>金額</th></tr></thead><tbody>${s.finance.receivables
                .map((r) => `<tr><td>${esc(r.label)}</td><td class="mono">Y${r.dueYear} M${r.dueMonth}</td><td class="mono">${yen(r.amount)}</td></tr>`)
                .join('')}</tbody></table>`
            : '<div class="muted">未回収の売掛金はありません。</div>'
        }
      </div>
      <div class="panel">
        <h3>設備投資（Lv.1〜5）</h3>
        ${D.FACILITIES.map((f) => {
          const lv = s.facilities[f.id] || 1;
          const cost = f.baseCost + (lv - 1) * f.costStep;
          return `
            <div style="display:flex;justify-content:space-between;align-items:center;gap:10px;padding:10px 0;border-bottom:1px solid var(--border)">
              <div>
                <div style="font-weight:800;font-size:13px">${esc(f.name)} <span class="pill ok">Lv.${lv}/${f.maxLv}</span></div>
                <div class="muted">${esc(f.desc)}（維持費 ${yen(lv * f.upkeepPerLv)}/月）</div>
              </div>
              <button class="btn small primary" ${lv >= f.maxLv ? 'disabled' : ''} data-upgrade="${f.id}">${lv >= f.maxLv ? 'MAX' : `増築 ${yen(cost)}`}</button>
            </div>`;
        }).join('')}
      </div>
      <div class="panel">
        <h3><span>大型投資・資本事業（${(s.projects || []).length}/${D.CAPITAL_PROJECTS.length}）</span><span class="muted">余剰資金の戦略投資・永続強化</span></h3>
        <div class="mgr-grid">
          ${D.CAPITAL_PROJECTS.map((p) => {
            const owned = (s.projects || []).includes(p.id);
            return `
              <div class="mgr-card" style="${owned ? 'border-color:var(--gold);background:rgba(210,153,34,0.10)' : ''}">
                <div class="mgr-head">
                  <span>${p.icon} ${esc(p.name)}</span>
                  <span class="pill ${owned ? 'ok' : 'srank'}">${owned ? '完了' : yen(p.cost)}</span>
                </div>
                <div class="muted" style="font-size:10px">${esc(p.desc)}</div>
                <button class="btn small ${owned ? 'ghost' : 'primary'}" ${owned ? 'disabled' : ''} data-buy-project="${p.id}">${owned ? '稼働中' : `投資する (${yen(p.cost)})`}</button>
              </div>`;
          }).join('')}
        </div>
      </div>
      <div class="panel">
        <h3><span>随時施策（キャッシュ活用）</span><span class="muted">${s.prBoostMonths > 0 ? `PRブースト残り ${s.prBoostMonths}ヶ月 (+15%)` : 'いつでも実行可'}</span></h3>
        <div style="display:flex;flex-wrap:wrap;gap:8px">
          <button class="btn primary" data-bonus-payout="1">💰 全社員ボーナス支給 (¥500k / 忠誠+14・疲労-20)</button>
          <button class="btn primary" data-pr-campaign="1">📣 王都PRキャンペーン (¥1,000k / 評判+10・報酬+15%)</button>
        </div>
      </div>`;
  }

  function renderAch(s) {
    const owned = s.relics || [];
    return `
      <div class="panel">
        <h3><span>戦利品・ギルドレリック（${owned.length}/${D.RELICS.length}）</span><span class="muted">S級案件・大成功でドロップ</span></h3>
        <div class="ach-grid">
          ${D.RELICS.map((r) => {
            const on = owned.includes(r.id);
            return `<div class="ach-card ${on ? 'unlocked' : ''}"><div class="ach-ico">${on ? r.icon : '？'}</div><div><div class="ach-name">${on ? esc(r.name) : '未発見の遺物'}</div><div class="ach-desc">${esc(r.desc)}</div></div></div>`;
          }).join('')}
        </div>
      </div>
      <div class="panel">
        <h3><span>実績トロフィー（${s.achievements.length}/${D.ACHIEVEMENTS.length}）</span></h3>
        <div class="ach-grid">
          ${D.ACHIEVEMENTS.map((a) => {
            const on = s.achievements.includes(a.id);
            return `<div class="ach-card ${on ? 'unlocked' : ''}"><div class="ach-ico">${a.icon}</div><div><div class="ach-name">${esc(a.name)}</div><div class="ach-desc">${esc(a.desc)}</div></div></div>`;
          }).join('')}
        </div>
      </div>
      <div class="panel">
        <h3>活動ログ</h3>
        ${s.logs.slice(0, 30).map((l) => `<div style="font-size:11px;padding:3px 0;border-bottom:1px solid rgba(255,255,255,0.04)" class="mono">${esc(l)}</div>`).join('')}
      </div>`;
  }

  function renderInspector(s) {
    const el = $('inspector');
    if (runtime.tab === 'quests') {
      const q = s.quests.find((x) => x.id === runtime.selectedQuestId) || s.quests[0];
      if (!q) { el.innerHTML = '<div class="muted">案件なし</div>'; return; }
      runtime.selectedQuestId = q.id;
      const est = E.estimateQuestChance(s, q, q.assignedIds, false);
      const cls = est.chance >= 75 ? 'hi' : est.chance >= 45 ? 'mid' : 'lo';
      const breakHtml = q.assignedIds.length
        ? `<div class="chance-box">
            <div class="chance-head"><span>推定成功率（大成功 ${est.critChance}%）</span><span class="chance-val mono ${cls}">${est.chance}%</span></div>
            <div class="chance-track"><div class="chance-fill ${cls}" style="width:${est.chance}%"></div></div>
            <div class="chance-break">${est.breakdown.map((b) => `<span>${esc(b.label)} <b>${esc(b.val)}</b></span>`).join('')}</div>
          </div>`
        : `<div class="chance-box"><div class="muted">メンバーを選択するとリアルタイムで成功率が表示されます。</div></div>`;
      el.innerHTML = `
        <img class="insp-thumb" src="${D.QUEST_THUMBS[q.type]}" alt="" />
        <div class="insp-title">${esc(q.title)}</div>
        <div class="muted">発注元: ${esc(q.client)}（信用 ${q.clientGrade}） / 報酬 ${yen(q.reward)}</div>
        <div class="muted" style="font-size:10px">${D.STAT_LABELS[q.type]}特権: ${esc(D.DEPT_PERKS[q.type] || '')}</div>
        <div class="bar-row"><span>想定難度</span><div class="bar-track"><div class="bar-fill gold" style="width:${q.diffShown}%"></div></div><span class="mono">${q.diffShown}</span></div>
        ${breakHtml}
        <div class="muted" style="margin-top:6px">メンバー配置（最大3名 / クリックで割当）:</div>
        <div class="insp-actions">
          ${activeMembers(s)
            .map((m) => {
              const on = q.assignedIds.includes(m.id);
              return `<button class="btn small ${on ? 'primary' : ''}" data-assign-q="${q.id}" data-assign-m="${m.id}">${on ? '✓ ' : ''}${esc(m.name)}（${D.STAT_LABELS[q.type]}:${m.stats[q.type]} / 疲${m.hidden.stress}）</button>`;
            })
            .join('')}
        </div>`;
      return;
    }

    const m = s.members.find((x) => x.id === runtime.selectedMemberId) || s.members[0];
    if (!m) { el.innerHTML = '<div class="muted">メンバー未選択</div>'; return; }
    runtime.selectedMemberId = m.id;
    const h = m.hidden;
    const lt = E.getLeadershipTier(m.leadership);
    const fl = m.flavor || {};
    const freeInt = E.hasSkill(s, 'org_1');
    el.innerHTML = `
      <img class="insp-portrait" src="./assets/${esc(m.portrait)}.webp" alt="${esc(m.name)}" />
      <div class="insp-title">${esc(m.name)} <span class="muted" style="font-weight:400">${m.gender === 'F' ? '♀' : '♂'} ${m.age}歳</span></div>
      <div class="muted">${fl.epithet ? `【${esc(fl.epithet)}】` : ''}${esc(m.roleLabel)} · ${m.contract === 'FULL_TIME' ? `専属 (${yen(m.salary)}/月)` : 'フリー'}</div>
      <div class="flavor-box">
        <div class="flavor-quote">${esc(E.getMemberQuote(s, m))}</div>
        <div class="flavor-meta">出身: ${esc(fl.origin || '不詳')}</div>
        <div class="flavor-meta">裏の事情: ${m.revealed >= 1 ? esc(fl.secret || '特記事項なし') : '（面談で判明）'}</div>
      </div>
      <div class="bar-row"><span>武勇</span><div class="bar-track"><div class="bar-fill red" style="width:${m.stats.combat}%"></div></div><span class="mono">${m.stats.combat}</span></div>
      <div class="bar-row"><span>探索</span><div class="bar-track"><div class="bar-fill green" style="width:${m.stats.explore}%"></div></div><span class="mono">${m.stats.explore}</span></div>
      <div class="bar-row"><span>魔導</span><div class="bar-track"><div class="bar-fill purple" style="width:${m.stats.magic}%"></div></div><span class="mono">${m.stats.magic}</span></div>
      <div class="bar-row"><span>交渉</span><div class="bar-track"><div class="bar-fill gold" style="width:${m.stats.negotiate}%"></div></div><span class="mono">${m.stats.negotiate}</span></div>
      <div class="bar-row"><span>統率</span><div class="bar-track"><div class="bar-fill" style="width:${m.leadership || 50}%"></div></div><span class="mono">${m.leadership || 50}(${lt.label})</span></div>
      <div class="muted" style="margin-top:4px">内部特性（調査精度: ${m.revealed === 2 ? '確定' : m.revealed === 1 ? '中' : '粗い'}）</div>
      <div style="display:grid;grid-template-columns:1fr 1fr;gap:4px;font-size:11px" class="mono">
        <span>忠誠: ${estRange(h.loyalty, m.revealed)}</span>
        <span>倫理: ${estRange(h.ethics, m.revealed)}</span>
        <span>野心: ${estRange(h.ambition, m.revealed)}</span>
        <span>疲労: ${h.stress}</span>
      </div>
      ${
        m.status !== 'DEAD' && m.status !== 'QUIT'
          ? `<div class="insp-actions">
              <div class="insp-row">
                <button class="btn small" style="flex:1" data-mact="interview" data-mid="${m.id}">面談 (${freeInt ? '無料' : '¥30k'})</button>
                <button class="btn small" style="flex:1" data-mact="rest" data-mid="${m.id}">休養 (¥20k)</button>
              </div>
              <div class="insp-row">
                ${m.contract === 'FULL_TIME' ? `<button class="btn small primary" style="flex:1" data-mact="raise" data-mid="${m.id}">昇給 (+¥15k)</button>` : `<button class="btn small primary" style="flex:1" data-mact="convert" data-mid="${m.id}">専属登用 (¥120k)</button>`}
                <button class="btn small" data-mact="row" data-mid="${m.id}">${m.row === 'FRONT' ? '後衛へ' : '前衛へ'}</button>
              </div>
              <button class="btn small danger" data-mact="dismiss" data-mid="${m.id}">解雇・契約終了</button>
            </div>`
          : `<div class="pill danger" style="text-align:center">${m.status === 'DEAD' ? '殉職（ロスト）' : '他ギルドへ移籍'}</div>`
      }`;
  }

  // --- Event Bindings ---
  function bindEvents() {
    $('scene-opening').addEventListener('click', finishOpening);
    $('btn-title-start').addEventListener('click', async () => {
      showScene('scene-slots');
      await loadCloudSlots();
    });
    $('btn-title-back').addEventListener('click', () => { window.location.href = '../'; });
    $('btn-slots-back').addEventListener('click', () => showScene('scene-title'));
    $('btn-slots-refresh').addEventListener('click', loadCloudSlots);

    $('slots-grid').addEventListener('click', async (e) => {
      const loadBtn = e.target.closest('[data-slot-load]');
      const newBtn = e.target.closest('[data-slot-new]');
      const delBtn = e.target.closest('[data-slot-del]');
      if (loadBtn) {
        const slot = Number(loadBtn.dataset.slotLoad);
        const sv = runtime.slots[slot];
        if (!sv || !sv.data) return;
        runtime.activeSlot = slot;
        runtime.state = E.migrateState(sv.data);
        await playTransition(`SLOT ${slot} · LOADING`, sv.guild_name, `Y${sv.year} M${sv.month} — ランク ${sv.rank}位`, 700);
        showScene('scene-game');
        renderGame();
      } else if (newBtn) {
        runtime.creatingSlot = Number(newBtn.dataset.slotNew);
        $('new-guild-slot').textContent = String(runtime.creatingSlot);
        $('new-guild-name').value = '';
        $('new-guild-panel').classList.remove('hidden');
        setTimeout(() => $('new-guild-name').focus(), 20);
      } else if (delBtn) {
        await deleteCloudSlot(Number(delBtn.dataset.slotDel));
      }
    });

    $('btn-new-guild-cancel').addEventListener('click', () => $('new-guild-panel').classList.add('hidden'));
    $('btn-new-guild-start').addEventListener('click', async () => {
      const slot = runtime.creatingSlot || 1;
      const name = $('new-guild-name').value.trim() || '蒼月の商剣会';
      runtime.activeSlot = slot;
      runtime.state = createNewGameState(name);
      $('new-guild-panel').classList.add('hidden');
      scheduleAutoSave(true);
      await playTransition('NEW GUILD FOUNDED', name, 'YEAR 1 — MONTH 1 開幕', 780);
      showScene('scene-game');
      renderGame();
      if (!runtime.state.seenBriefings.includes('intro')) {
        runtime.state.seenBriefings.push('intro');
        scheduleAutoSave(true);
        openAdvisorModal('intro');
      }
    });

    $('login-form').addEventListener('submit', async (e) => {
      e.preventDefault();
      const tok = $('login-token').value.trim();
      if (!tok) return;
      runtime.token = tok;
      try { localStorage.setItem(LS_TOKEN_KEY, tok); } catch {}
      $('login-overlay').classList.add('hidden');
      await loadCloudSlots();
    });

    $('btn-theme').addEventListener('click', () => applyTheme(runtime.theme === 'pc98' ? 'modern' : 'pc98'));
    const sfxBtn = $('btn-sfx');
    if (sfxBtn && SFX) {
      sfxBtn.textContent = SFX.isEnabled() ? '🔊' : '🔇';
      sfxBtn.addEventListener('click', () => {
        const on = SFX.toggle();
        sfxBtn.textContent = on ? '🔊' : '🔇';
        showToast(on ? '効果音 ON' : '効果音 OFF');
      });
    }
    $('btn-next-month').addEventListener('click', advanceMonth);
    $('btn-to-title').addEventListener('click', () => {
      scheduleAutoSave(true);
      showScene('scene-title');
    });

    document.querySelectorAll('.nav-btn[data-tab]').forEach((b) => {
      b.addEventListener('click', () => {
        if (SFX) SFX.click();
        runtime.tab = b.dataset.tab;
        renderGame();
      });
    });

    $('main-stage').addEventListener('click', (e) => {
      const skBtn = e.target.closest('[data-unlock-skill]');
      if (skBtn && runtime.state) {
        const res = E.unlockMasterSkill(runtime.state, skBtn.dataset.unlockSkill);
        showToast(res.msg);
        if (res.ok && SFX) SFX.levelup();
        scheduleAutoSave(true);
        renderGame();
        return;
      }
      const q = e.target.closest('[data-pick-quest]');
      if (q) { runtime.selectedQuestId = q.dataset.pickQuest; renderGame(); return; }
      const m = e.target.closest('[data-pick-member]');
      if (m) { runtime.selectedMemberId = m.dataset.pickMember; renderGame(); return; }
      const hire = e.target.closest('[data-hire]');
      if (hire) { hireRecruit(hire.dataset.hire); return; }
      const div = e.target.closest('[data-pick-div]');
      if (div) { runtime.state.selectedDivision = div.dataset.pickDiv; scheduleAutoSave(); renderGame(); return; }
      const tac = e.target.closest('[data-pick-tactic]');
      if (tac) { runtime.state.tactic = tac.dataset.pickTactic; scheduleAutoSave(); renderGame(); return; }
      const pol = e.target.closest('[data-pick-policy]');
      if (pol) { runtime.state.execPolicy = pol.dataset.pickPolicy; showToast(`経営方針を変更しました`); scheduleAutoSave(); renderGame(); return; }
      const rg = e.target.closest('[data-ringi-opt]');
      if (rg) {
        const msg = E.resolveRingi(runtime.state, rg.dataset.ringiOpt);
        if (msg) showToast(msg);
        scheduleAutoSave(true);
        renderGame();
        return;
      }
      const br = e.target.closest('[data-borrow]');
      if (br) { borrow(Number(br.dataset.borrow)); return; }
      const rp = e.target.closest('[data-repay]');
      if (rp) { repay(Number(rp.dataset.repay)); return; }
      const up = e.target.closest('[data-upgrade]');
      if (up) { upgradeFacility(up.dataset.upgrade); return; }
      const bg = e.target.closest('[data-pick-budget]');
      if (bg && runtime.state) {
        runtime.state.councilBudget = bg.dataset.pickBudget;
        const b = D.COUNCIL_BUDGETS.find((x) => x.id === bg.dataset.pickBudget);
        if (SFX) SFX.click();
        showToast(`戦略予算を「${b ? b.name : ''}」に変更しました`);
        scheduleAutoSave(true);
        renderGame();
        return;
      }
      const proj = e.target.closest('[data-buy-project]');
      if (proj && runtime.state) {
        const res = E.buyCapitalProject(runtime.state, proj.dataset.buyProject);
        showToast(res.msg);
        if (res.ok && SFX) SFX[res.lvUp ? 'levelup' : 'critical']();
        scheduleAutoSave(true);
        renderGame();
        return;
      }
      const bo = e.target.closest('[data-buyout-rival]');
      if (bo && runtime.state) {
        const res = E.buyoutRivalGuild(runtime.state, bo.dataset.buyoutRival);
        showToast(res.msg);
        if (res.ok && SFX) SFX.critical();
        scheduleAutoSave(true);
        renderGame();
        return;
      }
      const bon = e.target.closest('[data-bonus-payout]');
      if (bon && runtime.state) {
        const res = E.runBonusPayout(runtime.state);
        showToast(res.msg);
        if (res.ok && SFX) SFX.success();
        scheduleAutoSave(true);
        renderGame();
        return;
      }
      const pr = e.target.closest('[data-pr-campaign]');
      if (pr && runtime.state) {
        const res = E.runPRCampaign(runtime.state);
        showToast(res.msg);
        if (res.ok && SFX) SFX.success();
        scheduleAutoSave(true);
        renderGame();
        return;
      }
    });

    $('main-stage').addEventListener('change', (e) => {
      const sel = e.target.closest('[data-set-mgr]');
      if (sel && runtime.state) {
        const val = sel.value || null;
        const res = E.setManager(runtime.state, sel.dataset.setMgr, val);
        if (res && res.msg) showToast(res.msg);
        if (res && res.ok && SFX) SFX.assign();
        scheduleAutoSave(true);
        renderGame();
      }
    });

    $('modal-ringi').addEventListener('click', (e) => {
      const rg = e.target.closest('[data-ringi-opt]');
      if (!rg || !runtime.state) return;
      const msg = E.resolveRingi(runtime.state, rg.dataset.ringiOpt);
      $('modal-ringi').classList.add('hidden');
      if (msg) showToast(msg);
      scheduleAutoSave(true);
      renderGame();
    });
    $('btn-ringi-later').addEventListener('click', () => $('modal-ringi').classList.add('hidden'));

    $('inspector').addEventListener('click', (e) => {
      const a = e.target.closest('[data-assign-q]');
      if (a) { toggleAssign(a.dataset.assignQ, a.dataset.assignM); return; }
      const act = e.target.closest('[data-mact]');
      if (act) { memberAction(act.dataset.mid, act.dataset.mact); return; }
    });

    $('btn-month-close').addEventListener('click', () => {
      $('modal-month').classList.add('hidden');
      if (runtime.state && runtime.state.pendingRingi) openRingiModal();
    });
    $('btn-trny-speed').addEventListener('click', () => {
      runtime.trnySpeed = runtime.trnySpeed === 1 ? 2 : runtime.trnySpeed === 2 ? 4 : 1;
      $('btn-trny-speed').textContent = `速度: ${runtime.trnySpeed}x`;
    });
    $('btn-trny-skip').addEventListener('click', () => {
      clearTimeout(runtime.trnyTimer);
      const logEl = $('trny-log');
      while (runtime.trnyIdx < runtime.trnyLines.length) {
        const div = document.createElement('div');
        div.textContent = runtime.trnyLines[runtime.trnyIdx++];
        logEl.appendChild(div);
      }
      logEl.scrollTop = logEl.scrollHeight;
      if (runtime.trnyDoneCb) runtime.trnyDoneCb();
    });
    $('btn-trny-close').addEventListener('click', () => {
      $('modal-tournament').classList.add('hidden');
      const cb = runtime.trnyDoneCb;
      runtime.trnyDoneCb = null;
      if (cb) cb();
    });
    $('btn-ending-continue').addEventListener('click', () => {
      runtime.state.meta.endless = true;
      $('modal-ending').classList.add('hidden');
      scheduleAutoSave(true);
      renderGame();
    });
    $('btn-ending-title').addEventListener('click', () => {
      $('modal-ending').classList.add('hidden');
      showScene('scene-title');
    });

    // --- Advisor / Chief of Staff Briefing Modal (G) ---
    let advisorCtaTab = null;
    function openAdvisorModal(trigger) {
      const s = runtime.state;
      if (!s) return;
      const b = E.getAdvisorBrief(s, trigger === 'live' ? undefined : trigger);
      $('advisor-modal-tag').textContent = `セシリア・クロフォード · ${b.tag}`;
      $('advisor-modal-title').textContent = b.title;
      $('advisor-modal-msg').textContent = b.message;
      $('advisor-modal-tips').innerHTML = (b.tips || []).map((t) => `<li>${esc(t)}</li>`).join('');
      advisorCtaTab = b.ctaTab || null;
      const ctaBtn = $('btn-advisor-cta');
      if (advisorCtaTab) {
        ctaBtn.textContent = b.ctaLabel || '対応画面を開く';
        ctaBtn.classList.remove('hidden');
      } else {
        ctaBtn.classList.add('hidden');
      }
      $('modal-advisor').classList.remove('hidden');
    }

    function maybeTriggerPhaseBriefing() {
      const s = runtime.state;
      if (!s) return;
      const curPhase = E.getCompanyPhase(s).id;
      if (curPhase > (s.lastPhase || 1)) {
        s.lastPhase = curPhase;
        const key = curPhase === 3 ? 'phase3' : 'phase2';
        if (!s.seenBriefings.includes(key)) {
          s.seenBriefings.push(key);
          scheduleAutoSave(true);
          openAdvisorModal(key);
        }
      }
    }

    $('btn-advisor').addEventListener('click', () => openAdvisorModal('live'));
    $('btn-advisor-close').addEventListener('click', () => $('modal-advisor').classList.add('hidden'));
    $('btn-advisor-cta').addEventListener('click', () => {
      $('modal-advisor').classList.add('hidden');
      if (advisorCtaTab) {
        runtime.tab = advisorCtaTab;
        renderGame();
      }
    });
    $('main-stage').addEventListener('click', (e) => {
      const adv = e.target.closest('[data-open-advisor]');
      if (adv) { openAdvisorModal(adv.dataset.openAdvisor); return; }
      const hire = e.target.closest('[data-hire]');
      if (hire) { setTimeout(maybeTriggerPhaseBriefing, 80); }
    });

    // --- Controls Help Modal ---
    $('btn-help').addEventListener('click', () => $('modal-help').classList.toggle('hidden'));
    $('btn-help-close').addEventListener('click', () => $('modal-help').classList.add('hidden'));

    // --- Mouse QoL: Double-click a quest card to auto-assign the best available member ---
    $('main-stage').addEventListener('dblclick', (e) => {
      const qEl = e.target.closest('[data-pick-quest]');
      if (!qEl || !runtime.state) return;
      quickAutoAssignQuest(qEl.dataset.pickQuest);
    });

    function quickAutoAssignQuest(questId) {
      const s = runtime.state;
      const q = s && s.quests.find((x) => x.id === questId);
      if (!q) return;
      if (q.assignedIds.length >= 3) {
        showToast('この案件は満員です（最大3名）');
        return;
      }
      const busyIds = new Set(s.quests.flatMap((oq) => oq.assignedIds));
      const candidates = activeMembers(s)
        .filter((m) => !busyIds.has(m.id))
        .sort((a, b) => (b.stats[q.type] || 0) - (a.stats[q.type] || 0));
      const pickBest = candidates[0] || activeMembers(s).find((m) => !q.assignedIds.includes(m.id));
      if (!pickBest) {
        showToast('配置できるメンバーがいません');
        return;
      }
      toggleAssign(q.id, pickBest.id);
      showToast(`${pickBest.name} を「${q.title}」へ自動配置しました`);
    }

    // --- Unified Scene-Aware Navigation Helpers (Keyboard + Gamepad) ---
    const TAB_ORDER = ['overview', 'quests', 'members', 'master', 'org', 'tournament', 'finance', 'ach'];
    let slotCursor = 1;

    function currentScene() {
      if (!$('scene-opening').classList.contains('hidden')) return 'opening';
      if (!$('scene-title').classList.contains('hidden')) return 'title';
      if (!$('scene-slots').classList.contains('hidden')) return 'slots';
      return 'game';
    }

    function openHelpToggle() {
      $('modal-help').classList.toggle('hidden');
    }

    function highlightSlotCursor() {
      document.querySelectorAll('.slot-card').forEach((el, idx) => {
        el.classList.toggle('kb-focus', idx + 1 === slotCursor);
      });
    }

    function cycleTab(delta) {
      const idx = TAB_ORDER.indexOf(runtime.tab);
      runtime.tab = TAB_ORDER[(idx + delta + TAB_ORDER.length) % TAB_ORDER.length];
      renderGame();
    }

    function moveGameSelection(delta) {
      const s = runtime.state;
      if (!s) return;
      if (runtime.tab === 'quests' && s.quests.length) {
        const idx = Math.max(0, s.quests.findIndex((q) => q.id === runtime.selectedQuestId));
        runtime.selectedQuestId = s.quests[(idx + delta + s.quests.length) % s.quests.length].id;
        renderGame();
      } else if (runtime.tab === 'members' && s.members.length) {
        const idx = Math.max(0, s.members.findIndex((m) => m.id === runtime.selectedMemberId));
        runtime.selectedMemberId = s.members[(idx + delta + s.members.length) % s.members.length].id;
        renderGame();
      } else if (runtime.tab === 'tournament') {
        const ids = D.DIVISIONS.map((d) => d.id);
        const idx = Math.max(0, ids.indexOf(s.selectedDivision));
        s.selectedDivision = ids[(idx + delta + ids.length) % ids.length];
        scheduleAutoSave();
        renderGame();
      } else {
        cycleTab(delta);
      }
    }

    function handleActionConfirm() {
      if (!$('modal-help').classList.contains('hidden')) { $('modal-help').classList.add('hidden'); return; }
      if (!$('modal-month').classList.contains('hidden')) { $('modal-month').classList.add('hidden'); return; }
      if (!$('modal-tournament').classList.contains('hidden')) {
        if (!$('btn-trny-close').classList.contains('hidden')) $('btn-trny-close').click();
        else $('btn-trny-skip').click();
        return;
      }
      if (!$('modal-ending').classList.contains('hidden')) {
        if (!$('btn-ending-continue').classList.contains('hidden')) $('btn-ending-continue').click();
        else $('btn-ending-title').click();
        return;
      }
      const sc = currentScene();
      if (sc === 'opening') { finishOpening(); return; }
      if (sc === 'title') { $('btn-title-start').click(); return; }
      if (sc === 'slots') {
        const sv = runtime.slots[slotCursor];
        if (sv && sv.data) {
          const btn = document.querySelector(`[data-slot-load="${slotCursor}"]`);
          if (btn) btn.click();
        } else {
          const btn = document.querySelector(`[data-slot-new="${slotCursor}"]`);
          if (btn) btn.click();
        }
        return;
      }
      if (sc === 'game' && runtime.tab === 'quests' && runtime.selectedQuestId) {
        quickAutoAssignQuest(runtime.selectedQuestId);
      } else if (sc === 'game' && runtime.tab === 'overview') {
        advanceMonth();
      }
    }

    function handleActionBack() {
      if (!$('modal-advisor').classList.contains('hidden')) { $('modal-advisor').classList.add('hidden'); return; }
      if (!$('modal-help').classList.contains('hidden')) { $('modal-help').classList.add('hidden'); return; }
      if (!$('modal-ringi').classList.contains('hidden')) { $('modal-ringi').classList.add('hidden'); return; }
      if (!$('modal-month').classList.contains('hidden')) { $('modal-month').classList.add('hidden'); return; }
      if (!$('new-guild-panel').classList.contains('hidden')) { $('new-guild-panel').classList.add('hidden'); return; }
      if (!$('modal-tournament').classList.contains('hidden') && !$('btn-trny-close').classList.contains('hidden')) {
        $('btn-trny-close').click();
        return;
      }
      const sc = currentScene();
      if (sc === 'opening') { finishOpening(); return; }
      if (sc === 'slots') { showScene('scene-title'); return; }
      if (sc === 'title' || sc === 'game') { window.location.href = '../'; }
    }

    // --- Global Keyboard Shortcuts ---
    document.addEventListener('keydown', (e) => {
      if (e.key === 'F1') { e.preventDefault(); window.location.href = '../?screen=help'; return; }
      if (e.key === 'F2') { e.preventDefault(); window.location.href = '../?screen=chat'; return; }
      if (e.key === 'F3') { e.preventDefault(); window.location.href = '../?screen=bbs'; return; }
      if (e.key === 'F4') { e.preventDefault(); window.location.href = '../?screen=settings'; return; }
      if (e.key === 'F5') { e.preventDefault(); window.location.href = '../?screen=games'; return; }

      const sc = currentScene();
      if (sc === 'opening') {
        if (e.key === 'Enter' || e.key === ' ' || e.key === 'Escape') {
          e.preventDefault();
          finishOpening();
        }
        return;
      }

      const inInput = ['INPUT', 'TEXTAREA', 'SELECT'].includes((document.activeElement || {}).tagName);
      if (inInput) {
        if (e.key === 'Escape') {
          e.preventDefault();
          handleActionBack();
        }
        return;
      }

      if (e.key === '?') { e.preventDefault(); openHelpToggle(); return; }
      if ((e.key === 'g' || e.key === 'G') && sc === 'game') {
        e.preventDefault();
        if ($('modal-advisor').classList.contains('hidden')) openAdvisorModal('live');
        else $('modal-advisor').classList.add('hidden');
        return;
      }
      if (e.key === 'v' || e.key === 'V') { applyTheme(runtime.theme === 'pc98' ? 'modern' : 'pc98'); return; }
      if (e.key === 'Escape') { e.preventDefault(); handleActionBack(); return; }

      // Active modals
      if (!$('modal-tournament').classList.contains('hidden')) {
        if (e.key === 's' || e.key === 'S') { e.preventDefault(); $('btn-trny-speed').click(); }
        else if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); handleActionConfirm(); }
        return;
      }
      if (!$('modal-month').classList.contains('hidden') || !$('modal-ending').classList.contains('hidden') || !$('modal-help').classList.contains('hidden')) {
        if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); handleActionConfirm(); }
        return;
      }

      if (sc === 'title') {
        if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); $('btn-title-start').click(); }
        return;
      }

      if (sc === 'slots') {
        if (e.key === 'ArrowLeft' || e.key === 'h' || e.key === '1') { e.preventDefault(); slotCursor = 1; highlightSlotCursor(); }
        else if (e.key === 'ArrowRight' || e.key === 'l' || e.key === '2') { e.preventDefault(); slotCursor = 2; highlightSlotCursor(); }
        else if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); handleActionConfirm(); }
        else if (e.key === 'd' || e.key === 'D' || e.key === 'Delete') { e.preventDefault(); deleteCloudSlot(slotCursor); }
        else if (e.key === 'r' || e.key === 'R') { e.preventDefault(); loadCloudSlots(); }
        return;
      }

      if (sc === 'game') {
        if (e.key >= '1' && e.key <= '8') {
          e.preventDefault();
          runtime.tab = TAB_ORDER[Number(e.key) - 1];
          renderGame();
        } else if (e.key === 'Tab') {
          e.preventDefault();
          cycleTab(e.shiftKey ? -1 : 1);
        } else if (e.key === 'ArrowRight' || e.key === 'l' || e.key === 'ArrowDown' || e.key === 'j') {
          e.preventDefault();
          moveGameSelection(1);
        } else if (e.key === 'ArrowLeft' || e.key === 'h' || e.key === 'ArrowUp' || e.key === 'k') {
          e.preventDefault();
          moveGameSelection(-1);
        } else if (e.key === 'n' || e.key === 'N') {
          e.preventDefault();
          advanceMonth();
        } else if ((e.key === ' ' || e.key === 'a' || e.key === 'A') && runtime.tab === 'quests' && runtime.selectedQuestId) {
          e.preventDefault();
          quickAutoAssignQuest(runtime.selectedQuestId);
        } else if (e.key === 'Enter') {
          e.preventDefault();
          handleActionConfirm();
        } else if (runtime.tab === 'members' && runtime.selectedMemberId) {
          const m = runtime.state && runtime.state.members.find((x) => x.id === runtime.selectedMemberId);
          if (!m) return;
          if (e.key === 'm' || e.key === 'M') { e.preventDefault(); memberAction(m.id, 'interview'); }
          else if (e.key === 'r' || e.key === 'R') { e.preventDefault(); memberAction(m.id, 'rest'); }
          else if (e.key === 'u' || e.key === 'U') {
            e.preventDefault();
            memberAction(m.id, m.contract === 'FULL_TIME' ? 'raise' : 'convert');
          }
        }
      }
    });

    // --- Web Gamepad API Support ---
    const padPrev = {};
    let lastStickMove = 0;

    function updatePadBadge() {
      const pads = navigator.getGamepads ? Array.from(navigator.getGamepads()).filter(Boolean) : [];
      $('hud-pad').classList.toggle('hidden', pads.length === 0);
    }
    window.addEventListener('gamepadconnected', (e) => {
      updatePadBadge();
      showToast(`🎮 コントローラー接続: ${e.gamepad.id.slice(0, 28)}`);
    });
    window.addEventListener('gamepaddisconnected', () => {
      updatePadBadge();
      showToast('🎮 コントローラー切断');
    });

    function pollGamepad() {
      const pads = navigator.getGamepads ? navigator.getGamepads() : [];
      const gp = pads && Array.from(pads).find(Boolean);
      if (gp) {
        const now = performance.now();
        const pressed = (idx) => {
          const isDown = !!(gp.buttons[idx] && gp.buttons[idx].pressed);
          const wasDown = !!padPrev[idx];
          padPrev[idx] = isDown;
          return isDown && !wasDown;
        };

        const sc = currentScene();
        // A (0): Confirm / Enter
        if (pressed(0)) handleActionConfirm();
        // B (1): Back / Escape
        if (pressed(1)) handleActionBack();
        // X (2): Context action (auto-assign / interview / speed / theme)
        if (pressed(2)) {
          if (!$('modal-tournament').classList.contains('hidden')) $('btn-trny-speed').click();
          else if (sc === 'game' && runtime.tab === 'quests' && runtime.selectedQuestId) quickAutoAssignQuest(runtime.selectedQuestId);
          else if (sc === 'game' && runtime.tab === 'members' && runtime.selectedMemberId) memberAction(runtime.selectedMemberId, 'interview');
          else applyTheme(runtime.theme === 'pc98' ? 'modern' : 'pc98');
        }
        // Y (3): Next Month (game) / Delete slot (slots)
        if (pressed(3)) {
          if (sc === 'game' && !$('modal-tournament').classList.contains('hidden')) $('btn-trny-skip').click();
          else if (sc === 'game') advanceMonth();
          else if (sc === 'slots') deleteCloudSlot(slotCursor);
        }
        // LB (4) / RB (5): Tab switching
        if (pressed(4) && sc === 'game') cycleTab(-1);
        if (pressed(5) && sc === 'game') cycleTab(1);
        // Select (8): Help
        if (pressed(8)) openHelpToggle();
        // Start (9): Next Month / Skip / Confirm
        if (pressed(9)) {
          if (sc === 'game' && $('modal-tournament').classList.contains('hidden') && $('modal-month').classList.contains('hidden')) advanceMonth();
          else handleActionConfirm();
        }
        // D-Pad (12=Up, 13=Down, 14=Left, 15=Right)
        if (pressed(12) || pressed(14)) {
          if (sc === 'slots') { slotCursor = 1; highlightSlotCursor(); }
          else if (sc === 'game') moveGameSelection(-1);
        }
        if (pressed(13) || pressed(15)) {
          if (sc === 'slots') { slotCursor = 2; highlightSlotCursor(); }
          else if (sc === 'game') moveGameSelection(1);
        }
        // Left stick debounce
        const axX = gp.axes[0] || 0;
        const axY = gp.axes[1] || 0;
        if (now - lastStickMove > 220) {
          if (axX < -0.6 || axY < -0.6) {
            lastStickMove = now;
            if (sc === 'slots') { slotCursor = 1; highlightSlotCursor(); }
            else if (sc === 'game') moveGameSelection(-1);
          } else if (axX > 0.6 || axY > 0.6) {
            lastStickMove = now;
            if (sc === 'slots') { slotCursor = 2; highlightSlotCursor(); }
            else if (sc === 'game') moveGameSelection(1);
          }
        }
      }
      requestAnimationFrame(pollGamepad);
    }
    requestAnimationFrame(pollGamepad);
  }

  function init() {
    runtime.proxyUrl = (localStorage.getItem(LS_PROXY_KEY) || DEFAULT_PROXY_URL).trim();
    runtime.token = (localStorage.getItem(LS_TOKEN_KEY) || '').trim();
    applyTheme(localStorage.getItem(LS_THEME_KEY) || 'modern');
    initOpeningParticles();
    bindEvents();
    showScene('scene-opening');
    runtime.opTimer = setTimeout(finishOpening, 3400);
  }

  init();
})();
