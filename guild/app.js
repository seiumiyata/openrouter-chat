(() => {
  'use strict';

  const D = window.GUILD_DATA;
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

  // --- Game State Factory ---
  function makeMember(template, idNum, contractOverride) {
    const p = template || pick(D.PORTRAITS);
    const portraitId = template ? template.portrait : p.id;
    const roleLabel = template ? template.roleLabel : p.role;
    const contract = contractOverride || (template ? template.contract : (Math.random() < 0.65 ? 'FULL_TIME' : 'FREELANCE'));
    const stats = template
      ? { ...template.stats }
      : {
          combat: rand(26, 68),
          explore: rand(26, 68),
          magic: rand(22, 68),
          negotiate: rand(24, 68),
        };
    if (!template) {
      if (portraitId.includes('warrior')) stats.combat = rand(56, 82);
      if (portraitId.includes('scout')) stats.explore = rand(56, 82);
      if (portraitId.includes('mage')) stats.magic = rand(56, 82);
      if (portraitId.includes('nego')) stats.negotiate = rand(56, 82);
      if (portraitId === 'char_ace') {
        stats.combat = rand(70, 88);
        stats.magic = rand(65, 84);
        stats.explore = rand(60, 78);
        stats.negotiate = rand(54, 72);
      }
      if (portraitId === 'char_veteran') {
        stats.combat = rand(62, 78);
        stats.negotiate = rand(58, 76);
      }
    }
    const powerAvg = (stats.combat + stats.explore + stats.magic + stats.negotiate) / 4;
    const hidden = template
      ? { ...template.hidden }
      : {
          loyalty: rand(42, 82),
          ethics: rand(35, 88),
          ambition: rand(30, 85),
          stress: rand(6, 22),
        };
    return {
      id: `m_${idNum}`,
      name: template ? template.name : pick(D.FIRST_NAMES),
      portrait: portraitId,
      roleLabel,
      contract,
      salary: template ? template.salary : Math.round((78000 + powerAvg * 1450) / 1000) * 1000,
      age: template ? template.age : (portraitId === 'char_veteran' ? rand(39, 44) : rand(20, 32)),
      stats,
      hidden,
      revealed: 0, // 0=rough, 1=narrow, 2=exact (increased by Interview / Audit)
      status: 'ACTIVE', // ACTIVE | INJURED | DEAD | QUIT
      recoverMonths: 0,
      row: stats.combat >= stats.magic ? 'FRONT' : 'BACK',
      inSquad: true,
    };
  }

  function genMonthlyQuests(s) {
    const count = rand(3, 5);
    const types = ['combat', 'explore', 'magic', 'negotiate'];
    const quests = [];
    const tierMax = s.meta.year >= 4 || s.guild.rank <= 3 ? 3 : s.meta.year >= 2 || s.guild.rank <= 7 ? 2 : 1;
    const econMult = s.economy === 'boom' ? 1.2 : s.economy === 'recession' ? 0.84 : s.economy === 'special' ? 1.3 : 1.0;

    for (let i = 0; i < count; i++) {
      const type = i < 4 ? types[i] : pick(types);
      const tList = D.QUEST_TEMPLATES[type];
      const tier = Math.min(tierMax, rand(0, tierMax));
      const tpl = tList[tier];
      const reward = Math.round((tpl.reward * econMult * (0.9 + Math.random() * 0.25)) / 1000) * 1000;
      const hiddenBonus = Math.random() < 0.35 ? rand(12, 26) : 0;
      const isFake = Math.random() < (s.meta.year >= 2 ? 0.1 : 0.04);
      quests.push({
        id: `q_${s.meta.year}_${s.meta.month}_${i + 1}`,
        type,
        title: tpl.title,
        client: tpl.client,
        diffShown: tpl.diff,
        diffTrue: tpl.diff + hiddenBonus,
        reward,
        delay: tpl.delay,
        isSRank: tpl.diff >= 75,
        isFake,
        clientGrade: pick(tpl.diff >= 65 ? ['S', 'A', 'B'] : ['A', 'B', 'C', 'D']),
        assignedIds: [],
        riskRevealed: false,
      });
    }
    return quests;
  }

  function genRecruits(s) {
    const n = s.guild.rank <= 4 ? 4 : 3;
    const arr = [];
    for (let i = 0; i < n; i++) {
      const m = makeMember(null, `${s.nextMemberSeq++}`, Math.random() < 0.58 ? 'FULL_TIME' : 'FREELANCE');
      arr.push(m);
    }
    return arr;
  }

  function createNewGameState(guildName) {
    const s = {
      meta: {
        version: '1.0.0',
        year: 1,
        month: 1,
        endingShown: false,
        endless: false,
        gameOver: false,
      },
      guild: {
        name: guildName || '蒼月の商剣会',
        rank: 12,
        reputation: 50,
      },
      finance: {
        cash: 1500000,
        debt: 0,
        interestRate: 0.03,
        receivables: [], // { dueYear, dueMonth, amount, label }
        history: [], // { label, profit, cash }
      },
      economy: 'normal', // boom | normal | recession | special
      facilities: { training: 1, audit: 1, lounge: 1 },
      tactic: 'DEFENSIVE',
      selectedDivision: 'combat',
      nextMemberSeq: 10,
      members: D.STARTER_MEMBERS.map((tpl, i) => makeMember(tpl, i + 1)),
      recruits: [],
      quests: [],
      rivals: D.RIVAL_GUILDS.map((r) => ({ ...r })),
      achievements: [],
      stats: {
        questsCleared: 0,
        sQuestCleared: 0,
        fraudCaught: 0,
        losses: 0,
        summerWins: 0,
        crownWins: 0,
        convertedFT: 0,
        blackMonths: 0,
      },
      logs: [`${guildName || '蒼月の商剣会'} が設立された！ 5年後の王座制覇と黒字経営を目指そう。`],
    };
    s.quests = genMonthlyQuests(s);
    s.recruits = genRecruits(s);
    return s;
  }

  function addLog(msg) {
    const s = runtime.state;
    if (!s) return;
    s.logs.unshift(`[Y${s.meta.year} M${s.meta.month}] ${msg}`);
    if (s.logs.length > 60) s.logs.length = 60;
  }

  function econLabel(e) {
    return e === 'boom' ? '好況 (+20%)' : e === 'recession' ? '不況 (-16%)' : e === 'special' ? '特需 (+30%)' : '平常';
  }

  function activeMembers(s) {
    return s.members.filter((m) => m.status === 'ACTIVE');
  }

  function monthlyFixedCost(s) {
    const salaries = s.members
      .filter((m) => m.contract === 'FULL_TIME' && m.status !== 'DEAD' && m.status !== 'QUIT')
      .reduce((acc, m) => acc + m.salary, 0);
    const upkeep = D.FACILITIES.reduce((acc, f) => acc + (s.facilities[f.id] || 1) * f.upkeepPerLv, 0);
    const interest = Math.round(s.finance.debt * s.finance.interestRate);
    return { salaries, upkeep, interest, total: salaries + upkeep + interest };
  }

  function forecastCashflow(s) {
    const fc = monthlyFixedCost(s);
    const dueNow = s.finance.receivables
      .filter((r) => r.dueYear === s.meta.year && r.dueMonth === s.meta.month)
      .reduce((a, r) => a + r.amount, 0);
    const immediateQuest = s.quests
      .filter((q) => q.assignedIds.length > 0 && q.delay === 0)
      .reduce((a, q) => a + q.reward * 0.72, 0);
    return Math.round(dueNow + immediateQuest - fc.total);
  }

  function estRange(val, revealed) {
    if (revealed >= 2) return `${val}`;
    const spread = revealed === 1 ? 8 : 18;
    const lo = clamp(Math.round((val - spread * 0.5) / 5) * 5, 0, 100);
    const hi = clamp(Math.round((val + spread * 0.5) / 5) * 5, 0, 100);
    return `${lo}〜${hi}`;
  }

  function calcAuditPower(s) {
    const bestNego = activeMembers(s).reduce((mx, m) => Math.max(mx, m.stats.negotiate), 20);
    return clamp(22 + (s.facilities.audit || 1) * 14 + bestNego * 0.45, 25, 96);
  }

  function checkAchievements(s) {
    const unlock = (id) => {
      if (!s.achievements.includes(id)) {
        s.achievements.push(id);
        const info = D.ACHIEVEMENTS.find((a) => a.id === id);
        if (info) {
          addLog(`🏆 実績解除: 「${info.name}」`);
          showToast(`🏆 実績解除: ${info.name}`);
        }
      }
    };
    if (s.stats.blackMonths >= 1) unlock('first_black');
    if (s.finance.cash >= 5000000) unlock('cash_5m');
    if (s.meta.year >= 3 && s.finance.debt === 0) unlock('debt_free_y2');
    if (s.stats.summerWins >= 1) unlock('summer_win');
    if (s.stats.crownWins >= 1) unlock('crown_win');
    if (s.guild.rank <= 3) unlock('rank_top3');
    if (s.stats.fraudCaught >= 3) unlock('audit_3');
    if (s.stats.sQuestCleared >= 1) unlock('s_quest');
    if (s.stats.convertedFT >= 1) unlock('convert_ft');
    if (s.members.filter((m) => m.contract === 'FULL_TIME' && m.status === 'ACTIVE' && m.hidden.loyalty >= 80).length >= 3) unlock('high_loyalty');
    if (Object.values(s.facilities).some((lv) => lv >= 5)) unlock('fac_max');
  }

  function updateRank(s, delta) {
    s.guild.rank = clamp(s.guild.rank + delta, 1, 12);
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
      if (s.finance.cash < 30000) return showToast('資金不足（調査費 ¥30,000）');
      s.finance.cash -= 30000;
      m.revealed = Math.min(2, m.revealed + 1);
      addLog(`${m.name} と面談・監査を実施。内部特性の推定精度が上昇。`);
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
    if (s.members.filter((m) => m.status !== 'DEAD' && m.status !== 'QUIT').length >= 10) {
      return showToast('在籍上限は10名です');
    }
    const r = s.recruits[idx];
    const signFee = r.contract === 'FULL_TIME' ? 80000 : 20000;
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

  // --- Monthly Turn Processing ---
  async function advanceMonth() {
    const s = runtime.state;
    if (!s || s.meta.gameOver) return;

    const lines = [];
    const pushLine = (text, cls = '') => lines.push({ text, cls });

    // 1. Collect due receivables
    const dueNow = s.finance.receivables.filter(
      (r) => r.dueYear === s.meta.year && r.dueMonth === s.meta.month
    );
    s.finance.receivables = s.finance.receivables.filter(
      (r) => !(r.dueYear === s.meta.year && r.dueMonth === s.meta.month)
    );
    let revenue = 0;
    for (const r of dueNow) {
      revenue += r.amount;
      pushLine(`売掛金回収: ${r.label} (+${yen(r.amount)})`, 'ok');
    }

    // 2. Resolve assigned quests
    const auditPow = calcAuditPower(s);
    for (const q of s.quests) {
      if (!q.assignedIds.length) continue;
      const team = q.assignedIds.map((id) => s.members.find((m) => m.id === id)).filter(Boolean);
      const primaryKey = q.type;
      const teamScore =
        team.reduce((acc, m) => acc + m.stats[primaryKey] * 0.8 + ((m.stats.combat + m.stats.explore + m.stats.magic + m.stats.negotiate) / 4) * 0.25, 0) /
          team.length +
        (team.length - 1) * 14;
      const stressPenalty = team.reduce((a, m) => a + (m.hidden.stress >= 80 ? 12 : 0), 0);
      const chance = clamp(Math.round(58 + (teamScore - q.diffTrue) * 1.45 - stressPenalty), 15, 96);
      const ok = rand(1, 100) <= chance;

      // Stress & growth
      for (const m of team) {
        const gainBase = s.facilities.training * 0.7 + (m.age < 30 ? 1.5 : m.age < 40 ? 0.8 : 0.2);
        m.stats[primaryKey] = clamp(Math.round(m.stats[primaryKey] + (ok ? gainBase : gainBase * 0.4)), 1, 99);
        m.hidden.stress = clamp(m.hidden.stress + (ok ? rand(8, 16) : rand(16, 26)), 0, 100);
        if (m.contract === 'FULL_TIME') {
          m.hidden.loyalty = clamp(m.hidden.loyalty + (ok ? 2 : -3), 0, 100);
        }
      }

      if (ok && !q.isFake) {
        s.stats.questsCleared += 1;
        if (q.isSRank) s.stats.sQuestCleared += 1;
        let pay = q.reward;
        // Freelance commission share
        const flCount = team.filter((m) => m.contract === 'FREELANCE').length;
        const flShare = Math.round(pay * flCount * 0.22);
        pay -= flShare;

        // Fraud / skimming check
        const lowEthics = team.find((m) => m.hidden.ethics < 46 && Math.random() < 0.38);
        if (lowEthics) {
          const skim = Math.round(pay * 0.22);
          if (rand(1, 100) <= auditPow) {
            s.stats.fraudCaught += 1;
            lowEthics.revealed = 2;
            lowEthics.hidden.loyalty = clamp(lowEthics.hidden.loyalty - 10, 0, 100);
            pushLine(`【監査摘発】${lowEthics.name} が「${q.title}」で水増し請求を試みるも未然に阻止！`, 'warn');
          } else {
            pay -= skim;
            pushLine(`【疑惑】「${q.title}」の精算に不審な差額 (-${yen(skim)})。監査強化を推奨。`, 'warn');
          }
        }

        if (q.delay === 0) {
          revenue += pay;
          pushLine(`案件成功「${q.title}」 即時入金 +${yen(pay)}${flShare ? ` (委託費 -${yen(flShare)})` : ''}`, 'ok');
        } else {
          let dy = s.meta.year;
          let dm = s.meta.month + q.delay;
          while (dm > 12) { dm -= 12; dy += 1; }
          s.finance.receivables.push({ dueYear: dy, dueMonth: dm, amount: pay, label: q.title });
          pushLine(`案件成功「${q.title}」 売掛金 ${yen(pay)}（Y${dy} M${dm}入金予定）`, 'ok');
        }
        s.guild.reputation = clamp(s.guild.reputation + (q.isSRank ? 6 : 2), 0, 100);
        if (q.isSRank || Math.random() < 0.35) updateRank(s, -1);
      } else {
        const msg = q.isFake ? `偽依頼に遭遇！「${q.title}」報酬ゼロ・信用低下。` : `案件失敗「${q.title}」（成功率${chance}%）`;
        pushLine(msg, 'bad');
        s.guild.reputation = clamp(s.guild.reputation - 3, 0, 100);
        // Injury / PERMADEATH risk on hard failure
        const victim = pick(team);
        const deathRisk = q.diffTrue >= 68 && victim.hidden.stress >= 55 ? 0.22 : 0.08;
        if (Math.random() < deathRisk) {
          victim.status = 'DEAD';
          s.stats.losses += 1;
          const ins = 180000;
          revenue += ins;
          pushLine(`【ロスト】${victim.name} が「${q.title}」で殉職…（ギルド保険金 +${yen(ins)} / 弔慰処理）`, 'bad');
        } else if (Math.random() < 0.45) {
          victim.status = 'INJURED';
          victim.recoverMonths = rand(1, 2);
          pushLine(`【負傷】${victim.name} が重傷で ${victim.recoverMonths}ヶ月離脱。`, 'warn');
        }
      }
    }

    // 3. Fixed costs
    const fc = monthlyFixedCost(s);
    const totalCost = fc.total;
    const profit = revenue - totalCost;
    s.finance.cash += profit;
    if (profit > 0) s.stats.blackMonths += 1;
    pushLine(
      `月次収支: 収入 ${yen(revenue)} / 固定費 ${yen(totalCost)}（給与${yen(fc.salaries)}・設備${yen(fc.upkeep)}・利子${yen(fc.interest)}） → ${profit >= 0 ? '+' : ''}${yen(profit)}`,
      profit >= 0 ? 'ok' : 'bad'
    );

    s.finance.history.push({
      label: `${s.meta.year}/${s.meta.month}`,
      profit,
      cash: s.finance.cash,
    });
    if (s.finance.history.length > 18) s.finance.history.shift();

    // 4. Recovery & passive lounge healing
    for (const m of s.members) {
      if (m.status === 'INJURED') {
        m.recoverMonths -= 1;
        if (m.recoverMonths <= 0) {
          m.status = 'ACTIVE';
          pushLine(`${m.name} が負傷から復帰した！`, 'ok');
        }
      } else if (m.status === 'ACTIVE') {
        const heal = 4 + (s.facilities.lounge || 1) * 3;
        m.hidden.stress = clamp(m.hidden.stress - heal, 0, 100);
        // Poaching risk for ambitious low-loyalty members
        if (m.hidden.loyalty < 36 && m.hidden.ambition > 65 && Math.random() < 0.16 && activeMembers(s).length > 2) {
          m.status = 'QUIT';
          pushLine(`【引き抜き】${m.name} が他ギルドへ移籍してしまった…`, 'bad');
        }
      }
    }

    // 5. Check bankruptcy
    if (s.finance.cash < -500000) {
      s.meta.gameOver = true;
      addLog('資金ショートによりギルドは破産した…');
      scheduleAutoSave(true);
      showEnding(true);
      return;
    }

    // 6. Tournament check (June = Summer Cup, December = Crown Cup)
    const wasJune = s.meta.month === 6;
    const wasDec = s.meta.month === 12;

    // Advance calendar
    const prevYear = s.meta.year;
    s.meta.month += 1;
    if (s.meta.month > 12) {
      s.meta.month = 1;
      s.meta.year += 1;
      // Aging
      for (const m of s.members) {
        if (m.status !== 'DEAD' && m.status !== 'QUIT') m.age += 1;
      }
      // Shift economy
      const eRoll = Math.random();
      s.economy = eRoll < 0.22 ? 'boom' : eRoll < 0.42 ? 'recession' : eRoll < 0.52 ? 'special' : 'normal';
      pushLine(`年明け景気予測: ${econLabel(s.economy)}`, 'warn');
    } else if (Math.random() < 0.12) {
      s.economy = pick(['boom', 'normal', 'recession', 'special']);
    }

    s.quests = genMonthlyQuests(s);
    s.recruits = genRecruits(s);
    checkAchievements(s);
    for (const l of lines) addLog(l.text);
    scheduleAutoSave(true);

    if (wasJune || wasDec) {
      await playTransition(
        wasDec ? 'DECEMBER · GRAND FINAL' : 'JUNE · SUMMER CUP',
        wasDec ? '王座決定戦' : '夏季杯 開幕',
        `出場部門: ${D.DIVISIONS.find((d) => d.id === s.selectedDivision).name}`,
        650
      );
      runTournament(wasDec ? 'CROWN' : 'SUMMER', () => {
        if (wasDec && prevYear === 5 && !s.meta.endingShown) {
          s.meta.endingShown = true;
          scheduleAutoSave(true);
          showEnding(false);
        } else {
          renderGame();
        }
      });
      return;
    }

    await playTransition(
      `YEAR ${s.meta.year}`,
      `${s.meta.month}月`,
      `景気: ${econLabel(s.economy)} / 現金: ${yen(s.finance.cash)}`,
      380
    );
    showMonthModal(prevYear, wasDec ? 12 : s.meta.month - 1, lines);
    renderGame();
  }

  function showMonthModal(y, m, lines) {
    $('month-modal-title').textContent = `Y${y} M${m} 月次決算レポート`;
    $('month-modal-body').innerHTML = lines
      .map((l) => `<div class="mr-line ${l.cls}">${esc(l.text)}</div>`)
      .join('');
    $('modal-month').classList.remove('hidden');
  }

  // --- Multi-Division Tournament Engine ---
  function runTournament(kind, onDone) {
    const s = runtime.state;
    const div = D.DIVISIONS.find((d) => d.id === s.selectedDivision) || D.DIVISIONS[0];
    const rivalPool = s.rivals.slice().sort((a, b) => a.rank - b.rank);
    const rival = rivalPool[clamp(s.guild.rank - 2, 0, rivalPool.length - 1)] || rivalPool[0];

    // Loyalty participation check
    const rawSquad = activeMembers(s).filter((m) => m.inSquad && m.contract === 'FULL_TIME').slice(0, 5);
    const squad = [];
    const logs = [];
    for (const m of rawSquad) {
      if (m.hidden.loyalty < 40) {
        logs.push(`⚠ ${m.name}（忠誠${m.hidden.loyalty}）は出場を辞退した！`);
      } else if (m.hidden.loyalty < 60) {
        s.finance.cash -= 25000;
        m.hidden.stress = clamp(m.hidden.stress + 8, 0, 100);
        logs.push(`△ ${m.name} は出場手当(¥25,000)を条件に渋々参戦。`);
        squad.push(m);
      } else {
        logs.push(`◎ ${m.name}（前衛/後衛: ${m.row}）が快く参戦！`);
        squad.push(m);
      }
    }
    if (!squad.length) {
      const fb = activeMembers(s)[0];
      if (fb) squad.push(fb);
    }

    const tactic = s.tactic;
    const atkMult = tactic === 'AGGRESSIVE' ? 1.15 : tactic === 'DEFENSIVE' ? 0.90 : tactic === 'FOCUS' ? 1.10 : 0.78;
    const defMult = tactic === 'AGGRESSIVE' ? 1.15 : tactic === 'DEFENSIVE' ? 0.80 : tactic === 'SAFE' ? 0.55 : 1.0;

    let won = false;
    let pHp = 100;
    let eHp = 100;
    const rivalPow = rival.power + (kind === 'CROWN' ? 8 : 0) + (rival.specialty === div.id ? 6 : 0);

    if (div.isBattle) {
      const pAtk =
        (squad.reduce((a, m) => a + m.stats.combat * 0.75 + m.stats.magic * 0.35, 0) / Math.max(1, squad.length)) *
        atkMult;
      logs.push(`━━━ 【${div.name}】 対戦相手: ${rival.name}（総合${rivalPow}） ━━━`);
      for (let round = 1; round <= 6 && pHp > 0 && eHp > 0; round++) {
        const hit = Math.round(clamp(16 + (pAtk - rivalPow * 0.6) * 0.45 + rand(-6, 9), 8, 34));
        const eHit = Math.round(clamp((15 + (rivalPow - pAtk * 0.55) * 0.4 + rand(-6, 8)) * defMult, 6, 30));
        eHp = Math.max(0, eHp - hit);
        pHp = Math.max(0, pHp - eHit);
        const actor = pick(squad);
        logs.push(`R${round}: ${actor.name} の連携撃！ ${rival.name}に ${hit} dmg（敵HP ${eHp}%） / 反撃 ${eHit} dmg（自HP ${pHp}%）`);
      }
      won = eHp <= pHp;
    } else {
      // Explore / Magic / Negotiate scored competition!
      let pScore = 0;
      let eScore = 0;
      logs.push(`━━━ 【${div.name}】 対戦相手: ${rival.name}（専門:${rival.specialty}） ━━━`);
      for (let stage = 1; stage <= 4; stage++) {
        const actor = pick(squad);
        const statVal = actor.stats[div.primary] * 0.72 + actor.stats[div.secondary] * 0.35;
        const pts = Math.round(clamp((statVal * atkMult * 0.36) + rand(2, 12), 10, 38));
        const ePts = Math.round(clamp((rivalPow * 0.32) + rand(1, 11), 9, 34));
        pScore += pts;
        eScore += ePts;
        logs.push(`第${stage}課題: ${actor.name} が活躍 +${pts}pt（累計${pScore}） / ${rival.name} +${ePts}pt（累計${eScore}）`);
      }
      pHp = clamp(Math.round((pScore / Math.max(1, pScore + eScore)) * 100), 10, 95);
      eHp = 100 - pHp;
      won = pScore >= eScore;
    }

    // Outcome rewards / permadeath risk on aggressive battle loss
    let prize = 0;
    let outcomeMsg = '';
    if (won) {
      prize = kind === 'CROWN' ? 950000 : 480000;
      s.finance.cash += prize;
      if (kind === 'CROWN') s.stats.crownWins += 1;
      else s.stats.summerWins += 1;
      updateRank(s, kind === 'CROWN' ? -2 : -1);
      s.guild.reputation = clamp(s.guild.reputation + 10, 0, 100);
      outcomeMsg = `🏆 優勝・勝利！ 賞金 ${yen(prize)} 獲得 / ランク上昇（現在 ${s.guild.rank}位）`;
    } else {
      prize = kind === 'CROWN' ? 180000 : 80000;
      s.finance.cash += prize;
      updateRank(s, 1);
      outcomeMsg = `敗北… 参加賞 ${yen(prize)} / ランク低下（現在 ${s.guild.rank}位）`;
      if (div.isBattle && tactic === 'AGGRESSIVE' && squad.length && Math.random() < 0.25) {
        const victim = pick(squad);
        victim.status = 'DEAD';
        s.stats.losses += 1;
        s.finance.cash += 200000;
        logs.push(`【悲報】強攻策の末、${victim.name} が競技中に死亡（ロスト）… 慰謝料保険 +¥200,000`);
      }
    }
    checkAchievements(s);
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
    let rank = 'D';
    if (!isGameOver) {
      const score =
        (13 - s.guild.rank) * 10 +
        Math.min(40, Math.floor(s.finance.cash / 150000)) +
        s.stats.crownWins * 18 +
        s.stats.summerWins * 8 +
        s.achievements.length * 4;
      rank = score >= 140 ? 'S' : score >= 105 ? 'A' : score >= 75 ? 'B' : score >= 48 ? 'C' : 'D';
      if (rank === 'S' && !s.achievements.includes('ending_s')) {
        s.achievements.push('ending_s');
      }
    }
    $('ending-eyebrow').textContent = isGameOver ? 'BANKRUPTCY · GAME OVER' : 'YEAR 5 · FINAL EVALUATION';
    $('ending-title').textContent = isGameOver ? 'ギルド破産…' : `${s.guild.name} 5年次決算`;
    $('ending-rank-badge').textContent = isGameOver ? '×' : rank;
    $('ending-summary').innerHTML = `
      <div>最終ランク: <strong>${s.guild.rank}位</strong> / 現金: <strong class="mono">${yen(s.finance.cash)}</strong> / 借入: <strong class="mono">${yen(s.finance.debt)}</strong></div>
      <div>完遂案件: <strong>${s.stats.questsCleared}件</strong>（うちS級 ${s.stats.sQuestCleared}件） / 不正摘発: <strong>${s.stats.fraudCaught}回</strong></div>
      <div>大会優勝: 夏季杯 <strong>${s.stats.summerWins}回</strong> / 王座決定戦 <strong>${s.stats.crownWins}回</strong></div>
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

    // Topbar HUD
    $('hud-date').textContent = `Y${s.meta.year} M${s.meta.month}${s.meta.year > 5 ? ' (継続)' : ''}`;
    $('hud-econ').textContent = `景気: ${econLabel(s.economy)}`;
    $('hud-rank').textContent = `ランク ${s.guild.rank}位`;
    $('hud-cash').textContent = yen(s.finance.cash);
    $('hud-cash').className = `hud-val mono ${s.finance.cash >= 0 ? 'pos' : 'neg'}`;
    const cf = forecastCashflow(s);
    $('hud-cf').textContent = `${cf >= 0 ? '+' : ''}${yen(cf)}`;
    $('hud-cf').className = `hud-val mono ${cf >= 0 ? 'pos' : 'neg'}`;
    $('hud-debt').textContent = yen(s.finance.debt);
    $('nav-quest-badge').textContent = String(s.quests.filter((q) => !q.assignedIds.length).length);

    // Dynamic atmospheric backdrop
    const bgMap = {
      overview: s.finance.cash < 300000 ? './assets/bg_crisis.webp' : './assets/bg_office.webp',
      quests: './assets/bg_market.webp',
      members: './assets/bg_office.webp',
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

    return `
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
        <h3><span>今月の主要案件（${s.quests.length}件）</span><span class="muted">カード選択 → 右でメンバー配置</span></h3>
        <div class="quest-grid">
          ${s.quests
            .map((q) => {
              const sel = runtime.selectedQuestId === q.id ? 'selected' : '';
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
                    <div style="margin-top:6px;font-size:11px;color:${q.assignedIds.length ? '#7ee787' : '#8b949e'}">
                      配置: ${q.assignedIds.length ? q.assignedIds.map((id) => esc((s.members.find((m) => m.id === id) || {}).name || '')).join(', ') : '未配置'}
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
        <h3><span>在籍メンバー（${s.members.length}名 / 上限10名）</span><span class="muted">選択 → 右で面談・昇給・休養・登用</span></h3>
        <div class="member-grid">
          ${s.members
            .map((m) => {
              const sel = runtime.selectedMemberId === m.id ? 'selected' : '';
              const stTag = m.status === 'DEAD' ? '<span class="pill danger">殉職</span>' : m.status === 'QUIT' ? '<span class="pill danger">移籍</span>' : m.status === 'INJURED' ? `<span class="pill warn">負傷${m.recoverMonths}M</span>` : `<span class="pill ${m.contract === 'FULL_TIME' ? 'ok' : 'warn'}">${m.contract === 'FULL_TIME' ? '専属' : 'フリー'}</span>`;
              return `
                <div class="member-card ${sel} ${m.status === 'DEAD' || m.status === 'QUIT' ? 'dead' : ''}" data-pick-member="${m.id}">
                  <img class="member-avatar" src="./assets/${esc(m.portrait)}.webp" alt="${esc(m.name)}" />
                  <div class="member-info">
                    <div class="member-name"><span>${esc(m.name)}</span>${stTag}</div>
                    <div class="member-role">${esc(m.roleLabel)} · ${m.age}歳 · ${m.contract === 'FULL_TIME' ? `${yen(m.salary)}/月` : '成果報酬'}</div>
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
        <h3><span>今月の応募・スカウト候補</span><span class="muted">毎月入れ替わり</span></h3>
        <div class="member-grid">
          ${s.recruits
            .map(
              (r) => `
              <div class="member-card">
                <img class="member-avatar" src="./assets/${esc(r.portrait)}.webp" alt="${esc(r.name)}" />
                <div class="member-info">
                  <div class="member-name"><span>${esc(r.name)}</span><span class="pill">${r.contract === 'FULL_TIME' ? '専属' : 'フリー'}</span></div>
                  <div class="member-role">${esc(r.roleLabel)} · ${r.age}歳</div>
                  <div class="mini-stats mono">
                    <span>武:${r.stats.combat}</span><span>探:${r.stats.explore}</span>
                    <span>魔:${r.stats.magic}</span><span>交:${r.stats.negotiate}</span>
                  </div>
                  <button class="btn small primary" style="margin-top:6px" data-hire="${r.id}">採用 (${yen(r.contract === 'FULL_TIME' ? 80000 : 20000)})</button>
                </div>
              </div>`
            )
            .join('')}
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
          <div class="kpi"><div class="kpi-label">設備維持費</div><div class="kpi-val mono">${yen(fc.upkeep)}</div></div>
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
      </div>`;
  }

  function renderAch(s) {
    return `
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
      el.innerHTML = `
        <img class="insp-thumb" src="${D.QUEST_THUMBS[q.type]}" alt="" />
        <div class="insp-title">${esc(q.title)}</div>
        <div class="muted">発注元: ${esc(q.client)}（信用 ${q.clientGrade}） / 報酬 ${yen(q.reward)}</div>
        <div class="bar-row"><span>想定難度</span><div class="bar-track"><div class="bar-fill gold" style="width:${q.diffShown}%"></div></div><span class="mono">${q.diffShown}</span></div>
        <div class="muted" style="margin-top:6px">メンバー配置（最大3名 / クリックで割当）:</div>
        <div class="insp-actions">
          ${activeMembers(s)
            .map((m) => {
              const on = q.assignedIds.includes(m.id);
              return `<button class="btn small ${on ? 'primary' : ''}" data-assign-q="${q.id}" data-assign-m="${m.id}">${on ? '✓ ' : ''}${esc(m.name)}（${D.STAT_LABELS[q.type]}:${m.stats[q.type]}）</button>`;
            })
            .join('')}
        </div>`;
      return;
    }

    const m = s.members.find((x) => x.id === runtime.selectedMemberId) || s.members[0];
    if (!m) { el.innerHTML = '<div class="muted">メンバー未選択</div>'; return; }
    runtime.selectedMemberId = m.id;
    const h = m.hidden;
    el.innerHTML = `
      <img class="insp-portrait" src="./assets/${esc(m.portrait)}.webp" alt="${esc(m.name)}" />
      <div class="insp-title">${esc(m.name)} <span class="muted" style="font-weight:400">${m.age}歳</span></div>
      <div class="muted">${esc(m.roleLabel)} · ${m.contract === 'FULL_TIME' ? `専属 (${yen(m.salary)}/月)` : 'フリーランス'} · 配置:${m.row}</div>
      <div class="bar-row"><span>武勇</span><div class="bar-track"><div class="bar-fill red" style="width:${m.stats.combat}%"></div></div><span class="mono">${m.stats.combat}</span></div>
      <div class="bar-row"><span>探索</span><div class="bar-track"><div class="bar-fill green" style="width:${m.stats.explore}%"></div></div><span class="mono">${m.stats.explore}</span></div>
      <div class="bar-row"><span>魔導</span><div class="bar-track"><div class="bar-fill purple" style="width:${m.stats.magic}%"></div></div><span class="mono">${m.stats.magic}</span></div>
      <div class="bar-row"><span>交渉</span><div class="bar-track"><div class="bar-fill gold" style="width:${m.stats.negotiate}%"></div></div><span class="mono">${m.stats.negotiate}</span></div>
      <div class="muted" style="margin-top:6px">内部特性（調査精度: ${m.revealed === 2 ? '確定' : m.revealed === 1 ? '中' : '粗い'}）</div>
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
                <button class="btn small" style="flex:1" data-mact="interview" data-mid="${m.id}">面談・監査 (¥30k)</button>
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
        runtime.state = sv.data;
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
    $('btn-next-month').addEventListener('click', advanceMonth);
    $('btn-to-title').addEventListener('click', () => {
      scheduleAutoSave(true);
      showScene('scene-title');
    });

    document.querySelectorAll('.nav-btn[data-tab]').forEach((b) => {
      b.addEventListener('click', () => {
        runtime.tab = b.dataset.tab;
        renderGame();
      });
    });

    $('main-stage').addEventListener('click', (e) => {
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
      const br = e.target.closest('[data-borrow]');
      if (br) { borrow(Number(br.dataset.borrow)); return; }
      const rp = e.target.closest('[data-repay]');
      if (rp) { repay(Number(rp.dataset.repay)); return; }
      const up = e.target.closest('[data-upgrade]');
      if (up) { upgradeFacility(up.dataset.upgrade); return; }
    });

    $('inspector').addEventListener('click', (e) => {
      const a = e.target.closest('[data-assign-q]');
      if (a) { toggleAssign(a.dataset.assignQ, a.dataset.assignM); return; }
      const act = e.target.closest('[data-mact]');
      if (act) { memberAction(act.dataset.mid, act.dataset.mact); return; }
    });

    $('btn-month-close').addEventListener('click', () => $('modal-month').classList.add('hidden'));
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
    const TAB_ORDER = ['overview', 'quests', 'members', 'tournament', 'finance', 'ach'];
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
      if (!$('modal-help').classList.contains('hidden')) { $('modal-help').classList.add('hidden'); return; }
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
        if (e.key >= '1' && e.key <= '6') {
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
