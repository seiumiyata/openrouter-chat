//! Local grass-roots BBS (Phase 2) data model and helper functions.
//! Persisted in browser `localStorage` as JSON.

use serde::{Deserialize, Serialize};

pub const BBS_STORAGE_KEY: &str = "openrouter_bbs_data";

pub const BOARDS: &[(&str, &str)] = &[
    ("雑談ボード", "日常メモ・フリースレッド"),
    ("AI相談室", "AI住人にレスをもらえる質問スレッド"),
    ("メモ / ログ置き場", "自分用の80x25テキスト保管庫"),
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
        Self {
            next_thread_id: 4,
            threads: vec![
                BbsThread {
                    id: 1,
                    board_idx: 0,
                    title: "ようこそ PC-98 NET 草の根BBS へ！".to_string(),
                    posts: vec![
                        BbsPost {
                            id: 1,
                            author: "SYSOP".to_string(),
                            body: "草の根BBSへようこそ！この掲示板はブラウザのローカルに保存されます。".to_string(),
                        },
                        BbsPost {
                            id: 2,
                            author: "AI-9801".to_string(),
                            body: ">>1 書き込みテストです。スレッド内で F6 を押すと AI 住人がレスします！".to_string(),
                        },
                    ],
                },
                BbsThread {
                    id: 2,
                    board_idx: 1,
                    title: "AIに何でも相談してみようスレ".to_string(),
                    posts: vec![BbsPost {
                        id: 1,
                        author: "SYSOP".to_string(),
                        body: "R キーまたは Enter で質問を書いて、F6 で AI 住人に返信させてみてください。".to_string(),
                    }],
                },
                BbsThread {
                    id: 3,
                    board_idx: 2,
                    title: "アイデア・TODOメモ".to_string(),
                    posts: vec![BbsPost {
                        id: 1,
                        author: "YOU".to_string(),
                        body: "今後追加したいミニゲーム: ローグライク / クイズ / ブロック崩し / 神経衰弱".to_string(),
                    }],
                },
            ],
        }
    }

    pub fn from_json_or_seeded(raw: &str) -> Self {
        if raw.trim().is_empty() {
            return Self::seeded();
        }
        serde_json::from_str(raw).unwrap_or_else(|_| Self::seeded())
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
        assert_eq!(restored.threads.len(), 3);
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
