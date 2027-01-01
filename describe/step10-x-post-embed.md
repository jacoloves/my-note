# step10: X の投稿の埋め込み（xpost.rs）

設計全体は [step0-design.md](step0-design.md) を参照。前提は [step9-touch-updated.md](step9-touch-updated.md) まで完了し、master にマージ済みであること（PR #9）。

AGENTS.md の「ステータスURLは単独の行に貼り（エンジンが埋め込みに変換する予定）」を実装する。AGENTS.md の「エンジンの仕様」のうち、残っていた最後の1つ。この step でエンジンの開発を一区切りにする。

## この step のゴール

- 段落の中身が X の投稿の URL だけのとき、`<blockquote class="twitter-tweet">` にする（`xpost.rs`）
  - `https://x.com/<ユーザー名>/status/<数字>`。twitter.com・`www.`・`mobile.` も認め、href は x.com の形にそろえる
  - 文の途中の URL・`[文字](URL)` の形のリンク・箇条書きの項目は、今までどおりただのリンク
- 埋め込みがあるページだけが、X の widgets.js を読み込む（`Rendered` に `has_x_post` を足す）
- 閲覧時に widgets.js が blockquote を投稿の表示（iframe）に置き換える。読めないときは blockquote の中のリンクが見える
- 完了時: `cargo run -- serve` で `yo-app` と `chrome-p256-ca-distrust` を開くと、投稿が埋め込まれて表示される

```mermaid
flowchart LR
  P["pulldown-cmark<br/>Event 列"] --> M["① protect_math"]
  M --> D["② resolve_mermaid"]
  D --> W["③ resolve_wikilinks"]
  W --> T["④ TextMergeStream"]
  T --> A["⑤ resolve_autolinks<br/>生の URL → Link"]
  A --> X["⑥ resolve_x_posts<br/>投稿の URL だけの段落<br/>→ blockquote.twitter-tweet"]
  X --> G["⑦ resolve_tags"]
  G --> H["push_html"]
  X -. has_x_post .-> R["Rendered"]
  R --> J["note.html.jinja<br/>has_x_post なら widgets.js"]
```

この step で新しく入るのは ⑥ だけ。

---

## 予備知識

### X の埋め込みの仕組み（widgets.js）

X 公式の埋め込みは、「HTML に置いた blockquote」と「それを書き換える JavaScript（widgets.js）」の2つでできている。

```html
<blockquote class="twitter-tweet">
  <p lang="en" dir="ltr">just setting up my twttr</p>&mdash; Jack (@jack) <a href="https://x.com/jack/status/20">March 21, 2006</a>
</blockquote>
<script async src="https://platform.x.com/widgets.js" charset="utf-8"></script>
```

| 部分 | 役割 |
|---|---|
| `blockquote.twitter-tweet` | widgets.js は実行されると DOM を探し、この要素を投稿の表示（iframe）に置き換える |
| 中の `<a href=".../status/<ID>">` | どの投稿かを、このリンク先から読み取る |
| 中の `<p>`（投稿の本文） | X の「Embed Post」で作るコードには入っている。widgets.js が読めないときに見える |
| `platform.x.com/widgets.js` | 現在の公式ドキュメントが案内している配信元（古い資料では `platform.twitter.com`） |

公式ドキュメントの例には、いつも投稿の本文の `<p>` が入っている。**リンクだけの blockquote でも置き換わるかは、ドキュメントに書かれていない。** そこでこのマシンのヘッドレス Chrome で試した（実時間で15秒待ってから DOM を調べた）:

| blockquote の中身 | 結果 |
|---|---|
| 本文の `<p>`・作者・`<a>`（公式の形） | iframe に置き換わった |
| `<a href="https://x.com/.../status/...">` だけ | iframe に置き換わった |
| `<p><a href="https://twitter.com/.../status/...">` だけ | iframe に置き換わった |
| 存在しない投稿（`https://x.com/nouser_zz/status/1`） | 置き換わらず、blockquote とリンクがそのまま残った |

エンジンは Markdown にある URL しか知らない（投稿の本文は、X に問い合わせないと分からない）ので、**リンクだけの blockquote** を出す。

（`--virtual-time-budget` を付けた `--dump-dom` では、公式の形でも置き換わらなかった。widgets.js の通信を待たずに仮想時間が進むためとみられる（推測）。確かめるときは実時間で待つ）

### blockquote の属性とページの meta

| 書き方 | 意味 |
|---|---|
| `data-dnt="true"`（blockquote） | この投稿と、埋め込んだページを、X のおすすめや広告のパーソナライズに使わせない |
| `<meta name="twitter:dnt" content="on">`（ページ） | ページの全部の埋め込みに同じ指定をする |
| `data-theme="dark"`（blockquote） | 暗い背景に明るい文字で表示する（既定は light） |

