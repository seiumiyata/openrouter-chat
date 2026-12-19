# Cloudflare Workers 中継プロキシ（OpenRouter APIキー保護）

OpenRouter の APIキーをブラウザ（`localStorage`）に置かず、**Cloudflare Workers の暗号化 Secrets** で安全に管理するための標準プロキシです。

- フロントエンド（PWA）はこれまで通り **GitHub Pages** (`https://seiumiyata.github.io/openrouter-chat/`) で自動配信
- OpenRouter への通信だけこの Worker を経由し、APIキーをサーバー側で付与

## 1. セットアップ & デプロイ（初回のみ）

```bash
cd worker
npx wrangler login
npx wrangler secret put OPENROUTER_API_KEY
# ↑ 聞かれたら自分の OpenRouter APIキーを貼り付け（チャットやGitには残りません）

# （推奨・任意）簡易アクセストークンを設定すると、URLを知っている他人の利用を防げます
npx wrangler secret put APP_ACCESS_TOKEN

npx wrangler deploy
```

デプロイ完了時に表示される URL（例: `https://openrouter-chat-proxy.<your-subdomain>.workers.dev`）を控えます。

## 2. 動作確認

```bash
curl https://openrouter-chat-proxy.<your-subdomain>.workers.dev/api/health
```

`{"ok":true,"hasKey":true,"tokenRequired":...}` が返ればOKです。

## 3. アプリ（PC-98 AI TERMINAL）側での設定

1. `F4` キー（または `4. SETUP / MODELS`）を開く
2. `PROXY URL` に上で控えた Worker の URL を入力して `ENTER`
3. `APP_ACCESS_TOKEN` を設定した場合は `PROXY TOKEN` にも同じ値を入力して `ENTER`
4. これでブラウザ側に OpenRouter APIキーを保存しなくてもチャット・モデル一覧取得が動きます

## 4. さらに強固にする場合（任意）
- **Cloudflare Access（Zero Trust）** を Worker のドメイン前段に置くと、GoogleログインやメールOTPで自分専用に制限できます（無料枠: 最大50ユーザー）。
- **OpenRouter 側** でも Credit Limit（利用上限額）を設定しておくと二重で安心です。
