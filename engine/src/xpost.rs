//! 単独の段落に貼った X の投稿 URL を、埋め込みの `<blockquote class="twitter-tweet">` にする（pass2 の変換層）。
//!
//! AGENTS.md の仕様: 「ステータスURLは単独の行に貼り（エンジンが埋め込みに変換する）」。
//! エンジンは blockquote を出すだけで、閲覧時に X の widgets.js が iframe の埋め込みに置き換える。
//! widgets.js が読めないとき（オフライン・投稿が消えた）は、blockquote の中のリンクがそのまま見える。
//!
//! 埋め込みにする条件:
//! - 段落の中身が、**自動リンク1つだけ**（`autolink.rs` が作った生の URL のリンク、または `<https://...>`）
//! - その URL が投稿の URL（`https://x.com/<ユーザー名>/status/<数字>`。twitter.com なども可。`status_url` を参照）
//!
//! 次のものは埋め込みにしない（ただのリンクのまま）:
//! - 文の途中の URL（段落にほかの文字がある）
//! - `[文字](https://x.com/.../status/1)` のように、表示テキストを付けたリンク（埋め込みにしたくないときの書き方）
//! - 箇条書きの項目（段落にならない）・コードの中
//!
//! この層は `autolink.rs` の**後**、`#tag`（`tag.rs`）の**前**に置く。
//! 生の URL は autolink がリンクにした後でないと、`<https://...>` と同じ形で見分けられないため。

use pulldown_cmark::{CowStr, Event, LinkType, Tag, TagEnd};

/// 投稿の URL として認めるホスト名。
const HOSTS: [&str; 6] = [
    "x.com",
    "www.x.com",
    "mobile.x.com",
    "twitter.com",
    "www.twitter.com",
    "mobile.twitter.com",
];

/// X のユーザー名の最大の長さ（英数字と `_` で 1〜15 文字）。
const MAX_USER_LEN: usize = 15;

/// 自動リンク1つだけの段落のうち、投稿の URL のものを埋め込みの blockquote に置き換える。
///
/// 戻り値の bool は、埋め込みが1つでもあったか（あるページだけ widgets.js を読み込む）。
pub fn resolve_x_posts<'a>(events: impl IntoIterator<Item = Event<'a>>) -> (Vec<Event<'a>>, bool) {
    let mut out: Vec<Event<'a>> = Vec::new();
    let mut found = false;

    for event in events {
        let is_paragraph_end = matches!(event, Event::End(TagEnd::Paragraph));
        out.push(event);

        // 段落の終わりで、直前の5つが「段落・自動リンク・テキスト・リンクの終わり・段落の終わり」か調べる。
        if !is_paragraph_end {
            continue;
        }
        let Some(url) = sole_autolink(&out[out.len().saturating_sub(5)..]) else {
            continue;
        };
        let Some(canonical) = status_url(&url) else {
            continue;
        };

        // 段落の5つのイベントを、blockquote の HTML 1つに置き換える。
        out.truncate(out.len() - 5);
        out.push(Event::Html(CowStr::from(embed_html(&canonical))));
        found = true;
    }

    (out, found)
}

/// イベント5つが「自動リンク1つだけの段落」なら、そのリンク先を返す。
fn sole_autolink(events: &[Event<'_>]) -> Option<String> {
    match events {
        [
            Event::Start(Tag::Paragraph),
            Event::Start(Tag::Link {
                link_type: LinkType::Autolink,
                dest_url,
                ..
            }),
            Event::Text(_),
            Event::End(TagEnd::Link),
            Event::End(TagEnd::Paragraph),
        ] => Some(dest_url.to_string()),
        _ => None,
    }
}

/// 埋め込みの blockquote の HTML。
///
/// - `data-dnt="true"`: この投稿とページを、X のおすすめや広告のパーソナライズに使わせない
/// - 中のリンクは、widgets.js が読めないときにそのまま見える（フォールバック）
///
/// `url` は `status_url` が作った正規形（英数字・`_`・`/`・`:`・`.` だけ）なので、エスケープは要らない。
fn embed_html(url: &str) -> String {
    format!(
        "<blockquote class=\"twitter-tweet\" data-dnt=\"true\"><p><a href=\"{url}\">{url}</a></p></blockquote>\n"
    )
}

/// URL が X の投稿の URL なら、`https://x.com/<ユーザー名>/status/<数字>` の正規形にして返す。
///
/// - `http://` も `https://` も、`HOSTS` のどのホストも認める
/// - 末尾の `/`・クエリ（`?s=20` などの共有用の印）・フラグメントは外す
/// - `/status/<数字>/photo/1` のように後ろが続くもの、プロフィール（`/<ユーザー名>`）は投稿とみなさない
pub fn status_url(url: &str) -> Option<String> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let (host, path) = rest.split_once('/')?;
    if !HOSTS.contains(&host) {
        return None;
    }

    // クエリとフラグメントを外し、末尾の `/` を1つだけ外す。
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let path = path.strip_suffix('/').unwrap_or(path);

    let mut parts = path.split('/');
    match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some(user), Some("status"), Some(id), None) if is_user_name(user) && is_post_id(id) => {
            Some(format!("https://x.com/{user}/status/{id}"))
        }
        _ => None,
    }
}

