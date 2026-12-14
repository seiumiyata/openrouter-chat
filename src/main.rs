mod client;

#[cfg(not(target_arch = "wasm32"))]
fn main() {}

#[cfg(target_arch = "wasm32")]
mod app {
    use crate::client::{
        ChatRequest, FREE_ROUTER_ID, MUSE_SPARK_CONTRIBUTOR_ID, Message, ModelFilter, ModelInfo,
        ModelsResponse, SseEvent, filter_models, parse_sse_line, render_markdown_safe,
    };
    use js_sys::{Reflect, Uint8Array};
    use std::cell::RefCell;
    use std::rc::Rc;
    use wasm_bindgen::JsCast;
    use wasm_bindgen::prelude::*;
    use wasm_bindgen_futures::{JsFuture, spawn_local};
    use web_sys::{
        Document, Element, Event, Headers, HtmlButtonElement, HtmlElement, HtmlInputElement,
        HtmlOptionElement, HtmlSelectElement, HtmlTextAreaElement, KeyboardEvent,
        ReadableStreamDefaultReader, Request, RequestInit, RequestMode, Response, Storage,
        TextDecoder, Window,
    };

    const OPENROUTER_CHAT_URL: &str = "https://openrouter.ai/api/v1/chat/completions";
    const OPENROUTER_MODELS_URL: &str = "https://openrouter.ai/api/v1/models";
    const KEY_STORAGE: &str = "openrouter_api_key";
    const MODEL_STORAGE: &str = "openrouter_model";
    const SYSTEM_STORAGE: &str = "openrouter_system_prompt";

    struct AppState {
        history: Vec<Message>,
        all_models: Vec<ModelInfo>,
        is_streaming: bool,
    }

