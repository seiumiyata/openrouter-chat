mod action_98;
mod bbs;
mod bbs_extra_seed;
mod bbs_long_seed;
mod bbs_personas;
mod client;
mod exile_98;
mod exile_data;
mod exile_render;
mod exile_world;
mod rogue_classic;
mod rogue_neo;
mod screen;
mod sprites;
mod sudoku_98;
mod wiz_98;

#[cfg(not(target_arch = "wasm32"))]
fn main() {}

#[cfg(target_arch = "wasm32")]
mod app {
    use crate::action_98::Action98;
    use crate::bbs::{
        AUTO_BBS_FREE_MODELS, BBS_HANDLE_STORAGE_KEY, BBS_STORAGE_KEY, BOARDS, BbsStore,
        MAX_AUTO_THREADS_PER_BOARD, MAX_POSTS_PER_THREAD, parse_new_thread_response,
        sanitize_bbs_text,
    };
    use crate::bbs_personas::{next_rand, pick_board_for, pick_persona};
    use crate::client::{
        ChatRequest, FREE_ROUTER_ID, DEFAULT_MODEL_ID, Message, ModelFilter, ModelInfo,
        ModelsResponse, SseEvent, filter_models, parse_sse_line,
    };
    use crate::exile_98::Exile98;
    use crate::rogue_classic::ClassicRogue;
    use crate::rogue_neo::RogueNeo;
    use crate::sprites::SpriteBank;
    use crate::sudoku_98::Sudoku98;
    use crate::wiz_98::{WIZ_SAVE_KEY, Wiz98, WizView};
    use crate::screen::{
        Color, ScreenId, TextBuffer, ellipsis_cols, pad_right_cols, truncate_cols, wrap_text,
    };
    use js_sys::{Reflect, Uint8Array};
    use std::cell::RefCell;
    use std::rc::Rc;
    use wasm_bindgen::JsCast;
    use wasm_bindgen::prelude::*;
    use wasm_bindgen_futures::{JsFuture, spawn_local};
    use web_sys::{
        CanvasRenderingContext2d, Document, Element, Headers, HtmlButtonElement,
        HtmlCanvasElement, HtmlElement, HtmlInputElement, KeyboardEvent,
        ReadableStreamDefaultReader, Request, RequestInit, RequestMode, Response, Storage,
        TextDecoder, Window,
    };

    const OPENROUTER_CHAT_URL: &str = "https://openrouter.ai/api/v1/chat/completions";
    const OPENROUTER_MODELS_URL: &str = "https://openrouter.ai/api/v1/models";

    const KEY_STORAGE: &str = "openrouter_api_key";
    const PROXY_URL_STORAGE: &str = "openrouter_proxy_url";
    const PROXY_TOKEN_STORAGE: &str = "openrouter_proxy_token";
    const MODEL_STORAGE: &str = "openrouter_model";
    const SYSTEM_STORAGE: &str = "openrouter_system_prompt";
    const HISTORY_STORAGE: &str = "openrouter_chat_history";
    const MODELS_CACHE_STORAGE: &str = "openrouter_models_cache";
    const ROGUE_NEO_BEST_STORAGE: &str = "rogue_neo_best_floor";
    const ACTION_98_BEST_STORAGE: &str = "action_98_best_wave";
    const EXILE_98_BEST_STORAGE: &str = "exile_98_best_wave";
    const EXILE_SAVE_KEY: &str = "exile_98_v2_save";
    const SUDOKU_98_SOLVED_STORAGE: &str = "sudoku_98_solved";
    const WIZ_98_BEST_STORAGE: &str = "wiz_98_best_floor";