/// X のユーザー名（英数字と `_` で 1〜15 文字）か。
fn is_user_name(s: &str) -> bool {
    (1..=MAX_USER_LEN).contains(&s.len())
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// 投稿の ID（数字だけ）か。
fn is_post_id(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::render_markdown;
    use std::collections::HashMap;

    /// テスト用: Markdown を HTML にする（ノート一覧は空）。
    fn html(source: &str) -> String {
        render_markdown(source, &HashMap::new()).html
    }

    /// テストで使う投稿の URL と、その埋め込みの HTML。
    const POST: &str = "https://x.com/jack/status/20";
    const EMBED: &str = "<blockquote class=\"twitter-tweet\" data-dnt=\"true\"><p><a href=\"https://x.com/jack/status/20\">https://x.com/jack/status/20</a></p></blockquote>\n";

    // ---- 投稿の URL か（status_url） ----

    /// x.com の投稿の URL はそのまま正規形になる
    #[test]
    fn accepts_x_status_url() {
        assert_eq!(status_url(POST).as_deref(), Some(POST));
    }

    /// twitter.com・www・mobile・http も x.com の正規形にする
    #[test]
    fn normalizes_other_hosts_to_x_com() {
        for url in [
            "https://twitter.com/jack/status/20",
            "https://www.x.com/jack/status/20",
            "https://mobile.twitter.com/jack/status/20",
            "http://x.com/jack/status/20",
        ] {
            assert_eq!(status_url(url).as_deref(), Some(POST), "{url}");
        }
    }

    /// クエリ・フラグメント・末尾の `/` は外す
    #[test]
    fn strips_query_fragment_and_trailing_slash() {
        for url in [
            "https://x.com/jack/status/20?s=20",
            "https://x.com/jack/status/20/",
            "https://x.com/jack/status/20#m",
        ] {
            assert_eq!(status_url(url).as_deref(), Some(POST), "{url}");
        }
    }

    /// 投稿ではない URL は None
    #[test]
    fn rejects_non_status_urls() {
        for url in [
            "https://x.com/jack",                         // プロフィール
            "https://x.com/jack/status/20/photo/1",       // 投稿の中の画像
            "https://x.com/jack/status/abc",              // ID が数字でない
            "https://x.com/jack/status/",                 // ID がない
            "https://x.com//status/20",                   // ユーザー名がない
            "https://x.com/a_name_too_long_16/status/20", // ユーザー名が16文字
            "https://x.com.example.jp/jack/status/20",    // 別のホスト
            "https://example.com/jack/status/20",
            "ftp://x.com/jack/status/20",
        ] {
            assert_eq!(status_url(url), None, "{url}");
        }
    }

    // ---- 段落を埋め込みにする（resolve_x_posts） ----

    /// 単独の段落の生の URL を、埋め込みにする
    #[test]
    fn embeds_bare_url_paragraph() {
        assert_eq!(
            html("前\n\nhttps://x.com/jack/status/20\n\n後"),
            format!("<p>前</p>\n{EMBED}<p>後</p>\n")
        );
    }

    /// `<...>` で囲んだ URL も、twitter.com の URL も埋め込みにする（href は x.com の正規形）
    #[test]
    fn embeds_angle_bracket_and_twitter_url() {
        assert_eq!(html("<https://x.com/jack/status/20>"), EMBED);
        assert_eq!(html("https://twitter.com/jack/status/20?s=20"), EMBED);
    }

    /// 文の途中の URL は、ただのリンクのまま
    #[test]
    fn keeps_url_in_sentence_as_link() {
        assert_eq!(
            html("投稿 https://x.com/jack/status/20 を見た"),
            "<p>投稿 <a href=\"https://x.com/jack/status/20\">https://x.com/jack/status/20</a> を見た</p>\n"
        );
    }

    /// 表示テキストを付けたリンクは、単独の段落でも埋め込みにしない
    #[test]
    fn keeps_inline_link_as_link() {
        assert_eq!(
            html("[最初の投稿](https://x.com/jack/status/20)"),
            "<p><a href=\"https://x.com/jack/status/20\">最初の投稿</a></p>\n"
        );
    }

    /// 箇条書きの項目・コードの中は埋め込みにしない
    #[test]
    fn does_not_embed_in_lint_or_code() {
        assert!(!html("- https://x.com/jack/status/20").contains("twitter-tweet"));
        assert!(!html("`https://x.com/jack/status/20`").contains("twitter-tweet"));
        assert!(!html("```\nhttps://x.com/jack/status/20\n```").contains("twitter-tweet"));
    }

    /// 投稿でない URL の段落は、ただのリンクのまま
    #[test]
    fn keeps_profile_url_as_link() {
        assert_eq!(
            html("https://x.com/jack"),
            "<p><a href=\"https://x.com/jack\">https://x.com/jack</a></p>\n",
        );
    }

    /// 埋め込みがあるかを返す
    #[test]
    fn reports_whether_post_exists() {
        assert!(render_markdown(POST, &HashMap::new()).has_x_post);
        assert!(!render_markdown("本文 #rust", &HashMap::new()).has_x_post);
    }
}
