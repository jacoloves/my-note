//! `#tag` をタグページへのリンクに書き換える（pass2 の変換層）。
//!
//! 結合済みの `Text` の中から `#tag` を探し、`<a class="tag" href="tags/<tag>.html">#tag</a>` にする。
//!
//! タグの規則（AGENTS.md の `#tag` の仕様）:
//! - `#` の直後は英字または日本語（Unicode の「文字」）で始める
//! - 2文字目以降は英数字・`_`・`-`・Unicode の文字
//! - 数字・`_` では始められない（`#1234` のような Issue 番号を誤認しないため）
//! - 直前が英数字なら認識しない（`foo#bar`、URL フラグメント、`C#` を除外するため）
//! - 英字は小文字に正規化する（`#AI` = `#ai`）。日本語は正規化しない
//!
//! 次の場所では変換しない:
//! - コード・数式: そもそも `Text` として届かない（パーサ / `math.rs` が別のイベントにする）
//! - コードブロック: 中身は `Text` で届くので、Start〜End の間を飛ばす
//! - リンク・画像: `<a>` の入れ子は HTML として不正、画像の中身は alt 属性になるため
//!
//! Rust の `regex` クレートは後読み（`(?<!\w)`）に対応していないので、
//! 「直前が英数字か」を見るために `char` を1つずつ見る走査を自作する。

use std::ops::Range;

use pulldown_cmark::{CowStr, Event, Tag, TagEnd};

/// イベント列の中の `#tag` を、タグページへのリンクに書き換える。
///
/// - 戻り値: 書き換えたイベント列と、見つかったタグ（正規化した名前。出現順。重複を含む）。
///   タグは step5 でタグページを作るのに使う。
pub fn resolve_tags<'a>(
    events: impl IntoIterator<Item = Event<'a>>,
) -> (Vec<Event<'a>>, Vec<String>) {
    let mut out = Vec::new();
    let mut tags = Vec::new();
    // タグを探さない要素（リンク・画像・コードブロック）の中にいる深さ。0 なら外。
    let mut skip_depth = 0usize;

    for event in events {
        match &event {
            Event::Start(Tag::Link { .. } | Tag::Image { .. } | Tag::CodeBlock(_)) => {
                skip_depth += 1;
            }
            Event::End(TagEnd::Link | TagEnd::Image | TagEnd::CodeBlock) => {
                skip_depth = skip_depth.saturating_sub(1);
            }
            _ => {}
        }

        match event {
            Event::Text(text) if skip_depth == 0 => push_text_with_tags(text, &mut out, &mut tags),
            event => out.push(event),
        }
    }

    (out, tags)
}

/// Text を、タグの部分とそれ以外に切り分けて出す。
///
/// 例: `本文 #cdn と #web` → Text(`本文 `) / InlineHtml(`<a …>#cdn</a>`) / Text(` と `) / InlineHtml(…)
fn push_text_with_tags<'a>(text: CowStr<'a>, out: &mut Vec<Event<'a>>, tags: &mut Vec<String>) {
    let found = find_tags(&text);
    // タグがなければ Text をそのまま流す（余計なコピーをしない）。
    if found.is_empty() {
        out.push(Event::Text(text));
        return;
    }

    let mut pos = 0;
    for (range, name) in found {
        if pos < range.start {
            out.push(Event::Text(CowStr::from(
                text[pos..range.start].to_string(),
            )));
        }
        out.push(Event::InlineHtml(CowStr::from(tag_link(
            &text[range.clone()],
            &name,
        ))));
        tags.push(name);
        pos = range.end;
    }
    if pos < text.len() {
        out.push(Event::Text(CowStr::from(text[pos..].to_string())));
    }
}

/// タグのリンクの HTML（`<a class="tag" href="tags/cdn.html">#cdn</a>`）。
///
/// - `written`: 書いたままの `#tag`（表示に使う。`#AI` なら `#AI`）。
/// - `name`: 正規化したタグ名（URL に使う。`#AI` なら `ai`）。
///
/// タグに使える文字は英数字・`_`・`-`・Unicode の文字だけで、`<` `>` `&` `"` を含まないので、
/// HTML エスケープは不要。日本語のタグは href に生のまま書く（ブラウザが扱える）。
fn tag_link(written: &str, name: &str) -> String {
    format!("<a class=\"tag\" href=\"tags/{name}.html\">{written}</a>")
}

