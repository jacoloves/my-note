//! Markdown 本文を HTML に変換する（パイプラインの pass2）。
//!
//! `events` と `push_html` の間に、独自記法の変換層を差し込む。
//! - step3: `[[wikilink]]`（`wikilink.rs`）。数式（`math.rs` で範囲を求める）の中は変換しない
//! - step4 以降: `#tag` / mermaid / 数式

use std::collections::HashMap;
use std::ops::Range;

use pulldown_cmark::{Event, Options, Parser, TextMergeStream, html};

use crate::math::math_ranges;
use crate::wikilink::{WikiLinks, resolve_wikilinks};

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

/// Markdown を解析し、独自記法を変換したイベント列を返す。
///
/// 1. パーサのイベントを、ソース上の位置（バイト範囲）付きで受け取る
/// 2. 位置を使って数式の範囲を求め（`math.rs`）、wikilink を変換する（`wikilink.rs`）。
///    数式の中の wikilink は、元の文字列のまま Text に戻す
/// 3. 隣り合う Text イベントを結合する。pulldown-cmark は `[` や `]` のたびに Text を
///    細切れにする（例: `[b] と [c]` → `[` `b` `]` ` と ` ...）。
///    step4 で `#tag` を1つの文字列の中から探せるよう、ここで結合しておく
///
/// 位置情報は結合すると失われるので、位置が要る変換（wikilink）は結合の前に行う。
fn events<'a>(source: &'a str, titles: &HashMap<String, String>) -> (Vec<Event<'a>>, WikiLinks) {
    let parsed: Vec<(Event<'a>, Range<usize>)> = Parser::new_ext(source, options())
        .into_offset_iter()
        .collect();
    let math = math_ranges(source, &parsed);

    let (resolved, wikilinks) = resolve_wikilinks(parsed, source, &math, titles);
    (
        TextMergeStream::new(resolved.into_iter()).collect(),
        wikilinks,
    )
}

/// Markdown 文字列を HTML 文字列に変換する。
///
/// - `source`: `Note::body`（frontmatter を除いた本文）を想定する。
/// - `titles`: 全ノートの slug → タイトル。wikilink の存在確認と表示テキストに使う。
///
/// I/O を含まない純粋関数。存在しないリンク先の警告も表示せず、`broken_links` で返す。
pub fn render_markdown(source: &str, titles: &HashMap<String, String>) -> Rendered {
    let (events, wikilinks) = events(source, titles);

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
        events(source, &HashMap::new())
            .0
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