DNT（Do Not Track）は「パーソナライズに使わない」という指定で、**X への通信そのものは起きる**（widgets.js の読み込みと、投稿の取得）。埋め込みのあるページを開いたときだけ通信するように、widgets.js は埋め込みのあるページでだけ読み込む（step8 の KaTeX・mermaid.js と同じ考え方）。

### widgets.js に SRI を付けない理由

step8 では、CDN のライブラリをバージョン付きの URL で読み、`integrity`（SRI）で中身を確かめた。widgets.js には**バージョンを固定した URL がない**。X が中身を更新するとハッシュが合わなくなり、ブラウザが読み込みを拒むので、SRI は付けられない。

つまり widgets.js は「X が配信する、そのときの中身」をそのまま実行する。KaTeX・mermaid.js より信頼の置き方が一段ゆるい。ローカルで自分が見るだけなので受け入れる（「案の比較: 埋め込みの方式」を参照）。

### 「段落の中身が自動リンクだけ」をイベント列で見分ける

単独の行に貼った URL は、Markdown では1つの段落になる。step8 の `autolink.rs` を通した後、イベント列はこうなっている:

```text
Start(Paragraph)
Start(Link { link_type: Autolink, dest_url: "https://x.com/jack/status/20", .. })
Text("https://x.com/jack/status/20")
End(Link)
End(Paragraph)
```

`<https://x.com/...>`（CommonMark の自動リンク）も、pulldown-cmark が同じ `LinkType::Autolink` の5つにする。`[文字](https://x.com/...)` は `LinkType::Inline` なので区別できる。文の途中の URL なら、段落の中にほかの `Text` が入るので5つの形にならない。

### この step で使う Rust の機能

| 機能 | 例 | 意味 |
|---|---|---|
| スライスパターン | `match events { [Event::Start(Tag::Paragraph), .., Event::End(TagEnd::Paragraph)] => ... }` | スライスの長さと、各要素の形を一度に確かめる。長さが違えば当てはまらない |
| `Vec::truncate(n)` | `out.truncate(out.len() - 5)` | 長さを n に縮める（後ろの要素を捨てる） |
| `str::split([..])` | `path.split(['?', '#'])` | どれか1文字で区切る（step9 の `trim_end_matches` と同じ「文字の配列」のパターン） |
| `Option::or_else` | `a.strip_prefix("https://").or_else(\|\| a.strip_prefix("http://"))` | None のときだけ、次の候補を試す |
| タプルの match | `match (parts.next(), parts.next(), parts.next(), parts.next())` | 「ちょうど3つに分かれ、2つ目が `status`」を1つのパターンで書く |

---

## この step で決めたこと

| 論点 | 決定 | 理由 |
|---|---|---|
| 埋め込みの方式 | **blockquote を出し、閲覧時に widgets.js が置き換える**（推奨案で書いた） | X 公式の方式。エンジンはネットワークに触れない。読めないときもリンクが残る |
| 埋め込みにする条件 | **段落の中身が自動リンク1つだけで、その URL が投稿の URL** | AGENTS.md の「単独の行に貼る」をそのまま判定にできる |
| 埋め込みにしない書き方 | **`[文字](URL)`** | 単独の行でも、ただのリンクにしたいときの逃げ道 |
| 判定の位置 | **autolink の後、tag の前** | autolink の後なら、生の URL と `<URL>` が同じ形で届く。tag の前なら、埋め込みの HTML の中を tag が見ない（Html イベントは素通し） |
| 認める URL | **`x.com`・`twitter.com`（`www.`・`mobile.` も）の `/<ユーザー名>/status/<数字>`** | 共有メニューや古いリンクで、どの形でも貼られうる |
| href | **`https://x.com/<ユーザー名>/status/<数字>` にそろえる（クエリは捨てる）** | `?s=20` などの共有用の印を残さない。英数字と `/:._` だけになるので、HTML エスケープも要らない |
| blockquote の中身 | **`<p><a href="URL">URL</a></p>` だけ** | 投稿の本文はエンジンには分からない。リンクだけでも置き換わることを確かめた |
| DNT | **blockquote に `data-dnt="true"`、ページに `twitter:dnt` の meta** | パーソナライズに使わせない指定を、要素とページの両方に書く |
| 読み込む範囲 | **埋め込みのあるページだけ**（step8 と同じ） | ほかのページを開いたときに X と通信しない |
| SRI | **付けない** | バージョンを固定した URL がない |
| 配色 | **OS がダークモードなら `data-theme="dark"`（`static/x-init.js`）** | `style.css`・`mermaid-init.js` と合わせる |

### 案の比較: 埋め込みの方式

