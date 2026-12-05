# step2: Markdown→HTML の素通しと Text 結合（markdown.rs）

設計全体は [step0-design.md](step0-design.md) を参照。前提は [step1-note-parsing.md](step1-note-parsing.md) まで完了していること。

## この step のゴール

- pulldown-cmark を追加し、`Note::body` を HTML に変換できるようにする（パイプラインの pass2 の土台）
- 細切れになる `Text` イベントを結合しておき、step3（`[[...]]`）・step4（`#tag`）の変換層を差し込める形にする
- テーブル・取り消し線・タスクリスト・脚注の拡張を有効にする
- 完了時: `cargo run -- ../notes/src moc` で、実ノートの本文が HTML として表示される

```mermaid
flowchart LR
  B["Note::body<br/>(step1)"] --> P["Parser::new_ext<br/>options()"]
  P -->|"Event 列<br/>Text が細切れ"| M[TextMergeStream<br/>隣接 Text を結合]
  M -->|"step3 以降:<br/>ここに変換層を差し込む"| H[html::push_html]
  H --> O[HTML 文字列]
```

## この step で決めたこと

| 論点 | 決定 | 理由 |
|---|---|---|
| Text 結合 | **pulldown-cmark 標準の `TextMergeStream`** | 0.13 に同じ目的のアダプタがある。自作する理由がないので、step3 以降の状態機械・変換に集中する |
| 有効にする拡張 | **テーブル・取り消し線・タスクリスト・脚注** | 既存ノートで使う／使いそうな GFM 系記法 |
| 数式・wikilink の拡張 | **今は無効** | `ENABLE_MATH` は `$...$` 記法、`ENABLE_WIKILINKS` は Obsidian 風。AGENTS.md の仕様と合うかを step3 / step8 で検証してから決める |
| HTML の出力 | **pulldown-cmark の `html::push_html` をそのまま使う** | step2 は「素通し」がゴール。独自の出力が要るものは変換層でイベントを差し替える |

## 進め方（TDD）

| 手順 | 内容 | 期待する結果 |
|---|---|---|
| 1 | pulldown-cmark を追加 | `cargo build` が通る |
| 2 | `lib.rs` に `markdown` モジュールを登録 | ― |
| 3 | **Red**: `markdown.rs` に未完成の実装とテストを書く | `cargo test --lib` で 8 件失敗 |
| 4 | **Green**: 実装を仕上げる | lib 20 件成功 |
| 5 | 統合テスト（ファイル → HTML） | 統合テスト 5 件成功 |
| 6 | `main.rs` に「slug を指定すると HTML を表示」を追加 | `cargo run -- ../notes/src moc` で HTML |
| 7 | clippy / fmt / コミット / PR | 警告なし |

---

## 手順0: ブランチの確認

step2 用のブランチ `engine/step2-markdown` は作成済み（master から切ってある）。

```sh
cd ~/ghq/github.com/jacoloves/my-note
git switch engine/step2-markdown
git status -sb    # ## engine/step2-markdown と表示されること
```

---

## 手順1: pulldown-cmark を追加する

```sh
cd engine

# default-features を切り、HTML 出力（html 機能）だけを有効にする。
cargo add pulldown-cmark@0.13 --no-default-features --features html
```

`engine/Cargo.toml` の `[dependencies]` が次のようになっていることを確認する（`cargo add` はアルファベット順に並べる）。

```toml
[dependencies]
pulldown-cmark = { version = "0.13", default-features = false, features = ["html"] }
thiserror = "2"
```

- `version = "0.13"`: 0.x 系の semver では「0.13.x の最新」を意味する（0.14 には上がらない）。検証時は **0.13.6** が `Cargo.lock` に記録された。
- `default-features = false`: pulldown-cmark のデフォルト機能には、同梱のコマンドラインツール用の `getopts` が含まれる。ライブラリとして使うだけなので切り、必要な `html`（`pulldown_cmark::html` モジュール）だけを有効にする。依存クレートが減り、ビルドも速くなる。

---

## 手順2: lib.rs にモジュールを登録する

### `engine/src/lib.rs`（`pub mod markdown;` を追加）

```rust
//! my-note のレンダリングエンジン（ライブラリ部分）。
//!
//! main.rs（CLI）はこのライブラリを呼ぶだけの薄い層にし、
//! ロジックはすべてここに置いてテストしやすくする。

pub mod error;
pub mod markdown;
pub mod note;
```

---

