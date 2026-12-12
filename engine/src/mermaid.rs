//! ` ```mermaid ` のコードブロックを `<div class="mermaid">` にする（pass2 の変換層）。
//!
//! 閲覧時に mermaid.js が `.mermaid` の要素を探し、中の文字列を図に描き直す（AGENTS.md の仕様）。
//! pulldown-cmark はコードブロックを次のイベント列にする:
//!
//! ```text
//! Start(CodeBlock(Fenced("mermaid")))
//! Text("flowchart LR\n")
//! Text("  A --> B\n")        ← 行ごとに分かれて届くことがある
//! End(CodeBlock)
//! ```
//!
//! このモジュールは Start〜End の間の Text を集め、HTML エスケープして
//! `<div class="mermaid">…</div>` という1つの `Html` イベントに置き換える。
//! `Text` ではなくなるので、後ろの層（wikilink・URL 自動リンク・tag）は図の中に触れない
//! （AGENTS.md: 「ブロック内の `[[...]]` や `#tag` は解釈しない」）。
//!
//! エスケープしても図は壊れない。mermaid.js は要素の中身を読むときに
//! `&lt;` などの文字参照を元の文字に戻してから解釈する
//! （`A -->|a < b| B` のようなラベルも、そのまま描ける）。

use pulldown_cmark::{CodeBlockKind, CowStr, Event, Tag, TagEnd};

use crate::math::escape_html;

/// コードブロックの言語名が mermaid か（情報文字列の最初の語で判定する）。
///
/// ` ```mermaid title ` のように後ろに何か書いてあっても mermaid とみなす。
/// pulldown-cmark が `language-…` のクラスを付けるときも最初の語だけを使うので、それに合わせる。
fn is_mermaid(kind: &CodeBlockKind<'_>) -> bool {
    match kind {
        CodeBlockKind::Fenced(info) => info.split_whitespace().next() == Some("mermaid"),
        // インデントのコードブロックには言語名を書けない。
        CodeBlockKind::Indented => false,
    }
}

/// イベント列の中の mermaid のコードブロックを、`<div class="mermaid">` に書き換える。
///
/// - 戻り値: 書き換えたイベント列と、mermaid のブロックがあったか
///   （mermaid.js を読み込むページを決めるのに使う）。
pub fn resolve_mermaid<'a>(events: impl IntoIterator<Item = Event<'a>>) -> (Vec<Event<'a>>, bool) {
    let mut out = Vec::new();
    let mut found = false;
    // mermaid のブロックの中なら、ここまでに集めた図の文字列。外なら None。
    let mut diagram: Option<String> = None;

    for event in events {
        match (&mut diagram, event) {
            // ---- mermaid のブロックの始まり ----
            (None, Event::Start(Tag::CodeBlock(kind))) if is_mermaid(&kind) => {
                diagram = Some(String::new());
            }
            // ---- 中身: 集めるだけで、まだ出さない ----
            (Some(source), Event::Text(text)) => source.push_str(&text),
            // ---- 終わり: 集めた文字列を1つの Html イベントにして出す ----
            (Some(source), Event::End(TagEnd::CodeBlock)) => {
                out.push(Event::Html(CowStr::from(format!(
                    "<div class=\"mermaid\">{}</div>\n",
                    escape_html(source)
                ))));
                diagram = None;
                found = true;
            }
            // ---- それ以外はそのまま流す ----
            // （コードブロックの中に Text 以外は来ないので、mermaid の中で捨てるものはない）
            (_, event) => out.push(event),
        }
    }

    (out, found)
}

#[cfg(test)]
mod tests {
    use crate::markdown::render_markdown;
    use std::collections::HashMap;

    /// テスト用: Markdown を HTML にし、mermaid があったかと一緒に返す（ノート一覧は空）。
    fn render(source: &str) -> (String, bool) {
        let rendered = render_markdown(source, &HashMap::new());
        (rendered.html, rendered.has_mermaid)
    }

    /// mermaid のコードブロックを div.mermaid にする
    #[test]
    fn converts_mermaid_block_to_div() {
        let (html, has_mermaid) = render("```mermaid\nflowchart LR\n  A --> B\n```\n");

        assert_eq!(
            html,
            "<div class=\"mermaid\">flowchart LR\n  A --&gt; B\n</div>\n"
        );
        assert!(has_mermaid);
    }

    /// 情報文字列の後ろに何か書いてあっても mermaid とみなす
    #[test]
    fn accepts_info_string_with_extra_words() {
        let (html, _) = render("```mermaid title\ngraph TD\n```\n");

        assert_eq!(html, "<div class=\"mermaid\">graph TD\n</div>\n");
    }

    /// ほかの言語のコードブロックはそのまま
    #[test]
    fn keep_other_code_blocks() {
        let (html, has_mermaid) = render("```rust\nlet a = 1;\n```\n");

        assert_eq!(
            html,
            "<pre><code class=\"language-rust\">let a = 1;\n</code></pre>\n"
        );
        assert!(!has_mermaid);
    }

    /// `mermaidjs` のように、名前が前方一致するだけの言語は mermaid とみなさない
    #[test]
    fn requires_exact_language_name() {
        let (_, has_mermaid) = render("```mermaidjs\ngraph TD\n```\n");

        assert!(!has_mermaid);
    }

    /// 図の中の `[[...]]`・`#tag`・URL・数式の区切りは変換しない
    #[test]
    fn does_not_convert_syntax_inside_diagram() {
        let rendered = render_markdown(
            "```mermaid\nA[\"[[moc]] #tag https://a.jp/ $$x$$\"]\n```\n",
            &HashMap::new(),
        );

        assert_eq!(
            rendered.html,
            "<div class=\"mermaid\">A[\"[[moc]] #tag https://a.jp/ $$x$$\"]\n</div>\n"
        );
        assert!(rendered.links.is_empty());
        assert!(rendered.broken_links.is_empty());
        assert!(rendered.tags.is_empty());
    }

    /// 図の前後の本文は、いつもどおり変換する
    #[test]
    fn keeps_converting_text_around_diagram() {
        let (html, _) = render("前 #a\n\n```mermaid\ngraph TD\n```\n\n後 #b\n");

        assert_eq!(
            html,
            "<p>前 <a class=\"tag\" href=\"tags/a.html\">#a</a></p>\n\
             <div class=\"mermaid\">graph TD\n</div>\n\
             <p>後 <a class=\"tag\" href=\"tags/b.html\">#b</a></p>\n"
        );
    }

    /// リストの中の mermaid も変換する
    #[test]
    fn converts_mermaid_block_inside_list() {
        let (html, has_mermaid) = render("- 図:\n\n  ```mermaid\n  graph TD\n  ```\n");

        assert!(
            html.contains("<div class=\"mermaid\">graph TD\n</div>"),
            "{html}"
        );

        assert!(has_mermaid);
    }
}