| 観点 | **A. widgets.js（採用）** | B. ビルド時に oEmbed で HTML を取得して保存 | C. 埋め込まない（リンクのまま） |
|---|---|---|---|
| 表示 | 投稿の見た目そのまま（画像・いいね数など） | 本文入りの blockquote。見た目を整えるには結局 widgets.js が要る | URL の文字列だけ |
| ビルド | ネットワーク不要 | **ビルドのたびに X へ問い合わせる**（遅い・オフラインで失敗・取得結果のキャッシュが要る） | 変更なし |
| 閲覧時の X との通信 | 埋め込みのあるページだけ | 本文だけなら通信なし | なし |
| 読めないとき | URL のリンクが見える | 本文が見える | ― |
| SRI | 付けられない | ― | ― |
| AGENTS.md の仕様 | 満たす | 満たす | 仕様の方を書き換える |

### 案の比較: 判定の仕方

| 観点 | **A. イベント列で「自動リンク1つだけの段落」（採用）** | B. ソースの行を見て「URL だけの行」 |
|---|---|---|
| コードブロックの中 | パーサがコードと判定するので、届かない | 自前で除外が要る |
| 箇条書き・引用の中 | 段落かどうかでパーサの判定どおりに決まる | 行頭の `- ` `> ` の扱いを自前で決める |
| 実装 | 段落の終わりで直前の5つを見るだけ | 位置付きイベントとソースを突き合わせる |

---

## 進め方（TDD）

| 手順 | 内容 | 期待する結果 |
|---|---|---|
| 0 | ブランチを切る | `engine/step10-x-post-embed` にいる |
| 1 | `lib.rs` に `xpost` を登録 | ― |
| 2 | **Red**: `xpost.rs`（中身が空の版）とテスト | ― |
| 3 | **Red**: `markdown.rs` に `has_x_post` を足して空の層をつなぎ、`render.rs` にテンプレートの変数とテストを足す | ― |
| 4 | **Red**: fixture `leaf-a.md` に投稿の URL を足し、統合テストを足して実行 | `--lib` で **7 件失敗**（177 件成功）、`--test build_html` で **2 件失敗** |
| 5 | **Green**: `xpost.rs` を実装 | ― |
| 6 | **Green**: テンプレートと `static/x-init.js` | lib **184 件**・統合テスト全件成功 |
| 7 | 実ノートで確認 | 2件のノートで投稿が埋め込まれる |
| 8 | AGENTS.md・step0 を更新 | ― |
| 9 | clippy / fmt / コミット / PR | 警告なし |

---

## 手順0: ブランチを切る

```sh
cd ~/ghq/github.com/jacoloves/my-note
git switch master
git pull --ff-only          # PR #9（step9）のマージを取り込む
git switch -c engine/step10-x-post-embed
git status -sb              # ## engine/step10-x-post-embed と表示されること
cd engine
```

---

## 手順1: lib.rs にモジュールを登録する

### `engine/src/lib.rs`（`pub mod xpost;` を最後に追加。アルファベット順）

```rust
//! my-note のレンダリングエンジン（ライブラリ部分）。
//!
//! main.rs（CLI）はこのライブラリを呼ぶだけの薄い層にし、
//! ロジックはすべてここに置いてテストしやすくする。

pub mod autolink;
pub mod error;
pub mod markdown;
pub mod math;
pub mod mermaid;
pub mod note;
pub mod render;
pub mod server;
pub mod site;
pub mod tag;
pub mod touch;
pub mod watch;
pub mod wikilink;
pub mod xpost;
```

---

## 手順2（Red）: xpost.rs を、中身が空の版とテストで作る

`resolve_x_posts` はイベントをそのまま返し、`status_url` は何も認めない。テストはこの時点で完成形を書く。

### `engine/src/xpost.rs`（新規作成 — Red 版）