## 手順3（Red）: 未完成の実装とテストを書いて失敗させる

### 予備知識: pulldown-cmark の「イベント列」

pulldown-cmark は Markdown を木構造ではなく、**イベントの列**（`Iterator<Item = Event>`）として返す。検証時に実際に出力されたイベント列は次のとおり。

```text
入力: "# タイトル\n\n本文\n"
  Start(Heading H1), Text("タイトル"), End(Heading), Start(Paragraph), Text("本文"), End(Paragraph)

入力: "[[rust-ownership|所有権]] を読む\n"
  結合前: Start(Paragraph), Text("["), Text("["), Text("rust-ownership|所有権"), Text("]"), Text("]"), Text(" を読む"), End(Paragraph)
  結合後: Start(Paragraph), Text("[[rust-ownership|所有権]] を読む"), End(Paragraph)

入力: "前 `code` 後\n"
  結合前も後も: Start(Paragraph), Text("前 "), Code("code"), Text(" 後"), End(Paragraph)
```

- `[` `]` はリンク記法の候補なので、パーサはそこで `Text` を区切る。このままでは step3 で `[[...]]` を1つの文字列として探せない → **結合が必要**。
- インラインコードは `Text` ではなく `Code` という別のイベントになる。結合は `Text` 同士だけなので、**コード内の `[[...]]` は通常のテキストと混ざらない**。これが step0 で B2（イベント変換型）を選んだ理由そのもの。

### `engine/src/markdown.rs`（新規作成 — Red 版）

Red 版では **拡張は有効にするが、Text 結合と HTML 出力はまだ書かない**。step1 のように `todo!()` で panic させるのではなく、「動くが結果が間違っている」状態にする。こうするとテストの失敗理由が panic ではなく、期待値と実際の値の差として表示される。

> `fn events(...) -> impl Iterator<...>` の中身を `todo!()` にすると、`!`（never 型）は `Iterator` を実装していないのでコンパイルエラーになる。そのため Red 版では、結合していない `Parser` をそのまま返している。

```rust
//! Markdown 本文を HTML に変換する（パイプラインの pass2）。
//!
//! step2 時点では pulldown-cmark の出力をほぼ素通しする。
//! 独自記法（`[[...]]` / `#tag` / mermaid / 数式）の変換は step3 以降で、
//! `events` と `push_html` の間に変換層を差し込んで実装する。

use pulldown_cmark::{Event, Options, Parser};

/// 有効にする Markdown 拡張。
///
/// CommonMark にない GFM 系の記法のうち、ノートで使うものだけを有効にする。
/// 数式（ENABLE_MATH）と wikilink（ENABLE_WIKILINKS）は、step3 / step8 で扱いを決める。
fn options() -> Options {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES); // | a | b |
    options.insert(Options::ENABLE_STRIKETHROUGH); // ~~取り消し~~
    options.insert(Options::ENABLE_TASKLISTS); // - [ ] / - [x]
    options.insert(Options::ENABLE_FOOTNOTES); // 本文[^1] と [^1]: 注釈
    options
}

/// Markdown を解析したイベント列を返す。（Red: まだ Text を結合していない）
fn events(source: &str) -> impl Iterator<Item = Event<'_>> {
    Parser::new_ext(source, options())
}