/// 文字列の中のタグを探し、`#` を含む範囲（バイト位置）と正規化した名前を出現順に返す。
///
/// 文字列の先頭は「直前が英数字ではない」とみなす（直前は別のイベントなので見えない）。
fn find_tags(text: &str) -> Vec<(Range<usize>, String)> {
    let mut found = Vec::new();
    // 直前の文字（`#` の直前が英数字かを見るため）。
    let mut prev: Option<char> = None;
    let mut chars = text.char_indices().peekable();

    while let Some((start, c)) = chars.next() {
        let is_tag_start = c == '#'
            && !prev.is_some_and(|p| p.is_ascii_alphanumeric())
            && chars.peek().is_some_and(|&(_, next)| next.is_alphabetic());

        if !is_tag_start {
            prev = Some(c);
            continue;
        }

        // `#` の後ろの、タグに使える文字を読み進める。
        let mut end = start + c.len_utf8();
        while let Some(&(i, next)) = chars.peek() {
            if !is_tag_char(next) {
                break;
            }
            end = i + next.len_utf8();
            prev = Some(next);
            chars.next();
        }

        let name = normalize(&text[start + c.len_utf8()..end]);
        found.push((start..end, name));
    }

    found
}

/// タグの2文字目以降に使える文字か（英数字・`_`・`-`・Unicode の文字）。
fn is_tag_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-'
}

