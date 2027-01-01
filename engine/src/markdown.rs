//! Markdown 本文を HTML に変換する（パイプラインの pass2）。
//!
//! `events` と `push_html` の間に、独自記法の変換層を差し込む。
//! - 数式を KaTeX に渡す要素にし、不透明にする（`math.rs`）。後ろの層が数式の中を変換しないようにするため、最初に行う
//! - step8: mermaid のコードブロックを `<div class="mermaid">` にする（`mermaid.rs`）
//! - step3: `[[wikilink]]`（`wikilink.rs`）
//! - step8: 生の URL をリンクにする（`autolink.rs`）
//! - step10: 単独の段落の X の投稿 URL を、埋め込みの blockquote にする（`xpost.rs`）
//! - step4: `#tag`（`tag.rs`）

use std::collections::HashMap;

use pulldown_cmark::{Event, Options, Parser, TextMergeStream, html};

use crate::autolink::resolve_autolinks;
use crate::math::protect_math;
use crate::mermaid::resolve_mermaid;
use crate::tag::resolve_tags;
use crate::wikilink::{WikiLinks, resolve_wikilinks};
use crate::xpost::resolve_x_posts;

/// 1つのノートを HTML にした結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendered {
    /// 本文の HTML。
    pub html: String,
    /// 存在するノートへのリンク先 slug（出現順。重複を含む）。step5 のバックリンクで使う。
    pub links: Vec<String>,
    /// 存在しないノートへのリンク先（出現順。重複を含む）。警告の表示に使う。
    pub broken_links: Vec<String>,
    /// タグ（正規化した名前。出現順。重複を含む）。step5 のタグページで使う。
    pub tags: Vec<String>,
    /// 数式があるか。あるページだけ KaTeX を読み込む（step8）。
    pub has_math: bool,
    /// mermaid の図があるか。あるページだけ mermaid.js を読み込む（step8）。
    pub has_mermaid: bool,
    /// X の投稿の埋め込みがあるか。あるページだけ X の widgets.js を読み込む（step10）。
    pub has_x_post: bool,
}

/// 変換層を通した結果（イベント列と、途中で見つかったもの）。
struct Converted<'a> {
    /// `push_html` に渡すイベント列。
    events: Vec<Event<'a>>,
    /// 見つかった wikilink。
    wikilinks: WikiLinks,
    /// 見つかったタグ。
    tags: Vec<String>,
    /// 数式があったか。
    has_math: bool,
    /// mermaid の図があったか。
    has_mermaid: bool,
    /// X の投稿の埋め込みがあったか。
    has_x_post: bool,
}

/// 有効にする Markdown 拡張。
///
/// CommonMark にない GFM 系の記法のうち、ノートで使うものだけを有効にする。
/// `[[...]]` の検出には ENABLE_WIKILINKS を使う（変換は `wikilink.rs`）。
/// 数式は ENABLE_MATH を使わず、`math.rs` で扱う（理由は `math.rs` の先頭のコメント）。
fn options() -> Options {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_FOOTNOTES);
    options.insert(Options::ENABLE_WIKILINKS);
    options
}

/// Markdown を解析し、独自記法を変換したイベント列を返す。
///
/// 1. パーサのイベントを、ソース上の位置（バイト範囲）付きで受け取る
/// 2. 数式の部分を、KaTeX に渡す要素を持つ1つのイベントに置き換える（`math.rs`）。
///    位置が要るのはここだけ（数式の範囲はソース文字列から求める）
/// 3. mermaid のコードブロックを、`<div class="mermaid">` の1つのイベントに置き換える（`mermaid.rs`）
/// 4. wikilink をリンクにする（`wikilink.rs`）
/// 5. 隣り合う Text イベントを結合する。pulldown-cmark は `[` や `]` や `_` のたびに Text を
///    細切れにする（例: `[b] と [c]` → `[` `b` `]` ` と ` ...）ので、
///    URL と `#tag` を1つの文字列の中から探せるようにする
/// 6. 生の URL をリンクにする（`autolink.rs`）。URL の中の `#frag` をタグにしないため、tag より前
/// 7. 自動リンク1つだけの段落のうち、X の投稿の URL を埋め込みにする（`xpost.rs`）。
///    生の URL が autolink でリンクになった後でないと見分けられないので、autolink より後
/// 8. `#tag` をタグページへのリンクにする（`tag.rs`）
fn convert<'a>(source: &'a str, titles: &HashMap<String, String>) -> Converted<'a> {
    let parsed: Vec<_> = Parser::new_ext(source, options())
        .into_offset_iter()
        .collect();
    let (protected, has_math) = protect_math(parsed, source);
    let (diagrams, has_mermaid) = resolve_mermaid(protected);
    let (linked, wikilinks) = resolve_wikilinks(diagrams, titles);
    let merged = TextMergeStream::new(linked.into_iter());
    let autolinked = resolve_autolinks(merged);
    let (embedded, has_x_post) = resolve_x_posts(autolinked);
    let (events, tags) = resolve_tags(embedded);

    Converted {
        events,
        wikilinks,
        tags,
        has_math,
        has_mermaid,
        has_x_post,
    }
}

/// Markdown 文字列を HTML 文字列に変換する。
///
/// - `source`: `Note::body`（frontmatter を除いた本文）を想定する。
/// - `titles`: 全ノートの slug → タイトル。wikilink の存在確認と表示テキストに使う。
///
/// I/O を含まない純粋関数。存在しないリンク先の警告も表示せず、`broken_links` で返す。
pub fn render_markdown(source: &str, titles: &HashMap<String, String>) -> Rendered {
    let converted = convert(source, titles);

    let mut html_out = String::new();
    html::push_html(&mut html_out, converted.events.into_iter());

    Rendered {
        html: html_out,
        links: converted.wikilinks.links,
        broken_links: converted.wikilinks.broken,
        tags: converted.tags,
        has_math: converted.has_math,
        has_mermaid: converted.has_mermaid,
        has_x_post: converted.has_x_post,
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
        convert(source, &HashMap::new())
            .events
            .into_iter()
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
