# step3: `[[wikilink]]` をノートへのリンクにする（wikilink.rs）

設計全体は [step0-design.md](step0-design.md) を参照。前提は [step2-markdown.md](step2-markdown.md) まで完了していること。

## この step のゴール

- `[[slug]]` / `[[slug|ラベル]]` を、ノートへのリンク `<a href="slug.html">` にする
- ラベルがない `[[slug]]` は、リンク先ノートの**タイトル**を表示する
- 存在しないノートへのリンクは、クリックできない `<span class="wikilink-broken">` にし、CLI で警告を出す
- コード内の `[[...]]` は変換しない
- 完了時: `cargo run -- ../notes/src salesforce-auth-moc` で、wikilink が `<a href="...html">タイトル</a>` になっている

```mermaid
flowchart LR
  B["Note::body"] --> P["Parser::new_ext<br/>ENABLE_WIKILINKS"]
  P --> M[TextMergeStream]
  M -->|"Start(Link{WikiLink})<br/>Text / End(Link)"| W["resolve_wikilinks<br/>(wikilink.rs)<br/>状態機械"]
  T["titles<br/>slug → タイトル"] --> W
  W -->|イベント列| H[html::push_html]
  W -->|"links / broken_links"| R[Rendered]
  H --> R
```

## この step で決めたこと

| 論点 | 決定 | 理由 |
|---|---|---|
| `[[...]]` の検出 | **pulldown-cmark の `ENABLE_WIKILINKS` ＋ イベント書き換え** | 自作で結合済み `Text` を走査する案では、`\[[a]]` のエスケープ（結合後は `\` が消えている）と、ラベル内の強調（`Text` が分かれる）を正しく扱えない |
| ラベルなしの表示 | **リンク先ノートのタイトル** | AGENTS.md の「タイトルでリンクを張る」。英語の slug より読みやすい |
| 存在しないリンク先 | **`<span class="wikilink-broken">`** | 静的サイトで 404 に飛ばない。見た目は step6 の CSS で変える |
| 警告の出し方 | **ライブラリは `broken_links` を返すだけ。表示は `main.rs`** | step1 からの「ライブラリは I/O をしない」方針 |
| URL の形 | **`slug.html`（相対パス）** | `public/` にフラットに置けば、`file://` で開いても serve でも動く |
| API | **`render_markdown(source, &titles) -> Rendered`** | `links` は step5 のバックリンク、`broken_links` は警告に使う |

## 進め方（TDD）

| 手順 | 内容 | 期待する結果 |
|---|---|---|
| 0 | ブランチの確認 | `engine/step3-wikilink` にいる |
| 1 | `lib.rs` に `wikilink` モジュールを登録 | ― |
| 2 | `markdown.rs` を `Rendered` を返す形に変える（配管） | ― |
| 3 | **Red**: `wikilink.rs` に素通しの実装とテストを書く | `cargo test --lib` で 9 件失敗 |
| 4 | **Green**: 状態機械を実装する | lib 33 件成功 |
| 5 | 統合テストを更新（ファイル → HTML ＋ wikilink 解決） | 統合テスト 2 件成功 |
| 6 | `main.rs` で `titles` を作り、存在しないリンクを警告する | 実ノートの HTML にリンクが出る |
| 7 | clippy / fmt / コミット / PR | 警告なし |

---

## 手順0: ブランチの確認

step3 用のブランチ `engine/step3-wikilink` は作成済み（step2 をマージした master から切ってある）。

```sh
cd ~/ghq/github.com/jacoloves/my-note
git switch engine/step3-wikilink
git status -sb    # ## engine/step3-wikilink と表示されること
```

依存クレートは増やさない（step2 で入れた pulldown-cmark 0.13 の機能だけを使う）。

---

## 手順1: lib.rs にモジュールを登録する

### `engine/src/lib.rs`（`pub mod wikilink;` を追加）

```rust
//! my-note のレンダリングエンジン（ライブラリ部分）。
//!
//! main.rs（CLI）はこのライブラリを呼ぶだけの薄い層にし、
//! ロジックはすべてここに置いてテストしやすくする。

pub mod error;
pub mod markdown;
pub mod note;
pub mod wikilink;
```

---

## 予備知識: `ENABLE_WIKILINKS` が出すイベント

検証時（pulldown-cmark 0.13.6）に実際に出力されたイベント列。`TextMergeStream` を通した後のもの。

```text
入力: "[[moc]]"
  Start(Link { link_type: WikiLink { has_pothole: false }, dest_url: "moc", title: "", id: "" })
  Text("moc")
  End(Link)

入力: "[[moc|**太字**]]"
  Start(Link { link_type: WikiLink { has_pothole: true }, dest_url: "moc", .. })
  Start(Strong) Text("太字") End(Strong)          ← ラベルは Markdown として解析される
  End(Link)

入力: "\[[moc]]"（エスケープ）
  Text("[[moc]]")                                  ← Link にならない

入力: "`[[moc]]`"（インラインコード）
  Code("[[moc]]")                                  ← Link にならない

入力: "| [[a\|b]] |"（テーブルのセル内）
  Start(Link { link_type: WikiLink { has_pothole: true }, dest_url: "a\\", .. })   ← 末尾に \ が残る
  Text("b")
  End(Link)

入力: "[[a|[b](c)]]"（ラベルの中に通常のリンク）
  Text("[[a|") Start(Link { link_type: Inline, dest_url: "c", .. }) Text("b") End(Link) Text("]]")
                                                   ← wikilink にならない（リンクの入れ子は起きない）
```

読み取れること:

- **`has_pothole`**（「pothole」は Wiki 用語でラベル付きリンクのこと）が `false` ならラベルなし。このとき `Text` には slug がそのまま入っている → タイトルに差し替える。
- **`dest_url`** は slug そのもの（`moc`）。`.html` は付かないので、こちらで付ける。
- エスケープ・コードは**パーサの段階で Link にならない**ので、変換層は何もしなくてよい。
- wikilink の中にリンクが入れ子になることはない → 「Start〜End の間にいるか」を1つの状態で持てば足りる。
- テーブルのセル内で `|` をラベルの区切りに使うには `\|` と書く（`|` のままだとセルが分かれる）。このとき `dest_url` の末尾に `\` が残るので、取り除く必要がある。

---

## 手順2: markdown.rs を `Rendered` を返す形に変える

wikilink の変換を差し込む「配管」の変更。変換そのもの（`resolve_wikilinks`）は手順3〜4で書く。

### `engine/src/markdown.rs`（全体を書き換え）

変更点:

1. `Rendered` 構造体を追加し、`render_markdown` の戻り値を `String` → `Rendered` にする。引数に `titles` を追加する。
2. `options()` に `ENABLE_WIKILINKS` を追加する。
3. `events` と `push_html` の間に `resolve_wikilinks` を挟む。
4. テストは `render_markdown("...")` を、ヘルパー `render("...")` に置き換える（ノート一覧は空）。
5. `merges_split_text_events_into_one` の入力を `[b] と [c] を読む` に変える。`[[...]]` は Link になり、Text 結合の確認には使えなくなったため。
6. テスト名の綴り `redners_heanding_and_paragraph` → `renders_heading_and_paragraph`（step2 の写経時の打ち間違いの修正）。

```rust
//! Markdown 本文を HTML に変換する（パイプラインの pass2）。
//!
//! `events` と `push_html` の間に、独自記法の変換層を差し込む。
//! - step3: `[[wikilink]]`（`wikilink.rs`）
//! - step4 以降: `#tag` / mermaid / 数式

use std::collections::HashMap;

use pulldown_cmark::{Event, Options, Parser, TextMergeStream, html};

use crate::wikilink::resolve_wikilinks;

/// 1つのノートを HTML にした結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendered {
    /// 本文の HTML。
    pub html: String,
    /// 存在するノートへのリンク先 slug（出現順。重複を含む）。step5 のバックリンクで使う。
    pub links: Vec<String>,
    /// 存在しないノートへのリンク先（出現順。重複を含む）。警告の表示に使う。
    pub broken_links: Vec<String>,
}

