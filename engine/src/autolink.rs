//! 本文中の生の URL（`https://...`）をリンクにする（pass2 の変換層）。
//!
//! pulldown-cmark が対応しているのは CommonMark の `<https://...>` だけで、
//! GFM の「拡張自動リンク」（`<>` で囲まない URL）には対応していない。そこで結合済みの
//! `Text` から URL を探し、`Start(Link)` / `Text` / `End(Link)` の3つのイベントに置き換える。
//!
//! URL の規則（GFM の拡張自動リンクに、日本語の文章向けの規則を足したもの）:
//! - `http://` か `https://` で始まり、その直後は英数字（`https://` だけの文字列はリンクにしない）
//! - 直前が英数字なら認識しない（`xhttps://` のような語の途中を除外する。`#tag` と同じ考え方）
//! - 空白・`<`・制御文字・**ASCII 以外の文字**で終わる。
//!   `本体はhttps://example.com/です` の `です` や、全角の `。` `）` を URL に含めないため
//! - 末尾の `?` `!` `.` `,` `:` `;` `*` `_` `~` `'` `"` は URL に含めない（文の句読点とみなす）
//! - 末尾の `)` は、URL の中の `(` と対応していなければ含めない
//!   （`(https://example.com/)` の `)` は外し、`https://ja.wikipedia.org/wiki/A_(B)` の `)` は残す）
//!
//! 次の場所では変換しない:
//! - コード・数式: そもそも `Text` として届かない（パーサ / `math.rs` が別のイベントにする）
//! - mermaid: `mermaid.rs` が `Html` イベントにするので届かない
//! - コードブロック: 中身は `Text` で届くので、Start〜End の間を飛ばす
//! - リンク・画像: すでにリンクの中（`[https://a](https://a)`・`<https://a>`）なので、入れ子にしない
//!
//! この層を `#tag`（`tag.rs`）より**前**に置く。`https://example.com/#frag` の `#frag` は
//! `/` の直後なのでタグの規則に当てはまってしまうが、先にリンクにしておけば、
//! `tag.rs` はリンクの中を飛ばすので、タグにならない。

use std::ops::Range;

use pulldown_cmark::{CowStr, Event, LinkType, Tag, TagEnd};

/// URL の始まりとして認める文字列。
const SCHEMES: [&str; 2] = ["https://", "http://"];

/// URL の末尾にあっても URL に含めない文字（文の句読点とみなす）。
const TRAILING_PUNCTUATION: [char; 11] = ['?', '!', '.', ',', ':', ';', '*', '_', '~', '\'', '"'];

/// イベント列の中の生の URL を、リンクのイベントに書き換える。
///
/// 隣り合う `Text` が結合済み（`TextMergeStream` を通した後）であることを前提にする。
/// 結合前だと、pulldown-cmark が `_` などで切った Text の境目で URL が途切れてしまう。
pub fn resolve_autolinks<'a>(events: impl IntoIterator<Item = Event<'a>>) -> Vec<Event<'a>> {
    let mut out = Vec::new();
    // URL を探さない要素（リンク・画像・コードブロック）の中にいる深さ。0 なら外。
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
            Event::Text(text) if skip_depth == 0 => push_text_with_links(text, &mut out),
            event => out.push(event),
        }
    }

    out
}

/// Text を、URL の部分とそれ以外に切り分けて出す。
///
/// 例: `本体は https://a.jp/ 。` → Text(`本体は `) / Start(Link) / Text(`https://a.jp/`) / End(Link) / Text(` 。`)
fn push_text_with_links<'a>(text: CowStr<'a>, out: &mut Vec<Event<'a>>) {
    let found = find_urls(&text);
    // URL がなければ Text をそのまま流す（余計なコピーをしない）。
    if found.is_empty() {
        out.push(Event::Text(text));
        return;
    }

    let mut pos = 0;
    for range in found {
        if pos < range.start {
            out.push(Event::Text(CowStr::from(
                text[pos..range.start].to_string(),
            )));
        }
        let url = text[range.clone()].to_string();
        // href の属性値と表示テキストのエスケープは push_html に任せる
        // （`&` → `&amp;`、`"` → `&quot;` など）。
        out.push(Event::Start(Tag::Link {
            link_type: LinkType::Autolink,
            dest_url: CowStr::from(url.clone()),
            title: CowStr::Borrowed(""),
            id: CowStr::Borrowed(""),
        }));
        out.push(Event::Text(CowStr::from(url)));
        out.push(Event::End(TagEnd::Link));
        pos = range.end;
    }

    if pos < text.len() {
        out.push(Event::Text(CowStr::from(text[pos..].to_string())));
    }
}