```rust
//! 単独の段落に貼った X の投稿 URL を、埋め込みの blockquote にする（Red 版）

use pulldown_cmark::Event;

/// 自動リンク1つだけの段落のうち、投稿の URL のものを埋め込みの blockquote に置き換える。（Red: まだ何もしない）
pub fn resolve_x_posts<'a>(events: impl IntoIterator<Item = Event<'a>>) -> (Vec<Event<'a>>, bool) {
    (events.into_iter().collect(), false)
}

/// URL が X の投稿の URL なら、正規形にして返す。（Red: まだ何も認めない）
pub fn status_url(_url: &str) -> Option<String> {
    None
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
    fn does_not_embed_in_list_or_code() {
        assert!(!html("- https://x.com/jack/status/20").contains("twitter-tweet"));
        assert!(!html("`https://x.com/jack/status/20`").contains("twitter-tweet"));
        assert!(!html("```\nhttps://x.com/jack/status/20\n```").contains("twitter-tweet"));
    }

    /// 投稿でない URL の段落は、ただのリンクのまま
    #[test]
    fn keeps_profile_url_as_link() {
        assert_eq!(
            html("https://x.com/jack"),
            "<p><a href=\"https://x.com/jack\">https://x.com/jack</a></p>\n"
        );
    }

    /// 埋め込みがあるかを返す
    #[test]
    fn reports_whether_post_exists() {
        assert!(render_markdown(POST, &HashMap::new()).has_x_post);
        assert!(!render_markdown("本文 #rust", &HashMap::new()).has_x_post);
    }
}
```

#### テストの観点

| テスト | 確かめること |
|---|---|
| `accepts_x_status_url` | 基本形。x.com の投稿の URL は、そのまま正規形 |
| `normalizes_other_hosts_to_x_com` | twitter.com・`www.`・`mobile.`・`http://` も、`https://x.com/...` にそろう |
| `strips_query_fragment_and_trailing_slash` | 共有メニューが付ける `?s=20`・末尾の `/`・`#...` を外す |
| `rejects_non_status_urls` | プロフィール・画像のページ・ID が数字でない・ユーザー名がない／長すぎる・**`x.com.example.jp` のような別のホスト**を投稿とみなさない |
| `embeds_bare_url_paragraph` | 前後の段落はそのままで、URL の段落だけが blockquote になる |
| `embeds_angle_bracket_and_twitter_url` | `<URL>` も同じく埋め込み。twitter.com の URL も href は x.com になる |
| `keeps_url_in_sentence_as_link` | 文の途中は step8 の自動リンクのまま |
| `keeps_inline_link_as_link` | `[文字](URL)` は埋め込みにしない（逃げ道） |
| `does_not_embed_in_list_or_code` | 箇条書き（段落にならない）・インラインコード・コードブロック |
| `keeps_profile_url_as_link` | 段落が自動リンク1つだけでも、投稿の URL でなければリンクのまま |
| `reports_whether_post_exists` | `has_x_post` が立つ（手順3で `Rendered` に足すまでコンパイルできない） |

`keeps_url_in_sentence_as_link` などの「埋め込みにしない」テストは、Red 版でもたまたま通る。

---

## 手順3（Red）: markdown.rs と render.rs に has_x_post を足す

### `engine/src/markdown.rs`（変更箇所のみ）

**① 先頭のコメント**（`step8: 生の URL をリンクにする` の行の後ろに1行足す）

```rust
//! - step8: 生の URL をリンクにする（`autolink.rs`）
//! - step10: 単独の段落の X の投稿 URL を、埋め込みの blockquote にする（`xpost.rs`）
//! - step4: `#tag`（`tag.rs`）
```

**② use**（`wikilink` の use の後ろに1行足す）

```rust
use crate::wikilink::{WikiLinks, resolve_wikilinks};
use crate::xpost::resolve_x_posts;
```

**③ `Rendered`**（`has_mermaid` の後ろに足す）

```rust
    /// mermaid の図があるか。あるページだけ mermaid.js を読み込む（step8）。
    pub has_mermaid: bool,
    /// X の投稿の埋め込みがあるか。あるページだけ X の widgets.js を読み込む（step10）。
    pub has_x_post: bool,
}
```

**④ `Converted`**（`has_mermaid` の後ろに足す）

```rust
    /// mermaid の図があったか。
    has_mermaid: bool,
    /// X の投稿の埋め込みがあったか。
    has_x_post: bool,
}
```

**⑤ `convert` のコメントの 6・7 番**（7 番を書き換え、8 番を足す）

```rust
/// 6. 生の URL をリンクにする（`autolink.rs`）。URL の中の `#frag` をタグにしないため、tag より前
/// 7. 自動リンク1つだけの段落のうち、X の投稿の URL を埋め込みにする（`xpost.rs`）。
///    生の URL が autolink でリンクになった後でないと見分けられないので、autolink より後
/// 8. `#tag` をタグページへのリンクにする（`tag.rs`）
```

**⑥ `convert` の本体**（`resolve_tags` の行を2行にし、`Converted` に1つ足す）

```rust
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
```

**⑦ `render_markdown`**（`Rendered` に1つ足す）

```rust
        has_math: converted.has_math,
        has_mermaid: converted.has_mermaid,
        has_x_post: converted.has_x_post,
    }
```

### `engine/src/render.rs`（2か所）

**① `Renderer::note` の `context!`**（`has_mermaid` の後ろに足す）

```rust
                // 数式・図があるページだけ、KaTeX・mermaid.js を読み込むのに使う（step8）。
                has_math => page.rendered.has_math,
                has_mermaid => page.rendered.has_mermaid,
                // X の投稿の埋め込みがあるページだけ、widgets.js を読み込むのに使う（step10）。
                has_x_post => page.rendered.has_x_post,
            },
