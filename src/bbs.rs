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
}
