# povo マネージャー (Windows)

複数の povo2.0 アカウントをデスクトップでまとめて管理する軽量・高機能な Windows アプリ。
API 通信は Rust 製コアライブラリ [`Berry1126/povo-core`](https://github.com/Berry1126/povo-core) を直接リンクして実行します（Tauri v2 + WebView2 + React / TypeScript）。

> **非公式クライアントです。** KDDI / povo / Circles.life とは無関係で、利用者自身のアカウント管理用途を前提としています。

## 主な機能

- **複数アカウント並列管理・全回線比較**: 同時実行数を 3 に制限したバックグラウンド並列更新、ソート可能な全回線比較テーブル、CSV / JSON エクスポート（認証トークン等の秘密情報は除外）
- **5 バケットデータ残量表示**: 基本 / 追加 / トッピング / ボーナス / プラスの各残量を小数 KB（1024 基準）で精密表示
- **OTP ログインウィザード**: メール / SMS / 追加 PIN の各認証ステップに順に対応
- **トッピング購入 + 隔離 3-D Secure**: ライブカタログ閲覧、確認ダイアログ、二重送信抑止、独立 WebView での 3-D Secure 認証（トークン・ブリッジ非共有）、注文履歴照合
- **請求タイムライン + PDF**: 過去・予定・都度課金の一覧と暗号化 PDF のダウンロード・表示（パスワードは生年月日 `YYYY-MM-DD`）
- **povo 公式ページ連携**: 支払い方法変更・メール変更・契約管理を専用の認証済み WebView で開く（`webfront://` トークン更新対応）
- **180 日ルール（利用停止目安）**: 回線ごとの手動起算日登録（有効期限または購入日＋日数）、停止予定日・契約解除目安の表示、Windows トースト通知
- **Windows ネイティブ統合**: Windows DPAPI によるトークン暗号化、SQLite キャッシュ分離、タスクトレイ常駐、自動起動、4 テーマ（システム / ライト / ダーク / povo カラー）、GitHub Releases 更新確認

## 開発・ビルド

ローカルでは隣接する `../povo-core/crates/povo-core` を参照します。

```powershell
# フロントエンド依存関係インストール
npm.cmd install

# Rust ユニットテスト
cargo test --manifest-path src-tauri/Cargo.toml

# TypeScript 型チェック & フロントエンドビルド
npx.cmd tsc --noEmit
npm.cmd run build

# Tauri Windows ビルド (NSIS / MSI)
npx.cmd tauri build
```
