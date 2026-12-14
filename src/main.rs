mod client;

use client::{Message, OpenRouterClient};
use rustyline::DefaultEditor;
use rustyline::error::ReadlineError;
use std::env;
use std::io::{self, Write};

const DEFAULT_MODEL: &str = "openai/gpt-4o-mini";

fn print_help() {
    println!("コマンド一覧:");
    println!("  /help              このヘルプを表示");
    println!("  /model [id]        現在のモデルを表示、またはモデルを変更");
    println!("  /system <prompt>   システムプロンプトを設定");
    println!("  /clear             会話履歴をリセット");
    println!("  /history           現在の会話履歴数を表示");
    println!("  /exit, /quit       終了 (Ctrl+D でも終了可能)");
}

fn reset_history(history: &mut Vec<Message>, system_prompt: &Option<String>) {
    history.clear();
    if let Some(sys) = system_prompt {
        history.push(Message::system(sys.clone()));
    }
}

#[tokio::main]
async fn main() {
    let _ = dotenvy::dotenv();

    let api_key = match env::var("OPENROUTER_API_KEY") {
        Ok(key) if !key.trim().is_empty() => key,
        _ => {
            eprintln!("エラー: 環境変数 OPENROUTER_API_KEY が設定されていません。");
            eprintln!("例: export OPENROUTER_API_KEY=\"sk-or-v1-...\"");
            std::process::exit(1);
        }
    };

    let mut model = env::var("OPENROUTER_MODEL").unwrap_or_else(|_| DEFAULT_MODEL.to_string());
    let mut system_prompt = env::var("OPENROUTER_SYSTEM").ok().filter(|s| !s.trim().is_empty());

    let client = OpenRouterClient::new(api_key);
    let mut history: Vec<Message> = Vec::new();
    reset_history(&mut history, &system_prompt);

    let mut rl = match DefaultEditor::new() {
        Ok(editor) => editor,
        Err(err) => {
            eprintln!("エディタ初期化エラー: {err}");
            std::process::exit(1);
        }
    };

    println!("OpenRouter CUI Chat (model: {model})");
    println!("/help でコマンド一覧を表示します。\n");

    loop {
        match rl.readline("You> ") {
            Ok(line) => {
                let input = line.trim();
                if input.is_empty() {
                    continue;
                }
                let _ = rl.add_history_entry(input);

                if input.starts_with('/') {
                    let mut parts = input.splitn(2, char::is_whitespace);
                    let cmd = parts.next().unwrap_or("");
                    let arg = parts.next().map(str::trim).unwrap_or("");

                    match cmd {
                        "/exit" | "/quit" => {
                            println!("終了します。");
                            break;
                        }
                        "/help" => print_help(),
                        "/model" => {
                            if arg.is_empty() {
                                println!("現在のモデル: {model}");
                            } else {
                                model = arg.to_string();
                                println!("モデルを変更しました: {model}");
                            }
                        }
                        "/system" => {
                            if arg.is_empty() {
                                system_prompt = None;
                                reset_history(&mut history, &system_prompt);
                                println!("システムプロンプトを解除し、履歴をリセットしました。");
                            } else {
                                system_prompt = Some(arg.to_string());
                                reset_history(&mut history, &system_prompt);
                                println!("システムプロンプトを設定し、履歴をリセットしました。");
                            }
                        }
                        "/clear" => {
                            reset_history(&mut history, &system_prompt);
                            println!("会話履歴をリセットしました。");
                        }
                        "/history" => {
                            println!("現在のメッセージ数: {}", history.len());
                        }
                        _ => {
                            println!("不明なコマンドです: {cmd} (/help で確認できます)");
                        }
                    }
                    println!();
                    continue;
                }

                history.push(Message::user(input));
                print!("AI> ");
                let _ = io::stdout().flush();

                let result = client
                    .stream_chat(&model, &history, |chunk| {
                        print!("{chunk}");
                        let _ = io::stdout().flush();
                    })
                    .await;

                println!("\n");

                match result {
                    Ok(reply) => {
                        history.push(Message::assistant(reply));
                    }
                    Err(err) => {
                        eprintln!("エラー: {err}\n");
                        history.pop();
                    }
                }
            }
            Err(ReadlineError::Interrupted) => {
                println!("(Ctrl+C: 終了するには /exit または Ctrl+D を入力してください)");
            }
            Err(ReadlineError::Eof) => {
                println!("終了します。");
                break;
            }
            Err(err) => {
                eprintln!("入力エラー: {err}");
                break;
            }
        }
    }
}
