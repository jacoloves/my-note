//! そこで変換層の**最初**に、数式の部分のイベントを、KaTeX に渡すための要素
//! （`<span class="math-inline">…</span>` / `<span class="math-display">…</span>`）を持つ
//! 1つの `InlineHtml` イベントに置き換える。`Text` ではなくなるので、後ろの層
//! （mermaid・wikilink・URL 自動リンク・tag）は数式を気にしなくてよくなる。
//! コードの中をパーサが `Code` / コードブロックとして不透明に扱うのと同じ考え方。
//!
//! 数式の範囲は、イベントではなく**ソース文字列**を走査して求める
//! （イベント上では `\(` が `(` になっていて区別できないため）。
//!
//! `ENABLE_MATH` を使わない理由:
//! - `\(...\)` に対応していない（`$...$` / `$$...$$` のみ）
//! - AGENTS.md にない `$x$`（インライン数式）まで有効になってしまう
//! - HTML の出力が `<span class="math ...">` に変わり、クラス名を自分で決められない
//!
//! 閲覧時の描画（step8）: `static/katex-init.js` が `.math-inline` / `.math-display` を探し、
//! 要素の文字列（区切り記号を除いた TeX）を `katex.render` に渡して描き直す。
//! ディスプレイ数式も `<div>` ではなく `<span>` にする。`$$...$$` は段落（`<p>`）の中に現れ、
//! `<p>` の中に `<div>` は置けない（ブラウザが段落を途中で閉じてしまう）ため。
//! 中央寄せの行にするのは KaTeX の役目（`displayMode: true` で `display: block` の要素を作る）。

use std::ops::Range;

use pulldown_cmark::{CowStr, Event, Tag, html};

/// ディスプレイ数式の区切り（開き・閉じとも同じ）。
const DISPLAY_DELIM: &str = "$$";
/// インライン数式の開き。
const INLINE_OPEN: &str = "\\(";
/// インライン数式の閉じ。
const INLINE_CLOSE: &str = "\\)";

/// 数式の部分のイベントを、KaTeX に渡す要素を持つ `InlineHtml` に置き換える。
///
/// - `events`: `source` を `Parser::into_offset_iter` で解析したイベントと、そのソース上の範囲。
/// - `source`: 解析した Markdown 本文。
/// - 戻り値: 置き換えた後のイベント列（後ろの層は位置情報を使わないので、範囲は捨てる）と、
///   数式があったか（KaTeX を読み込むページを決めるのに使う）。
///
/// 数式の中身（区切り記号を除いた TeX）は HTML エスケープして出す。
/// JS が `textContent` で読むと、エスケープが戻って書いたとおりの TeX になる。
pub fn protect_math<'a>(
    events: Vec<(Event<'a>, Range<usize>)>,
    source: &'a str,
) -> (Vec<Event<'a>>, bool) {
    let math = math_ranges(source, &events);
    // 数式ごとに「置き換えの InlineHtml をもう出したか」。数式に最初に触れたイベントの位置で1回だけ出す。
    let mut emitted = vec![false; math.len()];
    let mut out = Vec::new();

    for (event, range) in events {
        match event {
            // 元の文字列そのままの Text（エスケープや実体参照ではない）: 数式の境界で切り分ける。
            Event::Text(text) if text.as_ref() == &source[range.clone()] => {
                split_text(&range, source, &math, &mut emitted, &mut out);
            }
            // それ以外のイベントは、丸ごと数式の中なら捨て、そうでなければそのまま流す。
            // （数式の中の Link・強調・改行・エスケープされた `(` など）
            event => match math.iter().position(|m| contains(m, &range)) {
                Some(i) => emit_math(i, &math, source, &mut emitted, &mut out),
                None => out.push(event),
            },
        }
    }

    let has_math = !math.is_empty();
    (out, has_math)
}

