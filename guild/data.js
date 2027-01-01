(() => {
  'use strict';

  const PORTRAITS = [
    { id: 'char_warrior_m', src: './assets/char_warrior_m.webp', role: '前衛・騎士' },
    { id: 'char_warrior_f', src: './assets/char_warrior_f.webp', role: '前衛・聖騎士' },
    { id: 'char_scout_m', src: './assets/char_scout_m.webp', role: '斥候・盗賊' },
    { id: 'char_scout_f', src: './assets/char_scout_f.webp', role: '探索・レンジャー' },
    { id: 'char_mage_f', src: './assets/char_mage_f.webp', role: '魔導士' },
    { id: 'char_mage_m', src: './assets/char_mage_m.webp', role: '学者・術師' },
    { id: 'char_nego_f', src: './assets/char_nego_f.webp', role: '交渉・受付' },
    { id: 'char_nego_m', src: './assets/char_nego_m.webp', role: '監査・商人' },
    { id: 'char_veteran', src: './assets/char_veteran.webp', role: '熟練教官' },
    { id: 'char_ace', src: './assets/char_ace.webp', role: '特務エース' },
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
    { id: 'AGGRESSIVE', name: '速攻（AGGRESSIVE）', desc: '火力+15% / 被ダメ+15% / 負傷リスク↑' },
    { id: 'DEFENSIVE', name: '持久（DEFENSIVE）', desc: '被ダメ-20% / 火力-10% / 安定型' },
    { id: 'FOCUS', name: '集中（FOCUS）', desc: '弱点集中・撃破率↑ / 消耗やや↑' },
    { id: 'SAFE', name: '温存（SAFE）', desc: '負傷・ロスト大幅減 / 勝率低下' },
  ];

  const FACILITIES = [
    {
      id: 'training',
      name: '訓練場',
      desc: '毎月、専属メンバーの能力成長が加速（Lv毎に+1.5%）',
      maxLv: 5,
      baseCost: 350000,
      costStep: 280000,
      upkeepPerLv: 22000,
    },
    {
      id: 'audit',
      name: '監査室',
      desc: '水増し請求・中抜き・偽依頼の事前看破＆摘発率を大幅に強化',
      maxLv: 5,
      baseCost: 300000,
      costStep: 240000,
      upkeepPerLv: 18000,
    },
    {
      id: 'lounge',
      name: '休養室',
      desc: '毎月のストレス自然回復を増やし、燃え尽き・離反を防ぐ',
      maxLv: 5,
      baseCost: 260000,
      costStep: 210000,
      upkeepPerLv: 15000,
    },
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
      { title: '廃砦の魔狼群 討伐', client: '領主防衛局', diff: 42, reward: 260000, delay: 0 },
      { title: '街道の盗賊団 掃討', client: '東部運輸組合', diff: 52, reward: 340000, delay: 0 },
      { title: '黒鉄ゴーレム 緊急排除', client: '鉱山採掘会', diff: 64, reward: 490000, delay: 1 },
      { title: '古竜の眷属 討滅依頼', client: '王都参謀本部', diff: 78, reward: 780000, delay: 2 },
    ],
    explore: [
      { title: '霧の森 薬草ルート開拓', client: '薬師ギルド', diff: 38, reward: 230000, delay: 0 },
      { title: '旧地下水道 地図作成', client: '王都市政課', diff: 48, reward: 320000, delay: 0 },
      { title: '水晶洞窟 未知鉱脈調査', client: '宝石細工組合', diff: 62, reward: 470000, delay: 1 },
      { title: '禁断遺跡 最深部踏破', client: '王立考古学院', diff: 76, reward: 740000, delay: 2 },
    ],
    magic: [
      { title: '街灯魔石の定期保守', client: '市政魔導庁', diff: 40, reward: 240000, delay: 0 },
      { title: '結界陣の異常ノイズ解析', client: '中央図書館', diff: 54, reward: 360000, delay: 0 },
      { title: '暴走魔導炉の鎮圧支援', client: '工房連合', diff: 66, reward: 520000, delay: 1 },
      { title: '古代聖印の再構築契約', client: '大聖堂評議会', diff: 80, reward: 820000, delay: 2 },
    ],
    negotiate: [
      { title: '港湾関税の調整折衝', client: '海運協会', diff: 39, reward: 250000, delay: 0 },
      { title: '豪商邸の護衛・契約仲介', client: 'ヴァレリ商会', diff: 50, reward: 350000, delay: 1 },
      { title: '複数ギルド間 紛争仲裁', client: '商業裁判所', diff: 65, reward: 510000, delay: 1 },
      { title: '王室大規模物資 公開入札', client: '王室財務省', diff: 77, reward: 800000, delay: 2 },
    ],
  };

  const FIRST_NAMES = [
    'アルト', 'セリーナ', 'カイン', 'ミレイ', 'レン', 'シオン', 'ロイド', 'エリス',
    'ユナ', 'クロード', 'ノエル', 'ハルト', 'アリア', 'ガイル', 'リゼ', 'テオ',
    'レイナ', 'ソラ', 'ヴィクター', 'ルナ', 'ジーク', 'カナデ', 'オリバー', 'ミオ',
  ];

  const STARTER_MEMBERS = [
    {
      name: 'アルト',
      portrait: 'char_warrior_m',
      roleLabel: '前衛・騎士',
      contract: 'FULL_TIME',
      salary: 120000,
      age: 24,
      stats: { combat: 62, explore: 44, magic: 22, negotiate: 36 },
      hidden: { loyalty: 70, ethics: 74, ambition: 52, stress: 14 },
    },
    {
      name: 'エリス',
      portrait: 'char_scout_f',
      roleLabel: '探索・レンジャー',
      contract: 'FULL_TIME',
      salary: 105000,
      age: 22,
      stats: { combat: 46, explore: 66, magic: 30, negotiate: 40 },
      hidden: { loyalty: 66, ethics: 68, ambition: 60, stress: 18 },
    },
    {
      name: 'シオン',
      portrait: 'char_mage_f',
      roleLabel: '魔導士',
      contract: 'FULL_TIME',
      salary: 115000,
      age: 25,
      stats: { combat: 24, explore: 42, magic: 68, negotiate: 44 },
      hidden: { loyalty: 62, ethics: 80, ambition: 48, stress: 12 },
    },
    {
      name: 'クラリス',
      portrait: 'char_nego_f',
      roleLabel: '交渉・受付',
      contract: 'FULL_TIME',
      salary: 100000,
      age: 27,
      stats: { combat: 20, explore: 38, magic: 34, negotiate: 69 },
      hidden: { loyalty: 74, ethics: 82, ambition: 40, stress: 10 },
    },
  ];

  const MILESTONES = [
    { year: 1, title: '黎明期', targetText: 'ランク8位以内 & 黒字維持', check: (s) => s.guild.rank <= 8 && s.finance.cash >= 1500000 },
    { year: 2, title: '躍進期', targetText: 'ランク5位以内 & 設備1つLv2+', check: (s) => s.guild.rank <= 5 && Object.values(s.facilities).some((v) => v >= 2) },
    { year: 3, title: '試練期', targetText: '不況を乗り越え 現金250万G+', check: (s) => s.finance.cash >= 2500000 },
    { year: 4, title: '覇権争い', targetText: 'ランク2位以内 & S級案件達成', check: (s) => s.guild.rank <= 2 && s.stats.sQuestCleared >= 1 },
    { year: 5, title: '最終決算', targetText: '王座制覇 & 評価ランクS', check: (s) => s.stats.crownWins >= 1 && s.guild.rank === 1 },
  ];

  const ACHIEVEMENTS = [
    { id: 'first_black', icon: '¥', name: '黒字発進', desc: '月次黒字を達成する' },
    { id: 'cash_5m', icon: '◆', name: '金庫満杯', desc: '現金 5,000,000G を突破' },
    { id: 'debt_free_y2', icon: '🛡', name: '無借金経営', desc: '借入ゼロで2年目を突破' },
    { id: 'summer_win', icon: '☀', name: '夏季杯の覇者', desc: '6月夏季杯で優勝する' },
    { id: 'crown_win', icon: '♛', name: '王座奪取', desc: '12月王座決定戦で優勝する' },
    { id: 'rank_top3', icon: '★', name: '三強の一角', desc: 'ギルドランク3位以内' },
    { id: 'audit_3', icon: '⚖', name: '敏腕監査', desc: '不正・水増しを3回摘発' },
    { id: 's_quest', icon: '✦', name: '伝説の請負人', desc: 'S級（難度75+）案件を完遂' },
    { id: 'convert_ft', icon: '✎', name: '信頼の契約', desc: 'フリーランスを専属に登用' },
    { id: 'high_loyalty', icon: '♥', name: '鉄壁の結束', desc: '専属3名以上の忠誠が80+' },
    { id: 'fac_max', icon: '⌂', name: '理想の拠点', desc: 'いずれかの設備をLv5にする' },
    { id: 'ending_s', icon: '🏆', name: '黄金時代', desc: '5年次決算でSランク評価を獲得' },
  ];

  window.GUILD_DATA = {
    PORTRAITS,
    QUEST_THUMBS,
    STAT_LABELS,
    DIVISIONS,
    TACTICS,
    FACILITIES,
    RIVAL_GUILDS,
    QUEST_TEMPLATES,
    FIRST_NAMES,
    STARTER_MEMBERS,
    MILESTONES,
    ACHIEVEMENTS,
  };
})();