/// タグ名を正規化する。英字（ASCII）だけを小文字にし、日本語などはそのまま。
fn normalize(name: &str) -> String {
    name.to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use crate::markdown::render_markdown;
    use std::collections::HashMap;

    /// テスト用のノート一覧（slug → タイトル）。wikilink のラベル内のテストに使う。
    fn titles() -> HashMap<String, String> {
        HashMap::from([("moc".to_string(), "MOC".to_string())])
    }

    /// Markdown を HTML にする。
    fn html(source: &str) -> String {
        render_markdown(source, &titles()).html
    }

    /// Markdown から見つかったタグの一覧を返す。
    fn tags(source: &str) -> Vec<String> {
        render_markdown(source, &titles()).tags
    }

    /// タグのリンクの HTML（期待値を書きやすくするため）。
    fn link(written: &str, name: &str) -> String {
        format!("<a class=\"tag\" href=\"tags/{name}.html\">{written}</a>")
    }

    // ---- タグにするもの ----

    /// `#tag` をタグページへのリンクにする
    #[test]
    fn converts_tag_to_link() {
        assert_eq!(html("#cdn\n"), format!("<p>{}</p>\n", link("#cdn", "cdn")));
    }

    /// 本文末尾に並べた複数のタグ（日本語を含む）を変換する
    #[test]
    fn converts_multiple_tags_including_japanese() {
        assert_eq!(
            html("#cdn #キャッシュ #web\n"),
            format!(
                "<p>{} {} {}</p>\n",
                link("#cdn", "cdn"),
                link("#キャッシュ", "キャッシュ"),
                link("#web", "web")
            )
        );
    }

    /// 2文字目以降には数字・`_`・`-` を使える
    #[test]
    fn allows_digits_underscore_and_hyphen_after_first_char() {
        assert_eq!(
            tags("#ai-agent #claude_code #web3 #戦国時代\n"),
            ["ai-agent", "claude_code", "web3", "戦国時代"]
        );
    }

    /// 英字は小文字に正規化する。表示は書いたまま
    #[test]
    fn lowercases_ascii_but_keeps_written_form_for_display() {
        assert_eq!(html("#AI\n"), format!("<p>{}</p>\n", link("#AI", "ai")));
        assert_eq!(tags("#AI #Ai #ai\n"), ["ai", "ai", "ai"]);
    }

    /// 句読点や括弧の直後のタグも認識する
    #[test]
    fn converts_tag_after_punctuation() {
        assert_eq!(
            html("文末。#tag（#paren）\n"),
            format!(
                "<p>文末。{}（{}）</p>\n",
                link("#tag", "tag"),
                link("#paren", "paren")
            )
        );
    }

    /// タグの後ろの句読点はタグに含めない
    #[test]
    fn stops_tag_at_punctuation() {
        assert_eq!(tags("#a、#b。#c.\n"), ["a", "b", "c"]);
    }

    /// 見出しの中のタグも変換する
    #[test]
    fn converts_tag_in_heading() {
        assert_eq!(
            html("## 見出し #tag\n"),
            format!("<h2>見出し {}</h2>\n", link("#tag", "tag"))
        );
    }

    /// 強調の中のタグも変換する
    #[test]
    fn converts_tag_in_emphasis() {
        assert_eq!(
            html("**#tag**\n"),
            format!("<p><strong>{}</strong></p>\n", link("#tag", "tag"))
        );
    }

    /// 見つかったタグを出現順に記録する（重複を含む）
    #[test]
    fn records_tags_in_order() {
        assert_eq!(tags("#b #a\n\n本文 #b\n"), ["b", "a", "b"]);
    }

    // ---- タグにしないもの ----

    /// 数字・`_` で始まるものはタグにしない
    #[test]
    fn does_not_convert_tag_starting_with_digit_or_underscore() {
        assert_eq!(html("#1234 と #_x\n"), "<p>#1234 と #_x</p>\n");
    }

    /// 直前が英数字ならタグにしない（`foo#bar`、`C#`、URL フラグメント）
    #[test]
    fn does_not_convert_after_alphanumeric() {
        assert_eq!(
            html("foo#bar C#と F#言語 page#frag\n"),
            "<p>foo#bar C#と F#言語 page#frag</p>\n"
        );
    }

    /// `#` だけ、`# ` の後ろが空白のものはタグにしない
    #[test]
    fn does_not_convert_lone_hash() {
        assert_eq!(html("a # b と #\n"), "<p>a # b と #</p>\n");
    }

    /// 見出し行の `#` はタグにしない
    #[test]
    fn does_not_treat_heading_marker_as_tag() {
        assert_eq!(html("# タイトル\n"), "<h1>タイトル</h1>\n");
    }

    /// インラインコード・コードブロックの中はタグにしない
    #[test]
    fn does_not_convert_inside_code() {
        assert_eq!(html("`#tag`\n"), "<p><code>#tag</code></p>\n");
        assert_eq!(
            html("```rust\n#[derive(Debug)]\nlet x = #name;\n```\n"),
            "<pre><code class=\"language-rust\">#[derive(Debug)]\nlet x = #name;\n</code></pre>\n"
        );
    }

    /// 数式の中はタグにしない
    #[test]
    fn does_not_convert_inside_math() {
        assert_eq!(
            html("$$ #tag $$ と \\(#tag\\)\n"),
            "<p><span class=\"math-display\"> #tag </span> と <span class=\"math-inline\">#tag</span></p>\n"
        );
        assert!(tags("$$ #tag $$ と \\(#tag\\)\n").is_empty());
    }

    /// 通常のリンクの中はタグにしない（`<a>` の入れ子を防ぐ）
    #[test]
    fn does_not_convert_inside_link() {
        assert_eq!(
            html("[#x](https://example.com)\n"),
            "<p><a href=\"https://example.com\">#x</a></p>\n"
        );
    }

    /// wikilink のラベルの中はタグにしない
    #[test]
    fn does_not_convert_inside_wikilink_label() {
        assert_eq!(html("[[moc|#x]]\n"), "<p><a href=\"moc.html\">#x</a></p>\n");
    }

    /// 画像の代替テキストの中はタグにしない
    #[test]
    fn does_not_convert_inside_image_alt() {
        assert_eq!(
            html("![#x](a.png)\n"),
            "<p><img src=\"a.png\" alt=\"#x\" /></p>\n"
        );
    }

    /// リンクの後ろのタグは変換する（リンクの外に出たら元に戻る）
    #[test]
    fn converts_tag_after_link() {
        assert_eq!(
            html("[a](u) #tag\n"),
            format!("<p><a href=\"u\">a</a> {}</p>\n", link("#tag", "tag"))
        );
    }
}