/// 元の文字列そのままの Text（ソース上の範囲 `range`）を、数式の境界で切り分けて出す。
///
/// 例: `前 $$x$$ 後` → Text(`前 `) / InlineHtml(`$$x$$`) / Text(` 後`)
fn split_text<'a>(
    range: &Range<usize>,
    source: &'a str,
    math: &[Range<usize>],
    emitted: &mut [bool],
    out: &mut Vec<Event<'a>>,
) {
    let mut pos = range.start;

    // この Text と重なる数式を、前から順に処理する（math は出現順に並んでいる）。
    for (i, m) in math.iter().enumerate() {
        if m.end <= pos || range.end <= m.start {
            continue;
        }
        // 数式より前の部分は普通の Text。
        if pos < m.start {
            out.push(Event::Text(CowStr::Borrowed(&source[pos..m.start])));
        }
        emit_math(i, math, source, emitted, out);
        pos = m.end;
    }

    // 最後の数式より後ろの部分は普通の Text。
    if pos < range.end {
        out.push(Event::Text(CowStr::Borrowed(&source[pos..range.end])));
    }
}

/// `i` 番目の数式を、まだ出していなければ InlineHtml として出す。
fn emit_math<'a>(
    i: usize,
    math: &[Range<usize>],
    source: &'a str,
    emitted: &mut [bool],
    out: &mut Vec<Event<'a>>,
) {
    if !emitted[i] {
        emitted[i] = true;
        out.push(Event::InlineHtml(CowStr::from(math_element(
            &source[math[i].clone()],
        ))));
    }
}

/// 区切り記号を含む数式（`$$x$$` / `\(x\)`）を、KaTeX に渡す要素の HTML にする。
///
/// 例: `$$a<b$$` → `<span class="math-display">a&lt;b</span>`
///
/// `math` は `math_ranges` が求めた範囲なので、必ず開き・閉じの区切りで囲まれている。
fn math_element(math: &str) -> String {
    let (class, open, close) = if math.starts_with(DISPLAY_DELIM) {
        ("math-display", DISPLAY_DELIM, DISPLAY_DELIM)
    } else {
        ("math-inline", INLINE_OPEN, INLINE_CLOSE)
    };
    // 区切り記号を除いた TeX の部分。区切りは ASCII なので、バイトで切っても文字の境界になる。
    let body = &math[open.len()..math.len() - close.len()];
    format!("<span class=\"{class}\">{}</span>", escape_html(body))
}

/// 文字列を HTML の本文としてエスケープする（`<` → `&lt;` など）。
///
/// pulldown-cmark はエスケープ関数を公開していないので、
/// Text イベント1つを `push_html` に通して、ライブラリと同じエスケープを使う。
/// `mermaid.rs` でも使う。
pub(crate) fn escape_html(text: &str) -> String {
    let mut escaped = String::new();
    html::push_html(
        &mut escaped,
        std::iter::once(Event::Text(CowStr::Borrowed(text))),
    );
    escaped
}

/// 範囲 `outer` が範囲 `inner` を丸ごと含むか。
fn contains(outer: &Range<usize>, inner: &Range<usize>) -> bool {
    outer.start <= inner.start && inner.end <= outer.end
}

/// ソース中の数式の範囲（区切り記号を含むバイト範囲）を、出現順に返す。
///
/// - コード（インラインコード・コードブロック）の中の `$$` や `\(` は区切りとみなさない
///   （コード内の記号で数式が始まり、後ろの本文まで巻き込むのを防ぐため）。
/// - 閉じていない区切り（`$$` が1つだけ、など）は数式とみなさない。
/// - 段落や強調などの要素の境界をまたぐ範囲は数式とみなさない
///   （`$$ a` + 空行 + `b $$` のような範囲を置き換えると、段落の開き・閉じが壊れるため）。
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
                let range = start..end + close.len();
                if !crosses_element(&range, events) {
                    ranges.push(range);
                }
                pos = end + close.len();
            }
            // 閉じがない: この開きは数式ではない。開きの直後から続きを探す。
            None => pos = body_start,
        }
    }

    ranges
}