/// 文字列の中の URL を探し、その範囲（バイト位置）を出現順に返す。
///
/// 文字列の先頭は「直前が英数字ではない」とみなす（直前は別のイベントなので見えない）。
pub fn find_urls(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut pos = 0;

    while pos < text.len() {
        // 次の URL の始まりの候補（どちらかのスキームが最初に現れる位置）。
        let Some(start) = SCHEMES.iter().filter_map(|s| find_from(text, pos, s)).min() else {
            break;
        };

        match url_end(text, start) {
            // URL だった: 範囲を記録し、その後ろから続きを探す。
            Some(end) => {
                found.push(start..end);
                pos = end;
            }
            // URL ではなかった（直前が英数字、スキームの直後が英数字でない）:
            // 1文字だけ進めて探し直す。スキームは ASCII なので start + 1 は文字の境界。
            None => pos = start + 1,
        }
    }

    found
}

/// `from` 以降で `pattern` が最初に現れる位置（バイト単位）。
fn find_from(text: &str, from: usize, pattern: &str) -> Option<usize> {
    text[from..].find(pattern).map(|i| from + i)
}

/// `start` から始まる URL の終わりの位置を返す。URL として認めないなら `None`。
fn url_end(text: &str, start: usize) -> Option<usize> {
    // 直前が英数字なら、語の途中なので URL ではない
    if text[..start]
        .chars()
        .next_back()
        .is_some_and(|c| c.is_ascii_alphanumeric())
    {
        return None;
    }

    // どちらのスキームで始まっているか（`https://` を先に調べる）。
    let scheme = SCHEMES.iter().find(|s| text[start..].starts_with(*s))?;
    let host_start = start + scheme.len();

    // スキームの直後（ホスト名の先頭）は英数字でなければならない
    if !text[host_start..]
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphanumeric())
    {
        return None;
    }

    // URL に使える文字が続く限り読み進める。
    let end = text[host_start..]
        .char_indices()
        .find(|&(_, c)| !is_url_char(c))
        .map_or(text.len(), |(i, _)| host_start + i);

    Some(start + trim_trailing(&text[start..end]).len())
}

/// URL の中に現れてよい文字か。ASCII の表示できる文字（空白・制御文字を除く）のうち `<` 以外。
fn is_url_char(c: char) -> bool {
    c.is_ascii_graphic() && c != '<'
}

