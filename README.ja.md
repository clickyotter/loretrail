<h1 align="center">LoreTrail · 知迹</h1>

<p align="center"><strong>解決策を見つけ、判断の理由を残し、元の発言に戻る。</strong></p>
<p align="center"><a href="README.md">English</a> &nbsp;·&nbsp; <a href="README.zh-CN.md">简体中文</a> &nbsp;·&nbsp; <b>日本語</b></p>
<p align="center">
  <a href="https://github.com/clickyotter/loretrail/releases/tag/v0.4.0"><img alt="Download v0.4.0" src="https://img.shields.io/badge/release-v0.4.0-2371AC?style=flat-square"></a>
  <a href="docs/compatibility.md"><img alt="26 readers" src="https://img.shields.io/badge/readers-26-305F99?style=flat-square"></a>
  <a href="https://github.com/clickyotter/loretrail/actions/workflows/macos.yml"><img alt="macOS packages" src="https://github.com/clickyotter/loretrail/actions/workflows/macos.yml/badge.svg?branch=release%2Fv0.4.0"></a>
  <a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-495367?style=flat-square"></a>
</p>

先週、アップロードが `403` で失敗した原因をどのセッションで調べたか、覚えていますか。LoreTrail は **26 種類のエージェント** のローカル履歴を横断検索します。確認した解決策を保存し、根拠になったメッセージに戻れます。Rust、GPUI、SQLite で構築され、ローカル検索にアカウントやモデルの API キーは不要です。