/// Markdown 文字列を HTML 文字列に変換する。（Red: まだ未実装）
pub fn render_markdown(source: &str) -> String {
    let _ = source;
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// イベント列から Text の中身だけを取り出す（Text 結合のテスト用）。
    fn texts(source: &str) -> Vec<String> {
        events(source)
            .filter_map(|event| match event {
                Event::Text(text) => Some(text.into_string()),
                _ => None,
            })
            .collect()
    }

    // ---- 素通し（CommonMark の基本） ----

    /// 見出しと段落を HTML にできる
    #[test]
    fn renders_heading_and_paragraph() {
        let html = render_markdown("# タイトル\n\n本文\n");
        assert_eq!(html, "<h1>タイトル</h1>\n<p>本文</p>\n");
    }

    /// フェンス付きコードブロックに言語のクラスが付く
    #[test]
    fn renders_fenced_code_block_with_language_class() {
        let html = render_markdown("```rust\nlet x = 1;\n```\n");
        assert_eq!(
            html,
            "<pre><code class=\"language-rust\">let x = 1;\n</code></pre>\n"
        );
    }

    /// インラインコードと本文の特殊文字はエスケープされる
    #[test]
    fn escapes_special_chars_in_code_and_text() {
        let html = render_markdown("`a < b` と x & y\n");
        assert_eq!(html, "<p><code>a &lt; b</code> と x &amp; y</p>\n");
    }

    // ---- Text 結合 ----

    /// `[[...]]` で細切れになった Text が1つに結合される
    #[test]
    fn merges_split_text_events_into_one() {
        assert_eq!(
            texts("[[rust-ownership|所有権]] を読む\n"),
            ["[[rust-ownership|所有権]] を読む"]
        );
    }

    /// インラインコードをまたいでは結合しない（コード内の `[[...]]` を誤変換しないため）
    #[test]
    fn does_not_merge_text_across_inline_code() {
        assert_eq!(texts("前 `[[a]]` 後\n"), ["前 ", " 後"]);
    }

    // ---- 有効にした拡張 ----

    /// テーブル
    #[test]
    fn renders_table() {
        let html = render_markdown("| a | b |\n|---|---|\n| 1 | 2 |\n");
        assert_eq!(
            html,
            "<table><thead><tr><th>a</th><th>b</th></tr></thead><tbody>\n<tr><td>1</td><td>2</td></tr>\n</tbody></table>\n"
        );
    }

    /// 取り消し線
    #[test]
    fn renders_strikethrough() {
        assert_eq!(render_markdown("~~消す~~\n"), "<p><del>消す</del></p>\n");
    }

    /// タスクリスト
    #[test]
    fn renders_task_list() {
        let html = render_markdown("- [ ] todo\n- [x] done\n");
        assert!(
            html.contains("<input disabled=\"\" type=\"checkbox\"/>\ntodo"),
            "{html}"
        );
        assert!(
            html.contains("<input disabled=\"\" type=\"checkbox\" checked=\"\"/>\ndone"),
            "{html}"
        );
    }

    /// 脚注
    #[test]
    fn renders_footnote() {
        let html = render_markdown("本文[^1]\n\n[^1]: 注釈\n");
        assert!(
            html.contains("<sup class=\"footnote-reference\"><a href=\"#1\">1</a></sup>"),
            "{html}"
        );
        assert!(
            html.contains("<div class=\"footnote-definition\" id=\"1\">"),
            "{html}"
        );
    }
}
```

```sh
cargo test --lib
# test result: FAILED. 12 passed; 8 failed; ...
```

検証時の内訳:

| テスト | Red での結果 | 理由 |
|---|---|---|
| `note::tests::*`（step1 の 11 件） | 成功 | 変更していない |
| `does_not_merge_text_across_inline_code` | **成功** | 結合していなくても成り立つ。Green で「結合しすぎていないか」を見張るためのテスト |
| `merges_split_text_events_into_one` | 失敗 | `["[", "[", "rust-ownership\|所有権", "]", "]", " を読む"]` が返る |
| `renders_*` / `escapes_*`（7 件） | 失敗 | `render_markdown` が空文字列を返す |

#### 解説: テストの書き方

- **HTML は原則 `assert_eq!` で全体を比べる。** 「`<h1>` を含むか」だけを見ると、余計なタグや閉じ忘れを見逃す。期待値は手元の pulldown-cmark 0.13.6 で実際に出力された文字列。
- **タスクリストと脚注だけは `contains` で部分一致。** 出力の全体（`<ul>` やリンクの id の付け方）は pulldown-cmark のバージョンで変わりやすく、step2 で確かめたいのは「拡張が有効になっているか」だけだから。第2引数の `"{html}"` は、失敗時に実際の HTML を表示するためのメッセージ。
- **`texts` ヘルパー**: イベント列から `Text` だけを抜き出して `Vec<String>` にする。`text.into_string()` は `CowStr`（借用か所有かを持つ pulldown-cmark の文字列型）を `String` に変換する。
- `events` は非公開（`pub` なし）の関数だが、テストは同じファイル内の子モジュール `tests` にあり、`use super::*;` で非公開の関数も呼べる。

---

## 手順4（Green）: 実装を仕上げる

### `engine/src/markdown.rs`（Green 版。Red 版の `use` 行と `events`・`render_markdown` を書き換える）

変更は3か所。テスト部分（`#[cfg(test)] mod tests` 以下）は Red 版のまま変えない。

```rust
//! Markdown 本文を HTML に変換する（パイプラインの pass2）。
//!
//! step2 時点では pulldown-cmark の出力をほぼ素通しする。
//! 独自記法（`[[...]]` / `#tag` / mermaid / 数式）の変換は step3 以降で、
//! `events` と `push_html` の間に変換層を差し込んで実装する。