/// 有効にする Markdown 拡張。
///
/// CommonMark にない GFM 系の記法のうち、ノートで使うものだけを有効にする。
/// `[[...]]` の検出には ENABLE_WIKILINKS を使う（変換は `wikilink.rs`）。
/// 数式（ENABLE_MATH）は step8 で扱いを決める。
fn options() -> Options {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_FOOTNOTES);
    options.insert(Options::ENABLE_WIKILINKS);
    options
}

/// Markdown を解析し、隣り合う Text イベントを結合したイベント列を返す。
///
/// pulldown-cmark は `[` や `]` のたびに Text を細切れにする
/// （例: `[b] と [c]` → `[` `b` `]` ` と ` ...）。
/// step4 で `#tag` を1つの文字列の中から探せるよう、ここで結合しておく。
fn events(source: &str) -> impl Iterator<Item = Event<'_>> {
    TextMergeStream::new(Parser::new_ext(source, options()))
}

/// Markdown 文字列を HTML 文字列に変換する。
///
/// - `source`: `Note::body`（frontmatter を除いた本文）を想定する。
/// - `titles`: 全ノートの slug → タイトル。wikilink の存在確認と表示テキストに使う。
///
/// I/O を含まない純粋関数。存在しないリンク先の警告も表示せず、`broken_links` で返す。
pub fn render_markdown(source: &str, titles: &HashMap<String, String>) -> Rendered {
    let (events, wikilinks) = resolve_wikilinks(events(source), titles);

    let mut html_out = String::new();
    html::push_html(&mut html_out, events.into_iter());

    Rendered {
        html: html_out,
        links: wikilinks.links,
        broken_links: wikilinks.broken,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// wikilink を含まない Markdown を HTML にする（ノート一覧は空）。
    fn render(source: &str) -> String {
        render_markdown(source, &HashMap::new()).html
    }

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
        let html = render("# タイトル\n\n本文\n");
        assert_eq!(html, "<h1>タイトル</h1>\n<p>本文</p>\n");
    }

    /// フェンス付きコードブロックに言語のクラスが付く
    #[test]
    fn renders_fenced_code_block_with_language_class() {
        let html = render("```rust\nlet x = 1;\n```\n");
        assert_eq!(
            html,
            "<pre><code class=\"language-rust\">let x = 1;\n</code></pre>\n"
        );
    }

    /// インラインコードと本文の特殊文字はエスケープされる
    #[test]
    fn escapes_special_chars_in_code_and_text() {
        let html = render("`a < b` と x & y\n");
        assert_eq!(html, "<p><code>a &lt; b</code> と x &amp; y</p>\n");
    }

    // ---- Text 結合 ----

    /// `[` `]` で細切れになった Text が1つに結合される
    #[test]
    fn merges_split_text_events_into_one() {
        assert_eq!(texts("[b] と [c] を読む\n"), ["[b] と [c] を読む"]);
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
        let html = render("| a | b |\n|---|---|\n| 1 | 2 |\n");
        assert_eq!(
            html,
            "<table><thead><tr><th>a</th><th>b</th></tr></thead><tbody>\n<tr><td>1</td><td>2</td></tr>\n</tbody></table>\n"
        );
    }

    /// 取り消し線
    #[test]
    fn renders_strikethrough() {
        assert_eq!(render("~~消す~~\n"), "<p><del>消す</del></p>\n");
    }

    /// タスクリスト
    #[test]
    fn renders_task_list() {
        let html = render("- [ ] todo\n- [x] done\n");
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
        let html = render("本文[^1]\n\n[^1]: 注釈\n");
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

#### 解説

- **`Rendered` を返す理由**: HTML だけでなく「このノートからどこへリンクしているか」を pass2 で集める。step5 のバックリンク（「🔗 リンクされているノート」）は、全ノートの `links` を逆向きにたどって作る。
- **`titles: &HashMap<String, String>`**: slug → タイトルの表を**借用**で受け取る。全ノート分の表は1回だけ作り、ノートごとに使い回すため（step5 の `build` で 19 件を順に変換する）。
- **`events.into_iter()`**: `resolve_wikilinks` は `Vec<Event>` を返すので、`push_html` が受け取れる Iterator に変換する。
- **`TextMergeStream` は残す**: step3 では使わないが、step4 の `#tag` 検出で「1つの `Text` の中から `#tag` を探す」ために必要。

---

## 手順3（Red）: 素通しの実装とテストを書いて失敗させる

### `engine/src/wikilink.rs`（新規作成 — Red 版）

Red 版の `resolve_wikilinks` は、イベントを**何も変えずに**返し、wikilink の一覧も空のまま返す。step2 と同じく `todo!()` ではなく「動くが結果が間違っている」状態にして、期待値との差が表示されるようにする。

```rust
//! `[[wikilink]]` をノートへのリンクに書き換える（pass2 の変換層）。
//!
//! `[[...]]` を見つけるのは pulldown-cmark の `ENABLE_WIKILINKS` に任せる。
//! パーサは `[[foo|bar]]` を次のイベント列にする:
//!
//! ```text
//! Start(Link { link_type: WikiLink { has_pothole: true }, dest_url: "foo", .. })
//! Text("bar")
//! End(Link)
//! ```
//!
//! このモジュールは Start〜End の間を見て、次の3つを行う:
//! - リンク先のノートが存在するか確かめる
//! - 存在すれば URL を `foo.html` に付け替える。存在しなければクリックできない `<span>` にする
//! - ラベルがない `[[foo]]` は、表示テキストをノートのタイトルに差し替える

use std::collections::HashMap;

use pulldown_cmark::Event;

/// 1つのノートの中で見つかった wikilink の一覧。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct WikiLinks {
    /// 存在するノートへのリンク先 slug（出現順。重複を含む）。
    pub links: Vec<String>,
    /// 存在しないノートへのリンク先（出現順。重複を含む）。
    pub broken: Vec<String>,
}

/// イベント列の中の wikilink を、ノートへのリンクに書き換える。（Red: まだ素通し）
pub fn resolve_wikilinks<'a>(
    events: impl IntoIterator<Item = Event<'a>>,
    titles: &HashMap<String, String>,
) -> (Vec<Event<'a>>, WikiLinks) {
    let _ = titles;
    (events.into_iter().collect(), WikiLinks::default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::render_markdown;

    /// テスト用のノート一覧（slug → タイトル）。
    fn titles() -> HashMap<String, String> {
        HashMap::from([
            ("moc".to_string(), "MOC".to_string()),
            (
                "evergreen-notes".to_string(),
                "エバーグリーンノート".to_string(),
            ),
            ("amp".to_string(), "A & B <C>".to_string()),
        ])
    }

    /// Markdown を HTML にする（wikilink の一覧は捨てる）。
    fn html(source: &str) -> String {
        render_markdown(source, &titles()).html
    }

    // ---- 存在するノートへのリンク ----

    /// ラベルなしは、ノートのタイトルを表示する
    #[test]
    fn links_to_existing_note_with_its_title() {
        assert_eq!(html("[[moc]]\n"), "<p><a href=\"moc.html\">MOC</a></p>\n");
    }

    /// `|` の後ろがラベルになる
    #[test]
    fn uses_text_after_pipe_as_label() {
        assert_eq!(
            html("[[moc|ハブノート(MOC)]]\n"),
            "<p><a href=\"moc.html\">ハブノート(MOC)</a></p>\n"
        );
    }

    /// ラベルの中の Markdown（強調など）も HTML になる
    #[test]
    fn renders_inline_markup_in_label() {
        assert_eq!(
            html("[[moc|**太字**]]\n"),
            "<p><a href=\"moc.html\"><strong>太字</strong></a></p>\n"
        );
    }

    /// タイトルの特殊文字はエスケープされる
    #[test]
    fn escapes_title_used_as_label() {
        assert_eq!(
            html("[[amp]]\n"),
            "<p><a href=\"amp.html\">A &amp; B &lt;C&gt;</a></p>\n"
        );
    }

    /// 見出しの中の wikilink も変換する（「## [[moc]] の中での位置づけ」の形）
    #[test]
    fn converts_wikilink_in_heading() {
        assert_eq!(
            html("## [[moc]] の中での位置づけ\n"),
            "<h2><a href=\"moc.html\">MOC</a> の中での位置づけ</h2>\n"
        );
    }

    /// テーブルの中では `\|` でラベルを区切れる
    #[test]
    fn converts_escaped_pipe_wikilink_in_table() {
        let source = "| 列 |\n|---|\n| [[moc\\|ハブ]] |\n";
        assert!(
            html(source).contains("<td><a href=\"moc.html\">ハブ</a></td>"),
            "{}",
            html(source)
        );
    }

    // ---- 存在しないノートへのリンク ----

    /// 存在しないノートは span にし、slug をそのまま表示する
    #[test]
    fn marks_missing_note_as_broken() {
        assert_eq!(
            html("[[nope]]\n"),
            "<p><span class=\"wikilink-broken\">nope</span></p>\n"
        );
    }

    /// 存在しないノートでもラベルは表示する
    #[test]
    fn keeps_label_of_broken_link() {
        assert_eq!(
            html("[[nope|ラベル]]\n"),
            "<p><span class=\"wikilink-broken\">ラベル</span></p>\n"
        );
    }

    // ---- 変換しないもの ----

    /// インラインコードの中は変換しない
    #[test]
    fn does_not_convert_inside_inline_code() {
        assert_eq!(html("`[[moc]]`\n"), "<p><code>[[moc]]</code></p>\n");
    }

    /// コードブロックの中は変換しない
    #[test]
    fn does_not_convert_inside_code_block() {
        assert_eq!(
            html("```\n[[moc]]\n```\n"),
            "<pre><code>[[moc]]\n</code></pre>\n"
        );
    }

    /// `\[[...]]` とエスケープしたら変換しない
    #[test]
    fn does_not_convert_escaped_brackets() {
        assert_eq!(html("\\[[moc]]\n"), "<p>[[moc]]</p>\n");
    }

    /// 通常の Markdown リンクはそのまま
    #[test]
    fn keeps_normal_markdown_link() {
        assert_eq!(
            html("[公式](https://example.com)\n"),
            "<p><a href=\"https://example.com\">公式</a></p>\n"
        );
    }

    // ---- 見つかった wikilink の一覧 ----

    /// リンク先を出現順に記録し、存在しないものは broken に分ける
    #[test]
    fn records_links_and_broken_links_in_order() {
        let rendered = render_markdown(
            "[[moc]] [[nope]] [[evergreen-notes|EN]] [[moc]] `[[code]]`\n",
            &titles(),
        );
        assert_eq!(rendered.links, ["moc", "evergreen-notes", "moc"]);
        assert_eq!(rendered.broken_links, ["nope"]);
    }
}
```

```sh
cd engine
cargo test --lib
# test result: FAILED. 24 passed; 9 failed; ...
```

検証時の内訳:

| テスト | Red での結果 | 理由 |
|---|---|---|
| `note::tests::*`（11 件）・`markdown::tests::*`（9 件） | 成功 | 手順2 の配管だけで成り立つ |
| `does_not_convert_inside_inline_code` / `..._code_block` / `does_not_convert_escaped_brackets` / `keeps_normal_markdown_link` | **成功** | 素通しでも成り立つ。Green で「変換しすぎていないか」を見張るテスト |
| `links_to_existing_note_with_its_title` など残り 9 件 | 失敗 | `<a href="moc">moc</a>` のまま（`.html` もタイトルもない）・一覧が空 |

#### 解説: テストの書き方

- **テストは `render_markdown` 経由で HTML を比べる。** `resolve_wikilinks` にイベント列を直接渡すテストも書けるが、イベント列の期待値は長くて読みにくい。HTML なら一目で正しさが分かる。
- `use crate::markdown::render_markdown;`: `crate::` はこのクレート（`my_note_engine`）のルートから辿るパス。`markdown.rs` が `wikilink.rs` を使い、`wikilink.rs` のテストが `markdown.rs` を使う形になるが、Rust のモジュールは相互に参照してよい（循環 import のエラーはない）。
- **`HashMap::from([(k, v), ...])`**: 配列からまとめて `HashMap` を作る（Rust 1.56〜）。`insert` を3回書くより短い。
- **`titles()` に `amp`（`A & B <C>`）を入れる理由**: タイトルを `Text` として流せば `push_html` がエスケープしてくれることを確かめる（`escapes_title_used_as_label`）。`InlineHtml` で生の文字列として出してしまうと、ここでエスケープ漏れが起きる。
- **テーブルのテストだけ `contains`**: テーブル全体の HTML は長く、確かめたいのはセルの中身だけだから。
- **`records_links_and_broken_links_in_order`**: `[[moc]]` を2回書き、`links` が重複を含むことを確認している。重複を除くかどうかはバックリンクを作る step5 で決める（今は「見つかった順にすべて」）。

---

## 手順4（Green）: 状態機械を実装する

### `engine/src/wikilink.rs`（Green 版。テスト部分 `#[cfg(test)] mod tests` 以下は Red 版のまま）

変更は3か所: `use` 行、定数 `BROKEN_OPEN` / `BROKEN_CLOSE` の追加、`State` と `resolve_wikilinks`・`target_slug` の実装。

```rust
//! `[[wikilink]]` をノートへのリンクに書き換える（pass2 の変換層）。
//!
//! `[[...]]` を見つけるのは pulldown-cmark の `ENABLE_WIKILINKS` に任せる。
//! パーサは `[[foo|bar]]` を次のイベント列にする:
//!
//! ```text
//! Start(Link { link_type: WikiLink { has_pothole: true }, dest_url: "foo", .. })
//! Text("bar")
//! End(Link)
//! ```
//!
//! このモジュールは Start〜End の間を見て、次の3つを行う:
//! - リンク先のノートが存在するか確かめる
//! - 存在すれば URL を `foo.html` に付け替える。存在しなければクリックできない `<span>` にする
//! - ラベルがない `[[foo]]` は、表示テキストをノートのタイトルに差し替える

use std::collections::HashMap;

use pulldown_cmark::{CowStr, Event, LinkType, Tag, TagEnd};

/// 存在しないノートへのリンクの開始タグ（step6 の CSS で見た目を変える）。
const BROKEN_OPEN: &str = "<span class=\"wikilink-broken\">";
/// 存在しないノートへのリンクの終了タグ。
const BROKEN_CLOSE: &str = "</span>";

/// 1つのノートの中で見つかった wikilink の一覧。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct WikiLinks {
    /// 存在するノートへのリンク先 slug（出現順。重複を含む）。
    pub links: Vec<String>,
    /// 存在しないノートへのリンク先（出現順。重複を含む）。
    pub broken: Vec<String>,
}