[プロジェクトサイト](https://clickyotter.github.io/loretrail/) · [ブラウザーで試す](https://clickyotter.github.io/loretrail/#demo) · [サンプルの記録 5 を読む](fixtures/providers/codex/sessions/rollout-demo-403.jsonl#L5)

すべての AI コーディングハーネスへの対応を目指しています。ブラウザーのデモでは架空の会話を 3 件使用し、再読み込みでリセットされます。

## ダウンロード

| 環境 | デスクトップ | CLI 同梱の ZIP |
| --- | --- | --- |
| Windows x64 | [LoreTrail.exe](https://github.com/clickyotter/loretrail/releases/download/v0.4.0/LoreTrail.exe) · [sessionctl.exe](https://github.com/clickyotter/loretrail/releases/download/v0.4.0/sessionctl.exe) | [Windows ZIP](https://github.com/clickyotter/loretrail/releases/download/v0.4.0/LoreTrail-v0.4.0-windows-x64.zip) |
| macOS 14+ · Apple Silicon | [DMG](https://github.com/clickyotter/loretrail/releases/download/v0.4.0/LoreTrail-v0.4.0-macos-arm64.dmg) | [arm64 ZIP](https://github.com/clickyotter/loretrail/releases/download/v0.4.0/LoreTrail-v0.4.0-macos-arm64.zip) |
| macOS 14+ · Intel | [DMG](https://github.com/clickyotter/loretrail/releases/download/v0.4.0/LoreTrail-v0.4.0-macos-x86_64.dmg) | [x86_64 ZIP](https://github.com/clickyotter/loretrail/releases/download/v0.4.0/LoreTrail-v0.4.0-macos-x86_64.zip) |

[リリースノート](https://github.com/clickyotter/loretrail/releases/tag/v0.4.0) · [SHA-256](https://github.com/clickyotter/loretrail/releases/download/v0.4.0/SHA256SUMS.txt) · [対応形式](docs/compatibility.md)

> 初めて使う場合は ZIP を展開してください。アプリ、CLI、サンプル、ライセンスを同梱しています。Windows 版は未署名、Mac 版はアドホック署名のみで Apple の公証は受けていません。端末のセキュリティ方針に従ってください。画面と CLI のヘルプは簡体字中国語です。

![Windows 版のデモでアップロード障害の根拠を確認する画面](docs/dashboard.jpg)

## テーマを選ぶ

標準の **Orbit（光轨）** は公式サイトと同じ黒を基調に、シアン、青、紫を使います。サイドバーの **主题市场** を開き、**导入本地主题** から VS Code のカラーテーマ、VSIX、対応する DSH テーマパックを選べます。名前で絞り込み、プレビュー後に **应用并保存** で保存します。Esc でキャンセルできます。

[6 種類の配色を試す](https://clickyotter.github.io/loretrail/#themes) · [対応形式と制限](docs/themes.md) · [テーマを投稿](https://github.com/clickyotter/loretrail/issues/new?template=theme.yml)

取り込むのは静的な配色のみです。拡張機能のコードは実行せず、構文ハイライトとフォントは変更しません。

## この端末の会話を見つける

デスクトップ版は **device** で起動し、現在のユーザーの既知の履歴フォルダーを調べてツール別に表示します。起動中は **45 秒**ごとに再確認します。「扫描本机」で今すぐ確認し、「数据来源」で自動検出を停止できます。許可を取り消したフォルダーは自動で再登録されません。一部の形式ではエクスポートや終了後のスナップショットが必要です。

履歴をローカルで解析し、初期設定ではメタデータのみを保存します。1 件だけ一時的に読むか、複数プロジェクトを含み得るフォルダー単位で本文検索を許可できます。自動検出を使わない場合は `--domain personal` または `--domain demo` で起動してください。

「清理建议」で候補と理由を確認してからローカルにアーカイブできます。重複や 30 日以上前の未確認の履歴も別に表示できます。自動削除は行いません。

## 自分のモデルを使う

デスクトップの「AI 助手」で Codex CLI、Claude Code、OpenAI Chat Completions、OpenAI Responses、Anthropic Messages、Gemini、Ollama を選べます。DeepSeek 用プリセットと JSON ゲートウェイにも対応します。[設定と制限](docs/ai.md)。

接続テストでは固定の短文のみを送信します。キーは実行中のみ保持し、必要なら OS の資格情報ストアに保存できます。本文の利用を許可した会話の「AI 提炼」、知識の「AI 复盘来源」、または同じプロジェクト（自動検出では同じチャネル）から最大 5 件を選んで「AI 复查」を使います。送信先と抜粋を確認してから送信してください。ローカルの CLI も外部サービスを利用する場合があります。

提案は元の発言と照合して保存します。モデルによる自動削除はありません。ローカルアーカイブにはルールの確認とユーザーの承認が必要です。

## 2 分で試す

左下の領域名から `demo` を開くと、**3 プロジェクト、14 件の架空の会話**を試せます。CLI の初期設定も `demo` です。

1. **上传 403** と入力し、3 件の結果から「修复上传 403，排查临时凭证失效」を選びます。
2. 「消息证据」の 5 番目の記録から「采纳为知识」を選択します。判断を自分の言葉で記録できます。元の抜粋は別に保存されます。
3. 「知识库」で「回到原始证据」をクリックすると、メッセージを照合して元の位置を開きます。内容が変わっていれば再確認を求めます。

展開したフォルダーで次の検索も試せます。

```sh
./sessionctl probe
./sessionctl search "上传 403"
./sessionctl search "上传 403" --provider codex
```

Windows では `./sessionctl` の代わりに `.\sessionctl.exe` を使います。検索結果は順に 3 件、2 件です。結果の ID を使って `show <id>` を実行すると、メッセージの参照先を確認できます。

## できること

| 目的 | 操作 |
| --- | --- |
| 過去の調査を探す | エラーコードや識別子を検索して、プロジェクト、クライアント、期間、タグ、アーカイブ状態で絞り込みます。 |
| 履歴を整理する | 提案理由と重複グループを確認し、重要な会話を保護します。一括変更は事前に確認できます。 |
| 判断の経緯を残す | 決定、事実、成果、未完了の作業を記録し、版と引用を保持します。実際の成果物は別に確認してください。 |
| 別のエージェントで再利用する | Markdown を新しいファイルや Obsidian に書き出すか、プロジェクト単位で確認済みの知識を読み取り専用 MCP に共有できます。 |

<details>
<summary>ブラウザーで試す</summary>

[![プロジェクトサイト](docs/infinity.webp)](https://clickyotter.github.io/loretrail/#demo)

</details>

## アーキテクチャ

```mermaid
flowchart TB
    A["既知の履歴と手動で追加した記録"] --> R["26 種のリーダーと範囲確認"]
    R --> I[("SQLite · WAL · FTS5")]
    I --> D["検索・分類・重複判定"]
    D --> U["GPUI · sessionctl"]
    U --> K["確認済みの知識と版"]
    U --> S{"抜粋と送信先を確認"}
    S --> M["CLI またはモデル API"]
    M --> A["引用付きの提案"]
    A --> U
    K --> E["Markdown · MCP"]
    K -.->|"根拠を照合"| R
    U --> P{"プレビューと確認"}
    P --> L["ローカルの整理と監査"]
    P -->|"個別に許可"| C["Codex app-server"]
    C --> V["再確認と索引更新"]
    V --> I
```

リーダーは読み取り専用です。クライアントの履歴を変更する操作は独立した経路を通ります。クライアント、プロファイル、ホスト、元の ID でセッションを識別し、メッセージの位置と内容も照合します。

## 自分の履歴を追加する

- **範囲を指定する。** `--domain personal` で手動登録用の領域を開き、「数据来源」で履歴の専用フォルダーと正確な作業ディレクトリを登録します。初期設定はメタデータのみです。作業ディレクトリのない拡張形式では `@folder` がフォルダー全体の許可を意味します。[対応表](docs/compatibility.md)をご覧ください。
- **保存先を確認する。** ローカルのデータベースは暗号化されません。検索用の本文は直近 30 日間、プロジェクトごとに 100 MiB が上限です。採用した知識や抜粋は別に残ります。個人と会社のデータを分け、MCP ホストや同期先による外部共有に注意してください。
- **操作先を確認する。** ローカルアーカイブと非表示はダッシュボード内だけで有効です。[Codex の履歴操作](docs/compatibility.md#native-codex-actions)には CLI 0.177.1 と明示的な設定が必要です。1 件ずつ確認し、完全削除はアーカイブ済みで保護されていない会話に限り、確認文字列を入力します。他の 25 種類は読み取り専用です。

## ソースからビルド

Rust 1.100.1 とロック済みの依存関係を使用します。Windows GNU では GCC、`windres` と Windows SDK の `fxc.exe` を指す `GPUI_FXC_PATH` が必要です。macOS では Xcode コマンドラインツールを使います。CLI だけの場合、ビルド時に `--workspace` を `-p session-cli` に置き換えます。

```sh
cargo test --locked --workspace --all-features -j 1 -- --test-threads=1
cargo build --locked --release --workspace -j 1
```

[不具合の報告](https://github.com/clickyotter/loretrail/issues)には架空のサンプルとクライアントのバージョンを添え、実際の会話、インデックスや秘密情報は含めないでください。

[利用ガイド · 中国語](docs/接入与使用.md) · [設計 · 中国語](docs/架构与路线图.md) · [検証記録 · 中国語](docs/验证记录.md) · [貢献ガイド](CONTRIBUTING.md) · [MIT](LICENSE) · [第三者ライセンス](THIRD_PARTY/说明.md)
