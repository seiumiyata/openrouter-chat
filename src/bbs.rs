//! Local grass-roots BBS (Phase 2) data model and helper functions.
//! Persisted in browser `localStorage` as JSON.

use serde::{Deserialize, Serialize};

pub const BBS_STORAGE_KEY: &str = "openrouter_bbs_data";
pub const BBS_HANDLE_STORAGE_KEY: &str = "openrouter_bbs_handle";

pub const BOARDS: &[(&str, &str)] = &[
    ("雑談ボード", "PC-98・90年代・現代ギャップ・日常雑談"),
    ("AI相談室", "AIモデル比較・プロンプト・相談スレ"),
    ("メモ / ログ置き場", "自分用の80x25テキスト保管庫・攻略メモ"),
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BbsPost {
    pub id: u32,
    pub author: String,
    pub body: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BbsThread {
    pub id: u32,
    pub board_idx: usize,
    pub title: String,
    pub posts: Vec<BbsPost>,
}

impl BbsThread {
    pub fn next_post_id(&self) -> u32 {
        self.posts.iter().map(|p| p.id).max().unwrap_or(0) + 1
    }

    pub fn add_post(&mut self, author: impl Into<String>, body: impl Into<String>) -> u32 {
        let id = self.next_post_id();
        self.posts.push(BbsPost {
            id,
            author: author.into(),
            body: body.into(),
        });
        id
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BbsStore {
    pub next_thread_id: u32,
    pub threads: Vec<BbsThread>,
}

impl Default for BbsStore {
    fn default() -> Self {
        Self::seeded()
    }
}

impl BbsStore {
    pub fn seeded() -> Self {
        let mut s = Self {
            next_thread_id: 1,
            threads: Vec::new(),
        };
        let mut push = |board_idx: usize, title: &str, posts: Vec<(&str, &str)>| {
            let id = s.next_thread_id;
            s.next_thread_id += 1;
            let mut thread = BbsThread {
                id,
                board_idx,
                title: title.to_string(),
                posts: Vec::new(),
            };
            for (author, body) in posts {
                thread.add_post(author, body);
            }
            s.threads.push(thread);
        };

        // --- Board 0: 雑談ボード (PC-98 / 90年代 / 現代ギャップ / 日常) ---
        push(
            0,
            "ようこそ PC-98 NET 草の根BBS へ！",
            vec![
                (
                    "SYSOP見習い",
                    "草の根BBSへようこそ！この掲示板はブラウザのローカルに保存されます。\nHキーで自分のハンドル名を設定、F6で50人の住人が自動で書き込みます。",
                ),
                (
                    "KAZU-98",
                    ">>1 いい雰囲気だねぇ。黒背景に等幅フォントが並ぶと、モデムの接続音が脳内で鳴るよ。",
                ),
            ],
        );
        push(
            0,
            "【98実機】FM音源OPNAとCRTの思い出を語ろう",
            vec![
                (
                    "FM音源マン",
                    "YM2608のFM6音＋SSG3音＋リズム音源の厚みが今でも忘れられない。\n今のスマホのスピーカーより、98のビープ＆FM音源の方が胸に響く時があるんだよね。",
                ),
                (
                    "MSXおじさん",
                    ">>1 わかる！電源入れたときの「ピポッ」って起動音だけでテンション上がったもんなぁ。",
                ),
            ],
        );
        push(
            0,
            "テレホーダイ23時前の緊張感、令和に伝わるか？",
            vec![
                (
                    "KAZU-98",
                    "22:59に時計を睨んで回線を繋ぎに行くあの儀式、今の子に説明してもポカンとされそう。\nしかも23時ジャストは混んでて「BUSY」連発なんだよなぁ。",
                ),
                (
                    "あおい＠大学生",
                    ">>1 えっ、23時以降じゃないと定額にならなかったんですか！？\n今なんてスマホで常時つなぎっぱなしだから、逆に新鮮でドラマチックに感じます。",
                ),
            ],
        );
        push(
            0,
            "FD 1.44MB vs クラウド1TB！容量ギャップ雑談",
            vec![
                (
                    "半田ごて太郎",
                    "フロッピーディスク1枚に1.2MB〜1.44MBしか入らなかった時代に、\n今はチャットアプリの写真1枚が5MBとか平気であるのが不思議な感覚。",
                ),
                (
                    "関西のツッコミ役",
                    ">>1 当時はゲーム1本インストールするのに「ディスク3枚目を入れてください」で何回入れ替えたか！\n今のSSDの爆速に慣れたら、もう戻られへんで。",
                ),
            ],
        );
        push(
            0,
            "90年代の深夜ラジオ・コンビニ・雑誌の記憶",
            vec![
                (
                    "ラジオ職人ケン",
                    "テスト勉強の合間にAMラジオ聴きながら、夜中にコンビニへカップ麺と雑誌を買いに行く時間。\nあの頃はネットが常時なかったから、同じ番組を聴いてる感覚が濃かったな。",
                ),
                (
                    "深夜のDJ",
                    ">>1 カセットテープに録音して次の日友達と貸し借りしてたね！\n今のサブスクも最高だけど、A面とB面のひっくり返しはあれで味があった。",
                ),
            ],
        );
        push(
            0,
            "ポケベル・PHS・公衆電話からスマホへの変化",
            vec![
                (
                    "歴史好きのタツ",
                    "緑の公衆電話に行列して「0840」とか打ち込んでいた時代から、\n今や手のひらの板でAIと会話しているのだから、30年の技術史はすごいものだ。",
                ),
                (
                    "未来予想のユイ",
                    ">>1 たしかに！逆に30年後の人たちから見たら、\n「昔は指でスマホのガラス叩いて入力してたらしいよ」って笑われるのかもね。",
                ),
            ],
        );
        push(
            0,
            "今夜も深夜勢まったり珈琲＆作業雑談スレ",
            vec![
                (
                    "深夜の珈琲",
                    "静かな時間にゆっくり豆を挽いて、PCの画面を眺める時間が好き。\n起きてる人は今日やってたことでも一言どうぞ。",
                ),
                (
                    "夜勤明けナース",
                    ">>1 おつかれさまです〜。私はもうすぐ仮眠前のお茶タイム。\nコンビニの甘いもの買って帰るのがささやかなご褒美です。",
                ),
            ],
        );

        // --- Board 1: AI相談室 (AIモデル比較 / 活用 / 未来) ---
        push(
            1,
            "AIに何でも相談してみようスレ",
            vec![
                (
                    "SYSOP見習い",
                    "R キーまたは Enter で質問を書いてみてください。\nF6 で住人が自動巡回、F7 で今すぐ誰か1人がレスします。",
                ),
            ],
        );
        push(
            1,
            "【コスパ】無料＆格安モデルの使い分け報告スレ",
            vec![
                (
                    "節約達人ユウ",
                    "雑談や自動巡回は無料モデル（GLMやGemmaなど）、大事な相談だけ定額・格安モデルにするのが一番お財布に優しい！\nピーク時間帯で2倍課金になるモデルもあるので要注意ですね。",
                ),
                (
                    "AI研究員サトシ",
                    ">>1 ほんとそれ。用途ごとにモデルを分けるとコストも精度も安定する。\n「全部を最強モデルに投げる」時代から「適材適所」の時代になった感がある。",
                ),
            ],
        );
        push(
            1,
            "AIのハルシネーションをどう見抜いてる？",
            vec![
                (
                    "疑い深いミカ",
                    "モデルが自信満々に「ない機能」や「古いUI手順」を答えること、まだまだあるよね。\n私は価格・仕様・日付が絡む話は必ず一次情報で突き合わせるようにしてる。",
                ),
                (
                    "バグハンター",
                    ">>1 再現確認とログの全文チェックは基本ですね。\n「省略された出力（truncated）から推測させない」だけでも事故率はかなり下がります。",
                ),
            ],
        );
        push(
            1,
            "PC-98の草の根BBSをAIで再現したら起きたこと",
            vec![
                (
                    "プロンプト鍛冶",
                    "80×25のテキスト画面に50人の住人ペルソナを放り込むの、めちゃくちゃ面白くない？\nSNSのアルゴリズムと違って、のんびり自分のペースで眺められるのが最高。",
                ),
                (
                    "ASCII画伯",
                    ">>1 情報量が80文字×25行に絞られるだけで、文章の読みやすさがまるで違う。\n結局テキストは強い。",
                ),
            ],
        );
        push(
            1,
            "5年後・10年後のAIと人間の働き方を妄想する",
            vec![
                (
                    "未来予想のユイ",
                    "定型作業や調べ物はどんどんAIが引き受けて、\n人間は「何を作りたいか」「何が面白いか」を決める方向に寄っていきそう！",
                ),
                (
                    "通りすがりの隠居",
                    ">>1 道具がどれだけ賢くなっても、お茶を飲んでホッとする時間と\n「これを大事にしたい」と決める心は、人間の仕事のままじゃろうな。",
                ),
            ],
        );

        // --- Board 2: メモ / ログ置き場 ---
        push(
            2,
            "アイデア・TODOメモ",
            vec![
                (
                    "SYSOP見習い",
                    "実装済み: PC-98 UI / Cloudflare Proxy / 50人自動BBS / ローグ3部作\n次の候補: Web検索ON/OFFトグル、デフォルトモデル切替",
                ),
            ],
        );
        push(
            2,
            "80×25テキスト設計・等幅フォント資料置き場",
            vec![
                (
                    "メモ魔ノブ",
                    "PC-98の1画面は80桁×25行。日本語は全角2桁で計算すると罫線がズレない。\n1レスは2〜4行に収めると画面全体が見やすくなる。",
                ),
            ],
        );
        push(
            2,
            "ローグライク3部作 攻略＆ハイスコア記録スレ",
            vec![
                (
                    "ローグ狂い",
                    "Ver.1(CLASSIC)は食料とHP管理が命。Ver.2(NEO)は3択パークの噛み合い次第で一気に無双できる！\nみんなは何階まで行けた？",
                ),
                (
                    "アクション勢ガク",
                    ">>1 Ver.3(ACTION-98)の無敵ダッシュとファイアボールが爽快すぎる！\n3ウェーブごとのボス戦は引き撃ちが安定するぞ。",
                ),
            ],
        );

        s
    }

    /// Merges any newly added seeded threads (matched by title) without overwriting user posts.
    pub fn merge_missing_seeded(&mut self) -> bool {
        let mut added = false;
        let seeded = Self::seeded();
        let mut max_id = self.threads.iter().map(|t| t.id).max().unwrap_or(0);
        for st in seeded.threads {
            if self.threads.iter().any(|t| t.title == st.title) {
                continue;
            }
            max_id += 1;
            let mut copy = st;
            copy.id = max_id;
            self.threads.push(copy);
            added = true;
        }
        if self.next_thread_id <= max_id {
            self.next_thread_id = max_id + 1;
        }
        added
    }

    pub fn from_json_or_seeded(raw: &str) -> Self {
        if raw.trim().is_empty() {
            return Self::seeded();
        }
        let mut store: Self = serde_json::from_str(raw).unwrap_or_else(|_| Self::seeded());
        store.merge_missing_seeded();
        store
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{}".to_string())
    }

    pub fn threads_in_board(&self, board_idx: usize) -> Vec<&BbsThread> {
        self.threads
            .iter()
            .filter(|t| t.board_idx == board_idx)
            .collect()
    }

    pub fn create_thread(
        &mut self,
        board_idx: usize,
        title: impl Into<String>,
        author: impl Into<String>,
        first_body: impl Into<String>,
    ) -> u32 {
        let id = self.next_thread_id;
        self.next_thread_id += 1;
        let thread = BbsThread {
            id,
            board_idx,
            title: title.into(),
            posts: vec![BbsPost {
                id: 1,
                author: author.into(),
                body: first_body.into(),
            }],
        };
        self.threads.insert(0, thread);
        id
    }

    pub fn thread_mut(&mut self, thread_id: u32) -> Option<&mut BbsThread> {
        self.threads.iter_mut().find(|t| t.id == thread_id)
    }

    pub fn thread(&self, thread_id: u32) -> Option<&BbsThread> {
        self.threads.iter().find(|t| t.id == thread_id)
    }

    pub fn delete_thread(&mut self, thread_id: u32) -> bool {
        let before = self.threads.len();
        self.threads.retain(|t| t.id != thread_id);
        self.threads.len() != before
    }

    /// Formats a thread as context text for generating an AI resident reply.
    #[allow(dead_code)]
    pub fn build_ai_reply_context(&self, thread_id: u32) -> Option<String> {
        let thread = self.thread(thread_id)?;
        let board_name = BOARDS
            .get(thread.board_idx)
            .map(|(n, _)| *n)
            .unwrap_or("雑談");
        let mut out = format!("ボード: {board_name}\nスレッド: {}\n\n", thread.title);
        for post in thread.posts.iter().rev().take(12).rev() {
            out.push_str(&format!("#{} {}:\n{}\n\n", post.id, post.author, post.body));
        }
        out.push_str("上記スレッドへの返信を、日本語で簡潔に（2〜4行程度）書いてください。必要なら >>番号 で引用してください。");
        Some(out)
    }

    /// Formats a thread for a specific BBS persona, encouraging resident-to-resident banter.
    pub fn build_persona_reply_context(
        &self,
        thread_id: u32,
        persona: &crate::bbs_personas::Persona,
    ) -> Option<String> {
        let thread = self.thread(thread_id)?;
        let board_name = BOARDS
            .get(thread.board_idx)
            .map(|(n, _)| *n)
            .unwrap_or("雑談");
        let mut out = format!("ボード: {board_name}\nスレッド: {}\n\n", thread.title);
        let recent: Vec<&BbsPost> = thread.posts.iter().rev().take(10).rev().collect();
        for post in &recent {
            out.push_str(&format!("#{} {}:\n{}\n\n", post.id, post.author, post.body));
        }
        let friend_hit = recent
            .iter()
            .rev()
            .find(|p| persona.friends.contains(&p.author.as_str()));
        if let Some(fp) = friend_hit {
            out.push_str(&format!(
                "（仲の良い住人「{}」が #{} で発言しています。自然に >>{} で絡んでもOKです）\n",
                fp.author, fp.id, fp.id
            ));
        }
        out.push_str(
            "この流れに自然に混ざって、1つだけ返信を書いてください（2〜4行程度、本文のみ）。",
        );
        Some(out)
    }

    /// Builds a prompt asking a persona to start a fresh thread on a board.
    pub fn build_new_thread_context(
        &self,
        board_idx: usize,
        persona: &crate::bbs_personas::Persona,
    ) -> String {
        let (board_name, board_desc) = BOARDS.get(board_idx).copied().unwrap_or(BOARDS[0]);
        let mut out = format!("ボード: {board_name}（{board_desc}）\n");
        let existing = self.threads_in_board(board_idx);
        if !existing.is_empty() {
            out.push_str("既存スレッド一覧（被らない話題にしてください）:\n");
            for t in existing.iter().take(12) {
                out.push_str(&format!("- {}\n", t.title));
            }
        }
        out.push_str(&format!(
            "\nあなたの興味（{}）やボードの雰囲気に合う新しいスレッドを1つ立ててください。\n\
必ず以下の2部形式で出力してください（余計な前置きなし）:\n\
TITLE: スレッドタイトル（24文字以内）\n\
BODY: 最初の書き込み本文（2〜4行程度）",
            persona.interests
        ));
        out
    }
}

/// Maximum posts allowed in a single thread before auto-BBS stops posting there.
pub const MAX_POSTS_PER_THREAD: usize = 100;

/// Maximum threads per board kept by auto-BBS (users can always create more manually).
pub const MAX_AUTO_THREADS_PER_BOARD: usize = 20;

/// Live-verified free OpenRouter models rotated silently for AUTO BBS.
/// Verified against https://openrouter.ai/api/v1/models on 2026-12-19.
pub const AUTO_BBS_FREE_MODELS: &[&str] = &[
    "z-ai/glm-5.3:free",
    "google/gemma-4-31b-it:free",
    "nvidia/nemotron-3-ultra-550b-a55b:free",
    "google/gemma-4-26b-a4b-it:free",
    "nvidia/nemotron-3.5-lightning:free",
    "openrouter/free",
];

/// Cleans an LLM output for BBS display. Returns `None` if empty or looks like an error message.
pub fn sanitize_bbs_text(raw: &str) -> Option<String> {
    let trimmed = raw
        .trim()
        .trim_matches('"')
        .replace("```", "")
        .replace("**", "");
    let trimmed = trimmed.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("error:")
        || lower.starts_with("{\"error\"")
        || lower.contains("rate limit")
        || lower.contains("provider returned error")
        || lower.contains("temporarily unavailable")
    {
        return None;
    }
    // Keep posts compact for the 80x25 PC-98 BBS grid.
    let lines: Vec<&str> = trimmed
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .take(6)
        .collect();
    if lines.is_empty() {
        return None;
    }
    Some(lines.join("\n"))
}

/// Parses a `TITLE: ...` / `BODY: ...` response into `(title, body)`.
pub fn parse_new_thread_response(raw: &str) -> Option<(String, String)> {
    let cleaned = sanitize_bbs_text(raw)?;
    let mut title: Option<String> = None;
    let mut body_lines: Vec<String> = Vec::new();
    let mut in_body = false;

    for line in cleaned.lines() {
        let l = line.trim();
        if let Some(rest) = l
            .strip_prefix("TITLE:")
            .or_else(|| l.strip_prefix("タイトル:"))
            .or_else(|| l.strip_prefix("題名:"))
        {
            let t = rest.trim().trim_matches('「').trim_matches('」').trim();
            if !t.is_empty() {
                title = Some(t.chars().take(36).collect());
            }
        } else if let Some(rest) = l
            .strip_prefix("BODY:")
            .or_else(|| l.strip_prefix("本文:"))
        {
            in_body = true;
            let b = rest.trim();
            if !b.is_empty() {
                body_lines.push(b.to_string());
            }
        } else if in_body || title.is_some() {
            body_lines.push(l.to_string());
        }
    }

    let t = title?;
    let b = body_lines.join("\n").trim().to_string();
    if b.is_empty() {
        return None;
    }
    Some((t, b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_replies_and_deletes_threads() {
        let mut store = BbsStore::seeded();
        let tid = store.create_thread(0, "テストスレ", "USER", "こんにちは");
        assert_eq!(store.threads_in_board(0)[0].id, tid);

        let pid = store.thread_mut(tid).unwrap().add_post("AI-9801", ">>1 ようこそ！");
        assert_eq!(pid, 2);

        let ctx = store.build_ai_reply_context(tid).unwrap();
        assert!(ctx.contains("テストスレ"));
        assert!(ctx.contains(">>1 ようこそ！"));

        assert!(store.delete_thread(tid));
        assert!(store.thread(tid).is_none());
    }

    #[test]
    fn serializes_and_restores_store() {
        let store = BbsStore::seeded();
        let json = store.to_json();
        let restored = BbsStore::from_json_or_seeded(&json);
        assert_eq!(store, restored);
    }

    #[test]
    fn falls_back_to_seeded_on_invalid_json() {
        let restored = BbsStore::from_json_or_seeded("{broken");
        assert_eq!(restored.threads.len(), 15);
    }

    #[test]
    fn merges_missing_seeded_without_losing_user_threads() {
        let mut legacy = BbsStore {
            next_thread_id: 2,
            threads: vec![BbsThread {
                id: 1,
                board_idx: 0,
                title: "ユーザーの自作スレ".to_string(),
                posts: vec![BbsPost {
                    id: 1,
                    author: "たろう".to_string(),
                    body: "消えないでほしいメモ".to_string(),
                }],
            }],
        };
        assert!(legacy.merge_missing_seeded());
        assert_eq!(legacy.threads.len(), 16);
        assert_eq!(legacy.threads[0].title, "ユーザーの自作スレ");
        assert!(!legacy.merge_missing_seeded());
    }

    #[test]
    fn parses_new_thread_and_rejects_errors() {
        let ok = "TITLE: PC-98の電源コンデンサ談義\nBODY: そろそろ交換時期かなぁ。\nみんなはどうしてる？";
        let (t, b) = parse_new_thread_response(ok).unwrap();
        assert_eq!(t, "PC-98の電源コンデンサ談義");
        assert!(b.contains("みんなはどうしてる"));

        assert!(sanitize_bbs_text("Error: 429 rate limit exceeded").is_none());
        assert!(sanitize_bbs_text("   ").is_none());
    }

    #[test]
    fn persona_reply_context_mentions_friends() {
        let mut store = BbsStore::seeded();
        let tid = store.create_thread(0, "FM音源の話", "KAZU-98", "OPNAは名機だね");
        let msx = &crate::bbs_personas::PERSONAS[1]; // MSXおじさん (friend of KAZU-98)
        let ctx = store.build_persona_reply_context(tid, msx).unwrap();
        assert!(ctx.contains("KAZU-98"));
        assert!(ctx.contains(">>1"));
    }
}