/// 状態機械の状態: いま wikilink の Start〜End の間にいるか。
enum State {
    /// wikilink の外。イベントをそのまま流す。
    Outside,
    /// wikilink の中。
    Inside {
        /// リンク先が存在しない（End を `</span>` に置き換える）。
        broken: bool,
        /// 表示テキストをタイトルに差し替えたので、元の表示テキストを捨てる。
        skip_label: bool,
    },
}

/// イベント列の中の wikilink を、ノートへのリンクに書き換える。
///
/// - `titles`: 全ノートの slug → タイトル（pass1 で作る）。
/// - 戻り値: 書き換えたイベント列と、見つかった wikilink の一覧。
///
/// 通常の Markdown リンク（`[text](url)`）や、コード内の `[[...]]` には触れない
/// （コード内はパーサが `Code` / コードブロックとして扱うので、そもそも Link にならない）。
pub fn resolve_wikilinks<'a>(
    events: impl IntoIterator<Item = Event<'a>>,
    titles: &HashMap<String, String>,
) -> (Vec<Event<'a>>, WikiLinks) {
    let mut out = Vec::new();
    let mut found = WikiLinks::default();
    let mut state = State::Outside;

    for event in events {
        match (&state, event) {
            // ---- wikilink の始まり ----
            (
                State::Outside,
                Event::Start(Tag::Link {
                    link_type: LinkType::WikiLink { has_pothole },
                    dest_url,
                    ..
                }),
            ) => {
                let slug = target_slug(&dest_url);
                match titles.get(&slug) {
                    // リンク先が存在する: <a href="slug.html"> にする。
                    Some(title) => {
                        out.push(Event::Start(Tag::Link {
                            link_type: LinkType::WikiLink { has_pothole },
                            dest_url: CowStr::from(format!("{slug}.html")),
                            title: CowStr::Borrowed(""),
                            id: CowStr::Borrowed(""),
                        }));
                        // ラベルなし（[[slug]]）なら、表示テキストをタイトルにする。
                        if !has_pothole {
                            out.push(Event::Text(CowStr::from(title.clone())));
                        }
                        found.links.push(slug);
                        state = State::Inside {
                            broken: false,
                            skip_label: !has_pothole,
                        };
                    }
                    // リンク先が存在しない: <span class="wikilink-broken"> にする。
                    // ラベルなしの場合は slug がそのまま表示される。
                    None => {
                        out.push(Event::InlineHtml(CowStr::Borrowed(BROKEN_OPEN)));
                        found.broken.push(slug);
                        state = State::Inside {
                            broken: true,
                            skip_label: false,
                        };
                    }
                }
            }

            // ---- wikilink の終わり ----
            (State::Inside { broken, .. }, Event::End(TagEnd::Link)) => {
                out.push(if *broken {
                    Event::InlineHtml(CowStr::Borrowed(BROKEN_CLOSE))
                } else {
                    Event::End(TagEnd::Link)
                });
                state = State::Outside;
            }

            // ---- wikilink の中: タイトルに差し替えたので元の表示テキストは捨てる ----
            (
                State::Inside {
                    skip_label: true, ..
                },
                _,
            ) => {}

            // ---- それ以外: そのまま流す ----
            (_, event) => out.push(event),
        }
    }

    (out, found)
}