    const MENU_ITEMS: &[(&str, &str, ScreenId)] = &[
        ("1. AI CHAT", "OpenRouter LLM 対話ターミナル", ScreenId::Chat),
        ("2. BBS", "草の根掲示板 (住人50人 / AI自動投稿)", ScreenId::Bbs),
        ("3. GAMES", "ゲーム広場 (全7作プレイ可)", ScreenId::Games),
        ("4. SETUP / MODELS", "Proxy・APIキー・モデル設定", ScreenId::Settings),
    ];

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum GameMode {
        Menu,
        ClassicRogue,
        RogueNeo,
        Action98,
        Exile98,
        Sudoku98,
        Wiz98,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum BbsView {
        Boards,
        Threads,
        Posts,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum BbsInputMode {
        None,
        NewThreadTitle,
        Reply,
        SetHandle,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum SettingsField {
        ProxyUrl,
        ProxyToken,
        ApiKey,
        FetchModels,
        Filter,
        Search,
        ModelList,
        ModelId,
        SystemPrompt,
        ClearChat,
    }

    const SETTINGS_FIELDS: &[SettingsField] = &[
        SettingsField::ProxyUrl,
        SettingsField::ProxyToken,
        SettingsField::ApiKey,
        SettingsField::FetchModels,
        SettingsField::Filter,
        SettingsField::Search,
        SettingsField::ModelList,
        SettingsField::ModelId,
        SettingsField::SystemPrompt,
        SettingsField::ClearChat,
    ];

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum EditTarget {
        None,
        ProxyUrl,
        ProxyToken,
        ApiKey,
        Search,
        ModelId,
        SystemPrompt,
    }

    struct AppState {
        screen: ScreenId,
        menu_idx: usize,
        // Settings & model state
        proxy_url: String,
        proxy_token: String,
        api_key: String,
        model: String,
        system_prompt: String,
        all_models: Vec<ModelInfo>,
        filter: ModelFilter,
        search_query: String,
        settings_idx: usize,
        model_list_idx: usize,
        model_list_scroll: usize,
        in_model_list: bool,
        edit_target: EditTarget,
        is_fetching_models: bool,
        // Chat state
        history: Vec<Message>,
        chat_scroll: usize, // lines scrolled up from bottom
        is_streaming: bool,
        // BBS state (Phase 2)
        bbs: BbsStore,
        bbs_view: BbsView,
        bbs_board_idx: usize,
        bbs_thread_idx: usize,
        bbs_thread_id: Option<u32>,
        bbs_scroll: usize,
        bbs_input_mode: BbsInputMode,
        bbs_ai_generating: bool,
        bbs_auto_enabled: bool,
        bbs_auto_next_ms: f64,
        bbs_auto_session_posts: u32,
        bbs_auto_model_idx: usize,
        bbs_auto_rng: u64,
        bbs_auto_last_note: String,
        bbs_burst_remaining: u32,
        bbs_handle: String,
        // Games state
        game_mode: GameMode,
        game_menu_idx: usize,
        classic_rogue: ClassicRogue,
        rogue_neo: RogueNeo,
        action_98: Action98,
        exile_98: Exile98,
        sudoku_98: Sudoku98,
        wiz_98: Wiz98,
        sprites: SpriteBank,
        help_page: usize,
        // Login gate state
        authenticated: bool,
        login_busy: bool,
        login_fails: u32,
        login_msg: String,
        login_color: Color,
        // Status line
        status_msg: String,
        status_color: Color,
    }

    const DEFAULT_PROXY_URL: &str = "https://openrouter-chat-proxy.00reiwa.workers.dev";

    impl AppState {
        fn new() -> Self {
            let saved_proxy_url = load_setting(PROXY_URL_STORAGE);
            let proxy_url = if saved_proxy_url.trim().is_empty() {
                DEFAULT_PROXY_URL.to_string()
            } else {
                saved_proxy_url
            };
            let proxy_token = load_setting(PROXY_TOKEN_STORAGE);
            let api_key = load_setting(KEY_STORAGE);
            let saved_model = load_setting(MODEL_STORAGE);
            let model = if saved_model.trim().is_empty()
                || saved_model.trim() == "meta/muse-spark-1.3-contributor"
            {
                DEFAULT_MODEL_ID.to_string()
            } else {
                saved_model
            };
            let system_prompt = load_setting(SYSTEM_STORAGE);

            let cached_models: Vec<ModelInfo> = serde_json::from_str(&load_setting(MODELS_CACHE_STORAGE))
                .unwrap_or_default();
            let all_models = if cached_models.is_empty() {
                default_models()
            } else {
                cached_models
            };

            let history: Vec<Message> = serde_json::from_str(&load_setting(HISTORY_STORAGE))
                .unwrap_or_default();
            let bbs = BbsStore::from_json_or_seeded(&load_setting(BBS_STORAGE_KEY));

            let needs_login = !proxy_url.trim().is_empty();
            let initial_screen = if needs_login {
                ScreenId::Login
            } else {
                ScreenId::Menu
            };
            let (login_msg, login_color) = if !proxy_token.trim().is_empty() {
                ("保存済みパスコードで認証確認中...".to_string(), Color::Yellow)
            } else {
                ("パスコードを入力して ENTER を押してください。".to_string(), Color::Cyan)
            };

            let (status_msg, status_color) = if needs_login {
                ("LOGIN | パスコード認証が必要です".to_string(), Color::Yellow)
            } else if api_key.trim().is_empty() {
                (
                    "READY | Proxy URL または APIキーを [4] SETUP で設定してください".to_string(),
                    Color::Yellow,
                )
            } else {
                (
                    "READY | ↑↓/1-5/ENTER でメニュー選択 / F1-F5 で直接切替".to_string(),
                    Color::Green,
                )
            };

            Self {
                screen: initial_screen,
                menu_idx: 0,
                proxy_url,
                proxy_token,
                api_key,
                model,
                system_prompt,
                all_models,
                filter: ModelFilter::Recommended,
                search_query: String::new(),
                settings_idx: 0,
                model_list_idx: 0,
                model_list_scroll: 0,
                in_model_list: false,
                edit_target: EditTarget::None,
                is_fetching_models: false,
                history,
                chat_scroll: 0,
                is_streaming: false,
                bbs,
                bbs_view: BbsView::Boards,
                bbs_board_idx: 0,
                bbs_thread_idx: 0,
                bbs_thread_id: None,
                bbs_scroll: 0,
                bbs_input_mode: BbsInputMode::None,
                bbs_ai_generating: false,
                bbs_auto_enabled: false,
                bbs_auto_next_ms: 0.0,
                bbs_auto_session_posts: 0,
                bbs_auto_model_idx: 0,
                bbs_auto_rng: (js_sys::Date::now() as u64) ^ 0xA5A5_5A5A_1357_2468,
                bbs_auto_last_note: String::new(),
                bbs_burst_remaining: 0,
                bbs_handle: {
                    let h = load_setting(BBS_HANDLE_STORAGE_KEY);
                    if h.trim().is_empty() { "YOU".to_string() } else { h.trim().to_string() }
                },
                game_mode: GameMode::Menu,
                game_menu_idx: 0,
                help_page: 0,
                classic_rogue: ClassicRogue::new(js_sys::Date::now() as u32),
                rogue_neo: RogueNeo::new(
                    (js_sys::Date::now() as u32) ^ 0x5A5A_1234,
                    load_setting(ROGUE_NEO_BEST_STORAGE).parse().unwrap_or(1),
                ),
                action_98: Action98::new(
                    (js_sys::Date::now() as u32) ^ 0xCAFE_9801,
                    load_setting(ACTION_98_BEST_STORAGE).parse().unwrap_or(1),
                ),
                exile_98: {
                    let mut g = Exile98::new(
                        (js_sys::Date::now() as u32) ^ 0xE711_E980,
                        load_setting(EXILE_98_BEST_STORAGE).parse().unwrap_or(1),
                    );
                    let saved = load_setting(EXILE_SAVE_KEY);
                    if !saved.is_empty() {
                        g.load_from_json(&saved);
                    }
                    g
                },
                sudoku_98: Sudoku98::new(
                    (js_sys::Date::now() as u32) ^ 0x50D0_9801,
                    load_setting(SUDOKU_98_SOLVED_STORAGE).parse().unwrap_or(0),
                ),
                wiz_98: Wiz98::from_save_or_new(
                    &load_setting(WIZ_SAVE_KEY),
                    (js_sys::Date::now() as u32) ^ 0x0123_9801,
                    load_setting(WIZ_98_BEST_STORAGE).parse().unwrap_or(1),
                ),
                sprites: SpriteBank::new(),
                authenticated: !needs_login,
                login_busy: false,
                login_fails: 0,
                login_msg,
                login_color,
                status_msg,
                status_color,
            }
        }

        fn persist_bbs(&self) {
            save_setting(BBS_STORAGE_KEY, &self.bbs.to_json());
        }

        fn is_proxy_mode(&self) -> bool {
            !self.proxy_url.trim().is_empty()
        }

        fn normalized_proxy_base(&self) -> String {
            self.proxy_url.trim().trim_end_matches('/').to_string()
        }

        fn filtered_models(&self) -> Vec<ModelInfo> {
            filter_models(&self.all_models, self.filter, &self.search_query)
        }

        fn filter_label(&self) -> &'static str {
            match self.filter {
                ModelFilter::Recommended => "Free + Muse Spark + DeepSeek",
                ModelFilter::FreeOnly => "Free モデルのみ",
                ModelFilter::All => "すべてのモデル",
            }
        }

        fn set_status(&mut self, msg: impl Into<String>, color: Color) {
            self.status_msg = msg.into();
            self.status_color = color;
        }

        fn persist_history(&self) {
            if let Ok(json) = serde_json::to_string(&self.history) {
                save_setting(HISTORY_STORAGE, &json);
            }
        }

        fn persist_models_cache(&self) {
            if let Ok(json) = serde_json::to_string(&self.all_models) {
                save_setting(MODELS_CACHE_STORAGE, &json);
            }
        }

        fn cycle_filter(&mut self, forward: bool) {
            self.filter = match (self.filter, forward) {
                (ModelFilter::Recommended, true) => ModelFilter::FreeOnly,
                (ModelFilter::FreeOnly, true) => ModelFilter::All,
                (ModelFilter::All, true) => ModelFilter::Recommended,
                (ModelFilter::Recommended, false) => ModelFilter::All,
                (ModelFilter::FreeOnly, false) => ModelFilter::Recommended,
                (ModelFilter::All, false) => ModelFilter::FreeOnly,
            };
            self.model_list_idx = 0;
            self.model_list_scroll = 0;
        }

        fn build_chat_lines(&self, width: usize) -> Vec<(String, Color)> {
            let mut out = Vec::new();
            let visible_msgs: Vec<&Message> = self
                .history
                .iter()
                .filter(|m| m.role != "system")
                .collect();

            if visible_msgs.is_empty() {
                out.push(("OpenRouter AI チャットへようこそ。".to_string(), Color::Cyan));
                out.push(("下段のプロンプトにメッセージを入力し、Enter で送信します。".to_string(), Color::DimWhite));
                out.push((String::new(), Color::White));
                out.push(("TIPS:".to_string(), Color::Yellow));
                out.push(("  ・F4 でモデル取得・切替・設定ができます".to_string(), Color::DimWhite));
                out.push(("  ・PgUp / PgDn または ↑ / ↓ で履歴スクロールできます".to_string(), Color::DimWhite));
                out.push(("  ・ESC でメインメニューに戻ります".to_string(), Color::DimWhite));
                return out;
            }

            for (idx, msg) in visible_msgs.iter().enumerate() {
                let (prefix, p_color, body_color) = match msg.role.as_str() {
                    "user" => ("YOU> ", Color::Cyan, Color::Cyan),
                    "assistant" => ("AI>  ", Color::Green, Color::White),
                    _ => ("SYS> ", Color::Yellow, Color::Yellow),
                };

                let is_last = idx + 1 == visible_msgs.len();
                let mut content = msg.content.clone();
                if is_last && self.is_streaming && msg.role == "assistant" {
                    content.push('▌');
                }

                let wrapped = wrap_text(&content, width.saturating_sub(5));
                for (i, line) in wrapped.iter().enumerate() {
                    if i == 0 {
                        out.push((format!("{prefix}{line}"), p_color));
                    } else {
                        out.push((format!("     {line}"), body_color));
                    }
                }
                out.push((String::new(), Color::Black));
            }
            out
        }
    }

    fn default_models() -> Vec<ModelInfo> {
        vec![
            ModelInfo {
                id: DEFAULT_MODEL_ID.to_string(),
                name: Some("DeepSeek: DeepSeek V4.1 Flash 1214".to_string()),
                pricing: None,
            },
            ModelInfo {
                id: "deepseek/deepseek-v4-flash-0731".to_string(),
                name: Some("DeepSeek: DeepSeek V4 Flash 0731".to_string()),
                pricing: None,
            },
            ModelInfo {
                id: FREE_ROUTER_ID.to_string(),
                name: Some("Free Models Router (free)".to_string()),
                pricing: None,
            },
            ModelInfo {
                id: "z-ai/glm-5.3:free".to_string(),
                name: Some("Z.ai: GLM 5.3 (free)".to_string()),
                pricing: None,
            },
            ModelInfo {
                id: "google/gemma-4-31b-it:free".to_string(),
                name: Some("Google: Gemma 4 31B (free)".to_string()),
                pricing: None,
            },
            ModelInfo {
                id: "meta/muse-spark-1.3".to_string(),
                name: Some("Meta: Muse Spark 1.3".to_string()),
                pricing: None,
            },
        ]
    }

    fn window() -> Window {
        web_sys::window().expect("no global `window` exists")
    }

    fn document() -> Document {
        window().document().expect("should have a document on window")
    }

    fn local_storage() -> Option<Storage> {
        window().local_storage().ok().flatten()
    }

    fn get_el<T: JsCast>(id: &str) -> T {
        document()
            .get_element_by_id(id)
            .unwrap_or_else(|| panic!("missing element #{id}"))
            .dyn_into::<T>()
            .unwrap_or_else(|_| panic!("element #{id} has unexpected type"))
    }

    fn save_setting(key: &str, value: &str) {
        if let Some(storage) = local_storage() {
            let _ = storage.set_item(key, value);
        }
    }

    fn load_setting(key: &str) -> String {
        local_storage()
            .and_then(|s| s.get_item(key).ok().flatten())
            .unwrap_or_default()
    }

    fn is_online() -> bool {
        window().navigator().on_line()
    }

    fn mask_api_key(key: &str) -> String {
        let trimmed = key.trim();
        if trimmed.is_empty() {
            return "(未設定)".to_string();
        }
        if trimmed.len() <= 10 {
            return "*".repeat(trimmed.len());
        }
        format!("{}...{}", &trimmed[..6], &trimmed[trimmed.len() - 4..])
    }

    fn render_header(buf: &mut TextBuffer, state: &AppState) {
        buf.fill_row(0, ' ', Color::White, Color::DarkBlue);
        let screen_name = match state.screen {
            ScreenId::Login => "AUTH",
            ScreenId::Menu => "MENU",
            ScreenId::Chat => "CHAT",
            ScreenId::Bbs => "BBS ",
            ScreenId::Games => "GAME",
            ScreenId::Settings => "CONF",
            ScreenId::Help => "HELP",
        };
        let key_badge = if state.is_proxy_mode() {
            "PROXY "
        } else if state.api_key.trim().is_empty() {
            "KEY:--"
        } else {
            "KEY:OK"
        };
        let net_badge = if is_online() { "ONLINE" } else { "OFFLIN" };
        let model_short = ellipsis_cols(&state.model, 32);

        let left = format!(" PC-98 NET | {screen_name} | {model_short}");
        let right = format!("{key_badge} [{net_badge}] ");
        buf.put_str(0, 0, &left, Color::White, Color::DarkBlue);
        let r_col = 80usize.saturating_sub(right.len());
        let net_color = if state.is_proxy_mode() {
            Color::Green
        } else if state.api_key.trim().is_empty() {
            Color::Yellow
        } else {
            Color::Cyan
        };
        buf.put_str(0, r_col, &right, net_color, Color::DarkBlue);
    }

    fn render_status_row(buf: &mut TextBuffer, state: &AppState) {
        buf.fill_row(23, ' ', state.status_color, Color::Black);
        let msg = truncate_cols(&state.status_msg, 79);
        buf.put_str(23, 1, &msg, state.status_color, Color::Black);
    }

    fn render_login(buf: &mut TextBuffer, state: &AppState) {
        let banner = [
            r"  ___  ___ ___ _  _ ___  ___  _   _ _____ ___ ___     ___  ___  ",
            r" / _ \| _ \ __| \| | _ \/ _ \| | | |_   _| __| _ \___/ _ \( _ ) ",
            r"| (_) |  _/ _|| .` |   / (_) | |_| | | | | _||   /___| (_) / _ \",
            r" \___/|_| |___|_|\_|_|_\\___/ \___/  |_| |___|_|_\    \___/\___/",
        ];
        for (i, line) in banner.iter().enumerate() {
            buf.put_center(2 + i, line, Color::Cyan, Color::Black);
        }
        buf.put_center(
            7,
            "=== PC-98 NET ACCESS GATE ===",
            Color::Yellow,
            Color::Black,
        );

        buf.draw_box(
            10,
            10,
            7,
            60,
            Some("AUTHENTICATION"),
            Color::Blue,
            Color::Cyan,
            Color::Black,
        );
        buf.put_field(
            12,
            13,
            54,
            "ホスト接続のためパスコード認証が必要です。",
            Color::White,
            Color::Black,
        );
        let status = ellipsis_cols(&state.login_msg, 54);
        buf.put_field(14, 13, 54, &status, state.login_color, Color::Black);

        buf.put_center(
            18,
            "5回連続で間違えると15分間ロックされます",
            Color::DimWhite,
            Color::Black,
        );

        let box_color = if state.login_busy {
            Color::Yellow
        } else {
            Color::Cyan
        };
        buf.draw_box(
            20,
            0,
            3,
            80,
            Some("PASSWORD (入力して ENTER)"),
            box_color,
            Color::White,
            Color::Black,
        );
        buf.put_str(21, 2, ">", Color::Yellow, Color::Black);
    }

    fn render_menu(buf: &mut TextBuffer, state: &AppState) {
        let banner = [
            r"  ___  ___ ___ _  _ ___  ___  _   _ _____ ___ ___     ___  ___  ",
            r" / _ \| _ \ __| \| | _ \/ _ \| | | |_   _| __| _ \___/ _ \( _ ) ",
            r"| (_) |  _/ _|| .` |   / (_) | |_| | | | | _||   /___| (_) / _ \",
            r" \___/|_| |___|_|\_|_|_\\___/ \___/  |_| |___|_|_\    \___/\___/",
        ];
        for (i, line) in banner.iter().enumerate() {
            buf.put_center(2 + i, line, Color::Cyan, Color::Black);
        }
        buf.put_center(
            7,
            "=== PC-98風 80x25 AI TERMINAL & BBS HOST ===",
            Color::Yellow,
            Color::Black,
        );

        buf.draw_box(
            9,
            10,
            10,
            60,
            Some("MAIN MENU"),
            Color::Blue,
            Color::Cyan,
            Color::Black,
        );

        for (i, (title, desc, _)) in MENU_ITEMS.iter().enumerate() {
            let row = 10 + i;
            let selected = i == state.menu_idx;
            let (fg, bg) = if selected {
                (Color::Black, Color::Cyan)
            } else {
                (Color::White, Color::Black)
            };
            let marker = if selected { ">" } else { " " };
            let line = format!(" {marker} {}  {}", pad_right_cols(title, 18), desc);
            buf.put_field(row, 12, 56, &line, fg, bg);
        }
        let task_selected = state.menu_idx == MENU_ITEMS.len();
        let (tfg, tbg) = if task_selected {
            (Color::Black, Color::Cyan)
        } else {
            (Color::Yellow, Color::Black)
        };
        let tmarker = if task_selected { ">" } else { " " };
        let tline = format!(
            " {tmarker} {}  タスク管理PWA (D1クラウド同期)",
            pad_right_cols("5. TASK-98", 18)
        );
        buf.put_field(14, 12, 56, &tline, tfg, tbg);

        let cal_selected = state.menu_idx == MENU_ITEMS.len() + 1;
        let (cfg, cbg) = if cal_selected {
            (Color::Black, Color::Cyan)
        } else {
            (Color::Yellow, Color::Black)
        };
        let cmarker = if cal_selected { ">" } else { " " };
        let cline = format!(
            " {cmarker} {}  カレンダー・予定 (D1 / Lark連携)",
            pad_right_cols("6. CAL-98", 18)
        );
        buf.put_field(15, 12, 56, &cline, cfg, cbg);

        let help_selected = state.menu_idx == MENU_ITEMS.len() + 2;
        let (hfg, hbg) = if help_selected {
            (Color::Black, Color::Cyan)
        } else {
            (Color::Green, Color::Black)
        };
        let hmarker = if help_selected { ">" } else { " " };
        let hline = format!(
            " {hmarker} {}  操作ガイド・キーボード一覧",
            pad_right_cols("0. HELP", 18)
        );
        buf.put_field(17, 12, 56, &hline, hfg, hbg);

        buf.draw_box(
            19,
            10,
            3,
            60,
            Some("SYSTEM INFO"),
            Color::DimWhite,
            Color::Yellow,
            Color::Black,
        );
        let key_info = if state.is_proxy_mode() {
            "AUTH:PROXY"
        } else if state.api_key.trim().is_empty() {
            "KEY:UNSET"
        } else {
            "KEY:READY"
        };
        let chat_cnt = state.history.iter().filter(|m| m.role != "system").count();
        let info = format!(
            "{key_info}  MODELS:{}  CHAT:{chat_cnt}msgs  MODE:80x25 PWA",
            state.all_models.len()
        );
        buf.put_field(20, 12, 56, &info, Color::Green, Color::Black);
    }

    fn render_chat(buf: &mut TextBuffer, state: &AppState) {
        let lines = state.build_chat_lines(76);
        let view_h = 17; // rows 2..=18
        let max_scroll = lines.len().saturating_sub(view_h);
        let scroll = state.chat_scroll.min(max_scroll);
        let end = lines.len().saturating_sub(scroll);
        let start = end.saturating_sub(view_h);

        let title = if state.is_streaming {
            "AI CHAT [STREAMING...]".to_string()
        } else if scroll > 0 {
            format!("AI CHAT [SCROLL -{scroll}]")
        } else {
            let cnt = state.history.iter().filter(|m| m.role != "system").count();
            format!("AI CHAT [{cnt} msgs]")
        };

        buf.draw_box(
            1,
            0,
            19,
            80,
            Some(&title),
            Color::Blue,
            Color::Cyan,
            Color::Black,
        );

        for (i, (text, color)) in lines[start..end].iter().enumerate() {
            let row = 2 + i;
            buf.put_field(row, 2, 76, text, *color, Color::Black);
        }

        // Input box frame (rows 20..=22); actual <input> overlay sits on row 21
        let input_border = if state.is_streaming {
            Color::Yellow
        } else {
            Color::Cyan
        };
        buf.draw_box(
            20,
            0,
            3,
            80,
            Some("PROMPT (ENTER:送信 / PgUp,PgDn:スクロール / F4:モデル)"),
            input_border,
            Color::White,
            Color::Black,
        );
        buf.put_str(21, 2, ">", Color::Yellow, Color::Black);
    }

    fn render_settings(buf: &mut TextBuffer, state: &AppState) {
        buf.draw_box(
            1,
            0,
            19,
            80,
            Some("SETUP / OPENROUTER MODELS"),
            Color::Blue,
            Color::Cyan,
            Color::Black,
        );

        let filtered = state.filtered_models();
        let draw_row = |buf: &mut TextBuffer, row: usize, selected: bool, label: &str, value: &str, val_color: Color| {
            let (l_fg, l_bg) = if selected {
                (Color::Black, Color::Cyan)
            } else {
                (Color::Yellow, Color::Black)
            };
            let (v_fg, v_bg) = if selected {
                (Color::Black, Color::Cyan)
            } else {
                (val_color, Color::Black)
            };
            let marker = if selected { ">" } else { " " };
            buf.put_field(row, 2, 21, &format!("{marker} {label}"), l_fg, l_bg);
            buf.put_field(row, 23, 55, value, v_fg, v_bg);
        };

        let is_sel = |f: SettingsField| -> bool {
            !state.in_model_list && SETTINGS_FIELDS[state.settings_idx] == f
        };

        draw_row(
            buf,
            2,
            is_sel(SettingsField::ProxyUrl),
            "1. PROXY URL",
            if state.is_proxy_mode() {
                state.proxy_url.as_str()
            } else {
                "(未設定 / Cloudflare Workers推奨)"
            },
            if state.is_proxy_mode() {
                Color::Green
            } else {
                Color::DimWhite
            },
        );
        draw_row(
            buf,
            3,
            is_sel(SettingsField::ProxyToken),
            "2. PROXY TOKEN",
            if state.proxy_token.trim().is_empty() {
                "(任意 / 未設定)"
            } else {
                "******** (設定済)"
            },
            Color::White,
        );
        draw_row(
            buf,
            4,
            is_sel(SettingsField::ApiKey),
            "3. API KEY",
            &if state.is_proxy_mode() && state.api_key.trim().is_empty() {
                "(不要 / Cloudflare Worker側で管理中)".to_string()
            } else if state.is_proxy_mode() {
                format!("{} (Proxy優先)", mask_api_key(&state.api_key))
            } else {
                mask_api_key(&state.api_key)
            },
            if state.is_proxy_mode() || !state.api_key.trim().is_empty() {
                Color::Green
            } else {
                Color::Red
            },
        );
        let fetch_label = if state.is_fetching_models {
            "取得中... しばらくお待ちください"
        } else if state.is_proxy_mode() {
            "[ENTER] Proxy 経由でモデル一覧を取得"
        } else {
            "[ENTER] OpenRouter API から一覧を取得"
        };
        draw_row(
            buf,
            5,
            is_sel(SettingsField::FetchModels),
            "4. FETCH MODELS",
            fetch_label,
            Color::Cyan,
        );
        draw_row(
            buf,
            6,
            is_sel(SettingsField::Filter),
            "5. FILTER",
            &format!("< {} > ({}件)", state.filter_label(), filtered.len()),
            Color::White,
        );
        let search_disp = if state.search_query.is_empty() {
            "(なし / ENTER で入力)"
        } else {
            state.search_query.as_str()
        };
        draw_row(
            buf,
            7,
            is_sel(SettingsField::Search),
            "6. SEARCH",
            search_disp,
            Color::White,
        );

        // Model listbox header (rows 8..=14 => 5 visible model rows)
        let list_title = if state.in_model_list {
            "7. MODEL LIST [選択中: ↑↓+ENTER / ESCで戻る]"
        } else {
            "7. MODEL LIST [ENTERで一覧に入る]"
        };
        let list_border = if state.in_model_list {
            Color::Yellow
        } else if is_sel(SettingsField::ModelList) {
            Color::Cyan
        } else {
            Color::DimWhite
        };
        buf.draw_box(
            8,
            2,
            7,
            76,
            Some(list_title),
            list_border,
            Color::Cyan,
            Color::Black,
        );

        let visible_h = 5; // rows 9..=13
        if filtered.is_empty() {
            buf.put_field(9, 4, 72, "(一致するモデルがありません)", Color::DimWhite, Color::Black);
        } else {
            let start = state.model_list_scroll.min(filtered.len().saturating_sub(1));
            for i in 0..visible_h {
                let idx = start + i;
                if idx >= filtered.len() {
                    break;
                }
                let m = &filtered[idx];
                let row = 9 + i;
                let active = m.id == state.model;
                let cursor = state.in_model_list && idx == state.model_list_idx;
                let (fg, bg) = if cursor {
                    (Color::Black, Color::Yellow)
                } else if active {
                    (Color::Green, Color::Black)
                } else {
                    (Color::White, Color::Black)
                };
                let mark = if active { "*" } else { " " };
                let badge = m.price_badge();
                let label = if badge.is_empty() {
                    format!("{mark} {} ({})", m.display_name(), m.id)
                } else {
                    format!("{mark} {badge} {} ({})", m.display_name(), m.id)
                };
                buf.put_field(row, 4, 72, &label, fg, bg);
            }
        }

        draw_row(
            buf,
            15,
            is_sel(SettingsField::ModelId),
            "8. MODEL ID",
            &state.model,
            Color::Green,
        );
        let sys_disp = if state.system_prompt.trim().is_empty() {
            "(未設定 / ENTER で入力)"
        } else {
            state.system_prompt.as_str()
        };
        draw_row(
            buf,
            16,
            is_sel(SettingsField::SystemPrompt),
            "9. SYSTEM PROMPT",
            sys_disp,
            Color::White,
        );
        draw_row(
            buf,
            17,
            is_sel(SettingsField::ClearChat),
            "10. CLEAR LOG",
            "[ENTER] 保存済みチャット履歴を消去",
            Color::Red,
        );

        let edit_title = match state.edit_target {
            EditTarget::None => "INPUT (項目を選び ENTER で編集 / ↑↓で移動)",
            EditTarget::ProxyUrl => "PROXY URL 入力 (空で直接モード / ENTERで保存)",
            EditTarget::ProxyToken => "PROXY TOKEN 入力 (任意 / ENTERで保存)",
            EditTarget::ApiKey => "API KEY 入力 (空で消去 / ENTERで保存)",
            EditTarget::Search => "検索キーワード入力 (ENTERで適用 / ESCでキャンセル)",
            EditTarget::ModelId => "MODEL ID 直接入力 (ENTERで保存 / ESCでキャンセル)",
            EditTarget::SystemPrompt => "SYSTEM PROMPT 入力 (ENTERで保存 / ESCでキャンセル)",
        };
        let box_color = if state.edit_target == EditTarget::None {
            Color::DimWhite
        } else {
            Color::Yellow
        };
        buf.draw_box(
            20,
            0,
            3,
            80,
            Some(edit_title),
            box_color,
            Color::White,
            Color::Black,
        );
        buf.put_str(21, 2, ">", Color::Yellow, Color::Black);
    }

    fn render_bbs(buf: &mut TextBuffer, state: &AppState) {
        match state.bbs_view {
            BbsView::Boards => {
                buf.draw_box(
                    1,
                    0,
                    21,
                    80,
                    Some("BBS - 草の根掲示板 [ボード選択]"),
                    Color::Blue,
                    Color::Cyan,
                    Color::Black,
                );
                buf.put_str(
                    3,
                    4,
                    "ボードを選んでください (↑/↓/1-3/ENTER / ESCでメニュー):",
                    Color::Yellow,
                    Color::Black,
                );
                for (i, (name, desc)) in BOARDS.iter().enumerate() {
                    let row = 6 + i * 2;
                    let selected = i == state.bbs_board_idx;
                    let (fg, bg) = if selected {
                        (Color::Black, Color::Cyan)
                    } else {
                        (Color::White, Color::Black)
                    };
                    let marker = if selected { ">" } else { " " };
                    let count = state.bbs.threads_in_board(i).len();
                    let line = format!(
                        " {marker} [{}] {}  ({count}スレ)  {}",
                        i + 1,
                        pad_right_cols(name, 18),
                        desc
                    );
                    buf.put_field(row, 4, 72, &line, fg, bg);
                }
                buf.put_field(
                    14,
                    4,
                    72,
                    &format!("あなたのハンドル名: {}  (Hキーで変更 / localStorage保存)", state.bbs_handle),
                    Color::Green,
                    Color::Black,
                );
                let auto_line = if state.bbs_auto_enabled {
                    let secs = (state.bbs_auto_next_ms / 1000.0).ceil().max(0.0) as u32;
                    format!(
                        "自動BBS: [ON] 次回まで約{secs}秒 (住人50人 / 無料モデル自動切替 / 今回{}件)",
                        state.bbs_auto_session_posts
                    )
                } else {
                    "自動BBS: [OFF] F6で50人の住人が各ボードに自動投稿 (設定モデル優先)".to_string()
                };
                let auto_col = if state.bbs_auto_enabled { Color::Yellow } else { Color::Cyan };
                buf.put_field(16, 4, 72, &auto_line, auto_col, Color::Black);
                let note = if state.bbs_burst_remaining > 0 {
                    format!("一括投稿中 [残り {} 件] — {}", state.bbs_burst_remaining, state.bbs_auto_last_note)
                } else if state.bbs_auto_last_note.is_empty() {
                    "操作: H:名前 / F6:自動ON/OFF / F7:1件 / F8:一気に10件追加".to_string()
                } else {
                    format!("最新: {}  (F8:+10件)", state.bbs_auto_last_note)
                };
                buf.put_field(18, 4, 72, &note, Color::DimWhite, Color::Black);
                if state.bbs_input_mode == BbsInputMode::SetHandle {
                    buf.draw_box(
                        20,
                        0,
                        3,
                        80,
                        Some("ハンドル名を設定 (最大16文字 / ENTERで保存 / ESCで取消)"),
                        Color::Yellow,
                        Color::White,
                        Color::Black,
                    );
                    buf.put_str(21, 2, ">", Color::Yellow, Color::Black);
                }
            }
            BbsView::Threads => {
                let board_name = BOARDS
                    .get(state.bbs_board_idx)
                    .map(|(n, _)| *n)
                    .unwrap_or("ボード");
                let threads = state.bbs.threads_in_board(state.bbs_board_idx);
                let auto_tag = if state.bbs_auto_enabled {
                    let secs = (state.bbs_auto_next_ms / 1000.0).ceil().max(0.0) as u32;
                    format!(" [AUTO:ON {secs}s]")
                } else {
                    " [AUTO:OFF]".to_string()
                };
                let title = format!("BBS [{board_name}] ({}スレ){auto_tag}", threads.len());
                buf.draw_box(
                    1,
                    0,
                    19,
                    80,
                    Some(&title),
                    Color::Blue,
                    Color::Cyan,
                    Color::Black,
                );
                if threads.is_empty() {
                    buf.put_str(
                        4,
                        4,
                        "(スレッドがありません。N キーで新規作成できます)",
                        Color::DimWhite,
                        Color::Black,
                    );
                } else {
                    let view_rows = 16usize;
                    let scroll = if state.bbs_thread_idx >= view_rows {
                        state.bbs_thread_idx + 1 - view_rows
                    } else {
                        0
                    };
                    for (slot, t) in threads.iter().skip(scroll).take(view_rows).enumerate() {
                        let i = scroll + slot;
                        let row = 2 + slot;
                        let selected = i == state.bbs_thread_idx;
                        let (fg, bg) = if selected {
                            (Color::Black, Color::Cyan)
                        } else {
                            (Color::White, Color::Black)
                        };
                        let marker = if selected { ">" } else { " " };
                        let line = format!(
                            " {marker} #{:<3} {} ({}レス)",
                            t.id,
                            ellipsis_cols(&t.title, 56),
                            t.posts.len()
                        );
                        buf.put_field(row, 2, 76, &line, fg, bg);
                    }
                }
                let input_title = match state.bbs_input_mode {
                    BbsInputMode::NewThreadTitle => "新規スレッドタイトル (ENTERで作成 / ESCで取消)",
                    BbsInputMode::SetHandle => "ハンドル名を設定 (最大16文字 / ENTERで保存 / ESCで取消)",
                    _ => "ENTER:開く / N:新規 / D:削除 / H:名前 / F6:自動 / F7:1人 / ESC:戻る",
                };
                let b_col = if matches!(
                    state.bbs_input_mode,
                    BbsInputMode::NewThreadTitle | BbsInputMode::SetHandle
                ) {
                    Color::Yellow
                } else if state.bbs_auto_enabled {
                    Color::Green
                } else {
                    Color::DimWhite
                };
                buf.draw_box(20, 0, 3, 80, Some(input_title), b_col, Color::White, Color::Black);
                buf.put_str(21, 2, ">", Color::Yellow, Color::Black);
            }
            BbsView::Posts => {
                let tid = state.bbs_thread_id;
                let thread = tid.and_then(|id| state.bbs.thread(id));
                let title = if let Some(t) = thread {
                    let ai_tag = if state.bbs_ai_generating {
                        " [住人入力中...]"
                    } else if state.bbs_auto_enabled {
                        " [AUTO:ON]"
                    } else {
                        ""
                    };
                    format!("#{} {}{ai_tag}", t.id, ellipsis_cols(&t.title, 50))
                } else {
                    "スレッド".to_string()
                };
                buf.draw_box(
                    1,
                    0,
                    19,
                    80,
                    Some(&title),
                    Color::Blue,
                    Color::Cyan,
                    Color::Black,
                );

                let mut lines: Vec<(String, Color)> = Vec::new();
                if let Some(t) = thread {
                    for p in &t.posts {
                        let header_color = if p.author == state.bbs_handle || p.author == "YOU" {
                            Color::Cyan
                        } else if p.author == "SYSOP" || p.author == "SYSOP見習い" {
                            Color::Yellow
                        } else {
                            Color::Green
                        };
                        lines.push((format!("[#{}] {}", p.id, p.author), header_color));
                        for wl in wrap_text(&p.body, 73) {
                            lines.push((format!("  {wl}"), Color::White));
                        }
                        lines.push((String::new(), Color::Black));
                    }
                } else {
                    lines.push(("(スレッドが見つかりません)".to_string(), Color::Red));
                }

                let view_h = 17;
                let max_scroll = lines.len().saturating_sub(view_h);
                let scroll = state.bbs_scroll.min(max_scroll);
                let end = lines.len().saturating_sub(scroll);
                let start = end.saturating_sub(view_h);
                for (i, (text, col)) in lines[start..end].iter().enumerate() {
                    buf.put_field(2 + i, 2, 76, text, *col, Color::Black);
                }

                let input_title = match state.bbs_input_mode {
                    BbsInputMode::Reply => "レス投稿 (>>1 で引用可 / ENTERで投稿 / ESCで取消)",
                    BbsInputMode::SetHandle => "ハンドル名を設定 (最大16文字 / ENTERで保存 / ESCで取消)",
                    _ => "R/ENTER:レス / H:名前 / F6:自動 / Home,End:先頭,最新 / PgUp,Dn / ESC:戻る",
                };
                let b_col = if matches!(
                    state.bbs_input_mode,
                    BbsInputMode::Reply | BbsInputMode::SetHandle
                ) {
                    Color::Yellow
                } else if state.bbs_ai_generating || state.bbs_auto_enabled {
                    Color::Green
                } else {
                    Color::DimWhite
                };
                buf.draw_box(20, 0, 3, 80, Some(input_title), b_col, Color::White, Color::Black);
                buf.put_str(21, 2, ">", Color::Yellow, Color::Black);
            }
        }
    }

    fn render_games(buf: &mut TextBuffer, state: &AppState) {
        if state.game_mode == GameMode::ClassicRogue {
            state.classic_rogue.render(buf);
            return;
        }
        if state.game_mode == GameMode::Sudoku98 {
            state.sudoku_98.render(buf);
            return;
        }

        buf.draw_box(
            1,
            0,
            21,
            80,
            Some("GAMES - PC-98 ゲーム広場"),
            Color::Blue,
            Color::Cyan,
            Color::Black,
        );
        buf.put_str(
            3,
            4,
            "遊ぶゲームを選択してください (↑/↓/1-7/ENTER):",
            Color::Yellow,
            Color::Black,
        );

        let entries = [
            ("1. CLASSIC ROGUE", "80x25 ASCII 古き良きローグ", "[PLAYABLE]"),
            ("2. ROGUE-98 NEO", "PC-98ドット絵風 × スクロールローグ", "[PLAYABLE]"),
            ("3. ACTION-98", "POE2風ダークARPG (スクロール対応)", "[PLAYABLE]"),
            ("4. EXILE-98", "PoE2風ハクスラARPG (探索/ジェム/樹)", "[PLAYABLE]"),
            ("5. SUDOKU-98", "9x9 クラシック数独 (メモ/ヒント付)", "[PLAYABLE]"),
            ("6. WIZ-98", "一人称3D迷宮RPG (ウィザードリィ風)", "[PLAYABLE]"),
            ("7. GUILD-98", "ギルド経営シム (5年/多種目大会/D1)", "[NEW!]"),
        ];
        for (i, (name, desc, badge)) in entries.iter().enumerate() {
            let row = 5 + i * 2;
            let sel = i == state.game_menu_idx;
            let (fg, bg) = if sel {
                (Color::Black, Color::Cyan)
            } else {
                (Color::Green, Color::Black)
            };
            let marker = if sel { ">" } else { " " };
            let line = format!(
                " {marker} {}  {}  {badge}",
                pad_right_cols(name, 18),
                pad_right_cols(desc, 34)
            );
            buf.put_field(row, 4, 72, &line, fg, bg);
        }

        buf.put_str(
            19,
            4,
            "操作: ↑/↓ または数字キー 1-7 / ENTER で起動 / ESC でメインメニュー",
            Color::DimWhite,
            Color::Black,
        );
    }

    fn render_help(buf: &mut TextBuffer, page: usize) {
        let title = match page {
            0 => "HELP 1/3 - 基本操作・AIチャット・草の根BBS",
            1 => "HELP 2/3 - ゲーム広場 (1〜5)",
            _ => "HELP 3/3 - WIZ-98 (3D迷宮RPG・街・転職)",
        };
        buf.draw_box(
            1,
            0,
            21,
            80,
            Some(title),
            Color::Blue,
            Color::Cyan,
            Color::Black,
        );
        let rows: &[(&str, &str, Color)] = match page {
            0 => &[
                ("グローバル共通", "", Color::Yellow),
                ("  F1 / F2 / F3", "ヘルプ / AIチャット / 草の根BBS", Color::White),
                ("  F4 / F5 / ESC", "設定(モデル選択) / ゲーム広場 / 戻る", Color::White),
                ("メインメニュー", "", Color::Yellow),
                ("  ↑↓ (j/k) / 1-5", "項目移動 / 各画面へダイレクト移動", Color::White),
                ("  Enter", "選択中の項目を開く", Color::White),
                ("AIチャット画面", "", Color::Yellow),
                ("  Enter", "送信 (日本語IME変換中は誤送信しません)", Color::White),
                ("  ↑↓ / PgUp/PgDn", "会話履歴をスクロール", Color::White),
                ("  F6 / Ctrl+L", "会話履歴をクリア", Color::White),
                ("草の根BBS (50人住人ペルソナ)", "", Color::Yellow),
                ("  ↑↓ / Enter / ESC", "スレッド・一覧移動 / 開く / 戻る", Color::White),
                ("  N / R / H", "新規スレ立て / 返信 / ハンドル名変更", Color::White),
                ("  F6 / F7 / F8", "自動投稿ON/OFF / 単発AI投稿 / 10件連投", Color::White),
                ("APIキー保護: Cloudflare Workers Proxy利用時はブラウザ保存不要。", "", Color::Green),
                ("※自動BBSは無料OpenRouterモデルを裏で自動切替します。", "", Color::DimWhite),
            ],
            1 => &[
                ("1. CLASSIC ROGUE (80x25 ASCII 古き良きローグ)", "", Color::Yellow),
                ("  hjkl / 矢印", "移動・攻撃  >:階段  q:薬  r:巻物  e:食料", Color::White),
                ("  ESC", "ゲーム広場メニューへ戻る", Color::White),
                ("", "", Color::White),
                ("2. ROGUE-98 NEO (640x400 ドット絵スクロールローグ)", "", Color::Yellow),
                ("  矢印 / hjkl / WASD", "移動・攻撃  >:階段  q:薬  1/2/3:スキル", Color::White),
                ("", "", Color::White),
                ("3. ACTION-98 (POE2風ダークARPG・スクロール)", "", Color::Yellow),
                ("  WASD / 矢印", "移動  Space/Z:斬撃  Shift/X:回避  C:魔法", Color::White),
                ("", "", Color::White),
                ("4. EXILE-98 (POE2風ハクスラARPG)", "", Color::Yellow),
                ("  WASD / 矢印", "移動  Z/SPC:斬撃  X/SHF:回避  C:炎  V:氷", Color::White),
                ("  1 / 2 / E", "回復瓶 / マナ瓶 / 拾った装備を装着", Color::White),
                ("", "", Color::White),
                ("5. SUDOKU-98 (9x9 クラシック数独)", "", Color::Yellow),
                ("  矢印/hjkl / 1-9", "移動 / 数字入力  0/BS:消去  M:メモ切替", Color::White),
                ("  H / D / N", "ヒント / 難易度切替 / 新規問題", Color::White),
            ],
            _ => &[
                ("6. WIZ-98 (B1F〜B10F 16x16 一人称3D迷宮RPG)", "", Color::Yellow),
                ("  ↑W / ↓S / ←→AD", "前進 / 反転 / 左右旋回", Color::White),
                ("  > / C / P / T", "階段降り / キャンプ休憩 / 薬 / 街へ帰還", Color::White),
                ("戦闘 (1〜3体グループ / 毒・麻痺 / B5F中ボス / B10F古竜)", "", Color::Yellow),
                ("  1 / 2 / 3", "攻撃 / 全体炎 / 雷撃", Color::White),
                ("  4 / 5 / 6 / P", "回復 / 治療 / 逃走 / 薬", Color::White),
                ("罠付き宝箱 (毒針・爆弾・転移・警報)", "", Color::Yellow),
                ("  1 / 2 / 3", "解除(盗賊・忍者ボーナス) / 強行 / 立ち去る", Color::White),
                ("リルガミンの街 (Tキーでいつでも帰還)", "", Color::Yellow),
                ("  訓練場 (1)", "メンバー育成 / Q/W/E/R で7職転職", Color::White),
                ("   └ 職業7種", "戦士・騎士・盗賊・僧侶・魔術師・侍・忍者", Color::DimWhite),
                ("  ボルタック商店(2)", "1-5:購入  6:未鑑定品を鑑定  7:一括売却", Color::White),
                ("  カント寺院 (3)", "1:蘇生  2:状態異常治療", Color::White),
                ("  冒険者の宿 (4)", "宿泊してHP/MP全回復 (状態保存は自動)", Color::White),
                ("迷宮ギミック: 扉 / ダークゾーン / ワープ / 回転床 / 石碑", "", Color::Green),
                ("オートセーブ: localStorage (wiz_98_save_v2) へ自動保存", "", Color::Green),
            ],
        };
        for (i, (k, v, col)) in rows.iter().enumerate() {
            if v.is_empty() {
                buf.put_str(2 + i, 3, k, *col, Color::Black);
            } else {
                buf.put_field(2 + i, 3, 21, k, Color::Cyan, Color::Black);
                buf.put_str(2 + i, 25, v, *col, Color::Black);
            }
        }
        buf.put_str(
            20,
            3,
            "ページ切替: ←/→  1/2/3  Tab  Space  |  ESC: メニューへ戻る",
            Color::Yellow,
            Color::Black,
        );
    }

    fn sync_input_overlay(state: &AppState) {
        let input: HtmlInputElement = get_el("term-input");
        let show = matches!(state.screen, ScreenId::Login | ScreenId::Chat)
            || (state.screen == ScreenId::Settings && state.edit_target != EditTarget::None)
            || (state.screen == ScreenId::Bbs && state.bbs_input_mode != BbsInputMode::None);

        if show {
            let _ = input.class_list().remove_1("hidden");
            let _ = input.class_list().remove_1("masked");
            match state.screen {
                ScreenId::Login => {
                    input.set_type("text");
                    let _ = input.class_list().add_1("masked");
                    input.set_placeholder("パスコードを入力して Enter...");
                    input.set_disabled(state.login_busy);
                }
                ScreenId::Chat => {
                    input.set_type("text");
                    input.set_placeholder("メッセージを入力して Enter...");
                    input.set_disabled(state.is_streaming);
                }
                ScreenId::Bbs => {
                    input.set_type("text");
                    input.set_disabled(false);
                    match state.bbs_input_mode {
                        BbsInputMode::NewThreadTitle => {
                            input.set_placeholder("新しいスレッドのタイトルを入力して Enter...");
                        }
                        BbsInputMode::Reply => {
                            input.set_placeholder("レス本文を入力 (>>1 で引用可)...");
                        }
                        BbsInputMode::SetHandle => {
                            input.set_placeholder("ハンドル名を入力 (例: たろう / 98好き)...");
                        }
                        BbsInputMode::None => {}
                    }
                }
                ScreenId::Settings => {
                    input.set_disabled(false);
                    match state.edit_target {
                        EditTarget::ProxyUrl => {
                            input.set_type("text");
                            input.set_placeholder("https://openrouter-chat-proxy.xxx.workers.dev");
                        }
                        EditTarget::ProxyToken => {
                            input.set_type("text");
                            let _ = input.class_list().add_1("masked");
                            input.set_placeholder("APP_ACCESS_TOKEN (任意)");
                        }
                        EditTarget::ApiKey => {
                            input.set_type("password");
                            input.set_placeholder("sk-or-v1-... (空で消去)");
                        }
                        EditTarget::Search => {
                            input.set_type("text");
                            input.set_placeholder("例: gemma, llama, free...");
                        }
                        EditTarget::ModelId => {
                            input.set_type("text");
                            input.set_placeholder(DEFAULT_MODEL_ID);
                        }
                        EditTarget::SystemPrompt => {
                            input.set_type("text");
                            input.set_placeholder("例: 簡潔に日本語で回答してください。");
                        }
                        EditTarget::None => {}
                    }
                }
                _ => {}
            }
        } else {
            let _ = input.class_list().add_1("hidden");
            input.set_disabled(false);
        }
    }

    fn focus_input_with_value(value: &str) {
        let input: HtmlInputElement = get_el("term-input");
        let _ = input.class_list().remove_1("hidden");
        input.set_value(value);
        let _ = input.focus();
    }

    fn blur_input() {
        let input: HtmlInputElement = get_el("term-input");
        let _ = input.blur();
    }

    fn draw_canvas(state: &AppState) {
        let canvas: HtmlCanvasElement = get_el("game-canvas");
        let show = state.screen == ScreenId::Games
            && matches!(
                state.game_mode,
                GameMode::RogueNeo | GameMode::Action98 | GameMode::Exile98 | GameMode::Wiz98
            );
        if !show {
            let _ = canvas.class_list().add_1("hidden");
            return;
        }
        let _ = canvas.class_list().remove_1("hidden");
        if let Ok(Some(ctx_obj)) = canvas.get_context("2d")
            && let Ok(ctx) = ctx_obj.dyn_into::<CanvasRenderingContext2d>()
        {
            match state.game_mode {
                GameMode::RogueNeo => state.rogue_neo.draw(&ctx, &state.sprites),
                GameMode::Action98 => state.action_98.draw(&ctx, &state.sprites),
                GameMode::Exile98 => crate::exile_render::draw_exile98(&state.exile_98, &ctx, &state.sprites),
                GameMode::Wiz98 => state.wiz_98.draw(&ctx, &state.sprites),
                _ => {}
            }
        }
    }

    fn render(state: &AppState) {
        let mut buf = TextBuffer::new(Color::Black);
        render_header(&mut buf, state);

        match state.screen {
            ScreenId::Login => render_login(&mut buf, state),
            ScreenId::Menu => render_menu(&mut buf, state),
            ScreenId::Chat => render_chat(&mut buf, state),
            ScreenId::Bbs => render_bbs(&mut buf, state),
            ScreenId::Games => render_games(&mut buf, state),
            ScreenId::Settings => render_settings(&mut buf, state),
            ScreenId::Help => render_help(&mut buf, state.help_page),
        }

        render_status_row(&mut buf, state);

        let screen_el: Element = get_el("term-screen");
        screen_el.set_inner_html(&buf.render_html());
        sync_input_overlay(state);
        draw_canvas(state);

        // Highlight active function key button
        let ids = [
            ("fk-help", ScreenId::Help),
            ("fk-chat", ScreenId::Chat),
            ("fk-bbs", ScreenId::Bbs),
            ("fk-setup", ScreenId::Settings),
            ("fk-games", ScreenId::Games),
            ("fk-menu", ScreenId::Menu),
        ];
        for (id, target) in ids {
            if let Some(el) = document().get_element_by_id(id) {
                if state.screen == target {
                    let _ = el.class_list().add_1("active");
                } else {
                    let _ = el.class_list().remove_1("active");
                }
            }
        }
    }

    fn encode_header_token(token: &str) -> String {
        js_sys::encode_uri_component(token.trim())
            .as_string()
            .unwrap_or_else(|| token.trim().to_string())
    }

    async fn read_http_error(resp: &Response) -> String {
        let status = resp.status();
        let body = if let Ok(p) = resp.text() {
            JsFuture::from(p)
                .await
                .ok()
                .and_then(|v| v.as_string())
                .unwrap_or_default()
        } else {
            String::new()
        };

        if let Ok(json) = serde_json::from_str::<serde_json::Value>(&body) {
            if status == 401 {
                let rem = json["attemptsRemaining"].as_u64();
                let hint = json["hint"].as_str();
                let mut msg = "認証エラー (401): F4 → 2. PROXY TOKEN を確認".to_string();
                if let Some(h) = hint {
                    msg = format!("認証エラー (401): ヒント「{h}」");
                }
                if let Some(r) = rem {
                    msg.push_str(&format!(" (残り{r}回)"));
                }
                return msg;
            }
            if status == 429 {
                let sec = json["retryAfterSeconds"].as_u64().unwrap_or(900);
                return format!("一時ロック (429): 連続失敗のため停止中 (あと{sec}秒)");
            }
        }
        if body.trim().is_empty() {
            format!("HTTP {status} エラー")
        } else {
            format!("APIエラー ({status}): {body}")
        }
    }

    async fn fetch_openrouter_models(
        proxy_base: Option<String>,
        proxy_token: Option<String>,
        api_key: Option<String>,
    ) -> Result<Vec<ModelInfo>, String> {
        let headers = Headers::new().map_err(|e| format!("{e:?}"))?;
        let url = if let Some(base) = proxy_base {
            if let Some(tok) = proxy_token
                && !tok.trim().is_empty()
            {
                headers
                    .set("X-App-Token", &encode_header_token(&tok))
                    .map_err(|e| format!("{e:?}"))?;
            }
            format!("{base}/api/models")
        } else {
            if let Some(key) = api_key
                && !key.trim().is_empty()
            {
                headers
                    .set("Authorization", &format!("Bearer {}", key.trim()))
                    .map_err(|e| format!("{e:?}"))?;
            }
            OPENROUTER_MODELS_URL.to_string()
        };

        let opts = RequestInit::new();
        opts.set_method("GET");
        opts.set_mode(RequestMode::Cors);
        opts.set_headers(&headers);

        let request = Request::new_with_str_and_init(&url, &opts)
            .map_err(|e| format!("{e:?}"))?;

        let resp_val = JsFuture::from(window().fetch_with_request(&request))
            .await
            .map_err(|e| format!("ネットワークエラー: {e:?}"))?;
        let resp: Response = resp_val.dyn_into().map_err(|e| format!("{e:?}"))?;

        if !resp.ok() {
            return Err(read_http_error(&resp).await);
        }

        let text_val = JsFuture::from(resp.text().map_err(|e| format!("{e:?}"))?)
            .await
            .map_err(|e| format!("{e:?}"))?;
        let json_str = text_val
            .as_string()
            .ok_or_else(|| "レスポンスが文字列ではありません".to_string())?;

        let parsed: ModelsResponse =
            serde_json::from_str(&json_str).map_err(|e| format!("JSONパースエラー: {e}"))?;
        Ok(parsed.data)
    }

    async fn stream_openrouter(
        proxy_base: Option<String>,
        proxy_token: Option<String>,
        api_key: String,
        model: String,
        messages: Vec<Message>,
        state: Rc<RefCell<AppState>>,
    ) -> Result<String, String> {
        let headers = Headers::new().map_err(|e| format!("{e:?}"))?;
        headers
            .set("Content-Type", "application/json")
            .map_err(|e| format!("{e:?}"))?;

        let url = if let Some(base) = proxy_base {
            if let Some(tok) = proxy_token
                && !tok.trim().is_empty()
            {
                headers
                    .set("X-App-Token", &encode_header_token(&tok))
                    .map_err(|e| format!("{e:?}"))?;
            }
            format!("{base}/api/chat")
        } else {
            headers
                .set("Authorization", &format!("Bearer {api_key}"))
                .map_err(|e| format!("{e:?}"))?;
            headers
                .set("HTTP-Referer", "https://github.com/seiumiyata/openrouter-chat")
                .map_err(|e| format!("{e:?}"))?;
            headers
                .set("X-Title", "openrouter-chat-pc98-wasm")
                .map_err(|e| format!("{e:?}"))?;
            OPENROUTER_CHAT_URL.to_string()
        };

        let body_struct = ChatRequest {
            model: &model,
            messages: &messages,
            stream: true,
        };
        let body_json = serde_json::to_string(&body_struct).map_err(|e| e.to_string())?;

        let opts = RequestInit::new();
        opts.set_method("POST");
        opts.set_mode(RequestMode::Cors);
        opts.set_headers(&headers);
        opts.set_body(&JsValue::from_str(&body_json));

        let request = Request::new_with_str_and_init(&url, &opts)
            .map_err(|e| format!("{e:?}"))?;

        let resp_val = JsFuture::from(window().fetch_with_request(&request))
            .await
            .map_err(|e| format!("ネットワークエラー: {e:?}"))?;
        let resp: Response = resp_val.dyn_into().map_err(|e| format!("{e:?}"))?;

        if !resp.ok() {
            return Err(read_http_error(&resp).await);
        }

        let stream = resp
            .body()
            .ok_or_else(|| "レスポンスボディが空です".to_string())?;
        let reader: ReadableStreamDefaultReader = stream
            .get_reader()
            .dyn_into()
            .map_err(|e| format!("{e:?}"))?;

        let decoder = TextDecoder::new().map_err(|e| format!("{e:?}"))?;
        let mut line_buffer = String::new();
        let mut full_reply = String::new();

        loop {
            let chunk_val = JsFuture::from(reader.read())
                .await
                .map_err(|e| format!("ストリーム読み込みエラー: {e:?}"))?;

            let done = Reflect::get(&chunk_val, &JsValue::from_str("done"))
                .ok()
                .and_then(|v| v.as_bool())
                .unwrap_or(true);

            if done {
                break;
            }

            let value = Reflect::get(&chunk_val, &JsValue::from_str("value"))
                .map_err(|e| format!("{e:?}"))?;
            let bytes = Uint8Array::new(&value).to_vec();
            let decoded = decoder
                .decode_with_u8_array(&bytes)
                .map_err(|e| format!("{e:?}"))?;
            line_buffer.push_str(&decoded);

            let mut updated = false;
            while let Some(pos) = line_buffer.find('\n') {
                let line: String = line_buffer.drain(..=pos).collect();
                match parse_sse_line(&line) {
                    Ok(SseEvent::Content(delta)) => {
                        full_reply.push_str(&delta);
                        updated = true;
                    }
                    Ok(SseEvent::Done) => {
                        if updated {
                            let mut st = state.borrow_mut();
                            if let Some(last) = st.history.last_mut() {
                                last.content = full_reply.clone();
                            }
                            render(&st);
                        }
                        return Ok(full_reply);
                    }
                    Ok(SseEvent::Ignore) | Err(_) => {}
                }
            }

            if updated {
                let mut st = state.borrow_mut();
                if let Some(last) = st.history.last_mut() {
                    last.content = full_reply.clone();
                }
                st.chat_scroll = 0;
                render(&st);
            }
        }

        if !line_buffer.trim().is_empty()
            && let Ok(SseEvent::Content(delta)) = parse_sse_line(&line_buffer)
        {
            full_reply.push_str(&delta);
        }

        Ok(full_reply)
    }

    async fn verify_proxy_auth(proxy_base: String, token: String) -> Result<(), String> {
        let headers = Headers::new().map_err(|e| format!("{e:?}"))?;
        if !token.trim().is_empty() {
            headers
                .set("X-App-Token", &encode_header_token(&token))
                .map_err(|e| format!("{e:?}"))?;
        }
        let opts = RequestInit::new();
        opts.set_method("GET");
        opts.set_mode(RequestMode::Cors);
        opts.set_headers(&headers);

        let url = format!("{proxy_base}/api/auth");
        let request = Request::new_with_str_and_init(&url, &opts)
            .map_err(|e| format!("{e:?}"))?;
        let resp_val = JsFuture::from(window().fetch_with_request(&request))
            .await
            .map_err(|e| format!("ネットワークエラー: {e:?}"))?;
        let resp: Response = resp_val.dyn_into().map_err(|e| format!("{e:?}"))?;

        if !resp.ok() {
            return Err(read_http_error(&resp).await);
        }
        Ok(())
    }

    fn trigger_login(state: &Rc<RefCell<AppState>>, token_override: Option<String>) {
        let (proxy_base, token) = {
            let mut st = state.borrow_mut();
            if st.login_busy {
                return;
            }
            let raw = match token_override {
                Some(t) => t,
                None => {
                    let input: HtmlInputElement = get_el("term-input");
                    input.value()
                }
            };
            let trimmed = raw.trim().to_string();
            if trimmed.is_empty() {
                st.login_msg = "パスコードを入力してください。".to_string();
                st.login_color = Color::Yellow;
                st.set_status("LOGIN | パスコードを入力して ENTER", Color::Yellow);
                render(&st);
                return;
            }
            st.login_busy = true;
            st.login_msg = "認証確認中...".to_string();
            st.login_color = Color::Yellow;
            st.set_status("LOGIN | ホスト認証確認中...", Color::Yellow);
            render(&st);
            (st.normalized_proxy_base(), trimmed)
        };

        let state_done = Rc::clone(state);
        spawn_local(async move {
            let res = verify_proxy_auth(proxy_base, token.clone()).await;
            let input: HtmlInputElement = get_el("term-input");
            match res {
                Ok(()) => {
                    {
                        let mut st = state_done.borrow_mut();
                        st.login_busy = false;
                        st.login_fails = 0;
                        st.authenticated = true;
                        st.proxy_token = token.clone();
                        save_setting(PROXY_TOKEN_STORAGE, &token);
                        st.screen = ScreenId::Menu;
                        let search = js_sys::eval("window.location.search")
                            .ok()
                            .and_then(|v| v.as_string())
                            .unwrap_or_default();
                        if !search.is_empty() {
                            if let Some(target) = search
                                .trim_start_matches('?')
                                .split('&')
                                .find_map(|kv| kv.strip_prefix("screen="))
                            {
                                st.screen = match target {
                                    "help" => ScreenId::Help,
                                    "chat" => ScreenId::Chat,
                                    "bbs" => ScreenId::Bbs,
                                    "settings" => ScreenId::Settings,
                                    "games" => ScreenId::Games,
                                    _ => ScreenId::Menu,
                                };
                            }
                        }
                        st.set_status("LOGIN OK | ↑↓/1-5/ENTER でメニュー選択", Color::Green);
                        render(&st);
                    }
                    input.set_value("");
                    blur_input();
                }
                Err(mut err) => {
                    let mut st = state_done.borrow_mut();
                    st.login_busy = false;
                    st.authenticated = false;
                    if err.contains("(401)") {
                        st.login_fails = st.login_fails.saturating_add(1);
                        if st.login_fails >= 2 && !err.contains("いつもの") {
                            err = format!("認証エラー (401): ヒント「いつもの」");
                        }
                    }
                    st.login_msg = err.clone();
                    st.login_color = if err.contains("ヒント") {
                        Color::Yellow
                    } else {
                        Color::Red
                    };
                    st.set_status(err, Color::Red);
                    render(&st);
                    input.set_value("");
                    let _ = input.focus();
                }
            }
        });
    }

    fn navigate_to(state: &Rc<RefCell<AppState>>, target: ScreenId) {
        {
            let mut st = state.borrow_mut();
            if !st.authenticated && target != ScreenId::Login {
                st.set_status("LOGIN | 先にパスコード認証を完了してください", Color::Yellow);
                render(&st);
                return;
            }
            st.screen = target;
            st.edit_target = EditTarget::None;
            st.in_model_list = false;
            st.bbs_input_mode = BbsInputMode::None;
            match target {
                ScreenId::Login => {
                    st.set_status("LOGIN | パスコードを入力して ENTER", Color::Yellow);
                }
                ScreenId::Menu => {
                    st.set_status("MENU | ↑↓/1-5/ENTER で選択", Color::Green);
                }
                ScreenId::Chat => {
                    if !st.is_proxy_mode() && st.api_key.trim().is_empty() {
                        st.set_status("Proxy URL または APIキーを F4 (SETUP) で設定してください。", Color::Yellow);
                    } else if st.is_proxy_mode() {
                        st.set_status("CHAT [PROXY] | ENTER:送信 / PgUp,PgDn:スクロール / F6:履歴消去", Color::Green);
                    } else {
                        st.set_status("CHAT | ENTER:送信 / PgUp,PgDn:スクロール / F6:履歴消去", Color::Green);
                    }
                    st.chat_scroll = 0;
                }
                ScreenId::Settings => {
                    st.set_status("SETUP | ↑↓で移動 / ENTERで編集・実行 / ESCでメニュー", Color::Green);
                }
                ScreenId::Bbs => {
                    st.set_status("BBS | ↑↓/1-3/ENTER で操作 / F6:AI住人レス / ESC:戻る", Color::Green);
                }
                ScreenId::Games => {
                    st.game_mode = GameMode::Menu;
                    st.set_status("GAMES | ↑↓/1/ENTER で CLASSIC ROGUE を開始 / ESCで戻る", Color::Green);
                }
                ScreenId::Help => {
                    st.set_status("HELP | ←/→ / 1-3 / Tab でページ切替 / ESC でメニューに戻る", Color::Green);
                }
            }
            render(&st);
        }

        if target == ScreenId::Chat {
            let input: HtmlInputElement = get_el("term-input");
            input.set_value("");
            let _ = input.focus();
        } else {
            blur_input();
        }
    }

    fn trigger_fetch_models(state: &Rc<RefCell<AppState>>) {
        let (proxy_base, proxy_token, api_key_opt) = {
            let mut st = state.borrow_mut();
            if st.is_fetching_models {
                return;
            }
            st.is_fetching_models = true;
            if st.is_proxy_mode() {
                st.set_status("Proxy 経由でモデル一覧を取得中...", Color::Yellow);
            } else {
                st.set_status("OpenRouter API からモデル一覧を取得中...", Color::Yellow);
            }
            render(&st);
            let base = if st.is_proxy_mode() {
                Some(st.normalized_proxy_base())
            } else {
                None
            };
            let tok = if st.proxy_token.trim().is_empty() {
                None
            } else {
                Some(st.proxy_token.trim().to_string())
            };
            let k = st.api_key.trim().to_string();
            let k_opt = if k.is_empty() { None } else { Some(k) };
            (base, tok, k_opt)
        };

        let state_done = Rc::clone(state);
        spawn_local(async move {
            let result = fetch_openrouter_models(proxy_base, proxy_token, api_key_opt).await;
            let mut st = state_done.borrow_mut();
            st.is_fetching_models = false;
            match result {
                Ok(models) => {
                    let total = models.len();
                    st.all_models = models;
                    st.persist_models_cache();
                    let shown = st.filtered_models().len();
                    st.model_list_idx = 0;
                    st.model_list_scroll = 0;
                    st.set_status(
                        format!("モデル取得完了: {shown}件表示 (全{total}件をキャッシュ保存)"),
                        Color::Green,
                    );
                }
                Err(err) => {
                    st.set_status(format!("モデル取得失敗: {err}"), Color::Red);
                }
            }
            render(&st);
        });
    }

    fn trigger_send_chat(state: &Rc<RefCell<AppState>>) {
        let input: HtmlInputElement = get_el("term-input");
        let prompt = input.value().trim().to_string();
        if prompt.is_empty() {
            return;
        }

        let (proxy_base, proxy_token, api_key, model, snapshot) = {
            let mut st = state.borrow_mut();
            if st.is_streaming {
                return;
            }
            if !st.is_proxy_mode() && st.api_key.trim().is_empty() {
                st.set_status("Proxy URL または APIキーを F4 (SETUP) で設定してください。", Color::Red);
                render(&st);
                return;
            }

            input.set_value("");
            st.is_streaming = true;
            st.chat_scroll = 0;

            if st.history.is_empty() && !st.system_prompt.trim().is_empty() {
                let sys = st.system_prompt.trim().to_string();
                st.history.push(Message::system(sys));
            }
            st.history.push(Message::user(prompt));
            let snapshot = st.history.clone();
            st.history.push(Message::assistant(""));
            let model = if st.model.trim().is_empty() {
                DEFAULT_MODEL_ID.to_string()
            } else {
                st.model.trim().to_string()
            };
            st.set_status(format!("生成中 ({model})..."), Color::Yellow);
            render(&st);

            let base = if st.is_proxy_mode() {
                Some(st.normalized_proxy_base())
            } else {
                None
            };
            let tok = if st.proxy_token.trim().is_empty() {
                None
            } else {
                Some(st.proxy_token.trim().to_string())
            };
            (base, tok, st.api_key.trim().to_string(), model, snapshot)
        };

        let state_done = Rc::clone(state);
        spawn_local(async move {
            let result = stream_openrouter(
                proxy_base,
                proxy_token,
                api_key,
                model,
                snapshot,
                Rc::clone(&state_done),
            )
            .await;
            let mut st = state_done.borrow_mut();
            st.is_streaming = false;
            match result {
                Ok(reply) => {
                    if let Some(last) = st.history.last_mut() {
                        last.content = reply;
                    }
                    st.persist_history();
                    st.set_status("READY | 受信完了", Color::Green);
                }
                Err(err) => {
                    if let Some(last) = st.history.last_mut() {
                        last.content = format!("[ERROR] {err}");
                    }
                    st.set_status(format!("ERROR: {err}"), Color::Red);
                }
            }
            render(&st);
            if st.screen == ScreenId::Chat {
                let input: HtmlInputElement = get_el("term-input");
                let _ = input.focus();
            }
        });
    }

    fn clear_chat_history(state: &Rc<RefCell<AppState>>) {
        let mut st = state.borrow_mut();
        if st.is_streaming {
            return;
        }
        st.history.clear();
        st.chat_scroll = 0;
        save_setting(HISTORY_STORAGE, "[]");
        st.set_status("チャット履歴を消去しました", Color::Green);
        render(&st);
    }

    async fn request_openrouter_once(
        proxy_base: Option<String>,
        proxy_token: Option<String>,
        api_key: String,
        model: String,
        messages: Vec<Message>,
    ) -> Result<String, String> {
        let headers = Headers::new().map_err(|e| format!("{e:?}"))?;
        headers
            .set("Content-Type", "application/json")
            .map_err(|e| format!("{e:?}"))?;

        let url = if let Some(base) = proxy_base {
            if let Some(tok) = proxy_token
                && !tok.trim().is_empty()
            {
                headers
                    .set("X-App-Token", &encode_header_token(&tok))
                    .map_err(|e| format!("{e:?}"))?;
            }
            format!("{base}/api/chat")
        } else {
            headers
                .set("Authorization", &format!("Bearer {api_key}"))
                .map_err(|e| format!("{e:?}"))?;
            headers
                .set("HTTP-Referer", "https://github.com/seiumiyata/openrouter-chat")
                .map_err(|e| format!("{e:?}"))?;
            headers
                .set("X-Title", "openrouter-chat-pc98-wasm")
                .map_err(|e| format!("{e:?}"))?;
            OPENROUTER_CHAT_URL.to_string()
        };

        let mut body_val = serde_json::json!({
            "model": model,
            "messages": messages,
            "stream": false
        });
        if model.to_ascii_lowercase().contains("deepseek") {
            body_val["reasoning"] = serde_json::json!({ "enabled": false });
        }
        let body_json = serde_json::to_string(&body_val).map_err(|e| e.to_string())?;

        let opts = RequestInit::new();
        opts.set_method("POST");
        opts.set_mode(RequestMode::Cors);
        opts.set_headers(&headers);
        opts.set_body(&JsValue::from_str(&body_json));

        let request = Request::new_with_str_and_init(&url, &opts)
            .map_err(|e| format!("{e:?}"))?;
        let resp_val = JsFuture::from(window().fetch_with_request(&request))
            .await
            .map_err(|e| format!("ネットワークエラー: {e:?}"))?;
        let resp: Response = resp_val.dyn_into().map_err(|e| format!("{e:?}"))?;

        if !resp.ok() {
            return Err(read_http_error(&resp).await);
        }

        let text_val = JsFuture::from(resp.text().map_err(|e| format!("{e:?}"))?)
            .await
            .map_err(|e| format!("{e:?}"))?;
        let json_str = text_val
            .as_string()
            .ok_or_else(|| "レスポンスが文字列ではありません".to_string())?;
        let val: serde_json::Value =
            serde_json::from_str(&json_str).map_err(|e| format!("JSONパースエラー: {e}"))?;
        let content = val["choices"][0]["message"]["content"]
            .as_str()
            .unwrap_or("")
            .trim()
            .to_string();
        if content.is_empty() {
            return Err("AIからの応答が空でした".to_string());
        }
        Ok(content)
    }

    fn commit_bbs_input(state: &Rc<RefCell<AppState>>) {
        let input: HtmlInputElement = get_el("term-input");
        let val = input.value().trim().to_string();
        let mut st = state.borrow_mut();
        if val.is_empty() {
            st.bbs_input_mode = BbsInputMode::None;
            render(&st);
            blur_input();
            return;
        }

        let author = st.bbs_handle.clone();
        match st.bbs_input_mode {
            BbsInputMode::NewThreadTitle => {
                let board = st.bbs_board_idx;
                let tid = st.bbs.create_thread(board, val, author, "スレッドを作成しました。");
                st.persist_bbs();
                st.bbs_thread_idx = 0;
                st.bbs_thread_id = Some(tid);
                st.bbs_view = BbsView::Posts;
                st.bbs_scroll = 0;
                st.set_status(format!("スレッド #{tid} を作成しました (R:レス / F6:自動 / F7:1人)"), Color::Green);
            }
            BbsInputMode::Reply => {
                if let Some(tid) = st.bbs_thread_id
                    && let Some(t) = st.bbs.thread_mut(tid)
                {
                    let pid = t.add_post(author, val);
                    st.persist_bbs();
                    st.bbs_scroll = 0;
                    st.set_status(format!("#{pid} を投稿しました (F6:自動 / F7:1人投稿)"), Color::Green);
                }
            }
            BbsInputMode::SetHandle => {
                let clean: String = val.chars().take(16).collect();
                let new_handle = if clean.trim().is_empty() {
                    "YOU".to_string()
                } else {
                    clean.trim().to_string()
                };
                st.bbs_handle = new_handle.clone();
                save_setting(BBS_HANDLE_STORAGE_KEY, &new_handle);
                st.set_status(format!("ハンドル名を「{new_handle}」に変更しました"), Color::Green);
            }
            BbsInputMode::None => {}
        }

        st.bbs_input_mode = BbsInputMode::None;
        input.set_value("");
        render(&st);
        blur_input();
    }

    const AUTO_BBS_SESSION_CAP: u32 = 25;

    fn schedule_next_auto_ms(rng: &mut u64, backoff: bool) -> f64 {
        let span = if backoff { 18_000 } else { 16_000 };
        let base = if backoff { 25_000 } else { 14_000 };
        (base + (next_rand(rng) % span)) as f64
    }

    fn toggle_bbs_auto(state: &Rc<RefCell<AppState>>) {
        let mut st = state.borrow_mut();
        st.bbs_auto_enabled = !st.bbs_auto_enabled;
        if st.bbs_auto_enabled {
            st.bbs_auto_session_posts = 0;
            // Quick first post (2–4s) so toggling ON feels responsive
            st.bbs_auto_next_ms = (2_000 + (next_rand(&mut st.bbs_auto_rng) % 2_500)) as f64;
            st.set_status("自動BBS [ON] | 住人50人が各ボードに順次書き込みます (F6:停止 / F7:今すぐ)", Color::Yellow);
        } else {
            st.bbs_auto_next_ms = 0.0;
            st.set_status("自動BBS [OFF] | F6:自動ON / F7:今すぐ1人投稿", Color::DimWhite);
        }
        render(&st);
    }

    fn trigger_bbs_persona_action(state: &Rc<RefCell<AppState>>, bias_thread_id: Option<u32>, is_manual: bool) {
        enum ActionKind {
            Reply(u32),
            NewThread(usize),
        }

        let (persona, action, board_idx, system_prompt, user_prompt, proxy_base, proxy_token, api_key, start_model_idx, configured_model) = {
            let mut st = state.borrow_mut();
            if st.bbs_ai_generating {
                return;
            }
            if !is_manual && st.bbs_auto_session_posts >= AUTO_BBS_SESSION_CAP {
                st.bbs_auto_enabled = false;
                st.set_status(
                    format!("自動BBSを停止しました (今回の上限 {AUTO_BBS_SESSION_CAP} 件に到達 / F6で再開)"),
                    Color::Yellow,
                );
                render(&st);
                return;
            }
            if !st.is_proxy_mode() && st.api_key.trim().is_empty() {
                if is_manual {
                    st.set_status("Proxy URL または APIキーを F4 (SETUP) で設定してください", Color::Yellow);
                    render(&st);
                } else {
                    st.bbs_auto_enabled = false;
                }
                return;
            }

            let user_handle = st.bbs_handle.clone();
            let recent_user_threads: Vec<u32> = st
                .bbs
                .threads
                .iter()
                .filter(|t| {
                    t.posts.len() < MAX_POSTS_PER_THREAD
                        && t.posts.iter().rev().take(8).any(|p| {
                            (!user_handle.trim().is_empty() && p.author == user_handle.trim())
                                || p.author == "YOU"
                        })
                })
                .map(|t| t.id)
                .collect();

            // Decide target board & thread:
            // - If manual F7 inside a thread, 85% chance to reply right there.
            // - If the user recently posted in a thread, 60% chance for a resident to jump in and reply.
            // - Otherwise pick a random resident & their preferred board across the whole BBS.
            let use_biased = bias_thread_id.is_some()
                && (is_manual && (next_rand(&mut st.bbs_auto_rng) % 100) < 85
                    || (!is_manual && (next_rand(&mut st.bbs_auto_rng) % 100) < 35));

            let (persona, board_idx, action) = if use_biased
                && let Some(tid) = bias_thread_id
                && let Some(t) = st.bbs.thread(tid)
                && t.posts.len() < MAX_POSTS_PER_THREAD
            {
                let b = t.board_idx;
                let p = pick_persona(&mut st.bbs_auto_rng, Some(b));
                (p, b, ActionKind::Reply(tid))
            } else if !recent_user_threads.is_empty()
                && (next_rand(&mut st.bbs_auto_rng) % 100) < 60
                && let Some(&tid) = recent_user_threads
                    .get((next_rand(&mut st.bbs_auto_rng) as usize) % recent_user_threads.len())
                && let Some(t) = st.bbs.thread(tid)
            {
                let b = t.board_idx;
                let p = pick_persona(&mut st.bbs_auto_rng, Some(b));
                (p, b, ActionKind::Reply(tid))
            } else {
                let p = pick_persona(&mut st.bbs_auto_rng, None);
                let b = pick_board_for(p, &mut st.bbs_auto_rng);
                let board_threads: Vec<(u32, usize)> = st
                    .bbs
                    .threads_in_board(b)
                    .into_iter()
                    .map(|t| (t.id, t.posts.len()))
                    .collect();
                let open_threads: Vec<u32> = board_threads
                    .iter()
                    .filter(|(_, len)| *len < MAX_POSTS_PER_THREAD)
                    .map(|(id, _)| *id)
                    .collect();
                let want_new = open_threads.is_empty()
                    || (board_threads.len() < MAX_AUTO_THREADS_PER_BOARD
                        && (next_rand(&mut st.bbs_auto_rng) % 100) < p.new_thread_chance as u64);
                if want_new {
                    (p, b, ActionKind::NewThread(b))
                } else {
                    let pick_i = (next_rand(&mut st.bbs_auto_rng) as usize) % open_threads.len();
                    (p, b, ActionKind::Reply(open_threads[pick_i]))
                }
            };

            let user_prompt = match action {
                ActionKind::Reply(tid) => match st.bbs.build_persona_reply_context(tid, persona, &user_handle) {
                    Some(c) => c,
                    None => return,
                },
                ActionKind::NewThread(b) => st.bbs.build_new_thread_context(b, persona),
            };

            st.bbs_ai_generating = true;
            st.bbs_auto_model_idx = (st.bbs_auto_model_idx + 1) % AUTO_BBS_FREE_MODELS.len();
            if is_manual {
                st.set_status(format!("{} が書き込み中...", persona.handle), Color::Yellow);
            }
            render(&st);

            let base = if st.is_proxy_mode() {
                Some(st.normalized_proxy_base())
            } else {
                None
            };
            let tok = if st.proxy_token.trim().is_empty() {
                None
            } else {
                Some(st.proxy_token.trim().to_string())
            };
            (
                persona,
                action,
                board_idx,
                persona.system_prompt(),
                user_prompt,
                base,
                tok,
                st.api_key.trim().to_string(),
                st.bbs_auto_model_idx,
                st.model.trim().to_string(),
            )
        };

        let messages = vec![Message::system(system_prompt), Message::user(user_prompt)];
        let state_done = Rc::clone(state);
        spawn_local(async move {
            // Try the user's configured model first (e.g. deepseek/deepseek-v4.1-flash-1214),
            // then silently fall back to live-verified free models on failure.
            let mut candidates: Vec<String> = Vec::with_capacity(4);
            if !configured_model.is_empty() {
                candidates.push(configured_model);
            }
            for offset in 0..AUTO_BBS_FREE_MODELS.len().min(2) {
                let m = AUTO_BBS_FREE_MODELS[(start_model_idx + offset) % AUTO_BBS_FREE_MODELS.len()].to_string();
                if !candidates.contains(&m) {
                    candidates.push(m);
                }
            }
            let mut got_text: Option<String> = None;
            for model in candidates {
                if let Ok(raw) = request_openrouter_once(
                    proxy_base.clone(),
                    proxy_token.clone(),
                    api_key.clone(),
                    model,
                    messages.clone(),
                )
                .await
                {
                    if let Some(clean) = sanitize_bbs_text(&raw) {
                        got_text = Some(clean);
                        break;
                    }
                }
            }

            let mut st = state_done.borrow_mut();
            st.bbs_ai_generating = false;

            let Some(text) = got_text else {
                // Silent backoff: never show ugly error popups or error posts for auto-BBS.
                st.bbs_auto_next_ms = schedule_next_auto_ms(&mut st.bbs_auto_rng, true);
                if is_manual {
                    st.set_status("今は混み合っています。少し待ってから再度お試しください", Color::DimWhite);
                }
                render(&st);
                return;
            };

            let board_name = BOARDS.get(board_idx).map(|(n, _)| *n).unwrap_or("雑談");
            let mut posted = false;
            match action {
                ActionKind::Reply(tid) => {
                    if let Some(t) = st.bbs.thread_mut(tid) {
                        let pid = t.add_post(persona.handle, text);
                        st.persist_bbs();
                        if st.bbs_thread_id == Some(tid) {
                            st.bbs_scroll = 0;
                        }
                        let note = format!("{} が「{board_name}」#{tid} に >>{pid}", persona.handle);
                        st.bbs_auto_last_note = note.clone();
                        st.set_status(note, Color::Green);
                        posted = true;
                    }
                }
                ActionKind::NewThread(b) => {
                    if let Some((title, body)) = parse_new_thread_response(&text) {
                        let tid = st.bbs.create_thread(b, title.clone(), persona.handle, body);
                        st.persist_bbs();
                        let note = format!(
                            "{} が「{board_name}」に新スレ「{}」(#{tid})",
                            persona.handle,
                            ellipsis_cols(&title, 20)
                        );
                        st.bbs_auto_last_note = note.clone();
                        st.set_status(note, Color::Green);
                        posted = true;
                    }
                }
            }

            if posted && !is_manual {
                st.bbs_auto_session_posts = st.bbs_auto_session_posts.saturating_add(1);
            }
            if st.bbs_burst_remaining > 0 {
                st.bbs_burst_remaining = st.bbs_burst_remaining.saturating_sub(1);
                if st.bbs_burst_remaining > 0 {
                    st.bbs_auto_next_ms = if posted { 350.0 } else { 1_500.0 };
                    let rem = st.bbs_burst_remaining;
                    if posted {
                        st.set_status(format!("F8 一括投稿中 [残り {rem} 件]"), Color::Yellow);
                    }
                } else {
                    st.bbs_auto_next_ms = schedule_next_auto_ms(&mut st.bbs_auto_rng, !posted);
                    if posted {
                        st.set_status("F8 一括投稿 (10件) が完了しました！", Color::Green);
                    }
                }
            } else {
                st.bbs_auto_next_ms = schedule_next_auto_ms(&mut st.bbs_auto_rng, !posted);
            }
            render(&st);
        });
    }

    fn commit_settings_edit(state: &Rc<RefCell<AppState>>) {
        let input: HtmlInputElement = get_el("term-input");
        let val = input.value();
        let mut st = state.borrow_mut();
        match st.edit_target {
            EditTarget::ProxyUrl => {
                st.proxy_url = val.trim().trim_end_matches('/').to_string();
                save_setting(PROXY_URL_STORAGE, &st.proxy_url);
                if st.proxy_url.is_empty() {
                    st.set_status("Proxy URL をクリアしました (直接APIキーモード)", Color::Green);
                } else {
                    st.set_status("Proxy URL を保存しました (ブラウザAPIキー不要)", Color::Green);
                }
            }
            EditTarget::ProxyToken => {
                st.proxy_token = val.trim().to_string();
                save_setting(PROXY_TOKEN_STORAGE, &st.proxy_token);
                if st.proxy_token.is_empty() {
                    st.set_status("Proxy Token をクリアしました", Color::Green);
                } else {
                    st.set_status("Proxy Token を保存しました", Color::Green);
                }
            }
            EditTarget::ApiKey => {
                st.api_key = val.trim().to_string();
                save_setting(KEY_STORAGE, &st.api_key);
                if st.api_key.is_empty() {
                    st.set_status("APIキーをブラウザから消去しました", Color::Green);
                } else {
                    st.set_status("APIキーをブラウザに保存しました", Color::Green);
                }
            }
            EditTarget::Search => {
                st.search_query = val;
                st.model_list_idx = 0;
                st.model_list_scroll = 0;
                let count = st.filtered_models().len();
                st.set_status(format!("検索フィルタ適用: {count}件一致"), Color::Green);
            }
            EditTarget::ModelId => {
                let m = val.trim();
                st.model = if m.is_empty() {
                    DEFAULT_MODEL_ID.to_string()
                } else {
                    m.to_string()
                };
                save_setting(MODEL_STORAGE, &st.model);
                let msg = format!("モデルを設定しました: {}", st.model);
                st.set_status(msg, Color::Green);
            }
            EditTarget::SystemPrompt => {
                st.system_prompt = val.trim().to_string();
                save_setting(SYSTEM_STORAGE, &st.system_prompt);
                st.set_status("システムプロンプトを保存しました", Color::Green);
            }
            EditTarget::None => {}
        }
        st.edit_target = EditTarget::None;
        input.set_value("");
        render(&st);
        blur_input();
    }

    fn activate_settings_field(state: &Rc<RefCell<AppState>>) {
        let field = SETTINGS_FIELDS[state.borrow().settings_idx];
        match field {
            SettingsField::ProxyUrl => {
                let val = {
                    let mut st = state.borrow_mut();
                    st.edit_target = EditTarget::ProxyUrl;
                    st.set_status("Cloudflare Workers の URL を入力して ENTER / ESC でキャンセル", Color::Yellow);
                    render(&st);
                    st.proxy_url.clone()
                };
                focus_input_with_value(&val);
            }
            SettingsField::ProxyToken => {
                let val = {
                    let mut st = state.borrow_mut();
                    st.edit_target = EditTarget::ProxyToken;
                    st.set_status("APP_ACCESS_TOKEN を入力して ENTER (任意) / ESC でキャンセル", Color::Yellow);
                    render(&st);
                    st.proxy_token.clone()
                };
                focus_input_with_value(&val);
            }
            SettingsField::ApiKey => {
                let val = {
                    let mut st = state.borrow_mut();
                    st.edit_target = EditTarget::ApiKey;
                    st.set_status("APIキーを入力して ENTER (空で消去) / ESC でキャンセル", Color::Yellow);
                    render(&st);
                    st.api_key.clone()
                };
                focus_input_with_value(&val);
            }
            SettingsField::FetchModels => {
                trigger_fetch_models(state);
            }
            SettingsField::Filter => {
                let mut st = state.borrow_mut();
                st.cycle_filter(true);
                let label = st.filter_label();
                let cnt = st.filtered_models().len();
                st.set_status(format!("フィルタ切替: {label} ({cnt}件)"), Color::Green);
                render(&st);
            }
            SettingsField::Search => {
                let val = {
                    let mut st = state.borrow_mut();
                    st.edit_target = EditTarget::Search;
                    st.set_status("検索語を入力して ENTER / ESC でキャンセル", Color::Yellow);
                    render(&st);
                    st.search_query.clone()
                };
                focus_input_with_value(&val);
            }
            SettingsField::ModelList => {
                let mut st = state.borrow_mut();
                if st.filtered_models().is_empty() {
                    st.set_status("モデル一覧が空です。「4. FETCH MODELS」を実行してください。", Color::Yellow);
                } else {
                    st.in_model_list = true;
                    st.set_status("モデル選択中: ↑↓/PgUp/PgDn で移動 / ENTERで決定 / ESCで戻る", Color::Cyan);
                }
                render(&st);
            }
            SettingsField::ModelId => {
                let val = {
                    let mut st = state.borrow_mut();
                    st.edit_target = EditTarget::ModelId;
                    st.set_status("モデルIDを入力して ENTER / ESC でキャンセル", Color::Yellow);
                    render(&st);
                    st.model.clone()
                };
                focus_input_with_value(&val);
            }
            SettingsField::SystemPrompt => {
                let val = {
                    let mut st = state.borrow_mut();
                    st.edit_target = EditTarget::SystemPrompt;
                    st.set_status("システムプロンプトを入力して ENTER / ESC でキャンセル", Color::Yellow);
                    render(&st);
                    st.system_prompt.clone()
                };
                focus_input_with_value(&val);
            }
            SettingsField::ClearChat => {
                clear_chat_history(state);
            }
        }
    }

    fn handle_global_keydown(state: &Rc<RefCell<AppState>>, ev: &KeyboardEvent) {
        if ev.is_composing() || ev.key_code() == 229 {
            return;
        }
        let key = ev.key();

        let (authenticated, screen, edit_target, in_model_list) = {
            let st = state.borrow();
            (st.authenticated, st.screen, st.edit_target, st.in_model_list)
        };

        // Block all navigation while unauthenticated on Login screen
        if !authenticated || screen == ScreenId::Login {
            if key == "Enter" {
                ev.prevent_default();
                trigger_login(state, None);
            } else if matches!(key.as_str(), "F1" | "F2" | "F3" | "F4" | "F5" | "Escape") {
                ev.prevent_default();
            }
            return;
        }

        // Function keys always navigate across screens
        match key.as_str() {
            "F1" => {
                ev.prevent_default();
                navigate_to(state, ScreenId::Help);
                return;
            }
            "F2" => {
                ev.prevent_default();
                navigate_to(state, ScreenId::Chat);
                return;
            }
            "F3" => {
                ev.prevent_default();
                navigate_to(state, ScreenId::Bbs);
                return;
            }
            "F4" => {
                ev.prevent_default();
                navigate_to(state, ScreenId::Settings);
                return;
            }
            "F5" => {
                ev.prevent_default();
                navigate_to(state, ScreenId::Games);
                return;
            }
            _ => {}
        }

        // Settings inline input editor
        if screen == ScreenId::Settings && edit_target != EditTarget::None {
            if key == "Enter" {
                ev.prevent_default();
                commit_settings_edit(state);
            } else if key == "Escape" {
                ev.prevent_default();
                let mut st = state.borrow_mut();
                st.edit_target = EditTarget::None;
                st.set_status("編集をキャンセルしました", Color::DimWhite);
                render(&st);
                blur_input();
            }
            return;
        }

        // Chat screen
        if screen == ScreenId::Chat {
            match key.as_str() {
                "Escape" => {
                    ev.prevent_default();
                    navigate_to(state, ScreenId::Menu);
                }
                "Enter" => {
                    if !ev.shift_key() {
                        ev.prevent_default();
                        trigger_send_chat(state);
                    }
                }
                "F6" => {
                    ev.prevent_default();
                    clear_chat_history(state);
                }
                "l" | "L" if ev.ctrl_key() => {
                    ev.prevent_default();
                    clear_chat_history(state);
                }
                "PageUp" => {
                    ev.prevent_default();
                    let mut st = state.borrow_mut();
                    st.chat_scroll = st.chat_scroll.saturating_add(10);
                    render(&st);
                }
                "PageDown" => {
                    ev.prevent_default();
                    let mut st = state.borrow_mut();
                    st.chat_scroll = st.chat_scroll.saturating_sub(10);
                    render(&st);
                }
                "ArrowUp" => {
                    ev.prevent_default();
                    let mut st = state.borrow_mut();
                    st.chat_scroll = st.chat_scroll.saturating_add(1);
                    render(&st);
                }
                "ArrowDown" => {
                    ev.prevent_default();
                    let mut st = state.borrow_mut();
                    st.chat_scroll = st.chat_scroll.saturating_sub(1);
                    render(&st);
                }
                _ => {}
            }
            return;
        }

        // Settings screen navigation
        if screen == ScreenId::Settings {
            if in_model_list {
                match key.as_str() {
                    "Escape" => {
                        ev.prevent_default();
                        let mut st = state.borrow_mut();
                        st.in_model_list = false;
                        st.set_status("モデル一覧から戻りました", Color::Green);
                        render(&st);
                    }
                    "ArrowUp" | "k" => {
                        ev.prevent_default();
                        let mut st = state.borrow_mut();
                        if st.model_list_idx > 0 {
                            st.model_list_idx -= 1;
                            if st.model_list_idx < st.model_list_scroll {
                                st.model_list_scroll = st.model_list_idx;
                            }
                        }
                        render(&st);
                    }
                    "ArrowDown" | "j" => {
                        ev.prevent_default();
                        let mut st = state.borrow_mut();
                        let len = st.filtered_models().len();
                        if st.model_list_idx + 1 < len {
                            st.model_list_idx += 1;
                            if st.model_list_idx >= st.model_list_scroll + 5 {
                                st.model_list_scroll = st.model_list_idx + 1 - 5;
                            }
                        }
                        render(&st);
                    }
                    "PageUp" => {
                        ev.prevent_default();
                        let mut st = state.borrow_mut();
                        st.model_list_idx = st.model_list_idx.saturating_sub(5);
                        st.model_list_scroll = st.model_list_scroll.saturating_sub(5);
                        render(&st);
                    }
                    "PageDown" => {
                        ev.prevent_default();
                        let mut st = state.borrow_mut();
                        let len = st.filtered_models().len();
                        if len > 0 {
                            st.model_list_idx = (st.model_list_idx + 5).min(len - 1);
                            if st.model_list_idx >= st.model_list_scroll + 5 {
                                st.model_list_scroll = st.model_list_idx + 1 - 5;
                            }
                        }
                        render(&st);
                    }
                    "Enter" => {
                        ev.prevent_default();
                        let mut st = state.borrow_mut();
                        let filtered = st.filtered_models();
                        if let Some(m) = filtered.get(st.model_list_idx) {
                            st.model = m.id.clone();
                            save_setting(MODEL_STORAGE, &st.model);
                            st.in_model_list = false;
                            let msg = format!("モデルを選択しました: {}", st.model);
                            st.set_status(msg, Color::Green);
                        }
                        render(&st);
                    }
                    _ => {}
                }
                return;
            }

            match key.as_str() {
                "Escape" => {
                    ev.prevent_default();
                    navigate_to(state, ScreenId::Menu);
                }
                "ArrowUp" | "k" => {
                    ev.prevent_default();
                    let mut st = state.borrow_mut();
                    st.settings_idx = if st.settings_idx == 0 {
                        SETTINGS_FIELDS.len() - 1
                    } else {
                        st.settings_idx - 1
                    };
                    render(&st);
                }
                "ArrowDown" | "j" | "Tab" => {
                    ev.prevent_default();
                    let mut st = state.borrow_mut();
                    if key == "Tab" && ev.shift_key() {
                        st.settings_idx = if st.settings_idx == 0 {
                            SETTINGS_FIELDS.len() - 1
                        } else {
                            st.settings_idx - 1
                        };
                    } else {
                        st.settings_idx = (st.settings_idx + 1) % SETTINGS_FIELDS.len();
                    }
                    render(&st);
                }
                "ArrowLeft" if SETTINGS_FIELDS[state.borrow().settings_idx] == SettingsField::Filter => {
                    ev.prevent_default();
                    let mut st = state.borrow_mut();
                    st.cycle_filter(false);
                    render(&st);
                }
                "ArrowRight" if SETTINGS_FIELDS[state.borrow().settings_idx] == SettingsField::Filter => {
                    ev.prevent_default();
                    let mut st = state.borrow_mut();
                    st.cycle_filter(true);
                    render(&st);
                }
                "Enter" => {
                    ev.prevent_default();
                    activate_settings_field(state);
                }
                _ => {}
            }
            return;
        }

        // Main menu screen
        if screen == ScreenId::Menu {
            let menu_total = MENU_ITEMS.len() + 3; // +5. TASK-98, +6. CAL-98, +0. HELP
            match key.as_str() {
                "ArrowUp" | "k" => {
                    ev.prevent_default();
                    let mut st = state.borrow_mut();
                    st.menu_idx = if st.menu_idx == 0 {
                        menu_total - 1
                    } else {
                        st.menu_idx - 1
                    };
                    render(&st);
                }
                "ArrowDown" | "j" | "Tab" => {
                    ev.prevent_default();
                    let mut st = state.borrow_mut();
                    if key == "Tab" && ev.shift_key() {
                        st.menu_idx = if st.menu_idx == 0 {
                            menu_total - 1
                        } else {
                            st.menu_idx - 1
                        };
                    } else {
                        st.menu_idx = (st.menu_idx + 1) % menu_total;
                    }
                    render(&st);
                }
                "Enter" => {
                    ev.prevent_default();
                    let idx = state.borrow().menu_idx;
                    if let Some((_, _, target)) = MENU_ITEMS.get(idx) {
                        navigate_to(state, *target);
                    } else if idx == MENU_ITEMS.len() {
                        let _ = js_sys::eval("window.location.href='./tasks/'");
                    } else if idx == MENU_ITEMS.len() + 1 {
                        let _ = js_sys::eval("window.location.href='./calendar/'");
                    } else {
                        navigate_to(state, ScreenId::Help);
                    }
                }
                "1" | "2" | "3" | "4" => {
                    if let Ok(n) = key.parse::<usize>()
                        && let Some((_, _, target)) = MENU_ITEMS.get(n - 1)
                    {
                        ev.prevent_default();
                        state.borrow_mut().menu_idx = n - 1;
                        navigate_to(state, *target);
                    }
                }
                "5" => {
                    ev.prevent_default();
                    state.borrow_mut().menu_idx = MENU_ITEMS.len();
                    let _ = js_sys::eval("window.location.href='./tasks/'");
                }
                "6" => {
                    ev.prevent_default();
                    state.borrow_mut().menu_idx = MENU_ITEMS.len() + 1;
                    let _ = js_sys::eval("window.location.href='./calendar/'");
                }
                "0" | "9" => {
                    ev.prevent_default();
                    state.borrow_mut().menu_idx = MENU_ITEMS.len() + 2;
                    navigate_to(state, ScreenId::Help);
                }
                _ => {}
            }
            return;
        }

        // BBS screen (Phase 2)
        if screen == ScreenId::Bbs {
            let (view, input_mode) = {
                let st = state.borrow();
                (st.bbs_view, st.bbs_input_mode)
            };

            if input_mode != BbsInputMode::None {
                if key == "Enter" {
                    ev.prevent_default();
                    commit_bbs_input(state);
                } else if key == "Escape" {
                    ev.prevent_default();
                    let mut st = state.borrow_mut();
                    st.bbs_input_mode = BbsInputMode::None;
                    st.set_status("入力をキャンセルしました", Color::DimWhite);
                    render(&st);
                    blur_input();
                }
                return;
            }

            if key == "F6" {
                ev.prevent_default();
                toggle_bbs_auto(state);
                return;
            }
            if key == "F7" {
                ev.prevent_default();
                let bias_tid = state.borrow().bbs_thread_id;
                let in_posts = view == BbsView::Posts;
                trigger_bbs_persona_action(state, if in_posts { bias_tid } else { None }, true);
                return;
            }
            if key == "F8" {
                ev.prevent_default();
                let (should_fire_now, bias_tid) = {
                    let mut st = state.borrow_mut();
                    st.bbs_burst_remaining = (st.bbs_burst_remaining + 10).min(30);
                    let rem = st.bbs_burst_remaining;
                    st.set_status(format!("F8 一括投稿スタート！ (残り {rem} 件 / 無料モデル自動切替)"), Color::Yellow);
                    render(&st);
                    let busy = st.bbs_ai_generating;
                    let tid = if view == BbsView::Posts { st.bbs_thread_id } else { None };
                    (!busy, tid)
                };
                if should_fire_now {
                    trigger_bbs_persona_action(state, bias_tid, true);
                }
                return;
            }
            if key == "h" || key == "H" {
                ev.prevent_default();
                let current_handle = {
                    let mut st = state.borrow_mut();
                    st.bbs_input_mode = BbsInputMode::SetHandle;
                    st.set_status("ハンドル名を入力して ENTER で保存 / ESC で取消", Color::Yellow);
                    render(&st);
                    st.bbs_handle.clone()
                };
                focus_input_with_value(&current_handle);
                return;
            }

            match view {
                BbsView::Boards => match key.as_str() {
                    "Escape" => {
                        ev.prevent_default();
                        navigate_to(state, ScreenId::Menu);
                    }
                    "ArrowUp" | "k" => {
                        ev.prevent_default();
                        let mut st = state.borrow_mut();
                        st.bbs_board_idx = if st.bbs_board_idx == 0 {
                            BOARDS.len() - 1
                        } else {
                            st.bbs_board_idx - 1
                        };
                        render(&st);
                    }
                    "ArrowDown" | "j" | "Tab" => {
                        ev.prevent_default();
                        let mut st = state.borrow_mut();
                        st.bbs_board_idx = (st.bbs_board_idx + 1) % BOARDS.len();
                        render(&st);
                    }
                    "1" | "2" | "3" => {
                        if let Ok(n) = key.parse::<usize>()
                            && n >= 1
                            && n <= BOARDS.len()
                        {
                            ev.prevent_default();
                            let mut st = state.borrow_mut();
                            st.bbs_board_idx = n - 1;
                            st.bbs_thread_idx = 0;
                            st.bbs_view = BbsView::Threads;
                            st.set_status("BBS | ENTER:スレッドを開く / N:新規スレ / ESC:ボード一覧", Color::Green);
                            render(&st);
                        }
                    }
                    "Enter" => {
                        ev.prevent_default();
                        let mut st = state.borrow_mut();
                        st.bbs_thread_idx = 0;
                        st.bbs_view = BbsView::Threads;
                        st.set_status("BBS | ENTER:スレッドを開く / N:新規スレ / ESC:ボード一覧", Color::Green);
                        render(&st);
                    }
                    _ => {}
                },
                BbsView::Threads => match key.as_str() {
                    "Escape" => {
                        ev.prevent_default();
                        let mut st = state.borrow_mut();
                        st.bbs_view = BbsView::Boards;
                        st.set_status("BBS | ↑↓/1-3/ENTER でボード選択", Color::Green);
                        render(&st);
                    }
                    "ArrowUp" | "k" => {
                        ev.prevent_default();
                        let mut st = state.borrow_mut();
                        let len = st.bbs.threads_in_board(st.bbs_board_idx).len();
                        if len > 0 {
                            st.bbs_thread_idx = if st.bbs_thread_idx == 0 {
                                len - 1
                            } else {
                                st.bbs_thread_idx - 1
                            };
                        }
                        render(&st);
                    }
                    "ArrowDown" | "j" | "Tab" => {
                        ev.prevent_default();
                        let mut st = state.borrow_mut();
                        let len = st.bbs.threads_in_board(st.bbs_board_idx).len();
                        if len > 0 {
                            st.bbs_thread_idx = (st.bbs_thread_idx + 1) % len;
                        }
                        render(&st);
                    }
                    "Enter" => {
                        ev.prevent_default();
                        let mut st = state.borrow_mut();
                        let tid = st
                            .bbs
                            .threads_in_board(st.bbs_board_idx)
                            .get(st.bbs_thread_idx)
                            .map(|t| t.id);
                        if let Some(id) = tid {
                            st.bbs_thread_id = Some(id);
                            st.bbs_scroll = 0;
                            st.bbs_view = BbsView::Posts;
                            st.set_status("BBS | R/ENTER:レス投稿 / F6:AI住人レス / ESC:戻る", Color::Green);
                        }
                        render(&st);
                    }
                    "n" | "N" => {
                        ev.prevent_default();
                        {
                            let mut st = state.borrow_mut();
                            st.bbs_input_mode = BbsInputMode::NewThreadTitle;
                            st.set_status("新規スレッドタイトルを入力して ENTER / ESC で取消", Color::Yellow);
                            render(&st);
                        }
                        focus_input_with_value("");
                    }
                    "d" | "D" => {
                        ev.prevent_default();
                        let mut st = state.borrow_mut();
                        let tid = st
                            .bbs
                            .threads_in_board(st.bbs_board_idx)
                            .get(st.bbs_thread_idx)
                            .map(|t| t.id);
                        if let Some(id) = tid {
                            st.bbs.delete_thread(id);
                            st.persist_bbs();
                            let new_len = st.bbs.threads_in_board(st.bbs_board_idx).len();
                            if new_len == 0 {
                                st.bbs_thread_idx = 0;
                            } else if st.bbs_thread_idx >= new_len {
                                st.bbs_thread_idx = new_len - 1;
                            }
                            st.set_status(format!("スレッド #{id} を削除しました"), Color::Yellow);
                        }
                        render(&st);
                    }
                    _ => {}
                },
                BbsView::Posts => {
                    let max_scroll_for = |st: &AppState| -> usize {
                        let Some(t) = st.bbs_thread_id.and_then(|id| st.bbs.thread(id)) else {
                            return 0;
                        };
                        let total_lines: usize = t
                            .posts
                            .iter()
                            .map(|p| 2 + wrap_text(&p.body, 73).len())
                            .sum();
                        total_lines.saturating_sub(17)
                    };
                    match key.as_str() {
                    "Escape" => {
                        ev.prevent_default();
                        let mut st = state.borrow_mut();
                        st.bbs_view = BbsView::Threads;
                        st.set_status("BBS | ENTER:スレッドを開く / N:新規スレ / D:削除", Color::Green);
                        render(&st);
                    }
                    "ArrowUp" | "k" => {
                        ev.prevent_default();
                        let mut st = state.borrow_mut();
                        let max_s = max_scroll_for(&st);
                        st.bbs_scroll = st.bbs_scroll.min(max_s).saturating_add(1).min(max_s);
                        render(&st);
                    }
                    "ArrowDown" | "j" => {
                        ev.prevent_default();
                        let mut st = state.borrow_mut();
                        let max_s = max_scroll_for(&st);
                        st.bbs_scroll = st.bbs_scroll.min(max_s).saturating_sub(1);
                        render(&st);
                    }
                    "PageUp" => {
                        ev.prevent_default();
                        let mut st = state.borrow_mut();
                        let max_s = max_scroll_for(&st);
                        st.bbs_scroll = st.bbs_scroll.min(max_s).saturating_add(10).min(max_s);
                        render(&st);
                    }
                    "PageDown" => {
                        ev.prevent_default();
                        let mut st = state.borrow_mut();
                        let max_s = max_scroll_for(&st);
                        st.bbs_scroll = st.bbs_scroll.min(max_s).saturating_sub(10);
                        render(&st);
                    }
                    "Home" => {
                        ev.prevent_default();
                        let mut st = state.borrow_mut();
                        st.bbs_scroll = max_scroll_for(&st);
                        render(&st);
                    }
                    "End" => {
                        ev.prevent_default();
                        let mut st = state.borrow_mut();
                        st.bbs_scroll = 0;
                        render(&st);
                    }
                    "r" | "R" | "Enter" => {
                        ev.prevent_default();
                        {
                            let mut st = state.borrow_mut();
                            st.bbs_input_mode = BbsInputMode::Reply;
                            st.set_status("レス本文を入力して ENTER / ESC で取消", Color::Yellow);
                            render(&st);
                        }
                        focus_input_with_value("");
                    }
                    _ => {}
                }
                },
            }
            return;
        }

        // Games screen (Ver.1 CLASSIC ROGUE, Ver.2 ROGUE-98 NEO, Ver.3 ACTION-98)
        if screen == ScreenId::Games {
            let mode = state.borrow().game_mode;
            match mode {
                GameMode::Menu => match key.as_str() {
                    "Escape" => {
                        ev.prevent_default();
                        navigate_to(state, ScreenId::Menu);
                    }
                    "ArrowUp" | "k" => {
                        ev.prevent_default();
                        let mut st = state.borrow_mut();
                        st.game_menu_idx = if st.game_menu_idx == 0 { 6 } else { st.game_menu_idx - 1 };
                        render(&st);
                    }
                    "ArrowDown" | "j" | "Tab" => {
                        ev.prevent_default();
                        let mut st = state.borrow_mut();
                        st.game_menu_idx = (st.game_menu_idx + 1) % 7;
                        render(&st);
                    }
                    "1" => {
                        ev.prevent_default();
                        let mut st = state.borrow_mut();
                        st.game_menu_idx = 0;
                        st.game_mode = GameMode::ClassicRogue;
                        st.set_status("CLASSIC ROGUE | hjkl/矢印:移動  >:階段  q:薬  r:巻物  e:食料", Color::Green);
                        render(&st);
                    }
                    "2" => {
                        ev.prevent_default();
                        let mut st = state.borrow_mut();
                        st.game_menu_idx = 1;
                        st.game_mode = GameMode::RogueNeo;
                        st.set_status("ROGUE-98 NEO | 矢印/hjkl:移動  1/2/3:スキル  q:薬  >:階段", Color::Green);
                        render(&st);
                    }
                    "3" => {
                        ev.prevent_default();
                        let mut st = state.borrow_mut();
                        st.game_menu_idx = 2;
                        st.game_mode = GameMode::Action98;
                        st.set_status("ACTION-98 | WASD/矢印:移動  Space/Z:斬撃  Shift/X:回避  C:魔法", Color::Green);
                        render(&st);
                    }
                    "4" => {
                        ev.prevent_default();
                        let mut st = state.borrow_mut();
                        st.game_menu_idx = 3;
                        st.game_mode = GameMode::Exile98;
                        st.set_status("EXILE-98 | WASD:移動 ZCVF:技能 X:回避 1-3:瓶 E:拾う/施設 I:装備 K:ジェム P:樹 M:転送", Color::Yellow);
                        render(&st);
                    }
                    "5" => {
                        ev.prevent_default();
                        let mut st = state.borrow_mut();
                        st.game_menu_idx = 4;
                        st.game_mode = GameMode::Sudoku98;
                        st.set_status("SUDOKU-98 | 矢印/hjkl:移動  1-9:入力  0/BS:消去  M:メモ  H:ヒント  D:難易度  N:新規", Color::Green);
                        render(&st);
                    }
                    "6" => {
                        ev.prevent_default();
                        let mut st = state.borrow_mut();
                        st.game_menu_idx = 5;
                        st.game_mode = GameMode::Wiz98;
                        st.set_status("WIZ-98 | ↑W:前進 ←→AD:旋回 ↓S:反転 T:街 C:休憩 >:階段 戦闘1-6 罠1-3", Color::Cyan);
                        render(&st);
                    }
                    "7" => {
                        ev.prevent_default();
                        state.borrow_mut().game_menu_idx = 6;
                        let _ = js_sys::eval("window.location.href='./guild/'");
                    }
                    "Enter" => {
                        ev.prevent_default();
                        let mut st = state.borrow_mut();
                        match st.game_menu_idx {
                            0 => {
                                st.game_mode = GameMode::ClassicRogue;
                                st.set_status("CLASSIC ROGUE | hjkl/矢印:移動  >:階段  q:薬  r:巻物  e:食料", Color::Green);
                            }
                            1 => {
                                st.game_mode = GameMode::RogueNeo;
                                st.set_status("ROGUE-98 NEO | 矢印/hjkl:移動  1/2/3:スキル  q:薬  >:階段", Color::Green);
                            }
                            2 => {
                                st.game_mode = GameMode::Action98;
                                st.set_status("ACTION-98 | WASD/矢印:移動  Space/Z:斬撃  Shift/X:回避  C:魔法", Color::Green);
                            }
                            3 => {
                                st.game_mode = GameMode::Exile98;
                                st.set_status("EXILE-98 | WASD:移動 ZCVF:技能 X:回避 1-3:瓶 E:拾う/施設 I:装備 K:ジェム P:樹 M:転送", Color::Yellow);
                            }
                            4 => {
                                st.game_mode = GameMode::Sudoku98;
                                st.set_status("SUDOKU-98 | 矢印/hjkl:移動  1-9:入力  0/BS:消去  M:メモ  H:ヒント  D:難易度  N:新規", Color::Green);
                            }
                            5 => {
                                st.game_mode = GameMode::Wiz98;
                                st.set_status("WIZ-98 | ↑W:前進 ←→AD:旋回 ↓S:反転 T:街 C:休憩 >:階段 戦闘1-6 罠1-3", Color::Cyan);
                            }
                            _ => {
                                let _ = js_sys::eval("window.location.href='./guild/'");
                                return;
                            }
                        }
                        render(&st);
                    }
                    _ => {}
                },
                GameMode::ClassicRogue => {
                    let mut st = state.borrow_mut();
                    match key.as_str() {
                        "Escape" => {
                            ev.prevent_default();
                            st.game_mode = GameMode::Menu;
                            st.set_status("GAMES | ↑↓/1-6/ENTER で選択 / ESCでメニュー", Color::Green);
                        }
                        "ArrowUp" | "k" => {
                            ev.prevent_default();
                            st.classic_rogue.try_move(0, -1);
                        }
                        "ArrowDown" | "j" => {
                            ev.prevent_default();
                            st.classic_rogue.try_move(0, 1);
                        }
                        "ArrowLeft" | "h" => {
                            ev.prevent_default();
                            st.classic_rogue.try_move(-1, 0);
                        }
                        "ArrowRight" | "l" => {
                            ev.prevent_default();
                            st.classic_rogue.try_move(1, 0);
                        }
                        ">" | "." => {
                            ev.prevent_default();
                            st.classic_rogue.descend();
                        }
                        "q" | "Q" => {
                            ev.prevent_default();
                            st.classic_rogue.use_potion();
                        }
                        "r" => {
                            ev.prevent_default();
                            st.classic_rogue.use_scroll();
                        }
                        "e" | "E" => {
                            ev.prevent_default();
                            st.classic_rogue.eat_food();
                        }
                        "R" => {
                            ev.prevent_default();
                            st.classic_rogue.restart(js_sys::Date::now() as u32);
                        }
                        _ => return,
                    }
                    render(&st);
                }
                GameMode::RogueNeo => {
                    let mut st = state.borrow_mut();
                    match key.as_str() {
                        "Escape" => {
                            ev.prevent_default();
                            st.game_mode = GameMode::Menu;
                            st.set_status("GAMES | ↑↓/1-6/ENTER で選択 / ESCでメニュー", Color::Green);
                        }
                        "ArrowUp" | "k" | "w" | "W" => {
                            ev.prevent_default();
                            st.rogue_neo.try_move(0, -1);
                        }
                        "ArrowDown" | "j" | "s" | "S" => {
                            ev.prevent_default();
                            st.rogue_neo.try_move(0, 1);
                        }
                        "ArrowLeft" | "h" | "a" | "A" => {
                            ev.prevent_default();
                            st.rogue_neo.try_move(-1, 0);
                        }
                        "ArrowRight" | "l" | "d" | "D" => {
                            ev.prevent_default();
                            st.rogue_neo.try_move(1, 0);
                        }
                        "1" => {
                            ev.prevent_default();
                            if st.rogue_neo.pending_perks.is_some() {
                                st.rogue_neo.choose_perk(0);
                            } else {
                                st.rogue_neo.skill_spin();
                            }
                        }
                        "2" => {
                            ev.prevent_default();
                            if st.rogue_neo.pending_perks.is_some() {
                                st.rogue_neo.choose_perk(1);
                            } else {
                                st.rogue_neo.skill_frost();
                            }
                        }
                        "3" => {
                            ev.prevent_default();
                            if st.rogue_neo.pending_perks.is_some() {
                                st.rogue_neo.choose_perk(2);
                            } else {
                                st.rogue_neo.skill_blink();
                            }
                        }
                        "q" | "Q" => {
                            ev.prevent_default();
                            st.rogue_neo.use_potion();
                        }
                        ">" | "." | "Enter" => {
                            ev.prevent_default();
                            st.rogue_neo.descend();
                        }
                        "r" | "R" => {
                            ev.prevent_default();
                            st.rogue_neo.restart(js_sys::Date::now() as u32);
                        }
                        _ => return,
                    }
                    save_setting(ROGUE_NEO_BEST_STORAGE, &st.rogue_neo.best_floor.to_string());
                    render(&st);
                }
                GameMode::Action98 => {
                    let mut st = state.borrow_mut();
                    match key.as_str() {
                        "Escape" => {
                            ev.prevent_default();
                            st.action_98.input = Default::default();
                            st.game_mode = GameMode::Menu;
                            st.set_status("GAMES | ↑↓/1-6/ENTER で選択 / ESCでメニュー", Color::Green);
                            render(&st);
                            return;
                        }
                        "ArrowUp" | "w" | "W" => { ev.prevent_default(); st.action_98.input.up = true; }
                        "ArrowDown" | "s" | "S" => { ev.prevent_default(); st.action_98.input.down = true; }
                        "ArrowLeft" | "a" | "A" => { ev.prevent_default(); st.action_98.input.left = true; }
                        "ArrowRight" | "d" | "D" => { ev.prevent_default(); st.action_98.input.right = true; }
                        " " | "z" | "Z" => { ev.prevent_default(); st.action_98.trigger_slash(); }
                        "Shift" | "x" | "X" => { ev.prevent_default(); st.action_98.trigger_dash(); }
                        "c" | "C" => { ev.prevent_default(); st.action_98.trigger_fireball(); }
                        "1" => { ev.prevent_default(); st.action_98.choose_upgrade(0); }
                        "2" => { ev.prevent_default(); st.action_98.choose_upgrade(1); }
                        "3" => { ev.prevent_default(); st.action_98.choose_upgrade(2); }
                        "r" | "R" => {
                            ev.prevent_default();
                            st.action_98.restart(js_sys::Date::now() as u32);
                        }
                        _ => {}
                    }
                    save_setting(ACTION_98_BEST_STORAGE, &st.action_98.best_wave.to_string());
                    draw_canvas(&st);
                }
                GameMode::Exile98 => {
                    let mut st = state.borrow_mut();
                    match key.as_str() {
                        "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight" | " " | "Tab" | "Shift" | "Backspace" => {
                            ev.prevent_default();
                        }
                        _ => {}
                    }
                    let exit = st.exile_98.handle_key(&key);
                    if exit {
                        st.exile_98.input = Default::default();
                        st.game_mode = GameMode::Menu;
                        st.set_status("GAMES | ↑↓/1-6/ENTER で選択 / ESCでメニュー", Color::Green);
                        render(&st);
                        return;
                    }
                    if st.exile_98.save_dirty {
                        st.exile_98.save_dirty = false;
                        save_setting(EXILE_SAVE_KEY, &st.exile_98.export_save_json());
                    }
                    save_setting(EXILE_98_BEST_STORAGE, &st.exile_98.best_wave.to_string());
                    draw_canvas(&st);
                }
                GameMode::Sudoku98 => {
                    let mut st = state.borrow_mut();
                    match key.as_str() {
                        "Escape" => {
                            ev.prevent_default();
                            st.game_mode = GameMode::Menu;
                            st.set_status("GAMES | ↑↓/1-6/ENTER で選択 / ESCでメニュー", Color::Green);
                            render(&st);
                            return;
                        }
                        "ArrowUp" | "w" | "W" | "k" | "K" => { ev.prevent_default(); st.sudoku_98.move_cursor(-1, 0); }
                        "ArrowDown" | "s" | "S" | "j" | "J" => { ev.prevent_default(); st.sudoku_98.move_cursor(1, 0); }
                        "ArrowLeft" | "a" | "A" => { ev.prevent_default(); st.sudoku_98.move_cursor(0, -1); }
                        "ArrowRight" | "l" | "L" => { ev.prevent_default(); st.sudoku_98.move_cursor(0, 1); }
                        "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => {
                            if let Ok(d) = key.parse::<u8>() {
                                ev.prevent_default();
                                st.sudoku_98.input_digit(d);
                            }
                        }
                        "0" | "Backspace" | "Delete" | " " => {
                            ev.prevent_default();
                            st.sudoku_98.clear_cell();
                        }
                        "m" | "M" => { ev.prevent_default(); st.sudoku_98.toggle_memo(); }
                        "h" | "H" => { ev.prevent_default(); st.sudoku_98.use_hint(); }
                        "d" | "D" => { ev.prevent_default(); st.sudoku_98.cycle_difficulty(); }
                        "n" | "N" => { ev.prevent_default(); st.sudoku_98.generate(); }
                        _ => return,
                    }
                    save_setting(SUDOKU_98_SOLVED_STORAGE, &st.sudoku_98.solved_count.to_string());
                    render(&st);
                }
                GameMode::Wiz98 => {
                    let mut st = state.borrow_mut();
                    if key == "v" || key == "V" {
                        ev.prevent_default();
                        st.wiz_98.toggle_style();
                        save_setting(WIZ_SAVE_KEY, &st.wiz_98.to_save_json());
                        draw_canvas(&st);
                        return;
                    }
                    let wv = st.wiz_98.view;
                    match wv {
                        WizView::Town => match key.as_str() {
                            "Escape" => {
                                ev.prevent_default();
                                save_setting(WIZ_SAVE_KEY, &st.wiz_98.to_save_json());
                                st.game_mode = GameMode::Menu;
                                st.set_status("GAMES | ↑↓/1-6/ENTER で選択 / ESCでメニュー", Color::Green);
                                render(&st);
                                return;
                            }
                            "1" | "Enter" => { ev.prevent_default(); st.wiz_98.open_maze(); }
                            "2" => { ev.prevent_default(); st.wiz_98.view = WizView::Training; }
                            "3" => { ev.prevent_default(); st.wiz_98.view = WizView::Boltac; }
                            "4" => { ev.prevent_default(); st.wiz_98.view = WizView::Temple; }
                            "5" => { ev.prevent_default(); st.wiz_98.view = WizView::Inn; }
                            _ => return,
                        },
                        WizView::Training => match key.as_str() {
                            "Escape" | "0" => { ev.prevent_default(); st.wiz_98.view = WizView::Town; }
                            "n" | "N" => { ev.prevent_default(); st.wiz_98.open_creator(); }
                            "m" | "M" => { ev.prevent_default(); st.wiz_98.open_roster(); }
                            "p" | "P" => { ev.prevent_default(); st.wiz_98.add_default_party(); }
                            "1" => { ev.prevent_default(); st.wiz_98.train_member(0); }
                            "2" => { ev.prevent_default(); st.wiz_98.train_member(1); }
                            "3" => { ev.prevent_default(); st.wiz_98.train_member(2); }
                            "4" => { ev.prevent_default(); st.wiz_98.train_member(3); }
                            "q" | "Q" => { ev.prevent_default(); st.wiz_98.change_class(0); }
                            "w" | "W" => { ev.prevent_default(); st.wiz_98.change_class(1); }
                            "e" | "E" => { ev.prevent_default(); st.wiz_98.change_class(2); }
                            "r" | "R" => { ev.prevent_default(); st.wiz_98.change_class(3); }
                            _ => return,
                        },
                        WizView::CreateChar => match key.as_str() {
                            "Escape" | "0" => { ev.prevent_default(); st.wiz_98.view = WizView::Training; }
                            "ArrowUp" | "w" | "W" | "k" | "K" => { ev.prevent_default(); st.wiz_98.creator_move_stat(-1); }
                            "ArrowDown" | "s" | "S" | "j" | "J" => { ev.prevent_default(); st.wiz_98.creator_move_stat(1); }
                            "ArrowLeft" | "a" | "A" | "-" => {
                                ev.prevent_default();
                                let idx = st.wiz_98.creator.stat_cursor;
                                st.wiz_98.creator_adjust_stat(idx, -1);
                            }
                            "ArrowRight" | "d" | "D" | "+" | "=" => {
                                ev.prevent_default();
                                let idx = st.wiz_98.creator.stat_cursor;
                                st.wiz_98.creator_adjust_stat(idx, 1);
                            }
                            "1" | "2" | "3" | "4" | "5" | "6" => {
                                ev.prevent_default();
                                if let Ok(n) = key.parse::<usize>() {
                                    st.wiz_98.creator_adjust_stat(n - 1, 1);
                                }
                            }
                            "r" | "R" => { ev.prevent_default(); st.wiz_98.creator_reroll(); }
                            "g" | "G" => { ev.prevent_default(); st.wiz_98.creator_cycle_race(true); }
                            "l" | "L" => { ev.prevent_default(); st.wiz_98.creator_cycle_align(); }
                            "n" | "N" => { ev.prevent_default(); st.wiz_98.creator_cycle_name(1); }
                            "p" | "P" => { ev.prevent_default(); st.wiz_98.creator_cycle_name(-1); }
                            "Tab" | "q" | "Q" | "e" | "E" => { ev.prevent_default(); st.wiz_98.creator_cycle_job(); }
                            "Enter" | "c" | "C" => { ev.prevent_default(); st.wiz_98.creator_finish(); }
                            _ => return,
                        },
                        WizView::Roster => match key.as_str() {
                            "Escape" | "0" => { ev.prevent_default(); st.wiz_98.view = WizView::Training; }
                            "ArrowUp" | "w" | "W" | "k" | "K" => { ev.prevent_default(); st.wiz_98.roster_move(-1); }
                            "ArrowDown" | "s" | "S" | "j" | "J" => { ev.prevent_default(); st.wiz_98.roster_move(1); }
                            "1" => { ev.prevent_default(); st.wiz_98.roster_swap_into_slot(0); }
                            "2" => { ev.prevent_default(); st.wiz_98.roster_swap_into_slot(1); }
                            "3" => { ev.prevent_default(); st.wiz_98.roster_swap_into_slot(2); }
                            "4" => { ev.prevent_default(); st.wiz_98.roster_swap_into_slot(3); }
                            "n" | "N" => { ev.prevent_default(); st.wiz_98.open_creator(); }
                            "x" | "X" | "Delete" | "Backspace" => { ev.prevent_default(); st.wiz_98.roster_delete(); }
                            _ => return,
                        },
                        WizView::Boltac => match key.as_str() {
                            "Escape" | "0" => { ev.prevent_default(); st.wiz_98.view = WizView::Town; }
                            "1" => { ev.prevent_default(); st.wiz_98.buy_boltac(0); }
                            "2" => { ev.prevent_default(); st.wiz_98.buy_boltac(1); }
                            "3" => { ev.prevent_default(); st.wiz_98.buy_boltac(2); }
                            "4" => { ev.prevent_default(); st.wiz_98.buy_boltac(3); }
                            "5" => { ev.prevent_default(); st.wiz_98.buy_boltac(4); }
                            "6" => { ev.prevent_default(); st.wiz_98.identify_next_item(); }
                            "7" => { ev.prevent_default(); st.wiz_98.sell_bag_extras(); }
                            "8" => { ev.prevent_default(); st.wiz_98.buy_boltac(5); }
                            _ => return,
                        },
                        WizView::Temple => match key.as_str() {
                            "Escape" | "0" => { ev.prevent_default(); st.wiz_98.view = WizView::Town; }
                            "1" => { ev.prevent_default(); st.wiz_98.temple_resurrect(); }
                            "2" => { ev.prevent_default(); st.wiz_98.temple_cure(); }
                            "3" => { ev.prevent_default(); st.wiz_98.temple_bless(); }
                            _ => return,
                        },
                        WizView::Inn => match key.as_str() {
                            "Escape" | "0" => { ev.prevent_default(); st.wiz_98.view = WizView::Town; }
                            "1" => { ev.prevent_default(); st.wiz_98.stay_inn_tier(0); }
                            "2" | "Enter" => { ev.prevent_default(); st.wiz_98.stay_inn_tier(1); }
                            "3" => { ev.prevent_default(); st.wiz_98.stay_inn_tier(2); }
                            _ => return,
                        },
                        WizView::Maze => {
                            if st.wiz_98.pending_trap.is_some() {
                                match key.as_str() {
                                    "1" => { ev.prevent_default(); st.wiz_98.chest_disarm(); }
                                    "2" => { ev.prevent_default(); st.wiz_98.chest_force_open(); }
                                    "3" | "Escape" => { ev.prevent_default(); st.wiz_98.chest_leave(); }
                                    _ => return,
                                }
                            } else if !st.wiz_98.enemies.is_empty() {
                                match key.as_str() {
                                    "1" => { ev.prevent_default(); st.wiz_98.cmd_attack(); }
                                    "2" => { ev.prevent_default(); st.wiz_98.cmd_fire(); }
                                    "3" => { ev.prevent_default(); st.wiz_98.cmd_lightning(); }
                                    "4" => { ev.prevent_default(); st.wiz_98.cmd_heal(); }
                                    "5" => { ev.prevent_default(); st.wiz_98.cmd_cure(); }
                                    "6" => { ev.prevent_default(); st.wiz_98.cmd_run(); }
                                    "7" => { ev.prevent_default(); st.wiz_98.cmd_sleep(); }
                                    "8" => { ev.prevent_default(); st.wiz_98.cmd_guard(); }
                                    "Tab" => { ev.prevent_default(); st.wiz_98.cycle_target(); }
                                    "p" | "P" => { ev.prevent_default(); st.wiz_98.use_potion(); }
                                    _ => return,
                                }
                            } else {
                                match key.as_str() {
                                    "Escape" => {
                                        ev.prevent_default();
                                        save_setting(WIZ_SAVE_KEY, &st.wiz_98.to_save_json());
                                        st.game_mode = GameMode::Menu;
                                        st.set_status("GAMES | ↑↓/1-6/ENTER で選択 / ESCでメニュー", Color::Green);
                                        render(&st);
                                        return;
                                    }
                                    "t" | "T" => { ev.prevent_default(); st.wiz_98.enter_town(); }
                                    "q" | "Q" => { ev.prevent_default(); st.wiz_98.use_return_scroll(); }
                                    "l" | "L" => { ev.prevent_default(); st.wiz_98.cast_loktofeit(); }
                                    "<" | "," | "u" | "U" => { ev.prevent_default(); st.wiz_98.try_ascend(); }
                                    "p" | "P" => { ev.prevent_default(); st.wiz_98.use_potion(); }
                                    "ArrowUp" | "w" | "W" => { ev.prevent_default(); st.wiz_98.step_forward(); }
                                    "ArrowDown" | "s" | "S" => { ev.prevent_default(); st.wiz_98.turn_around(); }
                                    "ArrowLeft" | "a" | "A" => { ev.prevent_default(); st.wiz_98.turn_left(); }
                                    "ArrowRight" | "d" | "D" => { ev.prevent_default(); st.wiz_98.turn_right(); }
                                    ">" | "." | "Enter" => { ev.prevent_default(); st.wiz_98.try_descend(); }
                                    "c" | "C" => { ev.prevent_default(); st.wiz_98.camp_rest(); }
                                    "r" | "R" => {
                                        ev.prevent_default();
                                        st.wiz_98.restart(js_sys::Date::now() as u32);
                                    }
                                    _ => return,
                                }
                            }
                        }
                    }
                    save_setting(WIZ_98_BEST_STORAGE, &st.wiz_98.best_floor.to_string());
                    save_setting(WIZ_SAVE_KEY, &st.wiz_98.to_save_json());
                    draw_canvas(&st);
                }
            }
            return;
        }

        // Help screen
        match key.as_str() {
            "Escape" => {
                ev.prevent_default();
                navigate_to(state, ScreenId::Menu);
            }
            "ArrowLeft" | "h" | "PageUp" => {
                ev.prevent_default();
                let mut st = state.borrow_mut();
                st.help_page = if st.help_page == 0 { 2 } else { st.help_page - 1 };
                render(&st);
            }
            "ArrowRight" | "l" | "Tab" | " " | "PageDown" => {
                ev.prevent_default();
                let mut st = state.borrow_mut();
                st.help_page = (st.help_page + 1) % 3;
                render(&st);
            }
            "1" => {
                ev.prevent_default();
                let mut st = state.borrow_mut();
                st.help_page = 0;
                render(&st);
            }
            "2" => {
                ev.prevent_default();
                let mut st = state.borrow_mut();
                st.help_page = 1;
                render(&st);
            }
            "3" => {
                ev.prevent_default();
                let mut st = state.borrow_mut();
                st.help_page = 2;
                render(&st);
            }
            _ => {}
        }
    }

    fn handle_global_keyup(state: &Rc<RefCell<AppState>>, ev: &KeyboardEvent) {
        let mut st = state.borrow_mut();
        if st.screen != ScreenId::Games {
            return;
        }
        match st.game_mode {
            GameMode::Action98 => match ev.key().as_str() {
                "ArrowUp" | "w" | "W" => st.action_98.input.up = false,
                "ArrowDown" | "s" | "S" => st.action_98.input.down = false,
                "ArrowLeft" | "a" | "A" => st.action_98.input.left = false,
                "ArrowRight" | "d" | "D" => st.action_98.input.right = false,
                _ => {}
            },
            GameMode::Exile98 => match ev.key().as_str() {
                "ArrowUp" | "w" | "W" => st.exile_98.input.up = false,
                "ArrowDown" | "s" | "S" => st.exile_98.input.down = false,
                "ArrowLeft" | "a" | "A" => st.exile_98.input.left = false,
                "ArrowRight" | "d" | "D" => st.exile_98.input.right = false,
                " " | "z" | "Z" => st.exile_98.input.attack = false,
                _ => {}
            },
            _ => {}
        }
    }

    fn bind_fkey_button(id: &str, target: ScreenId, state: &Rc<RefCell<AppState>>) {
        let btn: HtmlButtonElement = get_el(id);
        let st = Rc::clone(state);
        let cb = Closure::<dyn FnMut()>::new(move || {
            navigate_to(&st, target);
        });
        btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .unwrap();
        cb.forget();
    }

    pub fn start() {
        let state = Rc::new(RefCell::new(AppState::new()));
        render(&state.borrow());

        // Function key clickable buttons (row 24 equivalent, works on mobile tap & PC click)
        bind_fkey_button("fk-help", ScreenId::Help, &state);
        bind_fkey_button("fk-chat", ScreenId::Chat, &state);
        bind_fkey_button("fk-bbs", ScreenId::Bbs, &state);
        bind_fkey_button("fk-setup", ScreenId::Settings, &state);
        bind_fkey_button("fk-games", ScreenId::Games, &state);
        bind_fkey_button("fk-menu", ScreenId::Menu, &state);
        for (id, href) in [("fk-task", "./tasks/"), ("fk-cal", "./calendar/")] {
            let btn: HtmlButtonElement = get_el(id);
            let cb = Closure::<dyn FnMut()>::new(move || {
                let _ = js_sys::eval(&format!("window.location.href='{href}'"));
            });
            btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
                .unwrap();
            cb.forget();
        }

        // Global keyboard navigation
        {
            let st = Rc::clone(&state);
            let cb = Closure::<dyn FnMut(KeyboardEvent)>::new(move |ev: KeyboardEvent| {
                handle_global_keydown(&st, &ev);
            });
            window()
                .add_event_listener_with_callback("keydown", cb.as_ref().unchecked_ref())
                .unwrap();
            cb.forget();
        }
        {
            let st = Rc::clone(&state);
            let cb = Closure::<dyn FnMut(KeyboardEvent)>::new(move |ev: KeyboardEvent| {
                handle_global_keyup(&st, &ev);
            });
            window()
                .add_event_listener_with_callback("keyup", cb.as_ref().unchecked_ref())
                .unwrap();
            cb.forget();
        }

        // Lightweight requestAnimationFrame loop (ticks ACTION-98 and auto-BBS timer)
        {
            let f: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None));
            let g = Rc::clone(&f);
            let st = Rc::clone(&state);
            let last_ts = Rc::new(RefCell::new(0.0f64));
            *g.borrow_mut() = Some(Closure::new(move |ts: f64| {
                let mut prev = last_ts.borrow_mut();
                let dt = if *prev == 0.0 { 0.016 } else { ((ts - *prev) / 1000.0).clamp(0.0, 0.05) };
                *prev = ts;
                drop(prev);

                let mut fire_bbs_auto: Option<Option<u32>> = None;
                {
                    let mut s = st.borrow_mut();
                    if s.screen == ScreenId::Games && s.game_mode == GameMode::Action98 {
                        let prev_best = s.action_98.best_wave;
                        s.action_98.step(dt);
                        if s.action_98.best_wave > prev_best {
                            save_setting(ACTION_98_BEST_STORAGE, &s.action_98.best_wave.to_string());
                        }
                        draw_canvas(&s);
                    } else if s.screen == ScreenId::Games && s.game_mode == GameMode::Exile98 {
                        let prev_best = s.exile_98.best_wave;
                        s.exile_98.step(dt);
                        if s.exile_98.save_dirty {
                            s.exile_98.save_dirty = false;
                            save_setting(EXILE_SAVE_KEY, &s.exile_98.export_save_json());
                        }
                        if s.exile_98.best_wave > prev_best {
                            save_setting(EXILE_98_BEST_STORAGE, &s.exile_98.best_wave.to_string());
                        }
                        draw_canvas(&s);
                    } else if s.screen == ScreenId::Bbs
                        && !s.bbs_ai_generating
                        && (s.bbs_auto_enabled || s.bbs_burst_remaining > 0)
                    {
                        let prev_sec = (s.bbs_auto_next_ms / 1000.0).ceil().max(0.0) as u32;
                        s.bbs_auto_next_ms -= dt * 1000.0;
                        let cur_sec = (s.bbs_auto_next_ms / 1000.0).ceil().max(0.0) as u32;
                        if s.bbs_auto_next_ms <= 0.0 {
                            let bias = if s.bbs_view == BbsView::Posts {
                                s.bbs_thread_id
                            } else {
                                None
                            };
                            fire_bbs_auto = Some(bias);
                        } else if s.bbs_auto_enabled && cur_sec != prev_sec {
                            render(&s);
                        }
                    }
                }
                if let Some(bias_tid) = fire_bbs_auto {
                    trigger_bbs_persona_action(&st, bias_tid, false);
                }

                let _ = window().request_animation_frame(
                    f.borrow().as_ref().unwrap().as_ref().unchecked_ref(),
                );
            }));
            let _ = window().request_animation_frame(
                g.borrow().as_ref().unwrap().as_ref().unchecked_ref(),
            );
        }

