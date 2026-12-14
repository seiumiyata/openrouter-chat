mod client;

#[cfg(not(target_arch = "wasm32"))]
fn main() {}

#[cfg(target_arch = "wasm32")]
mod app {
    use crate::client::{ChatRequest, Message, SseEvent, parse_sse_line};
    use js_sys::{Reflect, Uint8Array};
    use std::cell::RefCell;
    use std::rc::Rc;
    use wasm_bindgen::JsCast;
    use wasm_bindgen::prelude::*;
    use wasm_bindgen_futures::{JsFuture, spawn_local};
    use web_sys::{
        Document, Element, Headers, HtmlButtonElement, HtmlElement, HtmlInputElement,
        HtmlSelectElement, HtmlTextAreaElement, KeyboardEvent, ReadableStreamDefaultReader,
        Request, RequestInit, RequestMode, Response, Storage, TextDecoder, Window,
    };

    const OPENROUTER_URL: &str = "https://openrouter.ai/api/v1/chat/completions";
    const KEY_STORAGE: &str = "openrouter_api_key";
    const MODEL_STORAGE: &str = "openrouter_model";
    const SYSTEM_STORAGE: &str = "openrouter_system_prompt";

    struct AppState {
        history: Vec<Message>,
        is_streaming: bool,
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
        body.set_class_name("msg-body");
        body.set_text_content(Some(text));

        let _ = wrapper.append_child(&label);
        let _ = wrapper.append_child(&body);
        let _ = container.append_child(&wrapper);
        container.set_scroll_top(container.scroll_height());
        body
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

        let request =
            Request::new_with_str_and_init(OPENROUTER_URL, &opts).map_err(|e| format!("{e:?}"))?;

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
                        target_el.set_text_content(Some(&full_reply));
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
            target_el.set_text_content(Some(&full_reply));
        }

        Ok(full_reply)
    }

    pub fn start() {
        let api_key_input: HtmlInputElement = get_el("api-key-input");
        let model_select: HtmlSelectElement = get_el("model-select");
        let model_input: HtmlInputElement = get_el("model-input");
        let system_input: HtmlInputElement = get_el("system-input");
        let prompt_input: HtmlTextAreaElement = get_el("prompt-input");
        let send_btn: HtmlButtonElement = get_el("send-btn");
        let clear_btn: HtmlButtonElement = get_el("clear-btn");

        // Restore saved settings from localStorage
        let saved_key = load_setting(KEY_STORAGE);
        if !saved_key.is_empty() {
            api_key_input.set_value(&saved_key);
        }

        let saved_model = load_setting(MODEL_STORAGE);
        let initial_model = if saved_model.is_empty() {
            "openai/gpt-4o-mini".to_string()
        } else {
            saved_model
        };
        model_input.set_value(&initial_model);

        let saved_sys = load_setting(SYSTEM_STORAGE);
        if !saved_sys.is_empty() {
            system_input.set_value(&saved_sys);
        }

        // Save API key on input
        {
            let input_el = api_key_input.clone();
            let cb = Closure::<dyn FnMut()>::new(move || {
                save_setting(KEY_STORAGE, &input_el.value());
            });
            api_key_input
                .add_event_listener_with_callback("input", cb.as_ref().unchecked_ref())
                .unwrap();
            cb.forget();
        }

        // Sync preset select -> custom model input
        {
            let select_el = model_select.clone();
            let input_el = model_input.clone();
            let cb = Closure::<dyn FnMut()>::new(move || {
                let val = select_el.value();
                if !val.is_empty() {
                    input_el.set_value(&val);
                    save_setting(MODEL_STORAGE, &val);
                }
            });
            model_select
                .add_event_listener_with_callback("change", cb.as_ref().unchecked_ref())
                .unwrap();
            cb.forget();
        }

        // Save model on input
        {
            let input_el = model_input.clone();
            let cb = Closure::<dyn FnMut()>::new(move || {
                save_setting(MODEL_STORAGE, &input_el.value());
            });
            model_input
                .add_event_listener_with_callback("input", cb.as_ref().unchecked_ref())
                .unwrap();
            cb.forget();
        }

        // Save system prompt on input
        {
            let input_el = system_input.clone();
            let cb = Closure::<dyn FnMut()>::new(move || {
                save_setting(SYSTEM_STORAGE, &input_el.value());
            });
            system_input
                .add_event_listener_with_callback("input", cb.as_ref().unchecked_ref())
                .unwrap();
            cb.forget();
        }

        let state = Rc::new(RefCell::new(AppState {
            history: Vec::new(),
            is_streaming: false,
        }));

        let trigger_send = {
            let state = Rc::clone(&state);
            Rc::new(move || {
                if state.borrow().is_streaming {
                    return;
                }

                let api_key_el: HtmlInputElement = get_el("api-key-input");
                let model_el: HtmlInputElement = get_el("model-input");
                let sys_el: HtmlInputElement = get_el("system-input");
                let prompt_el: HtmlTextAreaElement = get_el("prompt-input");
                let send_el: HtmlButtonElement = get_el("send-btn");
                let chat_box: Element = get_el("chat-messages");

                let api_key = api_key_el.value().trim().to_string();
                if api_key.is_empty() {
                    set_status("OpenRouter APIキーを上部の入力欄に設定してください。", true);
                    return;
                }

                let model = model_el.value().trim().to_string();
                let model = if model.is_empty() {
                    "openai/gpt-4o-mini".to_string()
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

        // Send button click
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

        // Enter to send (Shift+Enter for newline)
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

        // Clear chat button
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