/// wikilink のリンク先（`dest_url`）から slug を取り出す。
///
/// テーブルのセル内では `|` がセルの区切りになるため、`[[slug\|ラベル]]` と書く。
/// pulldown-cmark 0.13.6 はこのとき `dest_url` を `slug\`（末尾に `\` が残る）にするので、
/// 末尾の `\` を取り除く。
fn target_slug(dest_url: &str) -> String {
    dest_url.trim_end_matches('\\').to_string()
}

// #[cfg(test)] mod tests { ... } は Red 版のまま
```

```sh
cargo test --lib
# test result: ok. 33 passed; 0 failed; ...
```

### 解説: 状態機械

```mermaid
stateDiagram-v2
  [*] --> Outside
  Outside --> Inside: Start(Link{WikiLink})<br/>存在する → Start(Link{href=slug.html})<br/>存在しない → InlineHtml(span)
  Inside --> Inside: ラベルのイベント<br/>skip_label なら捨てる・それ以外は流す
  Inside --> Outside: End(Link)<br/>broken なら InlineHtml(/span)
  Outside --> Outside: その他のイベント（素通し）
```

| リンク先 | ラベル | 出力 | `State::Inside` |
|---|---|---|---|
| 存在する | なし `[[moc]]` | `<a href="moc.html">MOC</a>`（タイトルを差し込み、元の `Text("moc")` を捨てる） | `broken: false, skip_label: true` |
| 存在する | あり `[[moc\|ハブ]]` | `<a href="moc.html">ハブ</a>`（ラベルのイベントを流す） | `broken: false, skip_label: false` |
| 存在しない | なし `[[nope]]` | `<span class="wikilink-broken">nope</span>`（slug の `Text` をそのまま流す） | `broken: true, skip_label: false` |
| 存在しない | あり `[[nope\|ラベル]]` | `<span class="wikilink-broken">ラベル</span>` | `broken: true, skip_label: false` |

### 解説: 1行ずつ

#### `use pulldown_cmark::{CowStr, Event, LinkType, Tag, TagEnd};`

- `Tag` は `Start(...)` の中身（`Tag::Link { .. }` など）、`TagEnd` は `End(...)` の中身（`TagEnd::Link`）。0.10 以降、End 側はフィールドを持たない別の型になった。
- `CowStr` は pulldown-cmark の文字列型。`Borrowed(&str)`（入力の一部を借用）・`Boxed(Box<str>)`（自前で確保）などの形を持つ。

#### `const BROKEN_OPEN: &str = "<span class=\"wikilink-broken\">";`

- `push_html` には「`<span>` を出す」イベントがないので、`Event::InlineHtml` で**生の HTML** を差し込む。生の HTML はエスケープされないので、ここにはノートから来た文字列（slug など）を混ぜない。固定の文字列だけにしている。
- 存在するリンクの方は `Event::Start(Tag::Link)` を使う。`push_html` が `href` をエスケープしてくれるので、`[[a"b]]` のような変な slug でも HTML が壊れない。

#### `pub struct WikiLinks` / `enum State`

- `WikiLinks` は「見つかったリンクの一覧」。`#[derive(Default)]` で `WikiLinks::default()`（両方とも空の Vec）が作れる。
- `State` は状態機械の状態。`Inside` に2つの bool を持たせ、End のときに何を出すか（`broken`）、ラベルを捨てるか（`skip_label`）を覚えておく。**bool を2つ別々の変数にせず enum の中に入れる**ことで、`Outside` のときにそれらを誤って読むことがなくなる。

#### `pub fn resolve_wikilinks<'a>(events: impl IntoIterator<Item = Event<'a>>, ...) -> (Vec<Event<'a>>, WikiLinks)`

- **`<'a>`**: 入力のイベントと出力のイベントが**同じライフタイム**（元の Markdown 文字列を借用している期間）を持つことを表す。step1 の `split_frontmatter<'a>` と同じ考え方。素通しするイベントはコピーされず、借用のまま出力に移る。
- **`impl IntoIterator`**: `Vec` も Iterator もそのまま渡せる。
- **戻り値をタプルにする理由**: イベント列とリンク一覧の2つを返したいから。Iterator アダプタ（`TextMergeStream` のような形）にすると、リンク一覧を「最後まで回した後で取り出す」仕組みが要り、複雑になる。ノート1件のイベントは数百個なので、`Vec` にまとめても問題ない（下のトレードオフ表）。

#### `match (&state, event) { ... }`

- **状態とイベントの組でパターンマッチする**のがこの関数の中心。「どの状態で、どのイベントが来たら、何を出してどの状態に移るか」が1つの `match` に並ぶので、上の状態遷移図とそのまま対応する。
- `&state` と借用にしているのは、`State` が Copy ではないため。`state` そのものを渡す（ムーブする）と、状態を変えない腕（素通しなど）を通ったあと `state` が空になり、次のループで使えずコンパイルエラーになる。借用なら、腕の中で `state = ...` と書き換えることもできる。
- `event` はムーブで受け取り、`dest_url` などのフィールドを取り出したり、`out.push(event)` で出力に移したりする。
- **腕の順番が意味を持つ。** 上から順に照合されるので、「wikilink の中で `End(Link)` が来た」腕が「wikilink の中のその他（捨てる）」腕より先にある必要がある。逆にすると End まで捨ててしまう。

#### 腕1: `(State::Outside, Event::Start(Tag::Link { link_type: LinkType::WikiLink { has_pothole }, dest_url, .. }))`

- 入れ子のパターンで「Start で、中身が Link で、種類が WikiLink」のときだけ一致させる。通常のリンク（`LinkType::Inline`）はここに一致せず、最後の腕で素通しされる。
- `..` は「残りのフィールド（`title`・`id`）は使わない」。
- `titles.get(&slug)` は `Option<&String>`。`Some` なら存在する、`None` なら存在しない。
- `CowStr::from(format!("{slug}.html"))`: `String` から `CowStr` を作る（`Boxed` になる）。
- `Event::Text(CowStr::from(title.clone()))`: `titles` は借用なので、`title` を出力のイベントに入れるには `clone()` で自分の `String` にする必要がある。`Text` として流すので、`push_html` がエスケープする。

#### 腕2: `(State::Inside { broken, .. }, Event::End(TagEnd::Link))`

- `broken` は `&bool`（`&state` を通して借用しているため）。`*broken` で bool の値を読む。
- `if` を式として使い、`out.push(if ... { A } else { B })` と1回の `push` にまとめている。

#### 腕3: `(State::Inside { skip_label: true, .. }, _) => {}`

- パターンの中に値 `true` を直接書ける。「Inside で skip_label が true なら、イベントが何であれ何もしない（捨てる）」。

#### 腕4: `(_, event) => out.push(event)`

- 残り全部。wikilink の外のイベントと、wikilink の中でラベルを捨てない場合のイベント。

#### `fn target_slug(dest_url: &str) -> String`

- `trim_end_matches('\\')`: 末尾の `\` を取り除く（`'\\'` は `\` 1文字を表す char リテラル）。テーブル内の `[[slug\|ラベル]]` のため。
- **pulldown-cmark のバージョンを上げて、この挙動が直った場合**: 末尾に `\` がなくなるだけなので、この関数は何もしなくなる（壊れない）。テスト `converts_escaped_pipe_wikilink_in_table` がどちらの場合も見張る。

### トレードオフ: 変換層の形

| 観点 | A: `Vec` にまとめて返す（採用） | B: Iterator アダプタ（`TextMergeStream` と同じ形） |
|---|---|---|
| 読みやすさ | `for` と `match` だけで書ける | `impl Iterator for ...` の `next()` の中で状態を持ち回す必要がある |
| リンク一覧の返し方 | タプルで一緒に返すだけ | 最後まで回した後で取り出す仕組みが必要 |
| メモリ | ノート1件のイベントを全部保持する（数百個程度） | 1つずつ流すので最小 |
| step4 以降の変換を足すとき | `Vec` → `Vec` の関数を順に呼ぶ | アダプタを数珠つなぎにする |

ノートは数十件で、1件のイベントも数百個なので、メモリの差は気にしなくてよい。読みやすさを優先して A にした。

---

## 手順5: 統合テストを更新する

`render_markdown` のシグネチャが変わったので、step2 の統合テストを直す。あわせて「`load_notes`（pass1）で作った slug → タイトルの表で wikilink を解決できる」テストを足す。

テスト用ノートは step1 の `tests/fixtures/notes/` の `alpha.md`（アルファ）・`beta.md`（ベータ）をそのまま使う。`gamma.md` は存在しないので、存在しないリンクの確認に使える。

### `engine/tests/render_markdown.rs`（全体を書き換え）

```rust
//! 統合テスト: ファイルから読んだノートの本文を HTML にする（pass1 → pass2）。

use std::collections::HashMap;
use std::path::PathBuf;

use my_note_engine::markdown::render_markdown;
use my_note_engine::note::{load_note, load_notes};

/// テスト用ノートのディレクトリ。
fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/notes")
}

/// 読み込んだノートの本文（frontmatter を除く）を HTML にできる
#[test]
fn renders_body_of_loaded_note() {
    let note = load_note(&fixtures_dir().join("alpha.md")).unwrap();

    let html = render_markdown(&note.body, &HashMap::new()).html;

    // frontmatter（--- created: ... ---）は HTML に出てこない。
    assert_eq!(html, "<h1>アルファ</h1>\n<p>テスト用ノート。</p>\n");
}

/// 読み込んだノート一覧から作った slug → タイトルで、wikilink を解決できる
#[test]
fn resolves_wikilinks_with_titles_of_loaded_notes() {
    let notes = load_notes(&fixtures_dir()).unwrap();
    let titles: HashMap<String, String> = notes
        .iter()
        .map(|note| (note.slug.clone(), note.title.clone()))
        .collect();

    let rendered = render_markdown("[[beta]] と [[gamma]]\n", &titles);

    assert_eq!(
        rendered.html,
        "<p><a href=\"beta.html\">ベータ</a> と <span class=\"wikilink-broken\">gamma</span></p>\n"
    );
    assert_eq!(rendered.links, ["beta"]);
    assert_eq!(rendered.broken_links, ["gamma"]);
}
```

```sh
cargo test
# src/lib.rs のテスト:          33 passed
# tests/load_notes.rs:           4 passed
# tests/render_markdown.rs:      2 passed
```

- `notes.iter().map(|note| (note.slug.clone(), note.title.clone())).collect()`: `(キー, 値)` のタプルの Iterator を `collect` すると `HashMap` になる。変数に型 `HashMap<String, String>` を書いているので、`collect` がどの型を作るか推論できる。
- `use my_note_engine::note::{load_note, load_notes};`: 同じモジュールから2つ取り込むときは `{}` でまとめる。

---

## 手順6: main.rs で `titles` を作り、存在しないリンクを警告する

### `engine/src/main.rs`（全体を書き換え）

変更点: `use std::collections::HashMap;` の追加、冒頭コメントの「step3 時点」への更新、`Some(note) => { ... }` の中身。

```rust
//! my-note エンジンの CLI。
//!
//! step3 時点の使い方:
//! - `cargo run` / `cargo run -- <dir>`         … ノート一覧を表示
//! - `cargo run -- <dir> <slug>`                … そのノートの本文を HTML にして表示
//!   （存在しないノートへの `[[...]]` があれば、標準エラー出力に警告を出す）
//!
//! build / serve サブコマンドは後の step で追加する。

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::ExitCode;

use my_note_engine::markdown::render_markdown;
use my_note_engine::note::load_notes;

fn main() -> ExitCode {
    // 先頭（プログラム名）を飛ばして、引数を順に取り出す。
    let mut args = std::env::args().skip(1);
    // 第1引数でノートのディレクトリを指定できる。省略時は engine/ から見た ../notes/src。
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
                // wikilink の解決に使う「slug → タイトル」の表（step5 で site.rs に移す）。
                let titles: HashMap<String, String> = notes
                    .iter()
                    .map(|note| (note.slug.clone(), note.title.clone()))
                    .collect();

                let rendered = render_markdown(&note.body, &titles);
                print!("{}", rendered.html);

                // 存在しないノートへのリンクは警告にとどめる（HTML は出力済み・終了コードは 0）。
                for target in &rendered.broken_links {
                    eprintln!(
                        "警告: {slug}.md の [[{target}]] のリンク先が見つかりません\n  原因: {} に {target}.md がありません\n  対処: slug の綴りを確認するか、{target}.md を作成してください。",
                        dir.display()
                    );
                }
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

- **`titles` を `Some(note)` の中で作る理由**: slug を指定したときだけ必要だから。step5 で `site.rs` に「全ノートの索引」を作るときに、ここはそちらへ移す。
- `.map(|note| ...)` の `note` は外側の `note`（表示するノート）を**一時的に隠す**（シャドーイング）。クロージャの中だけの名前なので、外の `note` には影響しない。
- **警告でも終了コードは 0（成功）**: 存在しないリンクがあっても HTML は作れるため。AGENTS.md の仕様も「ビルド時に警告」。`print!` は標準出力、`eprintln!` は標準エラー出力なので、`| head` などで HTML だけを流しても警告は端末に出る。

### 実行して確かめる

```sh
cargo run -- ../notes/src salesforce-auth-moc | head -8
```

検証時の出力（抜粋）:

```html
<h1>Salesforce 連携認証 MOC</h1>
<p>Salesforce への外部連携の認証まわり（SOAP <code>login()</code> 廃止から OAuth への移行）を束ねるハブノート。<a href="moc.html">MOC</a> の方針に従い、深掘りは配下のノートに任せる。</p>
<h2>きっかけ</h2>
<ul>
<li><a href="dataloader-cli-oauth.html">DataLoader CLI の OAuth 化（SOAP API login() 廃止対応）</a> — ...</li>
</ul>
```

- `[[moc|MOC]]` → ラベル「MOC」、`[[dataloader-cli-oauth]]` → タイトル「DataLoader CLI の OAuth 化（...）」になっている。
- 検証時、`notes/src/` の 19 件すべてで警告（存在しないリンク）は出なかった。
- `moc.md` の `` `[[...]]` `` はインラインコードなので `<code>[[...]]</code>` のまま。

存在しないリンクの警告は、手元で一時的なノートを作って確かめられる（確認後に消す）。

```sh
printf '# 一時ノート\n\n[[nope]]\n' > ../notes/src/tmp-wikilink-check.md
cargo run -- ../notes/src tmp-wikilink-check
# <h1>一時ノート</h1>
# <p><span class="wikilink-broken">nope</span></p>
# 警告: tmp-wikilink-check.md の [[nope]] のリンク先が見つかりません
#   原因: ../notes/src に nope.md がありません
#   対処: slug の綴りを確認するか、nope.md を作成してください。
rm ../notes/src/tmp-wikilink-check.md
```

---

## 手順7: clippy / fmt / コミット / PR

```sh
cargo fmt
cargo clippy --all-targets -- -D warnings   # 警告なし
cargo test                                  # 全件成功

cd ..
git add engine/src/lib.rs engine/src/markdown.rs engine/src/wikilink.rs engine/src/main.rs engine/tests/render_markdown.rs describe/step3-wikilink.md
git commit -m "engine: step3 [[wikilink]] をノートへのリンクに変換"
git push -u origin engine/step3-wikilink
gh pr create --base master --title "engine: step3 [[wikilink]] をノートへのリンクに変換"
```

---

## 手順8: レビュー指摘への対応（数式の中の wikilink を変換しない）

PR #3 のレビューで「`$$...$$` / `\(...\)` の中の `[[...]]` までリンクになる（AGENTS.md の『数式内の `[[...]]` は解釈しない』に反する）」と指摘された。

### 調べたこと（pulldown-cmark 0.13.6）

| 入力 | 今の挙動 | `ENABLE_MATH` を有効にした場合 |
|---|---|---|
| `$$\n[[moc]]\n$$` | Link になる | `DisplayMath` になり守られる |
| `$$ [[moc]] $$` | Link になる | `DisplayMath` になり守られる |
| `\([[moc]]\)` | Link になる（`\(` はエスケープで `(` になる） | 変わらない（`\(...\)` は未対応） |
| `a $x$ と $5` | そのまま Text | `$x$` が `InlineMath` になる（AGENTS.md にない記法） |

`into_offset_iter()` で取れるイベントのソース上の範囲:

- wikilink の `Start(Link)` の範囲は `[[...]]` 全体（`5..18 "[[moc|**b**]]"`）
- `Code` の範囲はバッククォートを含む。`Start(CodeBlock)` の範囲はフェンスを含むブロック全体

### 決めたこと

| 案 | `$$` | `\(...\)` | 出力の変化 | 採否 |
|---|---|---|---|---|
| **A. ソース上の位置で数式の範囲を除外** | ✅ | ✅ | なし | **採用** |
| B. `ENABLE_MATH` を有効にする | ✅ | ❌ | `<span class="math …">` に変わる（step8 の先取り） | 不採用 |
| C. step8 まで既知の問題として残す | ❌ | ❌ | なし | 不採用 |

```mermaid
flowchart LR
  S[source] --> P["Parser<br/>into_offset_iter"]
  P -->|"(Event, Range)"| M["math_ranges<br/>(math.rs)"]
  M -->|数式の範囲| W
  P -->|"(Event, Range)"| W["resolve_wikilinks<br/>数式内は元の文字列に戻す"]
  W --> T[TextMergeStream] --> H[push_html]
```

- 数式の範囲は**ソース文字列**を走査して求める（`\(` はイベント上では `(` になっていて区別できないため）。
- コード（インラインコード・コードブロック）の範囲の中の区切りは無視する。コード内の `$$` で数式が始まり、後ろの本文の wikilink を巻き込まないようにするため。
- 位置情報は `TextMergeStream` で結合すると失われるので、**wikilink の変換を結合の前に移した**。
- 全 21 ノートの HTML 出力が変更前と完全に一致することを確認した（数式の中に `[[` を書いたノートはまだない）。

### `engine/src/math.rs`（新規作成）

```rust
//! 数式（`$$...$$` / `\(...\)`）がソースのどこにあるかを調べる。
//!
//! AGENTS.md の仕様では、数式の中の `[[...]]` や `#tag` は解釈しない。
//! ところが pulldown-cmark は（`ENABLE_MATH` を有効にしない限り）数式を知らないので、
//! `$$ [[moc]] $$` の `[[moc]]` も wikilink として Link イベントにしてしまう。
//! また `\(` は CommonMark のエスケープとして扱われ、イベント上では `(` になってしまう。
//!
//! そこでイベントではなく**ソース文字列**を走査して、数式の範囲（バイト位置）を求める。
//! wikilink の変換層は、Link イベントのソース上の位置がこの範囲内にあれば変換しない。
//!
//! `ENABLE_MATH` を使わない理由:
//! - `\(...\)` に対応していない（`$...$` / `$$...$$` のみ）
//! - AGENTS.md にない `$x$`（インライン数式）まで有効になってしまう
//! - HTML の出力が `<span class="math ...">` に変わり、step8（KaTeX）の設計を先取りしてしまう

use std::ops::Range;

use pulldown_cmark::{Event, Tag};

/// ディスプレイ数式の区切り（開き・閉じとも同じ）。
const DISPLAY_DELIM: &str = "$$";
/// インライン数式の開き。
const INLINE_OPEN: &str = "\\(";
/// インライン数式の閉じ。
const INLINE_CLOSE: &str = "\\)";

/// ソース中の数式の範囲（区切り記号を含むバイト範囲）を、出現順に返す。
///
/// - `source`: Markdown 本文。
/// - `events`: `source` を `Parser::into_offset_iter` で解析したイベントと、そのソース上の範囲。
///   コード（インラインコード・コードブロック）の範囲を知るためだけに使う。
///
/// コードの中の `$$` や `\(` は数式の区切りとみなさない（コード内の記号で
/// 数式が始まり、後ろの本文の wikilink まで巻き込むのを防ぐため）。
/// 閉じていない区切り（`$$` が1つだけ、など）は数式とみなさない。
pub fn math_ranges(source: &str, events: &[(Event<'_>, Range<usize>)]) -> Vec<Range<usize>> {
    let code = code_ranges(events);
    let mut ranges = Vec::new();
    let mut pos = 0;

    // 開きの区切りを探し、対応する閉じの区切りを探す、を繰り返す。
    while let Some((start, open)) =
        find_delimiter(source, pos, &[DISPLAY_DELIM, INLINE_OPEN], &code)
    {
        // `$$` は `$$` で、`\(` は `\)` で閉じる。
        let close = if open == DISPLAY_DELIM {
            DISPLAY_DELIM
        } else {
            INLINE_CLOSE
        };
        let body_start = start + open.len();

        match find_delimiter(source, body_start, &[close], &code) {
            // 閉じが見つかった: 区切り記号ごと数式の範囲にし、閉じの後ろから続きを探す。
            Some((end, _)) => {
                ranges.push(start..end + close.len());
                pos = end + close.len();
            }
            // 閉じがない: この開きは数式ではない。開きの直後から続きを探す。
            None => pos = body_start,
        }
    }

    ranges
}

/// インラインコード・コードブロックのソース上の範囲（区切りの `` ` `` や ```` ``` ```` を含む）。
fn code_ranges(events: &[(Event<'_>, Range<usize>)]) -> Vec<Range<usize>> {
    events
        .iter()
        .filter_map(|(event, range)| match event {
            // インラインコード（`` `...` ``）。範囲はバッククォートを含む。
            Event::Code(_) => Some(range.clone()),
            // コードブロックは Start の範囲がブロック全体（フェンスを含む）になる。
            Event::Start(Tag::CodeBlock(_)) => Some(range.clone()),
            _ => None,
        })
        .collect()
}

/// `from` 以降で、`delimiters` のどれかが最初に現れる位置と、その区切りを返す。
///
/// - コードの範囲の中は飛ばす。
/// - `\\`（バックスラッシュ自体のエスケープ）は2文字まとめて飛ばす。
///   `\\(` の `\(` を数式の開きと誤認しないため。
///
/// 位置はバイト単位。区切りはすべて ASCII で、UTF-8 では ASCII のバイトが
/// マルチバイト文字の途中に現れることはないので、バイト単位で比較しても誤認しない。
fn find_delimiter(
    source: &str,
    from: usize,
    delimiters: &[&'static str],
    code: &[Range<usize>],
) -> Option<(usize, &'static str)> {
    let bytes = source.as_bytes();
    let mut i = from;

    while i < bytes.len() {
        // コードの中: コードの終わりまで飛ばす。
        if let Some(c) = code.iter().find(|c| c.contains(&i)) {
            i = c.end;
            continue;
        }
        // `\\`: エスケープされたバックスラッシュ。区切りの一部ではない。
        if bytes[i..].starts_with(b"\\\\") {
            i += 2;
            continue;
        }
        if let Some(delimiter) = delimiters
            .iter()
            .find(|d| bytes[i..].starts_with(d.as_bytes()))
        {
            return Some((i, delimiter));
        }
        i += 1;
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use pulldown_cmark::{Options, Parser};

    /// テスト用: ソースを解析して数式の範囲を求め、範囲の中身の文字列で返す。
    fn math_texts(source: &str) -> Vec<&str> {
        let events: Vec<_> = Parser::new_ext(source, Options::empty())
            .into_offset_iter()
            .collect();
        math_ranges(source, &events)
            .into_iter()
            .map(|range| &source[range])
            .collect()
    }

    /// `$$...$$` を区切り記号ごと数式とみなす（行をまたいでもよい）
    #[test]
    fn finds_display_math() {
        assert_eq!(
            math_texts("前 $$x^2$$ 後\n\n$$\na + b\n$$\n"),
            ["$$x^2$$", "$$\na + b\n$$"]
        );
    }

    /// `\(...\)` を区切り記号ごと数式とみなす
    #[test]
    fn finds_inline_math() {
        assert_eq!(
            math_texts("点 \\(Q = dG\\) と \\(d\\)\n"),
            ["\\(Q = dG\\)", "\\(d\\)"]
        );
    }

    /// 閉じていない区切りは数式とみなさない
    #[test]
    fn ignores_unclosed_delimiters() {
        assert!(math_texts("$$ だけ と \\( だけ\n").is_empty());
    }

    /// インラインコード・コードブロックの中の区切りは無視する
    #[test]
    fn ignores_delimiters_inside_code() {
        assert!(math_texts("`$$` と `\\(`\n\n```\n$$\n```\n\n本文 $ だけ\n").is_empty());
    }

    /// コード内の `$$` と本文の `$$` を組み合わせない
    #[test]
    fn does_not_pair_code_delimiter_with_text_delimiter() {
        assert_eq!(math_texts("`$$` と $$a$$\n"), ["$$a$$"]);
    }

    /// `\\(`（バックスラッシュ自体のエスケープ）の後の `(` は数式の開きではない
    #[test]
    fn ignores_escaped_backslash() {
        assert!(math_texts("\\\\(a\\)\n").is_empty());
    }

    /// 日本語（マルチバイト文字）の中でも位置がずれない
    #[test]
    fn handles_multibyte_text() {
        assert_eq!(math_texts("素数 \\(p\\) を法とする\n"), ["\\(p\\)"]);
    }
}
```

### `engine/src/lib.rs` / `markdown.rs` / `wikilink.rs` の変更（差分）

```diff
diff --git a/engine/src/lib.rs b/engine/src/lib.rs
index 619e2cd..df0bf32 100644
--- a/engine/src/lib.rs
+++ b/engine/src/lib.rs
@@ -5,5 +5,6 @@
 
 pub mod error;
 pub mod markdown;
+pub mod math;
 pub mod note;
 pub mod wikilink;
diff --git a/engine/src/markdown.rs b/engine/src/markdown.rs
index e942b0b..d0195c8 100644
--- a/engine/src/markdown.rs
+++ b/engine/src/markdown.rs
@@ -1,14 +1,16 @@
 //! Markdown 本文を HTML に変換する（パイプラインの pass2）。
 //!
 //! `events` と `push_html` の間に、独自記法の変換層を差し込む。
-//! - step3: `[[wikilink]]`（`wikilink.rs`）
+//! - step3: `[[wikilink]]`（`wikilink.rs`）。数式（`math.rs` で範囲を求める）の中は変換しない
 //! - step4 以降: `#tag` / mermaid / 数式
 
 use std::collections::HashMap;
+use std::ops::Range;
 
 use pulldown_cmark::{Event, Options, Parser, TextMergeStream, html};
 
-use crate::wikilink::resolve_wikilinks;
+use crate::math::math_ranges;
+use crate::wikilink::{WikiLinks, resolve_wikilinks};
 
 /// 1つのノートを HTML にした結果。
 #[derive(Debug, Clone, PartialEq, Eq)]
@@ -36,13 +38,27 @@ fn options() -> Options {
     options
 }
 
-/// Markdown を解析し、隣り合う Text イベントを結合したイベント列を返す。
+/// Markdown を解析し、独自記法を変換したイベント列を返す。
 ///
-/// pulldown-cmark は `[` や `]` のたびに Text を細切れにする
-/// （例: `[b] と [c]` → `[` `b` `]` ` と ` ...）。
-/// step4 で `#tag` を1つの文字列の中から探せるよう、ここで結合しておく。
-fn events(source: &str) -> impl Iterator<Item = Event<'_>> {
-    TextMergeStream::new(Parser::new_ext(source, options()))
+/// 1. パーサのイベントを、ソース上の位置（バイト範囲）付きで受け取る
+/// 2. 位置を使って数式の範囲を求め（`math.rs`）、wikilink を変換する（`wikilink.rs`）。
+///    数式の中の wikilink は、元の文字列のまま Text に戻す
+/// 3. 隣り合う Text イベントを結合する。pulldown-cmark は `[` や `]` のたびに Text を
+///    細切れにする（例: `[b] と [c]` → `[` `b` `]` ` と ` ...）。
+///    step4 で `#tag` を1つの文字列の中から探せるよう、ここで結合しておく
+///
+/// 位置情報は結合すると失われるので、位置が要る変換（wikilink）は結合の前に行う。
+fn events<'a>(source: &'a str, titles: &HashMap<String, String>) -> (Vec<Event<'a>>, WikiLinks) {
+    let parsed: Vec<(Event<'a>, Range<usize>)> = Parser::new_ext(source, options())
+        .into_offset_iter()
+        .collect();
+    let math = math_ranges(source, &parsed);
+
+    let (resolved, wikilinks) = resolve_wikilinks(parsed, source, &math, titles);
+    (
+        TextMergeStream::new(resolved.into_iter()).collect(),
+        wikilinks,
+    )
 }
 
 /// Markdown 文字列を HTML 文字列に変換する。
@@ -52,7 +68,7 @@ fn events(source: &str) -> impl Iterator<Item = Event<'_>> {
 ///
 /// I/O を含まない純粋関数。存在しないリンク先の警告も表示せず、`broken_links` で返す。
 pub fn render_markdown(source: &str, titles: &HashMap<String, String>) -> Rendered {
-    let (events, wikilinks) = resolve_wikilinks(events(source), titles);
+    let (events, wikilinks) = events(source, titles);
 
     let mut html_out = String::new();
     html::push_html(&mut html_out, events.into_iter());
@@ -75,7 +91,9 @@ mod tests {
 
     /// イベント列から Text の中身だけを取り出す（Text 結合のテスト用）。
     fn texts(source: &str) -> Vec<String> {
-        events(source)
+        events(source, &HashMap::new())
+            .0
+            .into_iter()
             .filter_map(|event| match event {
                 Event::Text(text) => Some(text.into_string()),
                 _ => None,
diff --git a/engine/src/wikilink.rs b/engine/src/wikilink.rs
index d74ed15..1ad864d 100644
--- a/engine/src/wikilink.rs
+++ b/engine/src/wikilink.rs
@@ -13,8 +13,12 @@
 //! - リンク先のノートが存在するか確かめる
 //! - 存在すれば URL を `foo.html` に付け替える。存在しなければクリックできない `<span>` にする
 //! - ラベルがない `[[foo]]` は、表示テキストをノートのタイトルに差し替える
+//!
+//! ただし数式（`$$...$$` / `\(...\)`）の中の `[[...]]` は変換せず、元の文字列のまま残す
+//! （AGENTS.md の仕様。数式の範囲は `math.rs` が求める）。
 
 use std::collections::HashMap;
+use std::ops::Range;
 
 use pulldown_cmark::{CowStr, Event, LinkType, Tag, TagEnd};
 
@@ -43,25 +47,44 @@ enum State {
         /// 表示テキストをタイトルに差し替えたので、元の表示テキストを捨てる。
         skip_label: bool,
     },
+    /// 数式の中の wikilink の中。Start で元の文字列を出したので、End までの中身はすべて捨てる。
+    InMath,
 }
 
 /// イベント列の中の wikilink を、ノートへのリンクに書き換える。
 ///
+/// - `events`: イベントと、そのソース上の範囲（`Parser::into_offset_iter` の出力）。
+/// - `source`: 解析した Markdown 本文。数式の中の wikilink を元の文字列に戻すのに使う。
+/// - `math`: 数式の範囲（`math::math_ranges` の出力）。
 /// - `titles`: 全ノートの slug → タイトル（pass1 で作る）。
 /// - 戻り値: 書き換えたイベント列と、見つかった wikilink の一覧。
 ///
 /// 通常の Markdown リンク（`[text](url)`）や、コード内の `[[...]]` には触れない
 /// （コード内はパーサが `Code` / コードブロックとして扱うので、そもそも Link にならない）。
 pub fn resolve_wikilinks<'a>(
-    events: impl IntoIterator<Item = Event<'a>>,
+    events: impl IntoIterator<Item = (Event<'a>, Range<usize>)>,
+    source: &'a str,
+    math: &[Range<usize>],
     titles: &HashMap<String, String>,
 ) -> (Vec<Event<'a>>, WikiLinks) {
     let mut out = Vec::new();
     let mut found = WikiLinks::default();
     let mut state = State::Outside;
 
-    for event in events {
+    for (event, range) in events {
         match (&state, event) {
+            // ---- 数式の中の wikilink: 変換せず、元の文字列（`[[...]]`）を Text にする ----
+            (
+                State::Outside,
+                Event::Start(Tag::Link {
+                    link_type: LinkType::WikiLink { .. },
+                    ..
+                }),
+            ) if is_inside(&range, math) => {
+                out.push(Event::Text(CowStr::Borrowed(&source[range])));
+                state = State::InMath;
+            }
+
             // ---- wikilink の始まり ----
             (
                 State::Outside,
@@ -104,6 +127,13 @@ pub fn resolve_wikilinks<'a>(
                 }
             }
 
+            // ---- 数式の中の wikilink の終わり: 中身は Start で出したので何も出さない ----
+            // wikilink の中にリンクは入れ子にならないので、最初の End(Link) が対応する End。
+            (State::InMath, Event::End(TagEnd::Link)) => state = State::Outside,
+
+            // ---- 数式の中の wikilink の中身（ラベルの Text や強調など）は捨てる ----
+            (State::InMath, _) => {}
+
             // ---- wikilink の終わり ----
             (State::Inside { broken, .. }, Event::End(TagEnd::Link)) => {
                 out.push(if *broken {
@@ -130,6 +160,12 @@ pub fn resolve_wikilinks<'a>(
     (out, found)
 }
 
+/// `range`（wikilink のソース上の範囲）が、どれかの数式の範囲に含まれるか。
+fn is_inside(range: &Range<usize>, math: &[Range<usize>]) -> bool {
+    math.iter()
+        .any(|m| m.start <= range.start && range.end <= m.end)
+}
+
 /// wikilink のリンク先（`dest_url`）から slug を取り出す。
 ///
 /// テーブルのセル内では `|` がセルの区切りになるため、`[[slug\|ラベル]]` と書く。
@@ -268,6 +304,60 @@ mod tests {
         );
     }
 
+    // ---- 数式の中は変換しない（AGENTS.md の仕様） ----
+
+    /// 独立した行の `$$` で囲んだディスプレイ数式の中は変換しない
+    #[test]
+    fn does_not_convert_inside_display_math_block() {
+        assert_eq!(html("$$\n[[moc]]\n$$\n"), "<p>$$\n[[moc]]\n$$</p>\n");
+    }
+
+    /// 1行の `$$ ... $$` の中も変換しない（ラベル付き・強調入りでも元の文字列のまま）
+    #[test]
+    fn does_not_convert_inside_inline_display_math() {
+        assert_eq!(
+            html("$$ [[moc|**太字**]] $$\n"),
+            "<p>$$ [[moc|**太字**]] $$</p>\n"
+        );
+    }
+
+    /// `\(...\)` のインライン数式の中も変換しない
+    /// （`\(` の `\` が消えるのは CommonMark のエスケープによるもの。step8 で扱う）
+    #[test]
+    fn does_not_convert_inside_inline_math() {
+        assert_eq!(html("\\([[moc]]\\)\n"), "<p>([[moc]])</p>\n");
+    }
+
+    /// 数式の外の wikilink は、同じ行に数式があっても変換する
+    #[test]
+    fn converts_wikilink_next_to_math() {
+        assert_eq!(
+            html("\\(x\\) と [[moc]]\n"),
+            "<p>(x) と <a href=\"moc.html\">MOC</a></p>\n"
+        );
+    }
+
+    /// コード内の `$$` は数式の区切りにならないので、後ろの wikilink は変換する
+    #[test]
+    fn converts_wikilink_after_dollars_in_code() {
+        assert_eq!(
+            html("`$$` [[moc]] `$$`\n"),
+            "<p><code>$$</code> <a href=\"moc.html\">MOC</a> <code>$$</code></p>\n"
+        );
+    }
+
+    /// 数式の中の wikilink は、リンク・存在しないリンクのどちらにも記録しない
+    #[test]
+    fn does_not_record_wikilinks_inside_math() {
+        let rendered = render_markdown("$$ [[moc]] [[nope]] $$ と \\([[amp]]\\)\n", &titles());
+        assert!(rendered.links.is_empty(), "{:?}", rendered.links);
+        assert!(
+            rendered.broken_links.is_empty(),
+            "{:?}",
+            rendered.broken_links
+        );
+    }
+
     // ---- 見つかった wikilink の一覧 ----
 
     /// リンク先を出現順に記録し、存在しないものは broken に分ける
```

```sh
cd engine
cargo fmt
cargo clippy --all-targets -- -D warnings   # 警告なし
cargo test                                  # lib 46 件 / 統合テスト 6 件 成功
```

---

## この step で決めなかったこと（後の step へ）

| 論点 | いまの挙動 | 決める step |
|---|---|---|
| `links` の重複 | 同じノートへのリンクを2回書けば2回記録する | step5（バックリンク集計） |
| `![[x]]`（Obsidian の埋め込み） | 変換しない（`<img src="x" alt="x">` になる）。今のノートでは使っていない | 必要になったら |
| `[[slug#見出し]]`（見出しへのリンク） | `slug#見出し` という slug として扱い、存在しないリンクになる | 必要になったら |
| リンクの見た目（`wikilink-broken` の色など） | class を付けるだけ | step6（CSS） |
| `slug.html` の置き場所 | 相対パスなので、`public/` 直下にフラットに置く前提 | step6（出力） |
| `\(` の `\` が消える | CommonMark のエスケープで `(` になる（wikilink の除外は `math.rs` がソースを見るので影響しない） | step8（KaTeX） |
| `#tag` を数式の中で展開しない | 結合後の Text には位置情報がないので、`math_ranges` をそのままは使えない | step4（`#tag`） |

## 次の step

step4: `#tag`（`tag.rs`）。結合済みの `Text` の中から `#tag` を探し、タグページへのリンクにする。`C#` / `#1234` / `文末。#tag` / 英字の小文字化（AGENTS.md の `#tag` の仕様）をテストで押さえる。