/// 範囲 `math` が、段落・強調・リンクなどの要素の境界をまたぐか。
///
/// 要素の範囲（Start イベントの範囲）が、数式を丸ごと含むか・数式に丸ごと含まれるか・
/// 重ならないか、のどれかなら「またがない」。それ以外（一部だけ重なる）は「またぐ」。
fn crosses_element(math: &Range<usize>, events: &[(Event<'_>, Range<usize>)]) -> bool {
    events.iter().any(|(event, range)| {
        matches!(event, Event::Start(_))
            && range.start < math.end
            && math.start < range.end
            && !contains(range, math)
            && !contains(math, range)
    })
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
    use crate::markdown::render_markdown;
    use pulldown_cmark::{Options, Parser};
    use std::collections::HashMap;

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

    /// テスト用: Markdown を HTML にする（ノート一覧は空）。
    fn html(source: &str) -> String {
        render_markdown(source, &HashMap::new()).html
    }

    // ---- 数式の範囲（math_ranges） ----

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

    /// 段落をまたぐ範囲は数式とみなさない
    #[test]
    fn ignores_range_across_paragraphs() {
        assert!(math_texts("$$ a\n\nb $$\n").is_empty());
    }

    /// 強調などの要素の境界をまたぐ範囲は数式とみなさない
    #[test]
    fn ignores_range_across_inline_element() {
        assert!(math_texts("$$ **a $$ b**\n").is_empty());
    }

    // ---- KaTeX に渡す要素にする（protect_math） ----

    /// `$$...$$` を span.math-display にし、区切り記号を外す
    #[test]
    fn wraps_display_math_in_span() {
        assert_eq!(
            html("前 $$x^2$$ 後\n"),
            "<p>前 <span class=\"math-display\">x^2</span> 後</p>\n"
        );
    }

    /// 複数行の `$$...$$` も、改行を残したまま1つの span にする
    #[test]
    fn wraps_multiline_display_math_in_span() {
        assert_eq!(
            html("$$\na + b\n$$\n"),
            "<p><span class=\"math-display\">\na + b\n</span></p>\n"
        );
    }

    /// `\(...\)` を span.math-inline にする。中の `\` は消さない（エスケープとして扱わない）
    #[test]
    fn wraps_inline_math_in_span() {
        assert_eq!(
            html("点 \\(Q = dG\\) と \\(\\bmod n\\)\n"),
            "<p>点 <span class=\"math-inline\">Q = dG</span> と <span class=\"math-inline\">\\bmod n</span></p>\n"
        );
    }

    /// 数式の中の Markdown 記法（強調）を解釈しない
    #[test]
    fn does_not_interpret_markup_inside_math() {
        assert_eq!(
            html("$$a*b*c$$\n"),
            "<p><span class=\"math-display\">a*b*c</span></p>\n"
        );
    }

    /// 数式の中の HTML の特殊文字はエスケープする
    #[test]
    fn escapes_special_chars_inside_math() {
        assert_eq!(
            html("\\(a < b\\)\n"),
            "<p><span class=\"math-inline\">a &lt; b</span></p>\n"
        );
    }

    /// コードの中の数式の区切りには触れない
    #[test]
    fn dose_not_touch_match_delimiters_in_code() {
        assert_eq!(
            html("`\\(x\\)` と `$$`\n"),
            "<p><code>\\(x\\)</code> と <code>$$</code></p>\n"
        );
    }

    /// 段落をまたぐ `$$` は数式にせず、段落の構造を壊さない
    #[test]
    fn keeps_paragraphs_whtn_range_crosses_them() {
        assert_eq!(html("$$ a\n\nb $$\n"), "<p>$$ a</p>\n<p>b $$</p>\n");
    }

    // ---- 数式があったか ----

    /// 数式があれば has_math が true、なければ false
    #[test]
    fn reports_whether_math_exists() {
        let has_math = |source: &str| render_markdown(source, &HashMap::new()).has_math;

        assert!(has_math("\\(x\\)\n"));
        assert!(has_math("$$x$$\n"));
        assert!(!has_math("本文だけ\n"));
        // コードの中の区切りや、閉じていない区切りは数式ではない。
        assert!(!has_math("`$$x$$` と $$ だけ\n"));
    }
}