/// URL の末尾から、文の句読点と対応しない `)` を取り除く。
///
/// 両方が混ざることがある（`(https://a.jp/).` → `.` を外すと `)` が末尾に来る）ので、
/// 取り除くものがなくなるまで繰り返す。
fn trim_trailing(url: &str) -> &str {
    let mut url = url;
    loop {
        let Some(last) = url.chars().next_back() else {
            return url;
        };
        let remove = TRAILING_PUNCTUATION.contains(&last)
            || (last == ')' && url.matches('(').count() < url.matches(')').count());
        if !remove {
            return url;
        }
        // 末尾の文字は ASCII（1バイト）なので、1バイト縮めれば文字の境界のまま。
        url = &url[..url.len() - 1];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::render_markdown;
    use std::collections::HashMap;

    /// テスト用: 文字列の中の URL を、範囲の中身の文字列で返す。
    fn urls(text: &str) -> Vec<&str> {
        find_urls(text)
            .into_iter()
            .map(|range| &text[range])
            .collect()
    }

    /// テスト用: Markdown を HTML にする（ノート一覧は空）。
    fn html(source: &str) -> String {
        render_markdown(source, &HashMap::new()).html
    }

    // ---- URL の範囲（find_urls） ----

    /// https と http の URL を見つける
    #[test]
    fn finds_http_and_https_urls() {
        assert_eq!(
            urls("https://example.com/a と http://127.0.0.1:3000/"),
            ["https://example.com/a", "http://127.0.0.1:3000/"]
        );
    }

    /// 空白・日本語（ASCII 以外の文字）で URL が終わる
    #[test]
    fn stops_at_whitespace_and_non_ascii() {
        assert_eq!(
            urls("本体はhttps://example.com/です。 https://a.jp/b 。"),
            ["https://example.com/", "https://a.jp/b"]
        );
    }

    /// 全角の括弧・句読点で URL が終わる
    #[test]
    fn stops_at_full_width_punctuation() {
        assert_eq!(urls("（https://example.com/）、"), ["https://example.com/"]);
    }

    /// 末尾の句読点は URL に含めない
    #[test]
    fn trims_trailing_punctuation() {
        assert_eq!(
            urls("see https://example.com/a. or https://example.com/b, ok?"),
            ["https://example.com/a", "https://example.com/b"]
        );
    }

    /// 途中の句読点は URL に含める
    #[test]
    fn keeps_punctuation_in_the_middle() {
        assert_eq!(
            urls("https://example.com/a.html?q=1,2&x=y#frag"),
            ["https://example.com/a.html?q=1,2&x=y#frag"]
        );
    }

    /// 対応しない `)` は外し、対応する `)` は残す
    #[test]
    fn trims_only_unbalanced_closing_paren() {
        assert_eq!(
            urls("(https://example.com/) と https://ja.wikipedia.org/wiki/A_(B)"),
            [
                "https://example.com/",
                "https://ja.wikipedia.org/wiki/A_(B)"
            ]
        );
    }

    /// 句読点と `)` が混ざっていても、繰り返し取り除く
    #[test]
    fn trims_paren_and_punctuation_repeatedly() {
        assert_eq!(urls("(https://example.com/)."), ["https://example.com/"]);
    }

    /// `<` で URL が終わる
    #[test]
    fn stops_at_less_than() {
        assert_eq!(urls("https://example.com/<b>"), ["https://example.com/"]);
    }

    /// 直前が英数字なら URL とみなさない
    #[test]
    fn ignores_url_after_alphanumeric() {
        assert!(urls("xhttps://example.com/").is_empty());
    }

    /// スキームの直後が英数字でなければ URL とみなさない
    #[test]
    fn ignores_scheme_without_host() {
        assert!(urls("https:// と http://. と https://").is_empty());
    }

    /// 読点（ASCII 以外の文字）で区切って並べた URL を、それぞれ見つける
    #[test]
    fn finds_urls_separated_by_japanese_comma() {
        assert_eq!(
            urls("https://a.jp/、https://b.jp/"),
            ["https://a.jp/", "https://b.jp/"]
        );
    }

    // ---- リンクにする（resolve_autolinks） ----

    /// 本文の URL を <a> にする
    #[test]
    fn links_bare_url() {
        assert_eq!(
            html("本体は https://www.govbot.go.jp/ 。\n"),
            "<p>本体は <a href=\"https://www.govbot.go.jp/\">https://www.govbot.go.jp/</a> 。</p>\n"
        );
    }

    /// `&` は href でも表示テキストでもエスケープされる
    #[test]
    fn escapes_ampersand_in_url() {
        assert_eq!(
            html("https://example.com/?a=1&b=2\n"),
            "<p><a href=\"https://example.com/?a=1&amp;b=2\">https://example.com/?a=1&amp;b=2</a></p>\n"
        );
    }

    /// `_` を含む URL も1つのリンクになる（Text の結合のおかげ）
    #[test]
    fn links_url_with_underscores() {
        assert_eq!(
            html("https://example.com/a_b_c\n"),
            "<p><a href=\"https://example.com/a_b_c\">https://example.com/a_b_c</a></p>\n"
        );
    }

    /// URL の中の `#frag` はタグにならない
    #[test]
    fn fragment_in_url_is_not_a_tag() {
        let rendered = render_markdown("https://example.com/#frag\n", &HashMap::new());

        assert_eq!(
            rendered.html,
            "<p><a href=\"https://example.com/#frag\">https://example.com/#frag</a></p>\n"
        );
        assert!(rendered.tags.is_empty());
    }

    /// Markdown のリンク・`<...>` の自動リンクの中は二重にリンクにしない
    #[test]
    fn does_not_link_inside_existing_links() {
        assert_eq!(
            html("[https://a.jp/](https://a.jp/) と <https://b.jp/>\n"),
            "<p><a href=\"https://a.jp/\">https://a.jp/</a> と <a href=\"https://b.jp/\">https://b.jp/</a></p>\n"
        );
    }

    /// インラインコード・コードブロックの中の URL はリンクにしない
    #[test]
    fn does_not_link_inside_code() {
        assert_eq!(
            html("`https://a.jp/`\n\n```sh\ncurl https://b.jp/\n```\n"),
            "<p><code>https://a.jp/</code></p>\n<pre><code class=\"language-sh\">curl https://b.jp/\n</code></pre>\n"
        );
    }

    /// 数式の中の URL はリンクにしない
    #[test]
    fn does_not_link_inside_math() {
        assert_eq!(
            html("\\(https://a.jp/\\)\n"),
            "<p><span class=\"math-inline\">https://a.jp/</span></p>\n"
        );
    }
}