```

**② `mod tests` の最後**（`note_passes_math_and_mermaid_flags` の後ろに追加）

```rust

    /// X の投稿の埋め込みがあるかを、テンプレートに has_x_post で渡す
    #[test]
    fn note_passes_x_post_flag() {
        let site = Site::build(vec![
            note("x", "投稿", None, "https://x.com/jack/status/20"),
            note("p", "本文だけ", None, "本文"),
        ]);
        let r = renderer("note.html.jinja", "{% if has_x_post %}x{% endif %}");
        let flag = |slug: &str| r.note(&site, site.page(slug).unwrap()).unwrap();

        assert_eq!(flag("x"), "x");
        assert_eq!(flag("p"), "");
    }
```

---

## 手順4（Red）: fixture と統合テストを足して、失敗を確かめる

### `engine/tests/fixtures/site/leaf-a.md`（全体を書き換え）

投稿の URL を足す。タグとリンクは変えないので、`build_site.rs` の集計のテストには影響しない。

```markdown
# 葉A

[[hub]] から来た。[[missing]] はまだない。

https://x.com/jack/status/20

#rust #moc
```

（`https://x.com/jack/status/20` は X の最初の投稿として公式ドキュメントの例に使われているもの）

### `engine/tests/build_site.rs`・`engine/tests/build_html.rs`（先頭のコメントの leaf-a の行を書き換える。両方とも）

```rust
//! - leaf-a.md … hub と、存在しない missing にリンク。X の投稿の URL がある。#rust #moc
```

### `engine/tests/build_html.rs`（`writes_all_pages` の一覧に1つ足し、テストを1つ追加）

`writes_all_pages` の配列の `"mermaid-init.js",` の後ろ:

```rust
        "mermaid-init.js",
        "x-init.js",
    ] {
```

`note_page_loads_katex_and_mermaid_only_when_used` の後ろに追加:

```rust
/// X の投稿のあるページだけが widgets.js を読み込み、本文は埋め込みの blockquote になる
#[test]
fn note_page_loads_x_widgets_only_when_used() {
    let out = out_dir("x_widgets");
    build(&out).unwrap();

    let leaf_a = read(out.join("leaf-a.html"));
    for expected in [
        // <head> の読み込み
        "<meta name=\"twitter:dnt\" content=\"on\">",
        "src=\"x-init.js\"",
        "src=\"https://platform.x.com/widgets.js\"",
        // 本文
        "<blockquote class=\"twitter-tweet\" data-dnt=\"true\"><p><a href=\"https://x.com/jack/status/20\">",
    ] {
        assert!(
            leaf_a.contains(expected),
            "{expected} がありません\n{leaf_a}"
        );
    }

    // 投稿のないページは読み込まない
    for slug in ["hub", "leaf-b"] {
        let html = read(out.join(format!("{slug}.html")));
        assert!(!html.contains("widgets.js"), "{html}");
    }
}
```

### 実行（Red の確認）

```sh
cargo test --lib
# test result: FAILED. 177 passed; 7 failed; ...
#   （xpost 6 件・render 1 件。「埋め込みにしない」ことを確かめるテストは Red 版でもたまたま通る）
cargo test --test build_html
# test result: FAILED. 6 passed; 2 failed; ...
#   （writes_all_pages と note_page_loads_x_widgets_only_when_used）
```

---

## 手順5（Green）: xpost.rs を実装する

### `engine/src/xpost.rs`（`#[cfg(test)]` より上をすべて置き換える。テストはそのまま）

```rust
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

```

#### 解説（上から順に）

**`resolve_x_posts`**

| 行 | 役割 |
|---|---|
| `out.push(event)` してから調べる | まず普通に流し、段落の終わりが来たときだけ「今流した直前の5つ」を見直す。先読みが要らない |
| `is_paragraph_end` を push の前に取る | `event` は push で `out` に移る（所有権が移る）ので、その前に判定しておく |
| `&out[out.len().saturating_sub(5)..]` | 直前の5つ（5つ未満なら全部）。`saturating_sub` で、`out` が短いときに引き算が負にならない。5つ未満ならスライスパターンに当てはまらないだけ |
| `status_url(&url)?` に当たる2つの `let ... else` | 自動リンクだけの段落でも、投稿の URL でなければそのまま（`continue`） |
| `out.truncate(out.len() - 5)` | 段落の5つを捨てて、HTML の1つに置き換える。`Event::Html` は `push_html` がそのまま出力する（step8 の mermaid と同じ） |

`Html` イベントにした後は、後ろの `tag.rs` は中を見ない（`Text` ではないので）。だから URL の `#m` などがタグになる心配もない。

**`sole_autolink`**

| 部分 | 役割 |
|---|---|
| `match events { [a, b, c, d, e] => ... }` | スライスパターン。**ちょうど5つ**で、それぞれの形が合うときだけ当てはまる |
| `link_type: LinkType::Autolink, dest_url, ..` | 自動リンクだけを見る。`..` は `title`・`id` を無視する |
| `Event::Text(_)` | 表示テキスト。autolink は URL と同じ文字列を入れるので、中身は見なくてよい |

