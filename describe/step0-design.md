# step0: レンダリングエンジン設計メモ

`notes/src/*.md` を HTML 化する自作エンジン（`engine/`、Rust）の設計判断の記録。
各 step の写経手順は `describe/stepN-*.md` に置く。

## 決定事項

| 論点 | 決定 | 主な理由 |
|---|---|---|
| Markdown 解析 | **B2: pulldown-cmark ＋ イベント列の変換層を自作** | CommonMark の正しさはライブラリに任せ、独自記法（`[[...]]`/`#tag`/mermaid/数式）の変換層を自作して学ぶ。コード内か否かをパーサが判定するので誤爆しない |
| 出力方式 | **build（`public/` へ静的生成）＋ serve（配信＋保存時再ビルド）** | 中核は build でテストしやすい。将来の静的ホスティングにもそのまま使える |
| テンプレート | **minijinja** | 再コンパイルなしでデザイン調整できる |
| HTTP サーバ | **std の `TcpListener` で自作** | 依存ゼロ・HTTP/1.1 の学習。ローカル専用なので十分 |
| 依存バージョン | **semver 範囲指定 ＋ `Cargo.lock` をコミット** | バイナリなので lock で再現性を担保する Rust の標準的なやり方 |
| エラー型 | **thiserror** | 自前 enum を簡潔に定義し、「何が・なぜ・どう対処」をメッセージに含める |

参考実装: tokuhirom/64p.org の `regen-index.pl`（`TGP::Notes::regen`）。
あちらは「正規表現で前処理 → Discount で HTML 化」の前処理型（B1）。本エンジンは同じ3パス構成を、イベント変換型で実装する。

## 全体パイプライン

```mermaid
flowchart LR
  A[notes/src/*.md] --> B[pass1: 読込<br/>frontmatter・タイトル・slug]
  B --> C[pass2: Markdown→イベント→変換→HTML<br/>リンク・タグ・バックリンクを記録]
  C --> D[pass3: テンプレート描画]
  D --> E[public/*.html]
  E --> F[serve]
```

wikilink の解決には全ノートのタイトルが必要なので、pass1 で全ノートを先に読む。

## B2 変換層

```mermaid
flowchart LR
  P[pulldown-cmark<br/>Event列] --> M[① 隣接 Text の結合]
  M --> S{② 状態機械<br/>コード内か?}
  S -- コード内 --> K{mermaid?}
  K -- yes --> MM[div.mermaid]
  K -- no --> PASS[素通し]
  S -- 通常テキスト --> W["③ [[...]]→リンク / #tag→タグ / 数式 / URL自動リンク"]
  W --> H[pulldown_cmark::html]
  MM --> H
  PASS --> H
```

注意点:
- pulldown-cmark は `[` `]` 等で Text イベントを細切れにするので、先に結合する。
- Rust の `regex` は後読み `(?<!\w)` 非対応 → `#tag` の「直前が英数字なら無視」は `char` 操作で自作。
- GFM の拡張自動リンク（`<>` で囲まない URL）は pulldown-cmark 非対応 → 自作（step8 の `autolink.rs`。ASCII 以外の文字でも URL を終わらせる）。
- 数式: pulldown-cmark の `ENABLE_MATH` は `$...$` 記法で AGENTS.md の `\(...\)` に合わないので使わない。`math.rs` が `<span class="math-inline/display">` にし、閲覧時に KaTeX で描画する（step4・step8）。

## モジュール構成

```
engine/
├── Cargo.toml / Cargo.lock
├── src/
│   ├── main.rs      # CLI（build / serve）
│   ├── lib.rs
│   ├── error.rs     # thiserror によるエラー型
│   ├── note.rs      # frontmatter・タイトル抽出
│   ├── markdown.rs  # pulldown-cmark ＋ 変換層
│   ├── wikilink.rs  # [[...]] の解析
│   ├── tag.rs       # #tag の解析
│   ├── site.rs      # 全ノート索引・バックリンク・タグ
│   ├── render.rs    # minijinja で HTML 出力
│   └── server.rs    # TcpListener による serve
├── templates/
└── tests/
```

## step 一覧（TDD：各 step はテスト → 実装の順）

| step | 内容 | 主なテスト観点 |
|---|---|---|
| 1 | cargo 初期化・エラー型・frontmatter/タイトル抽出（`note.rs`） | frontmatter 有無・壊れた frontmatter のエラー |
| 2 | Markdown→HTML 素通し＋Text 結合（`markdown.rs`） | 見出し・段落・コード |
| 3 | `[[wikilink]]`（`wikilink.rs`） | 存在/不存在・label・コード内不変換 |
| 4 | `#tag`（`tag.rs`） | `C#` / `#1234` / `文末。#tag` / 小文字化 |
| 5 | サイト索引・バックリンク・タグページ（`site.rs`） | バックリンク集計 |
| 6 | minijinja テンプレート・CSS（`render.rs`） | 出力ファイル |
| 7 | `serve`（`server.rs`）＋自動再ビルド | リクエスト解析の単体テスト |
| 8 | mermaid・数式・URL 自動リンク（`mermaid.rs`・`math.rs`・`autolink.rs`） | コード内不変換・URL の終わり・使うページだけ JS を読む |
| 9 | frontmatter の `updated` の自動更新（`touch.rs`・`touch` サブコマンド・pre-commit フック） | 書き換えない行が変わらない・壊れたノートで止まる |