        // Clicking on the screen frame focuses the input when an input overlay is active
        {
            let screen_el: HtmlElement = get_el("term-screen");
            let st = Rc::clone(&state);
            let cb = Closure::<dyn FnMut()>::new(move || {
                let s = st.borrow();
                if matches!(s.screen, ScreenId::Login | ScreenId::Chat)
                    || (s.screen == ScreenId::Settings && s.edit_target != EditTarget::None)
                    || (s.screen == ScreenId::Bbs && s.bbs_input_mode != BbsInputMode::None)
                {
                    let input: HtmlInputElement = get_el("term-input");
                    let _ = input.focus();
                }
            });
            screen_el
                .add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
                .unwrap();
            cb.forget();
        }

        // Optional mouse aiming & left-click primary skill for EXILE-98 v2
        {
            let canvas_el: HtmlCanvasElement = get_el("game-canvas");
            let st_m = Rc::clone(&state);
            let c_m = canvas_el.clone();
            let cb_move = Closure::<dyn FnMut(web_sys::MouseEvent)>::new(move |ev: web_sys::MouseEvent| {
                let mut s = st_m.borrow_mut();
                if s.screen == ScreenId::Games && s.game_mode == GameMode::Exile98 {
                    let rect = c_m.get_bounding_client_rect();
                    if rect.width() > 0.0 && rect.height() > 0.0 {
                        let cx = (ev.client_x() as f64 - rect.left()) * (640.0 / rect.width());
                        let cy = (ev.client_y() as f64 - rect.top()) * (400.0 / rect.height());
                        s.exile_98.aim_at_canvas(cx, cy);
                    }
                }
            });
            let _ = canvas_el.add_event_listener_with_callback("mousemove", cb_move.as_ref().unchecked_ref());
            cb_move.forget();

            let st_d = Rc::clone(&state);
            let c_d = canvas_el.clone();
            let cb_down = Closure::<dyn FnMut(web_sys::MouseEvent)>::new(move |ev: web_sys::MouseEvent| {
                let mut s = st_d.borrow_mut();
                if s.screen == ScreenId::Games && s.game_mode == GameMode::Exile98 && ev.button() == 0 {
                    let rect = c_d.get_bounding_client_rect();
                    if rect.width() > 0.0 && rect.height() > 0.0 {
                        let cx = (ev.client_x() as f64 - rect.left()) * (640.0 / rect.width());
                        let cy = (ev.client_y() as f64 - rect.top()) * (400.0 / rect.height());
                        if !s.exile_98.handle_canvas_click(cx, cy) {
                            s.exile_98.aim_at_canvas(cx, cy);
                            s.exile_98.trigger_skill(0);
                        }
                        if s.exile_98.save_dirty {
                            s.exile_98.save_dirty = false;
                            save_setting(EXILE_SAVE_KEY, &s.exile_98.export_save_json());
                        }
                        draw_canvas(&s);
                    }
                }
            });
            let _ = canvas_el.add_event_listener_with_callback("mousedown", cb_down.as_ref().unchecked_ref());
            cb_down.forget();
        }

        // On startup, focus password input or auto-verify saved token
        let saved_token_opt = {
            let s = state.borrow();
            if s.screen == ScreenId::Login && !s.proxy_token.trim().is_empty() {
                Some(s.proxy_token.trim().to_string())
            } else {
                None
            }
        };
        if let Some(tok) = saved_token_opt {
            trigger_login(&state, Some(tok));
        } else if state.borrow().screen == ScreenId::Login {
            let input: HtmlInputElement = get_el("term-input");
            let _ = input.focus();
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn main() {
    app::start();
}