use pulldown_cmark::{Event, Options, Parser, TextMergeStream, html};

/// 有効にする Markdown 拡張。
///
/// CommonMark にない GFM 系の記法のうち、ノートで使うものだけを有効にする。
/// 数式（ENABLE_MATH）と wikilink（ENABLE_WIKILINKS）は、step3 / step8 で扱いを決める。
fn options() -> Options {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES); // | a | b |
    options.insert(Options::ENABLE_STRIKETHROUGH); // ~~取り消し~~
    options.insert(Options::ENABLE_TASKLISTS); // - [ ] / - [x]
    options.insert(Options::ENABLE_FOOTNOTES); // 本文[^1] と [^1]: 注釈
    options
}

/// Markdown を解析し、隣り合う Text イベントを結合したイベント列を返す。
///
/// pulldown-cmark は `[` や `]` のたびに Text を細切れにする
/// （例: `[[a]]` → `[` `[` `a` `]` `]` の5つ）。
/// step3 で `[[...]]` を1つの文字列として探せるよう、ここで結合しておく。
fn events(source: &str) -> impl Iterator<Item = Event<'_>> {
    TextMergeStream::new(Parser::new_ext(source, options()))
}

/// Markdown 文字列を HTML 文字列に変換する。
///
/// I/O を含まない純粋関数。入力は `Note::body`（frontmatter を除いた本文）を想定する。
pub fn render_markdown(source: &str) -> String {
    let mut html_out = String::new();
    html::push_html(&mut html_out, events(source));
    html_out
}

// #[cfg(test)] mod tests { ... } は Red 版のまま
```

```sh
cargo test --lib
# test result: ok. 20 passed; 0 failed; ...
```

### 解説: 1行ずつ

#### `use pulldown_cmark::{Event, Options, Parser, TextMergeStream, html};`

- `TextMergeStream` は本来 `pulldown_cmark::utils` モジュールにあるが、クレート直下に再エクスポートされているので `pulldown_cmark::TextMergeStream` で使える。
- `html` はモジュール（関数 `push_html` を持つ）。小文字のものは rustfmt の並び順で末尾に来る。

#### `fn options() -> Options`

- `Options` はビットフラグ（複数の ON/OFF を1つの整数で持つ型）。`Options::empty()` で全部 OFF から始め、`insert` で1つずつ ON にする。
- `Options::all()` で全部 ON にもできるが、`ENABLE_SMART_PUNCTUATION`（`"` を `“”` に変える）や `ENABLE_MATH` まで有効になり、意図しない変換が起きる。**使うものだけを明示的に列挙する**ほうが、何が有効か一目で分かる。

#### `fn events(source: &str) -> impl Iterator<Item = Event<'_>>`

- **`impl Iterator<...>`**: 「何かしらの Iterator を返す」という書き方。実際の型は `TextMergeStream<'_, Parser<'_>>` だが、呼び出し側にそれを見せない。step3 で間に変換層を挟んで型が変わっても、シグネチャを変えずに済む。
- **`Event<'_>`**: イベントは `source` の文字列を**コピーせずに借用**する（`Text(Borrowed("本文"))`）。`'_` は「引数 `source` と同じライフタイム」をコンパイラに推論させる省略記法。つまり「`source` が生きている間だけ使えるイベント列」。
- **`TextMergeStream::new(parser)`**: 隣り合う `Text` を1つにまとめる Iterator アダプタ。結合が起きたときだけ新しい文字列を確保し（`Text(Boxed(...))`）、それ以外は借用のまま流す。`Code` や `Start`/`End` は素通しするので、コード内の文字列とは結合されない。
- **Iterator は遅延評価**: この関数を呼んだだけではまだ解析は始まらない。`push_html` や `collect` が1つずつ取り出すたびに、パーサが少しずつ進む。

#### `pub fn render_markdown(source: &str) -> String`

- `html::push_html(&mut String, iter)` は、イベントを1つずつ HTML に変換して **既存の `String` に追記** する（戻り値なし）。新しい `String` を返す API ではないので、先に空の `String` を用意して `&mut` で渡す。
- `&`・`<`・`>`・`"` のエスケープは `push_html` がやってくれる（テスト `escapes_special_chars_in_code_and_text`）。
- **Markdown 内の生 HTML（`<b>x</b>` など）はエスケープされずにそのまま出力される**（CommonMark の仕様）。自分のノートだけを入力するので許容する（下のトレードオフ表）。
- `note.rs` と同じく I/O を持たない純粋関数にしてあるので、テストは文字列を渡すだけで書ける。

