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
        assert_eq!(rendered.broken_links, ["nope"])
    }
}