**`embed_html`**

- `<p>` で包むのは、widgets.js が読めないときに、ほかの段落と同じ余白で表示されるようにするため。
- `\n` で終えるのは、`push_html` が段落の後ろに改行を入れるのと合わせるため（HTML の見た目をそろえるだけ）。
- `format!` に入れる `url` をエスケープしないのは、`status_url` が作った形（英数字・`_`・`/`・`:`・`.`）しか来ないから。**元の URL を入れない**ことで、`"` や `<` が HTML に入る余地をなくしている。

**`status_url`**

| 行 | 役割 |
|---|---|
| `strip_prefix("https://").or_else(...)` | スキームを外す。どちらでもなければ `?` で None |
| `rest.split_once('/')?` | ホストとパスに分ける。`/` がなければ（`https://x.com` だけ）None |
| `HOSTS.contains(&host)` | ホストが**完全に一致**するときだけ。`x.com.example.jp` のような、前方だけ同じ別のホストを除く |
| `path.split(['?', '#']).next()` | `?` か `#` より前だけを取る |
| `strip_suffix('/')` | 末尾の `/` を1つだけ外す（`status/20/` を `status/20` にする） |
| `(parts.next(), ...4つ)` と `(Some(user), Some("status"), Some(id), None)` | パスがちょうど3つの部分で、2つ目が `status`。4つ目が `None` なので、`/photo/1` のように続くものは当てはまらない |
| `format!("https://x.com/{user}/status/{id}")` | 正規形を作り直す。元のホスト・クエリは捨てる |

`is_user_name` の 15 文字は X のユーザー名の上限。`s.len()` はバイト数だが、英数字と `_` しか通さないので文字数と同じになる。

---

## 手順6（Green）: テンプレートと初期化の JS

### `engine/templates/note.html.jinja`（`{% if has_mermaid %}...{% endif %}` の後ろ、`{% endblock %}` の前に追加）

```jinja
{#- X の投稿の埋め込みがあるページだけ、X の widgets.js を読む（step10）。
    - widgets.js にはバージョンを固定した URL がない。X が中身を更新すると integrity と合わなくなり読めなくなるので、SRI は付けない
    - twitter:dnt: このページの埋め込みを、X のおすすめや広告のパーソナライズに使わせない
    - x-init.js を先に書く: defer は書いた順に実行するので、widgets.js が blockquote を読む前に配色を決められる -#}
{% if has_x_post %}
<meta name="twitter:dnt" content="on">
<script defer src="{{ root }}x-init.js"></script>
<script defer src="https://platform.x.com/widgets.js" charset="utf-8"></script>
{% endif %}
```

追加した後の `{% block head %}` の全体:

```jinja
{% block head %}
{% if has_math %}
<link rel="stylesheet" href="https://cdn.jsdelivr.net/npm/katex@0.19.1/dist/katex.min.css" integrity="sha384-WwGtaC6ywCHxA5cstpj/3+xIZvTez8dq2IcBQaXRkenHZ7FVVq1ZROtURwfbtTlG" crossorigin="anonymous">
<script defer src="https://cdn.jsdelivr.net/npm/katex@0.19.1/dist/katex.min.js" integrity="sha384-a1WQdjRj162i159OYq041X6I4K8NenkrI09LlPmiHg0YOb7CR+wJOraXwK9abpnE" crossorigin="anonymous"></script>
<script defer src="{{ root }}katex-init.js"></script>
{% endif %}
{% if has_mermaid %}
<script defer src="https://cdn.jsdelivr.net/npm/mermaid@12.4.1/dist/mermaid.min.js" integrity="sha384-z0cuOi4jvuyyFKlaE/uufTDT1IuX+FasUgwIYWcQpTQbzihEruzZs4waB7YMxREO" crossorigin="anonymous"></script>
<script defer src="{{ root }}mermaid-init.js"></script>
{% endif %}
{#- X の投稿の埋め込みがあるページだけ、X の widgets.js を読む（step10）。
    - widgets.js にはバージョンを固定した URL がない。X が中身を更新すると integrity と合わなくなり読めなくなるので、SRI は付けない
    - twitter:dnt: このページの埋め込みを、X のおすすめや広告のパーソナライズに使わせない
    - x-init.js を先に書く: defer は書いた順に実行するので、widgets.js が blockquote を読む前に配色を決められる -#}
{% if has_x_post %}
<meta name="twitter:dnt" content="on">
<script defer src="{{ root }}x-init.js"></script>
<script defer src="https://platform.x.com/widgets.js" charset="utf-8"></script>
{% endif %}
{% endblock %}
```

### `engine/static/x-init.js`（新規作成）

