(function (root, factory) {
  const api = factory();
  if (typeof module === 'object' && module.exports) {
    module.exports = api;
  } else {
    root.GUILD_DATA = api;
  }
})(typeof window !== 'undefined' ? window : globalThis, () => {
  'use strict';

  // 60 unique portraits: gender ('M'|'F'), specialty, ageBand ('young'|'mid'|'senior')
  const PORTRAITS = [
    // --- Existing 10 ---
    { id: 'char_warrior_m', gender: 'M', specialty: 'combat', ageBand: 'young', role: '前衛・騎士' },
    { id: 'char_warrior_f', gender: 'F', specialty: 'combat', ageBand: 'young', role: '前衛・聖騎士' },
    { id: 'char_scout_m', gender: 'M', specialty: 'explore', ageBand: 'young', role: '斥候・盗賊' },
    { id: 'char_scout_f', gender: 'F', specialty: 'explore', ageBand: 'young', role: '探索・レンジャー' },
    { id: 'char_mage_f', gender: 'F', specialty: 'magic', ageBand: 'young', role: '魔導士' },
    { id: 'char_mage_m', gender: 'M', specialty: 'magic', ageBand: 'mid', role: '学者・術師' },
    { id: 'char_nego_f', gender: 'F', specialty: 'negotiate', ageBand: 'young', role: '交渉・受付' },
    { id: 'char_nego_m', gender: 'M', specialty: 'negotiate', ageBand: 'mid', role: '監査・商人' },
    { id: 'char_veteran', gender: 'M', specialty: 'combat', ageBand: 'senior', role: '熟練教官' },
    { id: 'char_ace', gender: 'M', specialty: 'magic', ageBand: 'young', role: '特務エース' },
    // --- Combat M (6) ---
    { id: 'p_cm_01', gender: 'M', specialty: 'combat', ageBand: 'young', role: '大剣傭兵' },
    { id: 'p_cm_02', gender: 'M', specialty: 'combat', ageBand: 'young', role: '槍騎士' },
    { id: 'p_cm_03', gender: 'M', specialty: 'combat', ageBand: 'mid', role: '近衛隊長' },
    { id: 'p_cm_04', gender: 'M', specialty: 'combat', ageBand: 'mid', role: '戦斧士' },
    { id: 'p_cm_05', gender: 'M', specialty: 'combat', ageBand: 'young', role: '東方剣士' },
    { id: 'p_cm_06', gender: 'M', specialty: 'combat', ageBand: 'senior', role: '老練聖騎士' },
    // --- Combat F (6) ---
    { id: 'p_cf_01', gender: 'F', specialty: 'combat', ageBand: 'young', role: '双剣闘士' },
    { id: 'p_cf_02', gender: 'F', specialty: 'combat', ageBand: 'young', role: '蒼槍の騎士' },
    { id: 'p_cf_03', gender: 'F', specialty: 'combat', ageBand: 'mid', role: '前衛部隊長' },
    { id: 'p_cf_04', gender: 'F', specialty: 'combat', ageBand: 'young', role: '拳闘士' },
    { id: 'p_cf_05', gender: 'F', specialty: 'combat', ageBand: 'mid', role: '大剣狩人' },
    { id: 'p_cf_06', gender: 'F', specialty: 'combat', ageBand: 'senior', role: '歴戦の将' },
    // --- Explore M (6) ---
    { id: 'p_em_01', gender: 'M', specialty: 'explore', ageBand: 'young', role: '斥候・密偵' },
    { id: 'p_em_02', gender: 'M', specialty: 'explore', ageBand: 'young', role: '弓レンジャー' },
    { id: 'p_em_03', gender: 'M', specialty: 'explore', ageBand: 'mid', role: '遺跡踏破士' },
    { id: 'p_em_04', gender: 'M', specialty: 'explore', ageBand: 'young', role: '罠解除技師' },
    { id: 'p_em_05', gender: 'M', specialty: 'explore', ageBand: 'mid', role: '影の偵察員' },
    { id: 'p_em_06', gender: 'M', specialty: 'explore', ageBand: 'senior', role: '古参案内人' },
    // --- Explore F (6) ---
    { id: 'p_ef_01', gender: 'F', specialty: 'explore', ageBand: 'young', role: '弩弓斥候' },
    { id: 'p_ef_02', gender: 'F', specialty: 'explore', ageBand: 'young', role: '地図測量士' },
    { id: 'p_ef_03', gender: 'F', specialty: 'explore', ageBand: 'mid', role: '追跡ハンター' },
    { id: 'p_ef_04', gender: 'F', specialty: 'explore', ageBand: 'young', role: '夜行斥候' },
    { id: 'p_ef_05', gender: 'F', specialty: 'explore', ageBand: 'mid', role: '遺物考古学者' },
    { id: 'p_ef_06', gender: 'F', specialty: 'explore', ageBand: 'senior', role: '踏破主任教官' },
    // --- Magic M (6) ---
    { id: 'p_mm_01', gender: 'M', specialty: 'magic', ageBand: 'young', role: '氷結魔導士' },
    { id: 'p_mm_02', gender: 'M', specialty: 'magic', ageBand: 'young', role: '治癒司祭' },
    { id: 'p_mm_03', gender: 'M', specialty: 'magic', ageBand: 'mid', role: '錬金研究官' },
    { id: 'p_mm_04', gender: 'M', specialty: 'magic', ageBand: 'young', role: '雷撃術士' },
    { id: 'p_mm_05', gender: 'M', specialty: 'magic', ageBand: 'mid', role: '宮廷魔導師' },
    { id: 'p_mm_06', gender: 'M', specialty: 'magic', ageBand: 'senior', role: '大賢者顧問' },
    // --- Magic F (6) ---
    { id: 'p_mf_01', gender: 'F', specialty: 'magic', ageBand: 'young', role: '炎撃魔導士' },
    { id: 'p_mf_02', gender: 'F', specialty: 'magic', ageBand: 'young', role: '聖女・回復師' },
    { id: 'p_mf_03', gender: 'F', specialty: 'magic', ageBand: 'mid', role: '影詠み魔女' },
    { id: 'p_mf_04', gender: 'F', specialty: 'magic', ageBand: 'young', role: 'ルーン研究員' },
    { id: 'p_mf_05', gender: 'F', specialty: 'magic', ageBand: 'mid', role: '結界統括師' },
    { id: 'p_mf_06', gender: 'F', specialty: 'magic', ageBand: 'senior', role: '筆頭魔導顧問' },
    // --- Negotiate / Management M (7) ---
    { id: 'p_nm_01', gender: 'M', specialty: 'negotiate', ageBand: 'young', role: '若手会計士' },
    { id: 'p_nm_02', gender: 'M', specialty: 'negotiate', ageBand: 'young', role: '案件ブローカー' },
    { id: 'p_nm_03', gender: 'M', specialty: 'negotiate', ageBand: 'mid', role: '内部監査役' },
    { id: 'p_nm_04', gender: 'M', specialty: 'negotiate', ageBand: 'mid', role: '通商外交官' },
    { id: 'p_nm_05', gender: 'M', specialty: 'negotiate', ageBand: 'senior', role: '財務統括・CFO' },
    { id: 'p_nm_06', gender: 'M', specialty: 'negotiate', ageBand: 'senior', role: '事業執行役員' },
    { id: 'p_nm_07', gender: 'M', specialty: 'negotiate', ageBand: 'mid', role: '人事ヘッドハンター' },
    // --- Negotiate / Management F (7) ---
    { id: 'p_nf_01', gender: 'F', specialty: 'negotiate', ageBand: 'young', role: 'ギルド書記' },
    { id: 'p_nf_02', gender: 'F', specialty: 'negotiate', ageBand: 'young', role: '渉外・広報担当' },
    { id: 'p_nf_03', gender: 'F', specialty: 'negotiate', ageBand: 'mid', role: '法務・監査部長' },
    { id: 'p_nf_04', gender: 'F', specialty: 'negotiate', ageBand: 'mid', role: '事業本部長' },
    { id: 'p_nf_05', gender: 'F', specialty: 'negotiate', ageBand: 'senior', role: '取締役議長' },
    { id: 'p_nf_06', gender: 'F', specialty: 'negotiate', ageBand: 'young', role: '情報分析官' },
    { id: 'p_nf_07', gender: 'F', specialty: 'negotiate', ageBand: 'senior', role: '名誉顧問・重鎮' },
  ].map((p) => Object.assign({}, p, { src: `./assets/${p.id}.webp` }));

  const MALE_FIRST_NAMES = [
    'アルト', 'カイン', 'ロイド', 'クロード', 'ハルト', 'ガイル', 'テオ', 'ヴィクター',
    'ジーク', 'オリバー', 'レオン', 'セドリック', 'ダニエル', 'エリック', 'フェリクス', 'ギルベルト',
    'ヒューゴ', 'イザーク', 'ジュリアン', 'キース', 'ルーカス', 'マーカス', 'ネイサン', 'オスカー',
    'フィリップ', 'ラルフ', 'サイモン', 'トリスタン', 'ヴァルター', 'ザック', 'レン', 'ソウタ',
    'アレン', 'バルト', 'エルウィン', 'フレッド', 'グレン', 'イアン', 'ジョシュア', 'ケイン',
    'リオ', 'ミハイル', 'ノア', 'パトリック', 'レイモンド', 'ステファン', 'トマス', 'ウェイン',
  ];

  const FEMALE_FIRST_NAMES = [
    'セリーナ', 'ミレイ', 'シオン', 'エリス', 'ユナ', 'ノエル', 'アリア', 'リゼ',
    'レイナ', 'ルナ', 'カナデ', 'ミオ', 'クラリス', 'アイリス', 'ベアトリーチェ', 'セシリア',
    'ダイアナ', 'エレナ', 'フィオナ', 'グレース', 'ヘレナ', 'イザベラ', 'ジュリア', 'カレン',
    'ラウラ', 'メリッサ', 'ナディア', 'オリヴィア', 'パウラ', 'レベッカ', 'ソフィア', 'テレーズ',
    'ウルスラ', 'ヴィオラ', 'アデレード', 'ブリジット', 'クロエ', 'エミリア', 'フローラ', 'ハンナ',
    'イングリッド', 'クララ', 'リーア', 'モニカ', 'ニーナ', 'ローザ', 'シルヴィア', 'ヴァネッサ',
  ];

  const SURNAMES = [
    'ヴァイス', 'クロノ', 'アルデン', 'シュタイン', 'ベルク', 'ローゼ', 'ファルク', 'メルカー',
    'グリム', 'ハミルトン', 'リヒター', 'フォード', 'カステル', 'ノイマン', 'ヴェバー', 'アークライト',
    'ホーク', 'グレイ', 'シモンズ', 'ブレイク', 'ケラー', 'マイヤー', 'ヴァーグ', 'ハインツ',
    'リンデン', 'オルフェン', 'ストーク', 'テイト', 'ウィンター', 'ベネット', 'クラウス', 'フェルナン',
    'ガーネット', 'ヘイワード', 'ラング', 'モーガン', 'ノーラン', 'パーカー', 'レイヴン', 'スペンサー',
    'ターナー', 'ヴァンス', 'ウォード', 'ツヴァイ', 'クロウ', 'ディーン', 'エリソン', 'フォスター',
    'グラント', 'ハーパー', 'ミラー', 'ピアース', 'リード', 'シャープ',
  ];

  const QUEST_THUMBS = {
    combat: './assets/quest_combat.webp',
    explore: './assets/quest_explore.webp',
    magic: './assets/quest_magic.webp',
    negotiate: './assets/quest_negotiate.webp',
  };

  const STAT_LABELS = {
    combat: '武勇',
    explore: '探索',
    magic: '魔導',
    negotiate: '交渉',
  };

  const PHASES = [
    {
      id: 1,
      minMembers: 1,
      maxMembers: 6,
      name: '創業期（スタートアップ）',
      short: 'Phase 1: 創業期',
      desc: 'プレイングマネージャーとして全案件の配置・採用・資金繰りを直接指揮。',
    },
    {
      id: 2,
      minMembers: 7,
      maxMembers: 14,
      name: '成長期（部門制）',
      short: 'Phase 2: 部門制',
      desc: '4部門に「部長」を任命して通常案件を委譲。監査と例外案件・稟議に集中。',
    },
    {
      id: 3,
      minMembers: 15,
      maxMembers: 28,
      name: '成熟期（役員会・CEO）',
      short: 'Phase 3: 役員会',
      desc: '現場は自律稼働。経営方針・幹部人事・重要稟議・資本政策のみに専念する。',
    },
  ];

  const EXEC_POLICIES = [
    { id: 'BALANCED', name: '均衡経営', desc: '収支・成長・疲労・不正対策すべて標準バランス' },
    { id: 'GROWTH', name: '拡大成長', desc: '案件報酬+18%・応募質↑ / 疲労+25%・不正リスク↑' },
    { id: 'PROFIT', name: '利益重視', desc: '固定費-12%・委託費↓ / 忠誠低下・離職リスク↑' },
    { id: 'QUALITY', name: '品質・統制', desc: '監査力+20・信用回復↑ / 案件単価やや抑えめ' },
  ];

  const DIVISIONS = [
    {
      id: 'combat',
      name: '武闘部門（模擬決戦）',
      short: '武闘',
      desc: '前衛・後衛のオートRPGバトル。忠誠心と作戦方針が勝敗を分ける。',
      primary: 'combat',
      secondary: 'magic',
      isBattle: true,
    },
    {
      id: 'explore',
      name: '迷宮踏破部門（遺跡レース）',
      short: '踏破',
      desc: '未知の遺跡を最速踏破・罠解除する競技。探索力と魔導支援が鍵。',
      primary: 'explore',
      secondary: 'magic',
      isBattle: false,
    },
    {
      id: 'magic',
      name: '魔導競演（術式・結界評定）',
      short: '魔導',
      desc: '大規模術式と結界制御の精密さを競う評定戦。魔導と交渉が活きる。',
      primary: 'magic',
      secondary: 'negotiate',
      isBattle: false,
    },
    {
      id: 'negotiate',
      name: '商談折衝部門（入札・外交戦）',
      short: '商談',
      desc: '評議会案件の公開入札・外交模擬戦。交渉力と探索（情報戦）が武器。',
      primary: 'negotiate',
      secondary: 'explore',
      isBattle: false,
    },
  ];

  const TACTICS = [
    { id: 'AGGRESSIVE', name: '速攻（AGGRESSIVE）', desc: '火力+15% / 被ダメ+15% / 負傷・ロスト↑' },
    { id: 'DEFENSIVE', name: '持久（DEFENSIVE）', desc: '被ダメ-20% / 火力-10% / 安定型' },
    { id: 'FOCUS', name: '集中（FOCUS）', desc: '弱点集中・撃破率↑ / 消耗やや↑' },
    { id: 'SAFE', name: '温存（SAFE）', desc: '負傷・ロスト大幅減 / 勝率低下' },
  ];

  const FACILITIES = [
    { id: 'training', name: '訓練場', desc: '毎月の専属メンバー成長速度↑', maxLv: 5, baseCost: 350000, costStep: 280000, upkeepPerLv: 22000 },
    { id: 'audit', name: '監査室', desc: '不正摘発＆管理職の虚偽報告看破率↑', maxLv: 5, baseCost: 300000, costStep: 240000, upkeepPerLv: 18000 },
    { id: 'lounge', name: '休養室', desc: '毎月の疲労回復↑・離職連鎖を抑制', maxLv: 5, baseCost: 260000, costStep: 210000, upkeepPerLv: 15000 },
  ];

  const RIVAL_GUILDS = [
    { id: 'g_01', name: '鉄鎖の傭兵団', rank: 1, power: 82, style: 'AGGRESSIVE', specialty: 'combat' },
    { id: 'g_02', name: '銀星魔導院', rank: 2, power: 78, style: 'FOCUS', specialty: 'magic' },
    { id: 'g_03', name: '黄金商会・白鷲', rank: 3, power: 74, style: 'DEFENSIVE', specialty: 'negotiate' },
    { id: 'g_04', name: '蒼穹の探索隊', rank: 4, power: 70, style: 'FOCUS', specialty: 'explore' },
    { id: 'g_05', name: '紅蓮の剣士会', rank: 5, power: 66, style: 'AGGRESSIVE', specialty: 'combat' },
    { id: 'g_06', name: '黒曜の監査局', rank: 6, power: 62, style: 'DEFENSIVE', specialty: 'negotiate' },
    { id: 'g_07', name: '翠風レンジャー団', rank: 7, power: 58, style: 'SAFE', specialty: 'explore' },
    { id: 'g_08', name: '紫電の結界師団', rank: 8, power: 54, style: 'FOCUS', specialty: 'magic' },
    { id: 'g_09', name: '灰狼の請負組', rank: 9, power: 49, style: 'AGGRESSIVE', specialty: 'combat' },
    { id: 'g_10', name: '灯火の開拓舎', rank: 10, power: 44, style: 'SAFE', specialty: 'explore' },
    { id: 'g_11', name: '新星トレーダーズ', rank: 11, power: 40, style: 'DEFENSIVE', specialty: 'negotiate' },
  ];

  const QUEST_TEMPLATES = {
    combat: [
      { title: '廃砦の魔狼群 討伐', client: '領主防衛局', diff: 40, reward: 290000, delay: 0 },
      { title: '街道の盗賊団 掃討', client: '東部運輸組合', diff: 50, reward: 380000, delay: 0 },
      { title: '黒鉄ゴーレム 緊急排除', client: '鉱山採掘会', diff: 64, reward: 540000, delay: 1 },
      { title: '古竜の眷属 討滅依頼', client: '王都参謀本部', diff: 78, reward: 880000, delay: 2 },
    ],
    explore: [
      { title: '霧の森 薬草ルート開拓', client: '薬師ギルド', diff: 38, reward: 260000, delay: 0 },
      { title: '旧地下水道 地図作成', client: '王都市政課', diff: 48, reward: 350000, delay: 0 },
      { title: '水晶洞窟 未知鉱脈調査', client: '宝石細工組合', diff: 62, reward: 520000, delay: 1 },
      { title: '禁断遺跡 最深部踏破', client: '王立考古学院', diff: 76, reward: 840000, delay: 2 },
    ],
    magic: [
      { title: '街灯魔石の定期保守', client: '市政魔導庁', diff: 39, reward: 270000, delay: 0 },
      { title: '結界陣の異常ノイズ解析', client: '中央図書館', diff: 52, reward: 390000, delay: 0 },
      { title: '暴走魔導炉の鎮圧支援', client: '工房連合', diff: 65, reward: 570000, delay: 1 },
      { title: '古代聖印の再構築契約', client: '大聖堂評議会', diff: 80, reward: 920000, delay: 2 },
    ],
    negotiate: [
      { title: '港湾関税の調整折衝', client: '海運協会', diff: 38, reward: 280000, delay: 0 },
      { title: '豪商邸の護衛・契約仲介', client: 'ヴァレリ商会', diff: 50, reward: 390000, delay: 1 },
      { title: '複数ギルド間 紛争仲裁', client: '商業裁判所', diff: 64, reward: 560000, delay: 1 },
      { title: '王室大規模物資 公開入札', client: '王室財務省', diff: 77, reward: 890000, delay: 2 },
    ],
  };

  const STARTER_MEMBERS = [
    {
      name: 'アルト・ヴァイス',
      gender: 'M',
      portrait: 'char_warrior_m',
      roleLabel: '前衛・騎士',
      contract: 'FULL_TIME',
      salary: 120000,
      age: 24,
      dept: 'combat',
      stats: { combat: 64, explore: 44, magic: 22, negotiate: 38 },
      hidden: { loyalty: 72, ethics: 76, ambition: 52, stress: 12 },
    },
    {
      name: 'エリス・リンデン',
      gender: 'F',
      portrait: 'char_scout_f',
      roleLabel: '探索・レンジャー',
      contract: 'FULL_TIME',
      salary: 105000,
      age: 22,
      dept: 'explore',
      stats: { combat: 46, explore: 67, magic: 30, negotiate: 40 },
      hidden: { loyalty: 68, ethics: 70, ambition: 58, stress: 14 },
    },
    {
      name: 'シオン・クロノ',
      gender: 'F',
      portrait: 'char_mage_f',
      roleLabel: '魔導士',
      contract: 'FULL_TIME',
      salary: 115000,
      age: 25,
      dept: 'magic',
      stats: { combat: 24, explore: 42, magic: 69, negotiate: 44 },
      hidden: { loyalty: 64, ethics: 80, ambition: 46, stress: 10 },
    },
    {
      name: 'クラリス・ベルク',
      gender: 'F',
      portrait: 'char_nego_f',
      roleLabel: '交渉・受付',
      contract: 'FULL_TIME',
      salary: 100000,
      age: 27,
      dept: 'negotiate',
      stats: { combat: 20, explore: 38, magic: 34, negotiate: 70 },
      hidden: { loyalty: 76, ethics: 84, ambition: 40, stress: 10 },
    },
  ];

  const MILESTONES = [
    { year: 1, title: '創業期', targetText: 'ランク9位以内 & 黒字維持', check: (s) => s.guild.rank <= 9 && s.finance.cash >= 1400000 },
    { year: 2, title: '部門制移行', targetText: '在籍7名以上（部門制解放） & 設備Lv2+', check: (s) => s.members.filter((m) => m.status !== 'DEAD' && m.status !== 'QUIT').length >= 7 && Object.values(s.facilities).some((v) => v >= 2) },
    { year: 3, title: '組織拡大の試練', targetText: '現金250万G+ & ランク5位以内', check: (s) => s.finance.cash >= 2500000 && s.guild.rank <= 5 },
    { year: 4, title: '覇権・統治', targetText: 'ランク2位以内 & S級案件達成', check: (s) => s.guild.rank <= 2 && s.stats.sQuestCleared >= 1 },
    { year: 5, title: '最終決算', targetText: '王座決定戦制覇 & 評価ランクS', check: (s) => s.stats.crownWins >= 1 && s.guild.rank === 1 },
  ];

  const ACHIEVEMENTS = [
    { id: 'first_black', icon: '¥', name: '黒字発進', desc: '月次黒字を達成する' },
    { id: 'cash_5m', icon: '◆', name: '金庫満杯', desc: '現金 5,000,000G を突破' },
    { id: 'cash_10m', icon: '❖', name: '大商会級', desc: '現金 10,000,000G を突破' },
    { id: 'debt_free_y2', icon: '🛡', name: '無借金経営', desc: '借入ゼロで2年目を突破' },
    { id: 'phase_2', icon: '⊞', name: '部門制移行', desc: '7名以上に拡大し部門制へ' },
    { id: 'phase_3', icon: '♛', name: 'CEO / 役員会', desc: '15名以上に拡大し役員会体制へ' },
    { id: 'summer_win', icon: '☀', name: '夏季杯の覇者', desc: '6月夏季杯で優勝する' },
    { id: 'crown_win', icon: '♚', name: '王座奪取', desc: '12月王座決定戦で優勝する' },
    { id: 'rank_top3', icon: '★', name: '三強の一角', desc: 'ギルドランク3位以内' },
    { id: 'audit_3', icon: '⚖', name: '敏腕監査', desc: '不正・水増しを3回摘発' },
    { id: 'catch_lie', icon: '◎', name: '虚偽報告看破', desc: '管理職の過少報告を監査で見抜く' },
    { id: 'ringi_5', icon: '✎', name: '決裁の重み', desc: '重要稟議を5件決裁する' },
    { id: 'honest_pr', icon: '◈', name: '誠実な公表', desc: '不祥事公表を選択して信頼を守る' },
    { id: 's_quest', icon: '✦', name: '伝説の請負人', desc: 'S級（難度75+）案件を完遂' },
    { id: 'convert_ft', icon: '◇', name: '信頼の契約', desc: 'フリーランスを専属に登用' },
    { id: 'high_loyalty', icon: '♥', name: '鉄壁の結束', desc: '専属3名以上の忠誠が80+' },
    { id: 'fac_max', icon: '⌂', name: '理想の拠点', desc: 'いずれかの設備をLv5にする' },
    { id: 'all_mgr', icon: '♟', name: '盤石の幹部陣', desc: '4部門すべてに部長を任命' },
    { id: 'year_10', icon: '∞', name: '十年存続', desc: '継続モードで10年目に到達' },
    { id: 'ending_s', icon: '🏆', name: '黄金時代', desc: '5年次決算でSランク評価を獲得' },
  ];

  return {
    PORTRAITS,
    MALE_FIRST_NAMES,
    FEMALE_FIRST_NAMES,
    SURNAMES,
    QUEST_THUMBS,
    STAT_LABELS,
    PHASES,
    EXEC_POLICIES,
    DIVISIONS,
    TACTICS,
    FACILITIES,
    RIVAL_GUILDS,
    QUEST_TEMPLATES,
    STARTER_MEMBERS,
    MILESTONES,
    ACHIEVEMENTS,
  };
});
