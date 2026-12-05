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