```js
// X の投稿の埋め込みの配色を決める（step10）。埋め込みのあるノートのページだけが読み込む。
//
// エンジン（xpost.rs）は投稿の URL を <blockquote class="twitter-tweet"> にして出力する。
// note.html.jinja で widgets.js より前に defer で読み込むので、
// ここが実行された後で widgets.js が blockquote を読み、iframe の埋め込みに置き換える。
"use strict";

// OS がダークモードなら暗い配色で描く（style.css の prefers-color-scheme・mermaid-init.js と合わせる）。
if (window.matchMedia("(prefers-color-scheme: dark)").matches) {
  for (const post of document.querySelectorAll("blockquote.twitter-tweet")) {
    post.dataset.theme = "dark";
  }
}
```

#### 解説

- **`defer` の順序**: `defer` の script は HTML を読み終えてから、**書いた順に**実行される（step8 の予備知識）。`x-init.js` を `widgets.js` より前に書くので、`data-theme` を付け終えてから widgets.js が blockquote を読む。
- **`async` にしない**: 公式の例は `async` だが、`async` は読み終えた順に実行されるので、`x-init.js` より先に widgets.js が動くことがある。
- **`post.dataset.theme = "dark"`**: `data-theme="dark"` 属性を付けるのと同じ（`dataset` は `data-*` 属性を JS から読み書きする口）。
- **`static/` に置く**: step6 の `copy_static` が `public/` にコピーし、step7 の serve が変更を監視する。`writes_all_pages` のテストに足したのはこのため。
- **CSS は足さない**: widgets.js が読めないときに見える blockquote は、`style.css` の既存の `blockquote` のスタイル（左の線・薄い文字色）で表示される。

### 実行（Green の確認）

```sh
cargo test
# test result: ok. 184 passed; ...   ← lib（step9 の 172 件 ＋ xpost 11 件 ＋ render 1 件）
# test result: ok. 0 passed; ...     ← main.rs
# test result: ok. 8 passed; ...     ← build_html
# test result: ok. 3 passed; ...     ← build_site
# test result: ok. 4 passed; ...     ← load_notes
# test result: ok. 2 passed; ...     ← render_markdown
# test result: ok. 3 passed; ...     ← serve_http
# test result: ok. 3 passed; ...     ← touch_file
```

---

## 手順7: 実ノートで確認する

### HTML を確かめる

```sh
cargo run -- build
# ../public に 45 件のノート・55 件のタグページを書き出しました

# widgets.js を読み込むのは、投稿の URL を単独の行に貼った2件だけ
grep -l 'widgets.js' ../public/*.html
# ../public/chrome-p256-ca-distrust.html
# ../public/yo-app.html

# 単独の行の URL は blockquote になる
grep -o '<blockquote class="twitter-tweet".*</blockquote>' ../public/yo-app.html
# <blockquote class="twitter-tweet" data-dnt="true"><p><a href="https://x.com/YoApp/status/2128820369611993586">https://x.com/YoApp/status/2128820369611993586</a></p></blockquote>

# 出典の箇条書きの [@YoApp の投稿](...) は、ただのリンクのまま
grep -o '<li><a href="https://x.com/YoApp/status[^<]*</a>' ../public/yo-app.html
# <li><a href="https://x.com/YoApp/status/2128820369611993586">@YoApp の投稿</a>
```

（ノートとタグの件数は、実行した時点のノートの数になる）

### ブラウザで

```sh
cargo run -- serve
open http://127.0.0.1:3000/yo-app.html
open http://127.0.0.1:3000/chrome-p256-ca-distrust.html
```

| 見るところ | 期待すること |
|---|---|
| 投稿の位置 | 少し待つと、URL の行が投稿の表示（アイコン・本文・日時）に置き換わる |
| OS をダークモードにして読み直す | 投稿も暗い配色になる（`data-theme` の効き目は試験ページでは確かめていない。公式ドキュメントの記述どおりなら暗くなる） |
| 開発者ツールの Network | `platform.x.com/widgets.js` と `platform.twitter.com/embed/Tweet.html?dnt=true&...` が読まれている（`dnt=true` が DNT の指定が届いた印） |
| ほかのノート（`moc` など）の Network | X への通信がない |
| Wi-Fi を切って読み直す | 置き換わらず、blockquote の中の URL のリンクが見える |

（このマシンの試験ページでは、`platform.x.com/widgets.js` を `defer` で読み、リンクだけの blockquote が iframe に置き換わり、iframe の URL に `dnt=true` が付くことを確かめた。ビルドしたページそのものでは試していないので、上の表で確かめる）

---

## 手順8: AGENTS.md と step0 を更新する

エンジンの仕様の最後の1つが埋まったので、「予定」の書き方を今の状態に合わせる。

### `AGENTS.md`（冒頭の段落の、エンジンについての文を置き換える）