---

## 手順5: 統合テスト（ファイル → HTML）

step1 のテスト用ノート `tests/fixtures/notes/alpha.md` をそのまま使い、「`load_note`（pass1）→ `render_markdown`（pass2）」がつながることを確かめる。

### `engine/tests/render_markdown.rs`（新規作成）

```rust
//! 統合テスト: ファイルから読んだノートの本文を HTML にする（pass1 → pass2）。

use std::path::PathBuf;

use my_note_engine::markdown::render_markdown;
use my_note_engine::note::load_note;

/// 読み込んだノートの本文（frontmatter を除く）を HTML にできる
#[test]
fn renders_body_of_loaded_note() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/notes/alpha.md");
    let note = load_note(&path).unwrap();

    let html = render_markdown(&note.body);

    // frontmatter（--- created: ... ---）は HTML に出てこない。
    assert_eq!(html, "<h1>アルファ</h1>\n<p>テスト用ノート。</p>\n");
}
```

```sh
cargo test
# src/lib.rs のテスト:          20 passed
# tests/load_notes.rs:           4 passed
# tests/render_markdown.rs:      1 passed
```

- パスは `tests/fixtures/...`（`tests` の **s** を忘れない。step1 でハマったところ）。
- frontmatter を除くのは step1 の `parse_note` の仕事。ここでは「`body` を渡せば frontmatter が HTML に混ざらない」ことだけを確かめている。
- タイトル行 `# アルファ` が `<h1>` として本文に残るのは step1 の決定どおり（テンプレートで二重表示になるなら step6 で調整する）。

---

## 手順6: main.rs で HTML を表示する

### `engine/src/main.rs`（step1 の内容を置き換え）

第2引数に slug を渡すと、そのノートの HTML を表示するようにする。

```rust
//! my-note エンジンの CLI。
//!
//! step2 時点の使い方:
//! - `cargo run` / `cargo run -- <dir>`         … ノート一覧を表示
//! - `cargo run -- <dir> <slug>`                … そのノートの本文を HTML にして表示
//!
//! build / serve サブコマンドは後の step で追加する。

use std::path::PathBuf;
use std::process::ExitCode;

use my_note_engine::markdown::render_markdown;
use my_note_engine::note::load_notes;

fn main() -> ExitCode {
    // 先頭（プログラム名）を飛ばして、引数を順に取り出す。
    let mut args = std::env::args().skip(1);
    // 第1引数: ノートのディレクトリ。省略時は engine/ から見た ../notes/src。
    let dir = args
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("../notes/src"));
    // 第2引数: HTML を表示したいノートの slug（省略可）。
    let slug = args.next();

    let notes = match load_notes(&dir) {
        Ok(notes) => notes,
        Err(err) => {
            // panic させず、詳細なメッセージを表示して終了コード 1 で終える。
            eprintln!("エラー: {err}");
            return ExitCode::FAILURE;
        }
    };

    match slug {
        // slug なし: step1 と同じく一覧を表示する。
        None => {
            for note in &notes {
                println!(
                    "{}\t{}\t(created: {}, updated: {})",
                    note.slug,
                    note.title,
                    note.created.as_deref().unwrap_or("-"),
                    note.updated.as_deref().unwrap_or("-"),
                );
            }
            println!("{} 件のノートを読み込みました", notes.len());
            ExitCode::SUCCESS
        }
        // slug あり: そのノートの本文を HTML にして表示する。
        Some(slug) => match notes.iter().find(|note| note.slug == slug) {
            Some(note) => {
                print!("{}", render_markdown(&note.body));
                ExitCode::SUCCESS
            }
            None => {
                eprintln!(
                    "エラー: slug `{slug}` のノートが見つかりませんでした\n  原因: {} に {slug}.md がありません\n  対処: slug を省略して実行し、一覧から正しい slug を確認してください。",
                    dir.display()
                );
                ExitCode::FAILURE
            }
        },
    }
}
```

