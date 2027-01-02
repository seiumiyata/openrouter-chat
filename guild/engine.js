(function (root, factory) {
  const isNode = typeof module === 'object' && module.exports;
  const D = isNode ? require('./data.js') : root.GUILD_DATA;
  const api = factory(D);
  if (isNode) {
    module.exports = api;
  } else {
    root.GUILD_ENGINE = api;
  }
})(typeof window !== 'undefined' ? window : globalThis, (D) => {
  'use strict';

  const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));
  const pick = (arr, rng = Math.random) => arr[Math.floor(rng() * arr.length)];
  const rand = (lo, hi, rng = Math.random) => lo + Math.floor(rng() * (hi - lo + 1));

  const DEPT_IDS = ['combat', 'explore', 'magic', 'negotiate'];

  function makeRng(seed) {
    if (seed == null) return Math.random;
    let t = seed >>> 0;
    return () => {
      t += 0x6d2b79f5;
      let r = Math.imul(t ^ (t >>> 15), 1 | t);
      r ^= r + Math.imul(r ^ (r >>> 7), 61 | r);
      return ((r ^ (r >>> 14)) >>> 0) / 4294967296;
    };
  }

  function aliveMembers(s) {
    return s.members.filter((m) => m.status !== 'DEAD' && m.status !== 'QUIT');
  }

  function activeMembers(s) {
    return s.members.filter((m) => m.status === 'ACTIVE');
  }

  function getCompanyPhase(s) {
    const count = aliveMembers(s).length;
    if (count >= 15) return D.PHASES[2];
    if (count >= 7) return D.PHASES[1];
    return D.PHASES[0];
  }

  const ADVISOR_NAME = 'セシリア・クロフォード';

  function ensureUsedLists(s) {
    if (!Array.isArray(s.usedNames)) s.usedNames = [];
    if (!Array.isArray(s.usedPortraits)) s.usedPortraits = [];
    if (!s.usedNames.includes(ADVISOR_NAME)) s.usedNames.push(ADVISOR_NAME);
    for (const m of s.members || []) {
      if (m.name && !s.usedNames.includes(m.name)) s.usedNames.push(m.name);
      if (m.portrait && !s.usedPortraits.includes(m.portrait)) s.usedPortraits.push(m.portrait);
    }
    for (const r of s.recruits || []) {
      if (r.name && !s.usedNames.includes(r.name)) s.usedNames.push(r.name);
      if (r.portrait && !s.usedPortraits.includes(r.portrait)) s.usedPortraits.push(r.portrait);
    }
  }

  function pickUniquePortrait(s, preferredSpecialty, rng) {
    ensureUsedLists(s);
    const usedSet = new Set(s.usedPortraits);
    let pool = D.PORTRAITS.filter((p) => !usedSet.has(p.id));
    if (preferredSpecialty) {
      const specPool = pool.filter((p) => p.specialty === preferredSpecialty);
      if (specPool.length) pool = specPool;
    }
    if (!pool.length) {
      // Fallback only after all 60 portraits have been used in this save
      pool = preferredSpecialty
        ? D.PORTRAITS.filter((p) => p.specialty === preferredSpecialty)
        : D.PORTRAITS;
    }
    const chosen = pick(pool, rng);
    if (!s.usedPortraits.includes(chosen.id)) s.usedPortraits.push(chosen.id);
    return chosen;
  }

  function generateUniqueName(s, gender, rng) {
    ensureUsedLists(s);
    const firstPool = gender === 'F' ? D.FEMALE_FIRST_NAMES : D.MALE_FIRST_NAMES;
    const usedSet = new Set(s.usedNames);
    for (let attempt = 0; attempt < 200; attempt++) {
      const candidate = `${pick(firstPool, rng)}・${pick(D.SURNAMES, rng)}`;
      if (!usedSet.has(candidate)) {
        s.usedNames.push(candidate);
        return candidate;
      }
    }
    // Exhaustive fallback scan guaranteeing uniqueness across 2,500+ combos per gender
    for (const fn of firstPool) {
      for (const sn of D.SURNAMES) {
        const candidate = `${fn}・${sn}`;
        if (!usedSet.has(candidate)) {
          s.usedNames.push(candidate);
          return candidate;
        }
      }
    }
    const fallback = `${pick(firstPool, rng)}・${pick(D.SURNAMES, rng)}#${s.usedNames.length + 1}`;
    s.usedNames.push(fallback);
    return fallback;
  }

  function ageFromBand(band, rng) {
    if (band === 'senior') return rand(40, 52, rng);
    if (band === 'mid') return rand(29, 39, rng);
    return rand(19, 28, rng);
  }

  function makeMember(s, template, idNum, contractOverride, rng = Math.random) {
    let portraitObj;
    if (template && template.portrait) {
      portraitObj = D.PORTRAITS.find((p) => p.id === template.portrait) || D.PORTRAITS[0];
      if (!s.usedPortraits.includes(portraitObj.id)) s.usedPortraits.push(portraitObj.id);
    } else {
      portraitObj = pickUniquePortrait(s, pick(DEPT_IDS, rng), rng);
    }
    const gender = template && template.gender ? template.gender : portraitObj.gender;
    const name = template && template.name
      ? (() => {
          if (!s.usedNames.includes(template.name)) s.usedNames.push(template.name);
          return template.name;
        })()
      : generateUniqueName(s, gender, rng);

    const roleLabel = (template && template.roleLabel) || portraitObj.role;
    const dept = (template && template.dept) || portraitObj.specialty;
    const contract = contractOverride || (template ? template.contract : (rng() < 0.7 ? 'FULL_TIME' : 'FREELANCE'));
    const age = template ? template.age : ageFromBand(portraitObj.ageBand, rng);

    let stats;
    if (template && template.stats) {
      stats = { ...template.stats };
    } else {
      const rankBoost = clamp((12 - (s.guild ? s.guild.rank : 12)) * 1.4, 0, 14);
      const specBase = rand(52, 74, rng) + Math.round(rankBoost);
      stats = {
        combat: rand(24, 58, rng),
        explore: rand(24, 58, rng),
        magic: rand(22, 58, rng),
        negotiate: rand(24, 58, rng),
      };
      stats[dept] = clamp(specBase, 45, 90);
      if (portraitObj.id === 'char_ace') {
        stats.combat = rand(68, 86, rng);
        stats.magic = rand(66, 84, rng);
        stats.explore = rand(58, 76, rng);
        stats.negotiate = rand(52, 72, rng);
      }
      if (age >= 40) {
        stats.negotiate = clamp(stats.negotiate + rand(6, 14, rng), 30, 92);
      }
    }

    const powerAvg = (stats.combat + stats.explore + stats.magic + stats.negotiate) / 4;
    const salary = template
      ? template.salary
      : Math.round((72000 + powerAvg * 1380 + (age >= 40 ? 15000 : 0)) / 1000) * 1000;

    // Hiring mismatch: interview estimate can deviate from real stats!
    const bias = template ? 0 : rand(-10, 12, rng);
    const interviewStats = {
      combat: clamp(stats.combat + (template ? 0 : rand(-6, 8, rng)), 10, 99),
      explore: clamp(stats.explore + (template ? 0 : rand(-6, 8, rng)), 10, 99),
      magic: clamp(stats.magic + (template ? 0 : rand(-6, 8, rng)), 10, 99),
      negotiate: clamp(stats.negotiate + (template ? 0 : rand(-6, 8, rng)), 10, 99),
    };

    const hidden = template
      ? { ...template.hidden }
      : {
          loyalty: rand(44, 84, rng),
          ethics: rand(34, 90, rng),
          ambition: rand(28, 86, rng),
          stress: rand(6, 20, rng),
        };

    // Leadership aptitude rises with age, negotiate, and ethics
    const leadership = clamp(
      Math.round(stats.negotiate * 0.42 + (age >= 30 ? 18 : 6) + (age >= 40 ? 10 : 0) + hidden.ethics * 0.25 + rand(-6, 8, rng)),
      20,
      98
    );

    const flavor = {
      origin: pick(D.ORIGINS, rng),
      epithet: pick(D.EPITHETS, rng),
      secret: pick(D.SECRETS, rng),
    };

    return {
      id: `m_${idNum}`,
      name,
      gender,
      portrait: portraitObj.id,
      roleLabel,
      dept,
      contract,
      salary,
      age,
      stats,
      interviewStats,
      interviewBias: bias,
      hidden,
      leadership,
      flavor,
      revealed: template ? 1 : 0, // 0=rough, 1=narrow, 2=exact
      probation: template ? 0 : 2, // months left before real stats stabilize
      status: 'ACTIVE', // ACTIVE | INJURED | DEAD | QUIT
      recoverMonths: 0,
      row: stats.combat >= stats.magic ? 'FRONT' : 'BACK',
      inSquad: true,
    };
  }

  function genMonthlyQuests(s, rng = Math.random) {
    const phase = getCompanyPhase(s).id;
    const count = phase === 3 ? rand(6, 8, rng) : phase === 2 ? rand(5, 6, rng) : rand(3, 4, rng);
    const quests = [];
    const tierMax = s.meta.year >= 4 || s.guild.rank <= 3 ? 3 : s.meta.year >= 2 || s.guild.rank <= 7 ? 2 : 1;
    const econMult = s.economy === 'boom' ? 1.2 : s.economy === 'recession' ? 0.84 : s.economy === 'special' ? 1.3 : 1.0;
    const polMult = s.execPolicy === 'GROWTH' ? 1.18 : s.execPolicy === 'QUALITY' ? 0.94 : 1.0;

    for (let i = 0; i < count; i++) {
      const type = i < 4 ? DEPT_IDS[i] : pick(DEPT_IDS, rng);
      const tList = D.QUEST_TEMPLATES[type];
      const tier = Math.min(tierMax, rand(0, tierMax, rng));
      const tpl = tList[tier];
      const reward = Math.round((tpl.reward * 0.78 * econMult * polMult * (0.9 + rng() * 0.24)) / 1000) * 1000;
      const hiddenBonus = rng() < 0.30 ? rand(10, 22, rng) : 0;
      const isFake = rng() < (s.meta.year >= 2 ? 0.08 : 0.03);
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
        clientGrade: pick(tpl.diff >= 65 ? ['S', 'A', 'B'] : ['A', 'B', 'C', 'D'], rng),
        assignedIds: [],
        delegatedByMgr: null,
      });
    }
    return quests;
  }

  function genRecruits(s, rng = Math.random) {
    const base = s.guild.rank <= 4 ? 5 : 4;
    const bonus = s.execPolicy === 'GROWTH' ? 1 : 0;
    const n = base + bonus;
    const arr = [];
    for (let i = 0; i < n; i++) {
      arr.push(makeMember(s, null, `${s.nextMemberSeq++}`, rng() < 0.65 ? 'FULL_TIME' : 'FREELANCE', rng));
    }
    return arr;
  }

  function genRingiEvent(s, rng = Math.random) {
    const phase = getCompanyPhase(s).id;
    const active = activeMembers(s);
    const ace = active.slice().sort((a, b) => (b.stats.combat + b.stats.magic) - (a.stats.combat + a.stats.magic))[0];
    const pool = [];

    // 1. Scandal / Invoice Fraud Disclosure vs Cover-up
    pool.push({
      id: `rg_${s.meta.year}_${s.meta.month}_scandal`,
      tag: 'コンプライアンス',
      title: '経費水増し疑惑・公表判断',
      body: '顧客から請求金額の相違について照会が入った。調査には時間と費用がかかる。',
      options: [
        { id: 'disclose', label: '公表・謝罪し全額補償', sub: '現金-¥260k / 評判+10 / 実績候補', effect: 'scandal_disclose' },
        { id: 'cover', label: '内部処分に留め伏せる', sub: '費用0 / 発覚リスク35%（大打撃）', effect: 'scandal_cover' },
      ],
    });

    // 2. Ace Independence
    if (ace && s.meta.year >= 2 && active.length >= 4) {
      pool.push({
        id: `rg_${s.meta.year}_${s.meta.month}_ace`,
        tag: '幹部人事',
        title: `${ace.name} の独立打診`,
        body: '主力メンバーが他所からの好条件オファーを受け、待遇改善か独立かを求めている。',
        targetId: ace.id,
        options: [
          { id: 'retain', label: '昇給(+¥30k/月)で慰留', sub: '固定費↑ / 忠誠+20', effect: 'ace_retain' },
          { id: 'partner', label: '暖簾分け・業務提携', sub: '離脱するが評判+8・報酬+¥200k', effect: 'ace_partner' },
          { id: 'reject', label: '慰留せず送り出す', sub: '引き抜き連鎖リスクあり', effect: 'ace_reject' },
        ],
      });
    }

    // 3. Large Venture / M&A Investment
    if (s.finance.cash >= 700000) {
      pool.push({
        id: `rg_${s.meta.year}_${s.meta.month}_ma`,
        tag: '新規投資 / M&A',
        title: '小規模ギルドの事業承継案件',
        body: '資金繰りに窮する地方ギルドから営業権買収の提案が届いた。先行投資は必要だが売上の柱になり得る。',
        options: [
          { id: 'buy', label: '買収を実行 (-¥550k)', sub: '65%で毎月収益増＆ランク↑', effect: 'ma_buy' },
          { id: 'pass', label: '見送る', sub: '現金温存・リスクゼロ', effect: 'noop' },
        ],
      });
    }

    // 4. Client Rebate / Bribe
    pool.push({
      id: `rg_${s.meta.year}_${s.meta.month}_rebate`,
      tag: '倫理・営業',
      title: '大口発注元の裏リベート打診',
      body: '「入札を通す見返りに、内密の協力金を出してほしい」との打診が届いた。',
      options: [
        { id: 'refuse', label: '毅然と断る', sub: '評判+8 / 社内倫理が向上', effect: 'rebate_refuse' },
        { id: 'accept', label: '黙認して受注 (+¥380k)', sub: '短期現金↑ / 倫理低下・摘発リスク', effect: 'rebate_accept' },
      ],
    });

    // 5. Recession / Cash Crisis
    if (s.economy === 'recession' || s.finance.cash < 500000) {
      pool.push({
        id: `rg_${s.meta.year}_${s.meta.month}_crisis`,
        tag: '危機対応',
        title: '固定費見直し・経営改善稟議',
        body: '資金繰りが悪化している。短期的な出血を止めるため決断が必要だ。',
        options: [
          { id: 'cut_exec', label: '役員報酬カット (-¥180k節約)', sub: '現金+¥180k / 安定策', effect: 'crisis_cut' },
          { id: 'push_sales', label: '現場へ増産指示', sub: '現金+¥300k / 全員疲労+16・忠誠-6', effect: 'crisis_push' },
          { id: 'hold', label: '様子見する', sub: '士気維持・現金改善なし', effect: 'noop' },
        ],
      });
    }

    // Higher phase triggers slightly more often
    const chance = phase === 3 ? 0.65 : phase === 2 ? 0.45 : 0.25;
    if (rng() > chance) return null;
    return pick(pool, rng);
  }

  function resolveRingi(s, optionId, rng = Math.random) {
    const ev = s.pendingRingi;
    if (!ev) return null;
    const opt = ev.options.find((o) => o.id === optionId);
    if (!opt) return null;
    s.pendingRingi = null;
    s.stats.ringiResolved = (s.stats.ringiResolved || 0) + 1;
    let msg = '';

    switch (opt.effect) {
      case 'scandal_disclose':
        s.finance.cash -= 260000;
        s.guild.reputation = clamp(s.guild.reputation + 10, 0, 100);
        s.stats.honestPR = (s.stats.honestPR || 0) + 1;
        for (const m of activeMembers(s)) m.hidden.ethics = clamp(m.hidden.ethics + 4, 0, 100);
        msg = '【決裁】不祥事を誠実に公表・補償。短期損失だが信用が大きく回復した！';
        break;
      case 'scandal_cover':
        if (rng() < 0.35) {
          s.finance.cash -= 600000;
          s.guild.reputation = clamp(s.guild.reputation - 18, 0, 100);
          s.guild.rank = clamp(s.guild.rank + 1, 1, 12);
          msg = '【炎上】隠蔽が外部にリーク！ 多額の賠償と信用失墜（-¥600,000）';
        } else {
          msg = '【決裁】内部処分で収束を図った。ひとまず表沙汰にはならなかった。';
        }
        break;
      case 'ace_retain': {
        const m = s.members.find((x) => x.id === ev.targetId);
        if (m) {
          m.salary += 30000;
          m.hidden.loyalty = clamp(m.hidden.loyalty + 20, 0, 100);
          msg = `【決裁】${m.name} を昇給慰留（+¥30,000/月）。忠誠が大幅回復！`;
        }
        break;
      }
      case 'ace_partner': {
        const m = s.members.find((x) => x.id === ev.targetId);
        if (m && activeMembers(s).length > 2) {
          m.status = 'QUIT';
          s.finance.cash += 200000;
          s.guild.reputation = clamp(s.guild.reputation + 8, 0, 100);
          msg = `【決裁】${m.name} が円満に独立・業務提携（提携金 +¥200,000）。`;
        } else {
          msg = '【決裁】少人数体制のため独立を延期してもらった。';
        }
        break;
      }
      case 'ace_reject': {
        const m = s.members.find((x) => x.id === ev.targetId);
        if (m && activeMembers(s).length > 2) {
          m.status = 'QUIT';
          for (const o of activeMembers(s)) {
            if (o.dept === m.dept) o.hidden.loyalty = clamp(o.hidden.loyalty - 9, 0, 100);
          }
          msg = `【決裁】${m.name} と決裂し退職。同部門の士気が低下した。`;
        }
        break;
      }
      case 'ma_buy':
        s.finance.cash -= 550000;
        if (rng() < 0.65) {
          s.finance.passiveIncome = (s.finance.passiveIncome || 0) + 120000;
          s.guild.rank = clamp(s.guild.rank - 1, 1, 12);
          s.guild.reputation = clamp(s.guild.reputation + 6, 0, 100);
          msg = '【投資成功】買収事業が軌道に乗った！ 毎月 +¥120,000 の安定収益を獲得。';
        } else {
          msg = '【投資難航】統合作業が難航し、買収資金を回収できなかった…';
        }
        break;
      case 'rebate_refuse':
        s.guild.reputation = clamp(s.guild.reputation + 8, 0, 100);
        for (const m of activeMembers(s)) m.hidden.ethics = clamp(m.hidden.ethics + 5, 0, 100);
        msg = '【決裁】違法リベートを毅然と拒否。社内外の信頼が高まった！';
        break;
      case 'rebate_accept':
        s.finance.cash += 380000;
        for (const m of activeMembers(s)) m.hidden.ethics = clamp(m.hidden.ethics - 6, 0, 100);
        if (rng() < 0.30) {
          s.finance.cash -= 520000;
          s.guild.reputation = clamp(s.guild.reputation - 14, 0, 100);
          msg = '【摘発】リベート取引が評議会に発覚！ 追徴課金 -¥520,000・信用低下。';
        } else {
          msg = '【決裁】短期利益を確保（+¥380,000）。ただし社内の倫理観が悪化した。';
        }
        break;
      case 'crisis_cut':
        s.finance.cash += 180000;
        msg = '【決裁】役員報酬を削減し ¥180,000 を捻出した。';
        break;
      case 'crisis_push':
        s.finance.cash += 300000;
        for (const m of activeMembers(s)) {
          m.hidden.stress = clamp(m.hidden.stress + 16, 0, 100);
          m.hidden.loyalty = clamp(m.hidden.loyalty - 6, 0, 100);
        }
        msg = '【決裁】現場へ増産を指示（+¥300,000）。疲労と不満が蓄積した。';
        break;
      default:
        msg = '【決裁】現状維持を選択した。';
    }
    checkAchievements(s);
    addLog(s, msg);
    return msg;
  }

  function createNewGameState(guildName, seed) {
    const rng = makeRng(seed);
    const s = {
      meta: {
        version: '2.0.0',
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
        passiveIncome: 0,
        receivables: [],
        history: [],
      },
      economy: 'normal',
      execPolicy: 'BALANCED',
      facilities: { training: 1, audit: 1, lounge: 1 },
      managers: { combat: null, explore: null, magic: null, negotiate: null },
      tactic: 'DEFENSIVE',
      selectedDivision: 'combat',
      pendingRingi: null,
      lastPhase: 1,
      seenBriefings: [],
      master: { level: 1, exp: 0, nextExp: 100, sp: 1, skills: [] },
      relics: [],
      projects: [],
      councilBudget: 'austerity',
      prBoostMonths: 0,
      acquiredRivals: [],
      combo: 0,
      usedNames: [ADVISOR_NAME],
      usedPortraits: [],
      nextMemberSeq: 10,
      members: [],
      recruits: [],
      quests: [],
      rivals: D.RIVAL_GUILDS.map((r) => ({ ...r })),
      achievements: [],
      stats: {
        questsCleared: 0,
        sQuestCleared: 0,
        critCount: 0,
        fraudCaught: 0,
        liesCaught: 0,
        ringiResolved: 0,
        honestPR: 0,
        losses: 0,
        summerWins: 0,
        crownWins: 0,
        convertedFT: 0,
        blackMonths: 0,
      },
      logs: [`${guildName || '蒼月の商剣会'} が設立された！ 創業期（〜6名）から幹部制、そして評議会を目指そう。`],
    };
    s.members = D.STARTER_MEMBERS.map((tpl, i) => makeMember(s, tpl, i + 1, 'FULL_TIME', rng));
    s.quests = genMonthlyQuests(s, rng);
    s.recruits = genRecruits(s, rng);
    return s;
  }

  function migrateState(s) {
    if (!s || typeof s !== 'object') return s;
    if (!s.managers) s.managers = { combat: null, explore: null, magic: null, negotiate: null };
    if (!s.execPolicy) s.execPolicy = 'BALANCED';
    if (s.pendingRingi === undefined) s.pendingRingi = null;
    if (!s.lastPhase) s.lastPhase = getCompanyPhase(s).id;
    if (!Array.isArray(s.seenBriefings)) s.seenBriefings = [];
    if (!s.master) s.master = { level: 1, exp: 0, nextExp: 100, sp: 1, skills: [] };
    if (!Array.isArray(s.relics)) s.relics = [];
    if (!Array.isArray(s.projects)) s.projects = [];
    if (!s.councilBudget) s.councilBudget = 'austerity';
    if (!s.prBoostMonths) s.prBoostMonths = 0;
    if (!Array.isArray(s.acquiredRivals)) s.acquiredRivals = [];
    if (s.combo == null) s.combo = 0;
    if (!s.finance.passiveIncome) s.finance.passiveIncome = 0;
    if (!s.stats.liesCaught) s.stats.liesCaught = 0;
    if (!s.stats.ringiResolved) s.stats.ringiResolved = 0;
    if (!s.stats.honestPR) s.stats.honestPR = 0;
    if (!s.stats.critCount) s.stats.critCount = 0;
    for (const m of s.members || []) {
      const pObj = D.PORTRAITS.find((p) => p.id === m.portrait) || D.PORTRAITS[0];
      if (!m.gender) m.gender = pObj.gender;
      if (!m.dept) m.dept = pObj.specialty;
      if (m.leadership == null) m.leadership = clamp(Math.round(m.stats.negotiate * 0.5 + m.age * 0.7), 25, 92);
      if (m.probation == null) m.probation = 0;
      if (!m.flavor) {
        m.flavor = {
          origin: pick(D.ORIGINS),
          epithet: pick(D.EPITHETS),
          secret: pick(D.SECRETS),
        };
      }
    }
    ensureUsedLists(s);
    return s;
  }

  function addLog(s, msg) {
    s.logs.unshift(`[Y${s.meta.year} M${s.meta.month}] ${msg}`);
    if (s.logs.length > 80) s.logs.length = 80;
  }

  function hasProject(s, id) {
    return !!(s && Array.isArray(s.projects) && s.projects.includes(id));
  }

  function getBudgetObj(s) {
    const phase = getCompanyPhase(s).id;
    if (phase < 3) return D.COUNCIL_BUDGETS[0];
    return D.COUNCIL_BUDGETS.find((b) => b.id === s.councilBudget) || D.COUNCIL_BUDGETS[0];
  }

  function buyCapitalProject(s, id) {
    const proj = D.CAPITAL_PROJECTS.find((p) => p.id === id);
    if (!proj) return { ok: false, msg: '案件が見つかりません' };
    if (!Array.isArray(s.projects)) s.projects = [];
    if (s.projects.includes(id)) return { ok: false, msg: 'すでに建設・取得済みです' };
    if (s.finance.cash < proj.cost) return { ok: false, msg: `資金不足（必要 ¥${proj.cost.toLocaleString('ja-JP')}）` };
    s.finance.cash -= proj.cost;
    s.projects.push(id);
    if (proj.income > 0) s.finance.passiveIncome = (s.finance.passiveIncome || 0) + proj.income;
    if (id === 'guild_tower') s.guild.reputation = clamp(s.guild.reputation + 15, 0, 100);
    if (id === 'royal_charter') s.guild.rank = clamp(s.guild.rank - 2, 1, 12);
    const lvUp = gainMasterExp(s, 90);
    addLog(s, `${proj.icon} 大型投資「${proj.name}」を実行！（-¥${proj.cost.toLocaleString('ja-JP')} / 安定収益 +¥${proj.income.toLocaleString('ja-JP')}/月）`);
    checkAchievements(s);
    return { ok: true, lvUp, msg: `${proj.icon}「${proj.name}」が完成しました！` };
  }

  function runBonusPayout(s) {
    const cost = 500000;
    if (s.finance.cash < cost) return { ok: false, msg: `資金不足（必要 ¥${cost.toLocaleString('ja-JP')}）` };
    s.finance.cash -= cost;
    for (const m of activeMembers(s)) {
      m.hidden.loyalty = clamp(m.hidden.loyalty + 14, 0, 100);
      m.hidden.stress = clamp(m.hidden.stress - 20, 0, 100);
    }
    const lvUp = gainMasterExp(s, 35);
    addLog(s, `💰 全社員ボーナス支給（-¥500,000）→ 全員 忠誠+14・疲労-20`);
    return { ok: true, lvUp, msg: '全社員へ特別賞与を支給しました！（忠誠+14 / 疲労-20）' };
  }

  function runPRCampaign(s) {
    const cost = 1000000;
    if (s.finance.cash < cost) return { ok: false, msg: `資金不足（必要 ¥${cost.toLocaleString('ja-JP')}）` };
    s.finance.cash -= cost;
    s.guild.reputation = clamp(s.guild.reputation + 10, 0, 100);
    s.prBoostMonths = Math.max(s.prBoostMonths || 0, 2);
    const lvUp = gainMasterExp(s, 35);
    addLog(s, `📣 王都PRキャンペーン実施（-¥1,000,000）→ 評判+10・2ヶ月間 案件報酬+15%`);
    return { ok: true, lvUp, msg: 'PRキャンペーン開始！（評判+10 / 2ヶ月間 報酬+15%）' };
  }

  function getRivalBuyoutCost(r) {
    return Math.round(((r.power * 160000) + (13 - r.rank) * 350000) / 100000) * 100000;
  }

  function buyoutRivalGuild(s, rivalId) {
    if (getCompanyPhase(s).id < 3) {
      return { ok: false, msg: 'ライバルギルド買収（M&A）は Phase 3（15名以上）で解放されます' };
    }
    if (!Array.isArray(s.acquiredRivals)) s.acquiredRivals = [];
    if (s.acquiredRivals.includes(rivalId)) return { ok: false, msg: 'すでに傘下ギルドです' };
    const r = (s.rivals || []).find((x) => x.id === rivalId);
    if (!r) return { ok: false, msg: '対象ギルドが見つかりません' };
    const cost = getRivalBuyoutCost(r);
    if (s.finance.cash < cost) return { ok: false, msg: `資金不足（買収資金 ¥${cost.toLocaleString('ja-JP')}）` };
    const dividend = Math.round((120000 + r.power * 3800) / 10000) * 10000;
    s.finance.cash -= cost;
    s.acquiredRivals.push(rivalId);
    s.finance.passiveIncome = (s.finance.passiveIncome || 0) + dividend;
    s.guild.reputation = clamp(s.guild.reputation + 8, 0, 100);
    const lvUp = gainMasterExp(s, 120);
    addLog(s, `🏛 【M&A成立】「${r.name}」を買収・傘下化！（-¥${cost.toLocaleString('ja-JP')} / 配当 +¥${dividend.toLocaleString('ja-JP')}/月）`);
    return { ok: true, lvUp, cost, dividend, msg: `「${r.name}」を買収しました！（毎月 +¥${dividend.toLocaleString('ja-JP')}）` };
  }

  function monthlyFixedCost(s) {
    const polMult = s.execPolicy === 'PROFIT' ? 0.88 : 1.0;
    const salaries = Math.round(
      s.members
        .filter((m) => m.contract === 'FULL_TIME' && m.status !== 'DEAD' && m.status !== 'QUIT')
        .reduce((acc, m) => acc + m.salary, 0) * polMult
    );
    const upkeep = Math.round(
      D.FACILITIES.reduce((acc, f) => acc + (s.facilities[f.id] || 1) * f.upkeepPerLv, 0) * polMult
    );
    const phase = getCompanyPhase(s).id;
    const overhead = phase === 3 ? 240000 : phase === 2 ? 90000 : 0;
    const budget = getBudgetObj(s).cost || 0;
    const interest = Math.round(s.finance.debt * s.finance.interestRate);
    return { salaries, upkeep, overhead, budget, interest, total: salaries + upkeep + overhead + budget + interest };
  }

  function hasSkill(s, id) {
    return !!(s && s.master && Array.isArray(s.master.skills) && s.master.skills.includes(id));
  }

  function hasRelic(s, id) {
    return !!(s && Array.isArray(s.relics) && s.relics.includes(id));
  }

  function getLeadershipTier(val) {
    const v = Number(val) || 0;
    if (v >= 85) return { tier: 3, label: '名将', maxDelegate: 3, bonusPct: 18, canAppoint: true, canCritBoost: true };
    if (v >= 70) return { tier: 2, label: '練達', maxDelegate: 2, bonusPct: 10, canAppoint: true, canCritBoost: false };
    if (v >= 50) return { tier: 1, label: '合格', maxDelegate: 1, bonusPct: 0, canAppoint: true, canCritBoost: false };
    return { tier: 0, label: '不可', maxDelegate: 0, bonusPct: 0, canAppoint: false, canCritBoost: false };
  }

  function gainMasterExp(s, amount) {
    if (!s.master) s.master = { level: 1, exp: 0, nextExp: 100, sp: 1, skills: [] };
    s.master.exp += Math.round(amount);
    let leveledUp = false;
    while (s.master.exp >= s.master.nextExp) {
      s.master.exp -= s.master.nextExp;
      s.master.level += 1;
      s.master.sp += 1;
      s.master.nextExp = Math.round(100 + (s.master.level - 1) * 45);
      leveledUp = true;
      addLog(s, `⭐ ギルドマスター Lv.${s.master.level} に昇格！ スキルポイント +1`);
    }
    return leveledUp;
  }

  function unlockMasterSkill(s, skillId) {
    if (!s.master) return { ok: false, msg: 'マスター情報なし' };
    const sk = D.MASTER_SKILLS.find((x) => x.id === skillId);
    if (!sk) return { ok: false, msg: 'スキルが見つかりません' };
    if (s.master.skills.includes(skillId)) return { ok: false, msg: 'すでに習得済みです' };
    if (sk.req && !s.master.skills.includes(sk.req)) {
      const reqSk = D.MASTER_SKILLS.find((x) => x.id === sk.req);
      return { ok: false, msg: `前提スキル「${reqSk ? reqSk.name : sk.req}」が必要です` };
    }
    if (s.master.sp < 1) return { ok: false, msg: 'スキルポイント（SP）が不足しています' };
    s.master.sp -= 1;
    s.master.skills.push(skillId);
    addLog(s, `✨ マスタースキル習得: 「${sk.name}」`);
    return { ok: true, msg: `「${sk.name}」を習得しました！`, skill: sk };
  }

  function getMemberQuote(s, m) {
    if (!m) return '';
    const isOfficer = DEPT_IDS.some((d) => s.managers && s.managers[d] === m.id);
    const pool = m.hidden && m.hidden.stress >= 70
      ? D.QUOTES.tired
      : isOfficer
      ? D.QUOTES.officer
      : m.hidden && m.hidden.loyalty >= 75
      ? D.QUOTES.loyal
      : D.QUOTES.normal;
    const idx = Math.abs(String(m.id).split('').reduce((a, c) => a + c.charCodeAt(0), 0)) % pool.length;
    return pool[idx];
  }

  function estimateQuestChance(s, q, teamIds, useTrueDiff = false) {
    const ids = Array.isArray(teamIds) ? teamIds : (q.assignedIds || []);
    const team = ids.map((id) => s.members.find((m) => m.id === id)).filter(Boolean);
    if (!team.length) {
      return { chance: 0, base: 62, teamScore: 0, synergy: 0, mgrBonus: 0, stressPenalty: 0, skillBonus: 0, relicBonus: 0, critChance: 0, missingGate: false, hiddenWarning: false, breakdown: [] };
    }
    const diff = useTrueDiff ? q.diffTrue : q.diffShown;
    const mgrId = s.managers && s.managers[q.type];
    const mgr = mgrId ? s.members.find((m) => m.id === mgrId && m.status === 'ACTIVE') : null;
    const lt = mgr ? getLeadershipTier(mgr.leadership) : { bonusPct: 0, canCritBoost: false };
    const synergyPer = hasSkill(s, 'cmd_2') ? 21 : 13;
    const synergy = (team.length - 1) * synergyPer;
    const bObj = getBudgetObj(s);
    const skillBonus = (hasSkill(s, 'org_4') ? 6 : 0) + (hasProject(s, 'guild_tower') ? 5 : 0) + (bObj.chanceBonus || 0);
    const relicBonus = q.type === 'combat' && hasRelic(s, 'rel_iron_banner') ? 7 : 0;
    const mgrBonus = lt.bonusPct + (mgr ? Math.round((mgr.leadership - 50) * 0.12) : 0);
    const statAvg = team.reduce((acc, m) => acc + m.stats[q.type] * 0.8 + ((m.stats.combat + m.stats.explore + m.stats.magic + m.stats.negotiate) / 4) * 0.24, 0) / team.length;
    const stressPenalty = team.reduce((a, m) => a + (m.hidden.stress >= 80 ? 12 : m.hidden.stress >= 60 ? 5 : 0), 0);
    const missingGate = q.isSRank && q.type === 'combat' && !team.some((m) => m.stats.combat >= 65);
    const gatePenalty = missingGate ? 18 : 0;
    const teamScore = statAvg + synergy;
    const chance = clamp(Math.round(62 + (teamScore - diff) * 1.38 + mgrBonus + skillBonus + relicBonus - stressPenalty - gatePenalty), 10, 97);
    const hasClairvoyance = hasSkill(s, 'org_2') || hasProject(s, 'intel_guild');
    const hiddenWarning = hasClairvoyance && (q.isFake || q.diffTrue > q.diffShown);
    const critBase = chance >= 70 ? 18 : chance >= 50 ? 28 : 8;
    const critChance = clamp(critBase + (hasSkill(s, 'cmd_4') ? 20 : 0) + (hasProject(s, 'magic_foundry') ? 10 : 0) + (bObj.critBonus || 0) + (lt.canCritBoost ? 10 : 0) + (team.some((m) => m.stats.magic >= 70) ? 8 : 0), 5, 75);

    const breakdown = [
      { label: `${D.STAT_LABELS[q.type]}力平均`, val: `${Math.round(statAvg)}` },
      { label: '難度差補正', val: `${Math.round((statAvg - diff) * 1.38) >= 0 ? '+' : ''}${Math.round((statAvg - diff) * 1.38)}%` },
    ];
    if (synergy > 0) breakdown.push({ label: 'チーム連携', val: `+${Math.round(synergy * 1.38)}%` });
    if (mgrBonus > 0) breakdown.push({ label: `${D.DEPT_TITLES[q.type]}統率`, val: `+${mgrBonus}%` });
    if (skillBonus > 0) breakdown.push({ label: '宰相スキル', val: `+${skillBonus}%` });
    if (relicBonus > 0) breakdown.push({ label: '戦利品効果', val: `+${relicBonus}%` });
    if (stressPenalty > 0) breakdown.push({ label: '疲労ペナルティ', val: `-${stressPenalty}%` });
    if (missingGate) breakdown.push({ label: 'S級武勇不足', val: '-18%' });

    return { chance, base: 62, teamScore, synergy, mgrBonus, stressPenalty, skillBonus, relicBonus, critChance, missingGate, hiddenWarning, breakdown };
  }

  function calcAuditPower(s) {
    const bestNego = activeMembers(s).reduce((mx, m) => Math.max(mx, m.stats.negotiate), 20);
    const polBonus = s.execPolicy === 'QUALITY' ? 20 : s.execPolicy === 'GROWTH' ? -8 : 0;
    const skillBonus = (hasSkill(s, 'org_3') ? 25 : 0) + (hasProject(s, 'intel_guild') ? 25 : 0);
    const relicBonus = hasRelic(s, 'rel_truth_mirror') ? 12 : 0;
    return clamp(22 + (s.facilities.audit || 1) * 14 + bestNego * 0.4 + polBonus + skillBonus + relicBonus, 18, 98);
  }

  function forecastCashflow(s) {
    const fc = monthlyFixedCost(s);
    const dueNow = s.finance.receivables
      .filter((r) => r.dueYear === s.meta.year && r.dueMonth === s.meta.month)
      .reduce((a, r) => a + r.amount, 0);
    const phase = getCompanyPhase(s).id;
    const autoBonus = phase >= 2
      ? s.quests.filter((q) => q.assignedIds.length === 0 && s.managers[q.type]).reduce((a, q) => a + q.reward * 0.62, 0)
      : 0;
    const assigned = s.quests
      .filter((q) => q.assignedIds.length > 0 && q.delay === 0)
      .reduce((a, q) => a + q.reward * 0.72, 0);
    const relicPassive = hasRelic(s, 'rel_crown_coin') ? 80000 : 0;
    return Math.round(dueNow + (s.finance.passiveIncome || 0) + relicPassive + assigned + autoBonus - fc.total);
  }

  function setManager(s, deptId, memberId) {
    if (!DEPT_IDS.includes(deptId)) return { ok: false, msg: '不明な部門です' };
    if (memberId === null) {
      s.managers[deptId] = null;
      return { ok: true, msg: '空席にしました' };
    }
    const m = s.members.find((x) => x.id === memberId && x.status === 'ACTIVE');
    if (!m) return { ok: false, msg: 'メンバーが見つかりません' };
    const lt = getLeadershipTier(m.leadership);
    if (!lt.canAppoint) {
      return { ok: false, msg: `${m.name} は統率不足（${m.leadership}/50必要）のため任命できません` };
    }
    for (const d of DEPT_IDS) {
      if (s.managers[d] === memberId) s.managers[d] = null;
    }
    s.managers[deptId] = memberId;
    m.dept = deptId;
    const title = D.DEPT_TITLES[deptId] || `${D.STAT_LABELS[deptId]}長`;
    addLog(s, `${m.name} を「${title}」（${lt.label} / 統率${m.leadership}）に任命した！`);
    checkAchievements(s);
    return { ok: true, msg: `${m.name} を${title}に任命しました！` };
  }

  function checkAchievements(s) {
    const unlock = (id) => {
      if (!s.achievements.includes(id)) {
        s.achievements.push(id);
        const info = D.ACHIEVEMENTS.find((a) => a.id === id);
        if (info) addLog(s, `🏆 実績解除: 「${info.name}」`);
      }
    };
    const count = aliveMembers(s).length;
    if (s.stats.blackMonths >= 1) unlock('first_black');
    if (s.finance.cash >= 5000000) unlock('cash_5m');
    if (s.finance.cash >= 10000000) unlock('cash_10m');
    if (s.meta.year >= 3 && s.finance.debt === 0) unlock('debt_free_y2');
    if (count >= 7) unlock('phase_2');
    if (count >= 15) unlock('phase_3');
    if (s.stats.summerWins >= 1) unlock('summer_win');
    if (s.stats.crownWins >= 1) unlock('crown_win');
    if (s.guild.rank <= 3) unlock('rank_top3');
    if (s.stats.fraudCaught >= 3) unlock('audit_3');
    if ((s.stats.liesCaught || 0) >= 1) unlock('catch_lie');
    if ((s.stats.ringiResolved || 0) >= 5) unlock('ringi_5');
    if ((s.stats.honestPR || 0) >= 1) unlock('honest_pr');
    if (s.stats.sQuestCleared >= 1) unlock('s_quest');
    if (s.stats.convertedFT >= 1) unlock('convert_ft');
    if (s.members.filter((m) => m.contract === 'FULL_TIME' && m.status === 'ACTIVE' && m.hidden.loyalty >= 80).length >= 3) unlock('high_loyalty');
    if (Object.values(s.facilities).some((lv) => lv >= 5)) unlock('fac_max');
    if (DEPT_IDS.every((d) => s.managers[d] && s.members.some((m) => m.id === s.managers[d] && m.status === 'ACTIVE'))) unlock('all_mgr');
    if (s.meta.year >= 10) unlock('year_10');
  }

  function advanceMonthCore(s, rng = Math.random) {
    const lines = [];
    const pushLine = (text, cls = '') => lines.push({ text, cls });
    const phase = getCompanyPhase(s).id;
    const auditPow = calcAuditPower(s);

    let hasCritical = false;
    let droppedRelic = null;
    let monthExp = 22;

    // 0. Auto-delegate unassigned quests in Phase 2/3 when department officer is appointed
    if (phase >= 2) {
      const busy = new Set(s.quests.flatMap((q) => q.assignedIds));
      for (const q of s.quests) {
        if (q.assignedIds.length > 0) continue;
        const mgrId = s.managers[q.type];
        const mgr = mgrId ? s.members.find((m) => m.id === mgrId && m.status === 'ACTIVE') : null;
        if (!mgr && phase < 3) continue;
        const lt = mgr ? getLeadershipTier(mgr.leadership) : { maxDelegate: 1 };
        const delegateCap = Math.min(3, lt.maxDelegate + (hasSkill(s, 'org_4') ? 1 : 0));
        const pool = activeMembers(s)
          .filter((m) => !busy.has(m.id))
          .sort((a, b) => (b.dept === q.type ? 15 : 0) + b.stats[q.type] - ((a.dept === q.type ? 15 : 0) + a.stats[q.type]));
        const take = pool.slice(0, phase === 3 ? Math.max(2, delegateCap) : delegateCap);
        if (take.length) {
          q.assignedIds = take.map((m) => m.id);
          q.delegatedByMgr = mgr ? `${mgr.name}(${D.DEPT_TITLES[q.type]})` : '部門代行';
          for (const m of take) busy.add(m.id);
        }
      }
    }

    // 1. Collect due receivables + passive income + relic + compound interest + routine counter revenue
    const dueNow = s.finance.receivables.filter((r) => r.dueYear === s.meta.year && r.dueMonth === s.meta.month);
    s.finance.receivables = s.finance.receivables.filter((r) => !(r.dueYear === s.meta.year && r.dueMonth === s.meta.month));
    let revenue = s.finance.passiveIncome || 0;
    if (revenue > 0) pushLine(`買収事業・安定収益 (+¥${revenue.toLocaleString('ja-JP')})`, 'ok');
    if (hasRelic(s, 'rel_crown_coin')) {
      revenue += 80000;
      pushLine(`【戦利品】王家の金貨による利権収入 (+¥80,000)`, 'ok');
    }
    if (hasSkill(s, 'fin_3') && s.finance.cash > 0) {
      const interestGain = Math.min(450000, Math.round(s.finance.cash * 0.02));
      if (interestGain > 0) {
        revenue += interestGain;
        pushLine(`【複利の魔導】資金運用益 (+¥${interestGain.toLocaleString('ja-JP')})`, 'ok');
      }
    }
    const assignedSet = new Set(s.quests.flatMap((q) => q.assignedIds));
    const idleActives = activeMembers(s).filter((m) => !assignedSet.has(m.id));
    if (idleActives.length > 0) {
      const econMult = s.economy === 'boom' ? 1.15 : s.economy === 'recession' ? 0.78 : s.economy === 'special' ? 1.22 : 1.0;
      const rankMult = 1.0 + clamp(12 - s.guild.rank, 0, 11) * 0.015;
      const routine = Math.round(
        idleActives.reduce((acc, m) => {
          const avg = (m.stats.combat + m.stats.explore + m.stats.magic + m.stats.negotiate) / 4;
          return acc + (22000 + avg * 360) * (m.contract === 'FREELANCE' ? 0.65 : 1.0);
        }, 0) * econMult * rankMult
      );
      if (routine > 0) {
        revenue += routine;
        pushLine(`通常受付・雑務売上（${idleActives.length}名稼働） (+¥${routine.toLocaleString('ja-JP')})`, 'ok');
      }
    }
    for (const r of dueNow) {
      revenue += r.amount;
      pushLine(`売掛金回収: ${r.label} (+¥${r.amount.toLocaleString('ja-JP')})`, 'ok');
    }

    // 2. Resolve assigned quests (using Single-Source-of-Truth estimateQuestChance)
    for (const q of s.quests) {
      if (!q.assignedIds.length) continue;
      const team = q.assignedIds.map((id) => s.members.find((m) => m.id === id)).filter(Boolean);
      if (!team.length) continue;
      const mgr = s.managers[q.type] ? s.members.find((m) => m.id === s.managers[q.type] && m.status === 'ACTIVE') : null;
      const est = estimateQuestChance(s, q, q.assignedIds, true);
      const ok = rand(1, 100, rng) <= est.chance;

      for (const m of team) {
        const bObj = getBudgetObj(s);
        const acadMult = hasProject(s, 'academy') ? 1.4 : 1.0;
        const gainBase = (s.facilities.training * 0.75 + (m.age < 30 ? 1.5 : m.age < 40 ? 0.8 : 0.2)) * acadMult * (bObj.growthMult || 1.0);
        m.stats[q.type] = clamp(Math.round(m.stats[q.type] + (ok ? gainBase : gainBase * 0.45)), 1, 99);
        const polStress = s.execPolicy === 'GROWTH' ? 5 : s.execPolicy === 'QUALITY' ? -3 : 0;
        m.hidden.stress = clamp(m.hidden.stress + (ok ? rand(6, 13, rng) : rand(14, 24, rng)) + polStress, 0, 100);
        if (m.contract === 'FULL_TIME') {
          m.hidden.loyalty = clamp(m.hidden.loyalty + (ok ? 2 : -2) + (s.execPolicy === 'PROFIT' ? -2 : 0) + (hasSkill(s, 'org_1') ? 1 : 0), 0, 100);
        }
      }

      if (ok && !q.isFake) {
        s.stats.questsCleared += 1;
        if (q.isSRank) s.stats.sQuestCleared += 1;
        s.combo = (s.combo || 0) + 1;
        const isCrit = rand(1, 100, rng) <= est.critChance;
        if (isCrit) {
          hasCritical = true;
          s.stats.critCount = (s.stats.critCount || 0) + 1;
        }
        monthExp += (q.isSRank ? 45 : 22) + (isCrit ? 24 : 0);

        const comboStep = hasSkill(s, 'fin_4') ? 0.05 : 0.03;
        const comboMult = 1.0 + Math.min(0.35, (s.combo - 1) * comboStep);
        const finMult = (hasSkill(s, 'fin_4') ? 1.25 : 1.0) * (hasProject(s, 'royal_charter') ? 1.20 : 1.0) * (s.prBoostMonths > 0 ? 1.15 : 1.0);
        const critMult = isCrit ? (hasSkill(s, 'cmd_4') ? 1.65 : 1.45) : 1.0;
        const relMult = (q.type === 'negotiate' && hasRelic(s, 'rel_dragon_seal') ? 1.18 : 1.0) * (q.type === 'negotiate' && hasProject(s, 'branch_port') ? 1.08 : 1.0);

        let pay = Math.round(q.reward * comboMult * finMult * critMult * relMult);
        const flCount = team.filter((m) => m.contract === 'FREELANCE').length;
        const flShare = Math.round(pay * flCount * (s.execPolicy === 'PROFIT' ? 0.17 : 0.22));
        pay -= flShare;

        // Explore perk: bonus treasure chest drop!
        const hasScout = team.some((m) => m.stats.explore >= 62);
        if (q.type === 'explore' && hasScout && rng() < (hasRelic(s, 'rel_compass') ? 0.55 : 0.35)) {
          const loot = rand(60000, 180000, rng);
          revenue += loot;
          pushLine(`【発見】迷宮の隠し財宝を確保！（+¥${loot.toLocaleString('ja-JP')}）`, 'crit');
        }

        // Collectible Relic drop on CRITICAL or S-rank!
        if ((isCrit || q.isSRank) && s.relics.length < D.RELICS.length && rng() < (isCrit ? 0.38 : 0.28)) {
          const unowned = D.RELICS.filter((r) => !s.relics.includes(r.id));
          if (unowned.length) {
            const rel = pick(unowned, rng);
            s.relics.push(rel.id);
            droppedRelic = rel;
            pushLine(`【戦利品獲得】${rel.icon} 「${rel.name}」を発見！（${rel.desc}）`, 'crit');
          }
        }

        // Fraud / skimming check
        const lowEthics = team.find((m) => m.hidden.ethics < 46 && rng() < (s.execPolicy === 'GROWTH' ? 0.45 : 0.34));
        if (lowEthics) {
          const skim = Math.round(pay * 0.20);
          if (rand(1, 100, rng) <= auditPow) {
            s.stats.fraudCaught += 1;
            lowEthics.revealed = 2;
            lowEthics.hidden.loyalty = clamp(lowEthics.hidden.loyalty - 8, 0, 100);
            const fine = hasSkill(s, 'org_3') ? skim * 2 : 0;
            if (fine > 0) revenue += fine;
            pushLine(`【監査摘発】${lowEthics.name} が「${q.title}」で水増し請求を試み阻止！${fine ? `（賠償回収 +¥${fine.toLocaleString('ja-JP')}）` : ''}`, 'warn');
          } else {
            pay -= skim;
            pushLine(`【疑惑】「${q.title}」で不審な差額 (-¥${skim.toLocaleString('ja-JP')})`, 'warn');
          }
        }

        // Officer information asymmetry (under-reporting)
        if (q.delegatedByMgr && mgr && (mgr.hidden.ethics < 50 || mgr.hidden.loyalty < 45) && rng() < 0.32) {
          const title = D.DEPT_TITLES[q.type] || '幹部';
          if (rand(1, 100, rng) <= auditPow) {
            s.stats.liesCaught = (s.stats.liesCaught || 0) + 1;
            mgr.revealed = 2;
            pushLine(`【虚偽報告看破】${mgr.name}${title}が「${q.title}」のコスト超過を隠蔽していた！`, 'bad');
          } else {
            pay = Math.round(pay * 0.85);
            pushLine(`【委譲】${q.delegatedByMgr} により「${q.title}」完了（報告上は順調…）`, 'ok');
          }
        } else {
          const tag = q.delegatedByMgr ? `[委譲:${q.delegatedByMgr}] ` : '';
          const effDelay = Math.max(0, q.delay - (hasSkill(s, 'fin_2') ? 1 : 0));
          const critLabel = isCrit ? '★大成功！ ' : '';
          const lineCls = isCrit ? 'crit' : 'ok';
          if (effDelay === 0) {
            revenue += pay;
            pushLine(`${critLabel}${tag}「${q.title}」 +¥${pay.toLocaleString('ja-JP')}${s.combo >= 2 ? ` (${s.combo}連勝)` : ''}`, lineCls);
          } else {
            let dy = s.meta.year;
            let dm = s.meta.month + effDelay;
            while (dm > 12) { dm -= 12; dy += 1; }
            s.finance.receivables.push({ dueYear: dy, dueMonth: dm, amount: pay, label: q.title });
            pushLine(`${critLabel}${tag}「${q.title}」 売掛 ¥${pay.toLocaleString('ja-JP')} (Y${dy}M${dm})`, lineCls);
          }
        }
        s.guild.reputation = clamp(s.guild.reputation + (q.isSRank ? 6 : 2) + (isCrit ? 2 : 0) + (s.execPolicy === 'QUALITY' ? 1 : 0), 0, 100);
        if (q.isSRank || isCrit || rng() < 0.38) s.guild.rank = clamp(s.guild.rank - 1, 1, 12);
      } else {
        s.combo = 0;
        pushLine(q.isFake ? `偽依頼に遭遇！「${q.title}」（信用低下・連勝途切れる）` : `案件失敗「${q.title}」（推定${est.chance}%）`, 'bad');
        s.guild.reputation = clamp(s.guild.reputation - 3, 0, 100);
        const victim = pick(team, rng);
        const hasMageGuard = team.some((m) => m.stats.magic >= 65);
        const deathMult = (hasSkill(s, 'cmd_3') ? 0.5 : 1.0) * (hasProject(s, 'magic_foundry') ? 0.75 : 1.0) * (hasMageGuard ? 0.72 : 1.0);
        const deathRisk = (q.diffTrue >= 68 && victim.hidden.stress >= 58 ? 0.12 : 0.03) * deathMult;
        if (rng() < deathRisk) {
          victim.status = 'DEAD';
          s.stats.losses += 1;
          revenue += 180000;
          for (const o of activeMembers(s)) {
            if (o.dept === victim.dept) {
              o.hidden.loyalty = clamp(o.hidden.loyalty - 8, 0, 100);
              o.hidden.stress = clamp(o.hidden.stress + 10, 0, 100);
            }
          }
          pushLine(`【ロスト】${victim.name} が殉職…（保険金 +¥180,000 / 同部門の士気低下）`, 'bad');
        } else if (rng() < 0.3 * (hasMageGuard ? 0.75 : 1.0)) {
          victim.status = 'INJURED';
          victim.recoverMonths = rand(1, 2, rng);
          pushLine(`【負傷】${victim.name} が重傷で ${victim.recoverMonths}ヶ月離脱。`, 'warn');
        }
      }
    }

    // 3. Fixed costs
    const fc = monthlyFixedCost(s);
    const profit = revenue - fc.total;
    s.finance.cash += profit;
    if (profit > 0) s.stats.blackMonths += 1;
    pushLine(
      `月次収支: 収入 ¥${revenue.toLocaleString('ja-JP')} / 固定費 ¥${fc.total.toLocaleString('ja-JP')} → ${profit >= 0 ? '+' : ''}¥${profit.toLocaleString('ja-JP')}`,
      profit >= 0 ? 'ok' : 'bad'
    );
    s.finance.history.push({ label: `${s.meta.year}/${s.meta.month}`, profit, cash: s.finance.cash });
    if (s.finance.history.length > 18) s.finance.history.shift();

    // 4. Probation, Recovery, Lounge healing & Contagion
    for (const m of s.members) {
      if (m.probation > 0) {
        m.probation -= 1;
        if (m.probation === 0 && m.revealed < 1) m.revealed = 1;
      }
      if (m.status === 'INJURED') {
        m.recoverMonths -= 1;
        if (m.recoverMonths <= 0) {
          m.status = 'ACTIVE';
          pushLine(`${m.name} が負傷から復帰した！`, 'ok');
        }
      } else if (m.status === 'ACTIVE') {
        const heal = 5 + (s.facilities.lounge || 1) * 3 + (hasSkill(s, 'cmd_1') ? 5 : 0) + (hasRelic(s, 'rel_saint_lamp') ? 5 : 0) + (getBudgetObj(s).healBonus || 0);
        m.hidden.stress = clamp(m.hidden.stress - heal, 0, 100);
        if (m.hidden.loyalty < 34 && m.hidden.ambition > 65 && rng() < 0.14 && activeMembers(s).length > 2) {
          m.status = 'QUIT';
          for (const d of DEPT_IDS) if (s.managers[d] === m.id) s.managers[d] = null;
          for (const o of activeMembers(s)) {
            if (o.dept === m.dept) o.hidden.loyalty = clamp(o.hidden.loyalty - 6, 0, 100);
          }
          pushLine(`【離職・引き抜き】${m.name} が移籍。同部門の忠誠が揺らいだ…`, 'bad');
        }
      }
    }

    if (s.prBoostMonths > 0) s.prBoostMonths -= 1;

    // 4.5 Guild Master EXP & Level Up
    if (profit > 0) monthExp += 18;
    if (hasProject(s, 'academy')) monthExp = Math.round(monthExp * 1.25);
    const leveledUp = gainMasterExp(s, monthExp);
    pushLine(`マスターEXP +${monthExp}${leveledUp ? ` → ★ Lv.${s.master.level} 昇格（SP +1）！` : ''}`, leveledUp ? 'crit' : 'ok');

    // 5. Bankruptcy check
    if (s.finance.cash < -500000) {
      s.meta.gameOver = true;
      addLog(s, '資金ショートによりギルドは破産した…');
      return { lines, gameOver: true, tournament: null, prevYear: s.meta.year, prevMonth: s.meta.month, hasCritical, leveledUp, droppedRelic, profit };
    }

    const prevYear = s.meta.year;
    const prevMonth = s.meta.month;
    const tournament = prevMonth === 12 ? 'CROWN' : prevMonth === 6 ? 'SUMMER' : null;

    s.meta.month += 1;
    if (s.meta.month > 12) {
      s.meta.month = 1;
      s.meta.year += 1;
      for (const m of aliveMembers(s)) {
        m.age += 1;
        if (m.age >= 40) {
          m.leadership = clamp(m.leadership + 2, 20, 99);
        }
      }
      const eRoll = rng();
      s.economy = eRoll < 0.24 ? 'boom' : eRoll < 0.44 ? 'recession' : eRoll < 0.54 ? 'special' : 'normal';
    } else if (rng() < 0.1) {
      s.economy = pick(['boom', 'normal', 'recession', 'special'], rng);
    }

    s.quests = genMonthlyQuests(s, rng);
    s.recruits = genRecruits(s, rng);
    if (!s.pendingRingi) {
      s.pendingRingi = genRingiEvent(s, rng);
    }
    checkAchievements(s);
    for (const l of lines) addLog(s, l.text);

    return { lines, gameOver: false, tournament, prevYear, prevMonth, hasCritical, leveledUp, droppedRelic, profit };
  }

  function runTournamentCore(s, kind, rng = Math.random) {
    const div = D.DIVISIONS.find((d) => d.id === s.selectedDivision) || D.DIVISIONS[0];
    const rivalPool = s.rivals.slice().sort((a, b) => a.rank - b.rank);
    const rival = rivalPool[clamp(s.guild.rank - 2, 0, rivalPool.length - 1)] || rivalPool[0];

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
        logs.push(`◎ ${m.name}（${m.row}）が快く参戦！`);
        squad.push(m);
      }
    }
    if (!squad.length) {
      const fb = activeMembers(s)[0];
      if (fb) squad.push(fb);
    }

    const mgr = s.managers[div.id] ? s.members.find((m) => m.id === s.managers[div.id] && m.status === 'ACTIVE') : null;
    const mgrBonus = mgr ? (mgr.leadership - 45) * 0.25 : 0;
    const tactic = s.tactic;
    const atkMult = tactic === 'AGGRESSIVE' ? 1.15 : tactic === 'DEFENSIVE' ? 0.90 : tactic === 'FOCUS' ? 1.10 : 0.78;
    const defMult = tactic === 'AGGRESSIVE' ? 1.15 : tactic === 'DEFENSIVE' ? 0.80 : tactic === 'SAFE' ? 0.55 : 1.0;

    let won = false;
    let pHp = 100;
    let eHp = 100;
    const rivalPow = rival.power + (kind === 'CROWN' ? 8 : 0) + (rival.specialty === div.id ? 6 : 0);

    if (div.isBattle) {
      const pAtk = (squad.reduce((a, m) => a + m.stats.combat * 0.75 + m.stats.magic * 0.35, 0) / Math.max(1, squad.length)) * atkMult + mgrBonus;
      logs.push(`━━━ 【${div.name}】 対戦: ${rival.name}（戦力${rivalPow}）${mgr ? ` / 指揮:${mgr.name}` : ''} ━━━`);
      for (let round = 1; round <= 6 && pHp > 0 && eHp > 0; round++) {
        const hit = Math.round(clamp(16 + (pAtk - rivalPow * 0.6) * 0.45 + rand(-6, 9, rng), 8, 34));
        const eHit = Math.round(clamp((15 + (rivalPow - pAtk * 0.55) * 0.4 + rand(-6, 8, rng)) * defMult, 6, 30));
        eHp = Math.max(0, eHp - hit);
        pHp = Math.max(0, pHp - eHit);
        const actor = pick(squad, rng);
        logs.push(`R${round}: ${actor.name} の連携撃！ ${hit}dmg（敵HP ${eHp}%） / 反撃 ${eHit}dmg（自HP ${pHp}%）`);
      }
      won = eHp <= pHp;
    } else {
      let pScore = 0;
      let eScore = 0;
      logs.push(`━━━ 【${div.name}】 対戦: ${rival.name}（専門:${rival.specialty}）${mgr ? ` / 指揮:${mgr.name}` : ''} ━━━`);
      for (let stage = 1; stage <= 4; stage++) {
        const actor = pick(squad, rng);
        const statVal = actor.stats[div.primary] * 0.72 + actor.stats[div.secondary] * 0.35 + mgrBonus * 0.5;
        const pts = Math.round(clamp(statVal * atkMult * 0.36 + rand(2, 12, rng), 10, 38));
        const ePts = Math.round(clamp(rivalPow * 0.32 + rand(1, 11, rng), 9, 34));
        pScore += pts;
        eScore += ePts;
        logs.push(`第${stage}課題: ${actor.name} +${pts}pt（計${pScore}） / ${rival.name} +${ePts}pt（計${eScore}）`);
      }
      pHp = clamp(Math.round((pScore / Math.max(1, pScore + eScore)) * 100), 10, 95);
      eHp = 100 - pHp;
      won = pScore >= eScore;
    }

    let prize = 0;
    let outcomeMsg = '';
    if (won) {
      prize = kind === 'CROWN' ? 950000 : 480000;
      s.finance.cash += prize;
      if (kind === 'CROWN') s.stats.crownWins += 1;
      else s.stats.summerWins += 1;
      s.guild.rank = clamp(s.guild.rank - (kind === 'CROWN' ? 2 : 1), 1, 12);
      s.guild.reputation = clamp(s.guild.reputation + 10, 0, 100);
      outcomeMsg = `🏆 優勝・勝利！ 賞金 ¥${prize.toLocaleString('ja-JP')} / ランク ${s.guild.rank}位`;
    } else {
      prize = kind === 'CROWN' ? 180000 : 80000;
      s.finance.cash += prize;
      s.guild.rank = clamp(s.guild.rank + 1, 1, 12);
      outcomeMsg = `敗北… 参加賞 ¥${prize.toLocaleString('ja-JP')} / ランク ${s.guild.rank}位`;
      if (div.isBattle && tactic === 'AGGRESSIVE' && squad.length && rng() < 0.22) {
        const victim = pick(squad, rng);
        victim.status = 'DEAD';
        s.stats.losses += 1;
        s.finance.cash += 200000;
        for (const d of DEPT_IDS) if (s.managers[d] === victim.id) s.managers[d] = null;
        logs.push(`【悲報】強攻策の末、${victim.name} が殉職（ロスト）… 保険金 +¥200,000`);
      }
    }
    checkAchievements(s);
    addLog(s, `${kind === 'CROWN' ? '王座決定戦' : '夏季杯'}(${div.short}): ${outcomeMsg}`);
    return { won, prize, outcomeMsg, pHp, eHp, logs, rival, div };
  }

  function evaluateEnding(s, isGameOver) {
    if (isGameOver) {
      return { rank: '×', score: 0, title: '破産・清算', isGameOver: true };
    }
    const score =
      (13 - s.guild.rank) * 10 +
      Math.min(45, Math.floor(s.finance.cash / 350000)) +
      s.stats.crownWins * 18 +
      s.stats.summerWins * 8 +
      s.achievements.length * 4 +
      Math.round((s.guild.reputation - 50) * 0.5) -
      s.stats.losses * 12;
    const rank = score >= 195 ? 'S' : score >= 155 ? 'A' : score >= 115 ? 'B' : score >= 75 ? 'C' : 'D';
    if (rank === 'S' && !s.achievements.includes('ending_s')) {
      s.achievements.push('ending_s');
    }
    let title = '駆け出しの請負主';
    if (s.stats.crownWins >= 2 && s.finance.cash >= 6000000) title = '黄金時代の覇者';
    else if (s.stats.honestPR >= 1 && s.stats.fraudCaught >= 2) title = '清廉の統治者';
    else if (s.finance.cash >= 5000000 && s.finance.debt === 0) title = '堅実の財務官';
    else if (aliveMembers(s).length >= 15) title = '組織改革のCEO';
    else if (s.stats.losses >= 2) title = '冷徹なる再建請負人';
    else if (s.guild.rank <= 3) title = '疾風のベンチャー王';
    return { rank, score, title, isGameOver: false };
  }

  function getAdvisorBrief(s, trigger) {
    const phase = getCompanyPhase(s);
    const active = activeMembers(s);
    const alive = aliveMembers(s);
    const unassigned = (s.quests || []).filter((q) => !q.assignedIds.length).length;
    const missingMgrs = DEPT_IDS.filter((d) => !s.managers || !s.managers[d] || !s.members.some((m) => m.id === s.managers[d] && m.status === 'ACTIVE'));
    const stressed = active.filter((m) => m.hidden.stress >= 70);

    if (trigger === 'intro') {
      return {
        tag: '就任ブリーフィング · 基礎ガイド',
        title: `ご就任おめでとうございます、${s.guild.name} 代表。`,
        tone: 'ok',
        message: '首席参謀のセシリアです。私は財務状況・人事・フェイズ移行時の戦略をご案内します。まずは今月の案件にメンバーを配置し、黒字を保ちながら組織を大きくしていきましょう。',
        tips: [
          '【基本の流れ】「案件」タブで配置（ダブルクリックで自動最適配置）→ 右上「次の月へ」で月次決算。',
          '【規模の進化】在籍 7名で「Phase 2: 部門制」、15名で「Phase 3: 役員会」へ進化し、部長への委譲や経営方針が重要になります。',
          '【リスク管理】過労や高難度失敗は殉職（ロスト）、低倫理は水増し・虚偽報告に繋がります。「人材」で面談・休養を活用してください。',
        ],
        ctaLabel: '「案件」タブを開く',
        ctaTab: 'quests',
      };
    }

    if (trigger === 'phase2') {
      return {
        tag: 'フェイズ移行 · PHASE 2',
        title: '組織が「部門制（中堅期）」へ突入しました！',
        tone: 'ok',
        message: `在籍 ${alive.length}名に到達しました。もう社長お一人で全案件を抱える段階ではありません。間接管理費（月¥90,000）が発生する代わりに、部門長（部長）へ実務を委譲できます。`,
        tips: [
          '【部長任命】「組織・決裁」タブで4部門（武勇・探索・魔導・交渉）の部長を任命してください。統率適性・年齢・忠誠が鍵です。',
          '【自動委譲】部長がいる部門の未配置案件は、月次決算時に自動で部下へ割り振られます。',
          '【情報非対称性】倫理や忠誠の低い部長は、損失やコスト超過を過少報告することがあります。「監査施設」強化と面談で見抜いてください。',
        ],
        ctaLabel: '「組織・決裁」で部長を任命',
        ctaTab: 'org',
      };
    }

    if (trigger === 'phase3') {
      return {
        tag: 'フェイズ移行 · PHASE 3 評議会解放',
        title: '「評議会・総長体制」へ昇格！ 新コマンドが解放されました',
        tone: 'ok',
        message: `在籍 ${alive.length}名に到達！ ここからが本当の総長経営です。「組織・決裁」タブが【評議会モード】に切り替わり、ライバル買収（M&A）と部門戦略予算が解放されました。`,
        tips: [
          '【M&A買収】余剰資金で他ギルドを買収・傘下化できます（毎月配当＋INDUSTRY制覇）。',
          '【戦略予算】緊縮〜総力戦（月¥1.5M）を切り替えて、全部門の成功率・大成功率・成長を一括ブースト。',
          '【大型投資】「財務・設備」に ¥2M〜¥12M の資本事業（港湾支部・魔導工房・王都タワー・王室勅許状）を用意しています。',
        ],
        ctaLabel: '「評議会・組織」を開く',
        ctaTab: 'org',
      };
    }

    // Live contextual recommendation
    if (s.pendingRingi) {
      return {
        tag: '至急 · 決裁待ち',
        title: `稟議「${s.pendingRingi.title}」の決裁が必要です`,
        tone: 'warn',
        message: '代表の判断を待つ重要な案件が届いています。先延ばしせず「組織・決裁」タブでご決裁ください。',
        tips: [
          s.pendingRingi.body,
          '選択肢によって現金・評判・社内倫理・離職リスクが大きく変わります。',
        ],
        ctaLabel: '今すぐ決裁する',
        ctaTab: 'org',
      };
    }
    if (s.finance.cash < 300000) {
      return {
        tag: '警告 · 資金繰り',
        title: '現預金が危険水準です！',
        tone: 'danger',
        message: `現在の現金は ¥${s.finance.cash.toLocaleString('ja-JP')} です。-¥500,000を下回ると破産となります。`,
        tips: [
          '「財務・設備」タブで短期融資を実行するか、即金案件（遅延0ヶ月）へ優先配置してください。',
          '不況期は固定費の低いフリーランス活用や、経営方針「利益重視（固定費-12%）」も有効です。',
        ],
        ctaLabel: '「財務・設備」を開く',
        ctaTab: 'finance',
      };
    }
    if (phase.id >= 2 && missingMgrs.length > 0) {
      const names = missingMgrs.map((d) => D.STAT_LABELS[d]).join('・');
      return {
        tag: '組織助言 · 部長空席',
        title: `${names}部門の部長が未任命です`,
        tone: 'warn',
        message: 'Phase 2以降は部長を任命すると未配置案件が自動委譲され、業績と成長効率が安定します。',
        tips: [
          '統率適性が高いメンバー（経験豊富なベテランや交渉型）を任命するのが定石です。',
          'ただし倫理観・忠誠が低い人物を部長にすると虚偽報告のリスクがあります。',
        ],
        ctaLabel: '「組織・決裁」で任命する',
        ctaTab: 'org',
      };
    }
    if (s.meta.month === 6 || s.meta.month === 12) {
      const cup = s.meta.month === 12 ? '王座決定戦' : '夏季杯';
      return {
        tag: `大会速報 · ${cup}`,
        title: `今月末に「${cup}」が開催されます`,
        tone: 'ok',
        message: '「編成・大会」タブで自軍の育成方針に合った出場部門（武闘・踏破・魔導・商談）と作戦を選びましょう。',
        tips: [
          '忠誠40未満の専属メンバーは出場を辞退します。主力の忠誠・疲労を確認してください。',
          '強攻策で武闘部門に敗れると殉職（ロスト）リスクがあります。',
        ],
        ctaLabel: '「編成・大会」を確認',
        ctaTab: 'tournament',
      };
    }
    if (unassigned > 0 && phase.id === 1) {
      return {
        tag: '参謀ブリーフィング',
        title: `未配置の案件が ${unassigned}件 あります`,
        tone: 'ok',
        message: '創業期は代表の目利きが命です。得意分野に合ったメンバーを案件へ配置してから月を進めてください。',
        tips: [
          '「案件」タブでカードをダブルクリックすると、空きの中で最適なメンバーを自動配置できます。',
          stressed.length > 0 ? `現在 ${stressed.length}名が高疲労です。休養を挟むと殉職リスクを抑えられます。` : '今月の人員コンディションは良好です。',
        ],
        ctaLabel: '「案件」タブへ',
        ctaTab: 'quests',
      };
    }
    return {
      tag: `Phase ${phase.id} · ${phase.name}`,
      title: '経営は順調です。次の一手を検討しましょう。',
      tone: 'ok',
      message: `在籍 ${alive.length}/28名、監査力 ${Math.round(calcAuditPower(s))}%。${stressed.length > 0 ? `${stressed.length}名が高疲労のため休養をご検討ください。` : '現場の疲労も落ち着いています。'}`,
      tips: [
        phase.id === 1 ? '在籍7名で「Phase 2: 幹部制」へ進化し、討伐隊長・執事長らへの委譲が可能になります。' : phase.id === 2 ? '在籍15名で「Phase 3: 評議会」へ進化。自律経営と大型稟議が本格化します。' : 'ギルド方針と幹部陣の倫理・忠誠を監査しながら、5年次決算の最高称号を目指しましょう。',
        'いつでも右上の「参謀」ボタン、またはキーボードの G キーでこのブリーフィングを開けます。',
      ],
      ctaLabel: phase.id >= 2 ? '「組織・決裁」を確認' : '「マスター」を確認',
      ctaTab: phase.id >= 2 ? 'org' : 'master',
    };
  }

  return {
    DEPT_IDS,
    ADVISOR_NAME,
    makeRng,
    aliveMembers,
    activeMembers,
    getCompanyPhase,
    getAdvisorBrief,
    hasSkill,
    hasRelic,
    getLeadershipTier,
    gainMasterExp,
    unlockMasterSkill,
    getMemberQuote,
    estimateQuestChance,
    hasProject,
    getBudgetObj,
    buyCapitalProject,
    runBonusPayout,
    runPRCampaign,
    getRivalBuyoutCost,
    buyoutRivalGuild,
    createNewGameState,
    migrateState,
    makeMember,
    genMonthlyQuests,
    genRecruits,
    monthlyFixedCost,
    calcAuditPower,
    forecastCashflow,
    setManager,
    resolveRingi,
    checkAchievements,
    advanceMonthCore,
    runTournamentCore,
    evaluateEnding,
    addLog,
    clamp,
    rand,
  };
});