    fn default_models() -> Vec<ModelInfo> {
        vec![
            ModelInfo {
                id: MUSE_SPARK_CONTRIBUTOR_ID.to_string(),
                name: Some("Meta: Muse Spark 1.3 Contributor".to_string()),
                pricing: None,
            },
            ModelInfo {
                id: FREE_ROUTER_ID.to_string(),
                name: Some("Free Models Router (free)".to_string()),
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

    fn set_status(text: &str, is_error: bool) {
        let status: HtmlElement = get_el("status-bar");
        status.set_text_content(Some(text));
        if is_error {
            status.set_class_name("status-bar status-error");
        } else {
            status.set_class_name("status-bar");
        }
    }

    fn open_settings_modal() {
        let modal: Element = get_el("settings-modal");
        let _ = modal.class_list().remove_1("hidden");
    }

    fn close_settings_modal() {
        let modal: Element = get_el("settings-modal");
        let _ = modal.class_list().add_1("hidden");
    }

    fn populate_select(select: &HtmlSelectElement, models: &[ModelInfo], current_id: &str) {
        select.set_inner_html("");
        let doc = document();
        let mut found_current = false;

        for m in models {
            let opt: HtmlOptionElement = doc.create_element("option").unwrap().unchecked_into();
            opt.set_value(&m.id);
            let label = if m.is_free() && !m.display_name().to_lowercase().contains("free") {
                format!("{} [FREE] ({})", m.display_name(), m.id)
            } else {
                format!("{} ({})", m.display_name(), m.id)
            };
            opt.set_text_content(Some(&label));
            if m.id == current_id {
                opt.set_selected(true);
                found_current = true;
            }
            let _ = select.append_child(&opt);
        }

        if !found_current && !current_id.is_empty() {
            let opt: HtmlOptionElement = doc.create_element("option").unwrap().unchecked_into();
            opt.set_value(current_id);
            opt.set_text_content(Some(current_id));
            opt.set_selected(true);
            let _ = select.append_child(&opt);
        }
    }

    fn refresh_model_lists(all_models: &[ModelInfo]) {
        let filter_el: HtmlSelectElement = get_el("model-filter-select");
        let search_el: HtmlInputElement = get_el("model-search-input");
        let model_input: HtmlInputElement = get_el("model-input");
        let header_select: HtmlSelectElement = get_el("header-model-select");
        let settings_select: HtmlSelectElement = get_el("settings-model-select");

        let filter = match filter_el.value().as_str() {
            "free" => ModelFilter::FreeOnly,
            "all" => ModelFilter::All,
            _ => ModelFilter::Recommended,
        };
        let query = search_el.value();
        let current_id = model_input.value().trim().to_string();

        let filtered = filter_models(all_models, filter, &query);
        populate_select(&header_select, &filtered, &current_id);
        populate_select(&settings_select, &filtered, &current_id);
    }

    fn append_message_bubble(container: &Element, role: &str, text: &str) -> Element {
        let doc = document();
        let wrapper = doc.create_element("div").unwrap();
        wrapper.set_class_name(&format!("msg msg-{role}"));

        let label = doc.create_element("div").unwrap();
        label.set_class_name("msg-role");
        label.set_text_content(Some(match role {
            "user" => "You",
            "assistant" => "AI",
            _ => "System",
        }));

        let body = doc.create_element("div").unwrap();
        if role == "assistant" {
            body.set_class_name("msg-body markdown-body");
            body.set_inner_html(&render_markdown_safe(text));
        } else {
            body.set_class_name("msg-body");
            body.set_text_content(Some(text));
        }

        let _ = wrapper.append_child(&label);
        let _ = wrapper.append_child(&body);
        let _ = container.append_child(&wrapper);
        container.set_scroll_top(container.scroll_height());
        body
    }

    async fn fetch_openrouter_models(api_key: Option<String>) -> Result<Vec<ModelInfo>, String> {
        let headers = Headers::new().map_err(|e| format!("{e:?}"))?;
        if let Some(key) = api_key
            && !key.trim().is_empty()
        {
            headers
                .set("Authorization", &format!("Bearer {}", key.trim()))
                .map_err(|e| format!("{e:?}"))?;
        }

        let opts = RequestInit::new();
        opts.set_method("GET");
        opts.set_mode(RequestMode::Cors);
        opts.set_headers(&headers);

        let request =
            Request::new_with_str_and_init(OPENROUTER_MODELS_URL, &opts).map_err(|e| format!("{e:?}"))?;

        let resp_val = JsFuture::from(window().fetch_with_request(&request))
            .await
            .map_err(|e| format!("モデル取得ネットワークエラー: {e:?}"))?;
        let resp: Response = resp_val.dyn_into().map_err(|e| format!("{e:?}"))?;

        if !resp.ok() {
            return Err(format!("モデル取得エラー (HTTP {})", resp.status()));
        }

        let text_promise = resp.text().map_err(|e| format!("{e:?}"))?;
        let text_val = JsFuture::from(text_promise)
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
        api_key: String,
        model: String,
        messages: Vec<Message>,
        target_el: Element,
        chat_box: Element,
    ) -> Result<String, String> {
        let headers = Headers::new().map_err(|e| format!("{e:?}"))?;
        headers
            .set("Content-Type", "application/json")
            .map_err(|e| format!("{e:?}"))?;
        headers
            .set("Authorization", &format!("Bearer {api_key}"))
            .map_err(|e| format!("{e:?}"))?;
        headers
            .set("HTTP-Referer", "https://github.com/seiumiyata/openrouter-chat")
            .map_err(|e| format!("{e:?}"))?;
        headers
            .set("X-Title", "openrouter-chat-wasm")
            .map_err(|e| format!("{e:?}"))?;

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

        let request = Request::new_with_str_and_init(OPENROUTER_CHAT_URL, &opts)
            .map_err(|e| format!("{e:?}"))?;

        let resp_val = JsFuture::from(window().fetch_with_request(&request))
            .await
            .map_err(|e| format!("ネットワークエラー: {e:?}"))?;
        let resp: Response = resp_val.dyn_into().map_err(|e| format!("{e:?}"))?;

        if !resp.ok() {
            let status = resp.status();
            let err_text = if let Ok(p) = resp.text() {
                JsFuture::from(p)
                    .await
                    .ok()
                    .and_then(|v| v.as_string())
                    .unwrap_or_default()
            } else {
                String::new()
            };
            return Err(format!("APIエラー ({status}): {err_text}"));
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

            while let Some(pos) = line_buffer.find('\n') {
                let line: String = line_buffer.drain(..=pos).collect();
                match parse_sse_line(&line) {
                    Ok(SseEvent::Content(delta)) => {
                        full_reply.push_str(&delta);
                        target_el.set_inner_html(&render_markdown_safe(&full_reply));
                        chat_box.set_scroll_top(chat_box.scroll_height());
                    }
                    Ok(SseEvent::Done) => return Ok(full_reply),
                    Ok(SseEvent::Ignore) | Err(_) => {}
                }
            }
        }

        if !line_buffer.trim().is_empty()
            && let Ok(SseEvent::Content(delta)) = parse_sse_line(&line_buffer)
        {
            full_reply.push_str(&delta);
            target_el.set_inner_html(&render_markdown_safe(&full_reply));
        }

        Ok(full_reply)
    }

    pub fn start() {
        let open_settings_btn: HtmlButtonElement = get_el("open-settings-btn");
        let close_settings_btn: HtmlButtonElement = get_el("close-settings-btn");
        let save_settings_btn: HtmlButtonElement = get_el("save-settings-btn");
        let settings_modal: Element = get_el("settings-modal");

        let api_key_input: HtmlInputElement = get_el("api-key-input");
        let toggle_key_btn: HtmlButtonElement = get_el("toggle-key-btn");
        let fetch_models_btn: HtmlButtonElement = get_el("fetch-models-btn");
        let model_filter_select: HtmlSelectElement = get_el("model-filter-select");
        let model_search_input: HtmlInputElement = get_el("model-search-input");
        let header_model_select: HtmlSelectElement = get_el("header-model-select");
        let settings_model_select: HtmlSelectElement = get_el("settings-model-select");
        let model_input: HtmlInputElement = get_el("model-input");
        let system_input: HtmlTextAreaElement = get_el("system-input");

        let prompt_input: HtmlTextAreaElement = get_el("prompt-input");
        let send_btn: HtmlButtonElement = get_el("send-btn");
        let clear_btn: HtmlButtonElement = get_el("clear-btn");

        // Restore saved settings
        let saved_key = load_setting(KEY_STORAGE);
        if !saved_key.is_empty() {
            api_key_input.set_value(&saved_key);
        } else {
            set_status("APIキーが未設定です。右上の「⚙ 設定」から入力してください。", false);
        }

        let saved_model = load_setting(MODEL_STORAGE);
        let initial_model = if saved_model.is_empty() {
            MUSE_SPARK_CONTRIBUTOR_ID.to_string()
        } else {
            saved_model
        };
        model_input.set_value(&initial_model);

        let saved_sys = load_setting(SYSTEM_STORAGE);
        if !saved_sys.is_empty() {
            system_input.set_value(&saved_sys);
        }

        let state = Rc::new(RefCell::new(AppState {
            history: Vec::new(),
            all_models: default_models(),
            is_streaming: false,
        }));

        refresh_model_lists(&state.borrow().all_models);

        // Modal open/close
        {
            let cb = Closure::<dyn FnMut()>::new(move || open_settings_modal());
            open_settings_btn
                .add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
                .unwrap();
            cb.forget();
        }
        {
            let cb = Closure::<dyn FnMut()>::new(move || close_settings_modal());
            close_settings_btn
                .add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
                .unwrap();
            cb.forget();
        }
        {
            let cb = Closure::<dyn FnMut()>::new(move || close_settings_modal());
            save_settings_btn
                .add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
                .unwrap();
            cb.forget();
        }
        {
            let modal_el = settings_modal.clone();
            let cb = Closure::<dyn FnMut(Event)>::new(move |ev: Event| {
                if let Some(target) = ev.target()
                    && target == *modal_el.as_ref()
                {
                    close_settings_modal();
                }
            });
            settings_modal
                .add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
                .unwrap();
            cb.forget();
        }

        // Toggle API key visibility
        {
            let key_el = api_key_input.clone();
            let btn_el = toggle_key_btn.clone();
            let cb = Closure::<dyn FnMut()>::new(move || {
                if key_el.type_() == "password" {
                    key_el.set_type("text");
                    btn_el.set_text_content(Some("隠す"));
                } else {
                    key_el.set_type("password");
                    btn_el.set_text_content(Some("表示"));
                }
            });
            toggle_key_btn
                .add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
                .unwrap();
            cb.forget();
        }

        // Save API key & system prompt
        {
            let el = api_key_input.clone();
            let cb = Closure::<dyn FnMut()>::new(move || {
                let val = el.value();
                save_setting(KEY_STORAGE, &val);
                if !val.trim().is_empty() {
                    set_status("準備完了", false);
                }
            });
            api_key_input
                .add_event_listener_with_callback("input", cb.as_ref().unchecked_ref())
                .unwrap();
            cb.forget();
        }
        {
            let el = system_input.clone();
            let cb = Closure::<dyn FnMut()>::new(move || {
                save_setting(SYSTEM_STORAGE, &el.value());
            });
            system_input
                .add_event_listener_with_callback("input", cb.as_ref().unchecked_ref())
                .unwrap();
            cb.forget();
        }

        // Model selection syncing
        {
            let state_ref = Rc::clone(&state);
            let h_sel = header_model_select.clone();
            let m_inp = model_input.clone();
            let cb = Closure::<dyn FnMut()>::new(move || {
                let val = h_sel.value();
                if !val.is_empty() {
                    m_inp.set_value(&val);
                    save_setting(MODEL_STORAGE, &val);
                    refresh_model_lists(&state_ref.borrow().all_models);
                }
            });
            header_model_select
                .add_event_listener_with_callback("change", cb.as_ref().unchecked_ref())
                .unwrap();
            cb.forget();
        }
        {
            let state_ref = Rc::clone(&state);
            let s_sel = settings_model_select.clone();
            let m_inp = model_input.clone();
            let cb = Closure::<dyn FnMut()>::new(move || {
                let val = s_sel.value();
                if !val.is_empty() {
                    m_inp.set_value(&val);
                    save_setting(MODEL_STORAGE, &val);
                    refresh_model_lists(&state_ref.borrow().all_models);
                }
            });
            settings_model_select
                .add_event_listener_with_callback("change", cb.as_ref().unchecked_ref())
                .unwrap();
            cb.forget();
        }
        {
            let state_ref = Rc::clone(&state);
            let m_inp = model_input.clone();
            let cb = Closure::<dyn FnMut()>::new(move || {
                save_setting(MODEL_STORAGE, &m_inp.value());
                refresh_model_lists(&state_ref.borrow().all_models);
            });
            model_input
                .add_event_listener_with_callback("input", cb.as_ref().unchecked_ref())
                .unwrap();
            cb.forget();
        }

        // Filter & search events
        {
            let state_ref = Rc::clone(&state);
            let cb = Closure::<dyn FnMut()>::new(move || {
                refresh_model_lists(&state_ref.borrow().all_models);
            });
            model_filter_select
                .add_event_listener_with_callback("change", cb.as_ref().unchecked_ref())
                .unwrap();
            cb.forget();
        }
        {
            let state_ref = Rc::clone(&state);
            let cb = Closure::<dyn FnMut()>::new(move || {
                refresh_model_lists(&state_ref.borrow().all_models);
            });
            model_search_input
                .add_event_listener_with_callback("input", cb.as_ref().unchecked_ref())
                .unwrap();
            cb.forget();
        }

        // Fetch models from OpenRouter API
        {
            let state_ref = Rc::clone(&state);
            let btn = fetch_models_btn.clone();
            let key_el = api_key_input.clone();
            let cb = Closure::<dyn FnMut()>::new(move || {
                let status_el: Element = get_el("models-status");
                status_el.set_text_content(Some("OpenRouter API からモデル一覧を取得中..."));
                btn.set_disabled(true);

                let state_done = Rc::clone(&state_ref);
                let btn_done = btn.clone();
                let api_key = key_el.value();
                let api_key_opt = if api_key.trim().is_empty() {
                    None
                } else {
                    Some(api_key)
                };

                spawn_local(async move {
                    match fetch_openrouter_models(api_key_opt).await {
                        Ok(models) => {
                            let total = models.len();
                            state_done.borrow_mut().all_models = models;
                            refresh_model_lists(&state_done.borrow().all_models);
                            let shown = get_el::<HtmlSelectElement>("settings-model-select")
                                .length();
                            status_el.set_text_content(Some(&format!(
                                "取得完了: {shown} 件表示 (全 {total} 件中)"
                            )));
                        }
                        Err(err) => {
                            status_el.set_text_content(Some(&format!("取得失敗: {err}")));
                        }
                    }
                    btn_done.set_disabled(false);
                });
            });
            fetch_models_btn
                .add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
                .unwrap();
            cb.forget();
        }

        // Send message
        let trigger_send = {
            let state = Rc::clone(&state);
            Rc::new(move || {
                if state.borrow().is_streaming {
                    return;
                }

                let api_key_el: HtmlInputElement = get_el("api-key-input");
                let model_el: HtmlInputElement = get_el("model-input");
                let sys_el: HtmlTextAreaElement = get_el("system-input");
                let prompt_el: HtmlTextAreaElement = get_el("prompt-input");
                let send_el: HtmlButtonElement = get_el("send-btn");
                let chat_box: Element = get_el("chat-messages");

                let api_key = api_key_el.value().trim().to_string();
                if api_key.is_empty() {
                    set_status("OpenRouter APIキーを設定してください。", true);
                    open_settings_modal();
                    return;
                }

                let model = model_el.value().trim().to_string();
                let model = if model.is_empty() {
                    MUSE_SPARK_CONTRIBUTOR_ID.to_string()
                } else {
                    model
                };

                let prompt = prompt_el.value().trim().to_string();
                if prompt.is_empty() {
                    return;
                }

                prompt_el.set_value("");
                save_setting(KEY_STORAGE, &api_key);
                save_setting(MODEL_STORAGE, &model);

                let sys_prompt = sys_el.value().trim().to_string();
                save_setting(SYSTEM_STORAGE, &sys_prompt);

                {
                    let mut st = state.borrow_mut();
                    st.is_streaming = true;
                    if st.history.is_empty() && !sys_prompt.is_empty() {
                        st.history.push(Message::system(sys_prompt));
                    }
                    st.history.push(Message::user(prompt.clone()));
                }

                send_el.set_disabled(true);
                set_status(&format!("生成中 ({model})..."), false);

                append_message_bubble(&chat_box, "user", &prompt);
                let assistant_body = append_message_bubble(&chat_box, "assistant", "");

                let messages_snapshot = state.borrow().history.clone();
                let state_done = Rc::clone(&state);

                spawn_local(async move {
                    let result = stream_openrouter(
                        api_key,
                        model,
                        messages_snapshot,
                        assistant_body.clone(),
                        chat_box,
                    )
                    .await;

                    let mut st = state_done.borrow_mut();
                    st.is_streaming = false;
                    send_el.set_disabled(false);

                    match result {
                        Ok(reply) => {
                            st.history.push(Message::assistant(reply));
                            set_status("準備完了", false);
                        }
                        Err(err) => {
                            st.history.pop();
                            assistant_body.set_text_content(Some(&format!("[エラー] {err}")));
                            set_status(&err, true);
                        }
                    }
                });
            })
        };

        {
            let send_fn = Rc::clone(&trigger_send);
            let cb = Closure::<dyn FnMut()>::new(move || {
                send_fn();
            });
            send_btn
                .add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
                .unwrap();
            cb.forget();
        }
        {
            let send_fn = Rc::clone(&trigger_send);
            let cb = Closure::<dyn FnMut(KeyboardEvent)>::new(move |ev: KeyboardEvent| {
                if ev.key() == "Enter" && !ev.shift_key() && !ev.is_composing() {
                    ev.prevent_default();
                    send_fn();
                }
            });
            prompt_input
                .add_event_listener_with_callback("keydown", cb.as_ref().unchecked_ref())
                .unwrap();
            cb.forget();
        }
        {
            let state = Rc::clone(&state);
            let cb = Closure::<dyn FnMut()>::new(move || {
                if state.borrow().is_streaming {
                    return;
                }
                state.borrow_mut().history.clear();
                let chat_box: Element = get_el("chat-messages");
                chat_box.set_inner_html("");
                set_status("会話履歴をリセットしました", false);
            });
            clear_btn
                .add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
                .unwrap();
            cb.forget();
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn main() {
    app::start();
}