置き換える前:

```markdown
HTMLレンダリングエンジン（`engine/`、Rust製）は開発予定。**エンジンが未完成の間も、ノートは下記の記法で書いてコミットしてよい。** 記法は先に仕様として確定させ、エンジンがそれを実装する（今書いたノートが後で無修正でレンダリングされることを目指す）。エンジン開発中に調べたことも、積極的にノート化を提案すること。
```

置き換えた後:

```markdown
HTMLレンダリングエンジン（`engine/`、Rust製）が、下記の記法で書いたノートを HTML にする（`cd engine && cargo run -- serve` で閲覧できる）。記法は先に仕様として確定させ、エンジンがそれを実装する（記法を足すときは、エンジンの対応が後からでもよい）。エンジンを直すときに調べたことも、積極的にノート化を提案すること。
```

### `AGENTS.md`（「X(Twitter)投稿を発端にしたノート」の1文を書き換える）

置き換える前:

```markdown
ステータスURLは単独の行に貼り（エンジンが埋め込みに変換する予定）、自分の考察は
```

置き換えた後:

```markdown
ステータスURLは単独の行に貼り（エンジンが埋め込みに変換する。埋め込みにしたくなければ `[表示テキスト](URL)` の形で書く）、自分の考察は
```

### `AGENTS.md`（「関連ファイル」の `engine/` の行を書き換える）

```markdown
- `engine/` — Rust 製レンダリングエンジン（`build`・`serve`・`touch` サブコマンド）
```

### `describe/step0-design.md`（step 一覧の表の最後に1行足す）

```markdown
| 10 | X の投稿の埋め込み（`xpost.rs`） | 単独の段落だけ・URL の正規化・使うページだけ widgets.js を読む |
```

---

## 手順9: clippy / fmt / コミット / PR

```sh
cargo fmt --check
cargo clippy --all-targets    # warning が 0 件であること
cargo test

cd ..
git add engine/src engine/tests engine/templates engine/static AGENTS.md describe/step0-design.md describe/step10-x-post-embed.md
git status -sb    # public/ が含まれていないこと（.gitignore 済み）
git commit -m "engine: step10 単独の行に貼った X の投稿 URL を埋め込みにする"
git push -u origin engine/step10-x-post-embed
gh pr create --base master
```

（このコミットに `notes/src/*.md` は含まれないので、step9 のフックは何もしない）

---

## この step で決めなかったこと

| 論点 | 今の扱い | 必要になったら |
|---|---|---|
| widgets.js の SRI | 付けない（付けられない） | 気になったら、案 B（ビルド時に本文を取得）か案 C（埋め込まない）に切り替える |
| 投稿の本文のフォールバック | URL のリンクだけ。オフラインでは本文が見えない | ノートの本文に投稿の要旨を書いておく（AGENTS.md の「Xでこう言っていた」の部分） |
| 箇条書き・表の中の投稿の URL | 埋め込みにしない | 単独の段落に書き直す |
| 投稿の中の画像の URL（`/status/<ID>/photo/1`） | 埋め込みにしない（リンクのまま） | `status_url` で `/photo/<数字>` を外す |
| widgets.js が読めなかったときの表示の整え | 既存の `blockquote` のスタイルのまま | `style.css` に `.twitter-tweet` 用のスタイルを足す |

## エンジンの開発の一区切り

step0 で決めた step 一覧（1〜8）と、その後に足した step9・step10 で、AGENTS.md の「エンジンの仕様」はすべて実装した。

| 残りの候補 | 扱い |
|---|---|
| ブラウザの自動リロード | 必要になったら（step7 の「決めなかったこと」に案がある） |
| 公開（GitHub Actions・静的ホスティング） | 必要になったら。リポジトリは private なので、公開範囲を先に決める |

## 出典

- [Embedded Posts overview | X Developer Platform](https://docs.x.com/x-for-websites/embedded-posts/overview) — `blockquote.twitter-tweet` を widgets.js が置き換える仕組み
- [Embedded Post parameter reference | X Developer Platform](https://docs.x.com/x-for-websites/embedded-posts/guides/embedded-tweet-parameter-reference) — `theme`・`dnt`・`conversation`・`lang` などの属性と、本文入りの blockquote の例
- [Webpage properties | X Developer Platform](https://docs.x.com/x-for-websites/webpage-properties) — `twitter:dnt`・`twitter:widgets:theme` の meta
- [Set up X for Websites | X Developer Platform](https://docs.x.com/x-for-websites/javascript-api/guides/set-up-x-for-websites) — `https://platform.x.com/widgets.js` の読み込み方
- [CMS best practices | X Developer Platform](https://docs.x.com/x-for-websites/embedded-posts/guides/cms-best-practices) — oEmbed の HTML をフォールバックとして保存する案（案 B）