```sh
cargo run -- ../notes/src moc | head -8
# <h1>MOC（Map of Content / ハブノート）</h1>
# <p>同じ話題領域に属する複数の原子ノートを、見取り図のように束ねるノート。…</p>
# <h2>役割</h2>
# <ul>
# <li>ハブノート自身には深掘りした内容を書かない。</li>
# <li>配下のノートを <code>[[...]]</code> でリンクし、それぞれの位置づけや違いを一言でまとめる。</li>
# <li>フォルダ階層の代わりに、リンクで「入口」を作る。[[evergreen-notes]] の「連想的オントロジー優先」を実践する方法の一つ。</li>
# </ul>

cargo run -- ../notes/src nope    # 存在しない slug
# エラー: slug `nope` のノートが見つかりませんでした
#   原因: ../notes/src に nope.md がありません
#   対処: slug を省略して実行し、一覧から正しい slug を確認してください。
echo $?   # → 1
```

上の出力で、step3 の仕事がはっきり見える。

- `<code>[[...]]</code>`: インラインコード内の `[[...]]` → **変換してはいけない**（すでに `Code` イベントとして分かれている）
- `[[evergreen-notes]]`: 本文中の `[[...]]` → **step3 でリンクに変換する**（結合済みの `Text` の中にある）

### 解説

- `std::env::args().skip(1)`: `args()` の先頭はプログラム自身のパスなので飛ばす。`let mut args` にして `next()` を呼ぶたびに次の引数が取れる（step1 の `nth(1)` は1つしか取れない）。
- `let notes = match ... { Ok(notes) => notes, Err(err) => { ...; return ...; } };`: エラーなら早期 return し、成功なら値を取り出して先に進む書き方。`?` 演算子は `main` が `Result` を返さないと使えないので、step1 と同じ理由（エラーを Display 形式で出したい）でこの形にしている。
- `notes.iter().find(|note| note.slug == slug)`: 最初に条件を満たす要素を `Option<&Note>` で返す。ノートは数十件なので線形探索で十分（step5 の `site.rs` で slug → ノートの索引を作る）。
- `print!`（`println!` ではない）: `render_markdown` の出力は末尾に改行を含んでいるので、改行を足さない。

---

## 手順7: 仕上げとコミット・PR

```sh
cargo fmt
cargo clippy --all-targets   # 警告ゼロを確認
cargo test                   # lib 20 件 + 統合 5 件すべて成功

cd ..
git add engine/ describe/
git status    # Cargo.toml・Cargo.lock・src/markdown.rs・tests/render_markdown.rs・describe/step2-markdown.md が含まれること
git commit -m "engine: step2 Markdown→HTML の素通しと Text 結合"
git push -u origin engine/step2-markdown
gh pr create --base master --fill
```

エンジンのコードを含むので、master ではなくブランチから PR を作る（AGENTS.md の方針）。

---

## 設計判断のトレードオフ

| 論点 | 採用 | 代替案 | 採用理由 |
|---|---|---|---|
| Text 結合 | `TextMergeStream`（標準） | 自作の Iterator アダプタ（`Peekable` で次を覗く）／一度 `Vec<Event>` に集めて結合 | コードもテストも最小。自作は Iterator 実装の練習になるが、step3 の状態機械で同じことを学べる。`Vec` 方式は読みやすいが、ストリームでなくなる |
| 変換層の形 | `events()` が `impl Iterator` を返し、step3 以降で Iterator を重ねる | 全イベントを `Vec` にしてから書き換える | 後から変換層を足してもシグネチャが変わらない。`Vec` 方式は「前後のイベントを見る」処理が書きやすいので、step3 で必要になったら切り替えを検討する |
| 拡張の指定 | 使うものを列挙 | `Options::all()` | スマート引用符・数式などの意図しない変換を避ける |
| 生 HTML | そのまま出力 | エスケープする／タグを除去する（ammonia 等でサニタイズ） | 入力は自分のノートだけで、ローカル閲覧が前提。他人の Markdown を表示する用途になったらサニタイズを入れる |
| pulldown-cmark の features | `html` だけ | デフォルト（`getopts` を含む） | 使わない依存を入れない |
| CLI の引数解析 | `std::env::args()` を手で取り出す | `clap` を追加 | 引数が2つだけ。build / serve のサブコマンドを足す step で `clap` を検討する |

## 次の step

step3: `[[wikilink]]` の解析（`wikilink.rs`）。結合済みの `Text` から `[[slug]]` / `[[slug|表示]]` を探してリンクに変換する。コード内（`Code` / コードブロック中の `Text`）は変換しない。pulldown-cmark の `ENABLE_WIKILINKS` を使う案と、自作する案を比べてから決める。
