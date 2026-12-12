# step8: mermaid・数式（KaTeX）・URL 自動リンク（mermaid.rs・math.rs・autolink.rs）

設計全体は [step0-design.md](step0-design.md) を参照。前提は [step7-serve.md](step7-serve.md) まで完了し、master にマージ済みであること（PR #7）。

## この step のゴール

- ` ```mermaid ` のコードブロックを `<div class="mermaid">` にし、閲覧時に mermaid.js で図にする（`mermaid.rs`）
- `$$...$$` / `\(...\)` を `<span class="math-display">` / `<span class="math-inline">` にし、閲覧時に KaTeX で描画する（`math.rs` の出力を変える）
- 本文の生の URL（`https://...`）をリンクにする（`autolink.rs`）
- KaTeX・mermaid.js は、**数式・図があるノートのページだけ**が CDN から読み込む（`Rendered` に `has_math`・`has_mermaid` を足す）
- いずれもコード・数式・既存のリンクの中では変換しない
- 完了時: `cargo run -- serve` で `ecdsa-p256` を開くと数式が組版され、`b-tree` を開くと図が描かれ、`govbot-japan` の URL がクリックできる

```mermaid
flowchart LR
  P["pulldown-cmark<br/>Event 列（位置つき）"] --> M["① protect_math<br/>数式 → span.math-*"]
  M --> D["② resolve_mermaid<br/>mermaid のコードブロック → div.mermaid"]
  D --> W["③ resolve_wikilinks"]
  W --> T["④ TextMergeStream<br/>Text の結合"]
  T --> A["⑤ resolve_autolinks<br/>生の URL → Link"]
  A --> G["⑥ resolve_tags"]
  G --> H["push_html"]
  M -. has_math .-> R["Rendered"]
  D -. has_mermaid .-> R
  R --> J["note.html.jinja<br/>has_math なら KaTeX<br/>has_mermaid なら mermaid.js"]
```

①〜⑥のうち、この step で新しく入るのは ②⑤ と、① の出力の変更。

---

## 予備知識

### GFM の「拡張自動リンク」と、この step の規則

CommonMark の自動リンクは `<https://example.com>` のように **`<>` で囲んだもの**だけ。GitHub の Markdown（GFM）は、囲まない URL もリンクにする「拡張自動リンク（extended autolink）」を足している。pulldown-cmark は GFM の多くに対応しているが、**拡張自動リンクには対応していない**（オプションがない）ので自作する。

GFM の規則のうち、この step で取り入れるもの:

| GFM の規則 | 例 | この step |
|---|---|---|
| `http://`・`https://` で始まる | `https://a.jp/` | 取り入れる |
| 行頭・空白・`*` `_` `~` `(` の直後でだけ始まる | `本体はhttps://a.jp/` はリンクにならない | **取り入れない**。直前が英数字でなければよい（日本語・全角の括弧の直後でも始まる） |
| `www.` で始まる | `www.a.jp` | **取り入れない**（実ノートに使っている所がない） |
| 空白か `<` で終わる | `https://a.jp/<b>` → `https://a.jp/` | 取り入れる |
| 末尾の `?` `!` `.` `,` `:` `*` `_` `~` は含めない | `see https://a.jp/.` → `https://a.jp/` | 取り入れる。`;` `'` `"` も足す |
| 末尾の `)` は、`(` と対応しなければ含めない | `(https://a.jp/)` → `https://a.jp/` | 取り入れる |
| 末尾の `&` ＋英数字＋`;` は実体参照とみなして含めない | `?q=a&hl;` → `?q=a` | 取り入れない（`;` を句読点として外すだけ） |

GFM の規則だけだと、**日本語の文章で困る**。GFM は「空白で終わる」なので、行頭の `https://example.com/です。` は `https://example.com/です。` 全体が URL になってしまう。さらに「空白などの直後でだけ始まる」ので、`本体はhttps://example.com/` はリンクにすらならない。日本語の文章では URL の前後にスペースを入れないことが多い。

そこで **ASCII 以外の文字（日本語・全角の `。` `、` `）`）でも URL を終わらせる**（Shotaro が選択）。始まりも「直前が英数字でなければよい」に緩める（`#tag` と同じ考え方）。URL の中の日本語は、本来パーセントエンコードして書くもの（[[percent-encoding]] を参照）なので、生の日本語で URL が終わるとみなしても、普通の URL は途切れない。

| 本文 | GFM そのまま | この step |
|---|---|---|
| `本体は https://www.govbot.go.jp/ 。` | `https://www.govbot.go.jp/` | 同じ |
| `本体はhttps://a.jp/です。` | リンクにならない（直前が `は`） | `https://a.jp/` |
| 行頭の `https://a.jp/です。` | `https://a.jp/です。` | `https://a.jp/` |
| `（https://a.jp/）` | リンクにならない（直前が全角の `（`） | `https://a.jp/` |
| `https://ja.wikipedia.org/wiki/A_(B)` | 全体 | 全体（`(` と `)` が対応している） |

### mermaid.js が要素の中身をどう読むか

mermaid.js は `.mermaid` の要素を探し、**`innerHTML` を読んでから文字参照（`&gt;` など）を元に戻して**図の定義として解釈する（mermaid@12.4.1 の `mermaid.min.js` の中の `run` → `entityDecode(element.innerHTML)` で確認）。

だから、エンジンは図の定義を **HTML エスケープして**出してよい（`A --> B` → `A --&gt; B`）。エスケープしないと、`A -->|a<b| B` の `<b` がタグとして解釈されて、図の定義が壊れる。

`<div class="mermaid">` にするのは AGENTS.md の仕様（「` ```mermaid ` ブロックは、エンジンが `<div class="mermaid">` へ変換し」）。

### KaTeX の `katex.render`

```js
katex.render("x^2", element, { displayMode: false, throwOnError: false });
```

| 引数・オプション | 意味 | この step |
|---|---|---|
| 第1引数 | TeX の文字列（区切り記号 `$$` `\(` は含めない） | 要素の `textContent` |
| 第2引数 | 描画結果で中身を置き換える要素 | `.math-inline` / `.math-display` の要素 |
| `displayMode` | `true` なら中央寄せの独立した行（`$$` 相当）、`false` なら文中（`\(` 相当） | `math-display` のときだけ `true` |
| `throwOnError` | `false` なら、TeX の誤りで例外を投げず、その数式を赤字で表示する | `false`。1つの誤りで残りの数式が描かれなくなるのを防ぐ |

KaTeX には、ページの文字から `$$` などを探して描く **auto-render 拡張**もある。この step では使わない（理由は「案の比較: 数式の渡し方」）。

### `<p>` の中に `<div>` は置けない

`$$...$$` は段落の中に書かれる（`<p><span class="math-display">…</span></p>`）。HTML の仕様では `<p>` の中に `<div>` などのブロック要素は置けず、ブラウザは `<div>` の手前で段落を勝手に閉じてしまう。そのため**ディスプレイ数式も `<span>`** にする。独立した行にするのは KaTeX の役目（`displayMode: true` だと `display: block` の要素を作る）。

### CDN・バージョン固定・SRI（Subresource Integrity）

jsDelivr は npm のパッケージをそのまま配信する CDN。URL にバージョンを書くと、そのバージョンのファイルが返る。

```text
https://cdn.jsdelivr.net/npm/katex@0.19.1/dist/katex.min.js
                             ^^^^^ ^^^^^^ ^^^^^^^^^^^^^^^^^^
                             パッケージ  バージョン  パッケージの中のパス
```

**SRI**（Subresource Integrity）は、`<script>`・`<link>` に `integrity="sha384-…"` を書いておくと、ブラウザがダウンロードしたファイルのハッシュを計算し、**一致しなければ実行しない**仕組み。CDN が乗っ取られて中身が書き換えられても、書き換えられた JS は実行されない。

| 属性 | 役割 |
|---|---|
| `integrity="sha384-<base64>"` | 期待するハッシュ（SHA-384 のダイジェストを base64 にしたもの） |
| `crossorigin="anonymous"` | 別オリジンのファイルのハッシュを確かめるのに必要（CORS で取りに行く）。jsDelivr は `Access-Control-Allow-Origin: *` を返すので通る |

ハッシュは自分で計算できる（バージョンを上げるときにやり直す）:

```sh
curl -sL https://cdn.jsdelivr.net/npm/katex@0.19.1/dist/katex.min.js \
  | openssl dgst -sha384 -binary | openssl base64 -A
# a1WQdjRj162i159OYq041X6I4K8NenkrI09LlPmiHg0YOb7CR+wJOraXwK9abpnE
```

KaTeX の CSS が参照するフォント（`fonts/KaTeX_*.woff2`）は CSS からの相対パスなので、CDN から読まれる。フォントには `integrity` を付けられないが、実行されるコードではないので、JS・CSS に付ければ十分とする。

### `<script defer>` の実行順

| 書き方 | いつ実行されるか | 順番 |
|---|---|---|
| `<script src>` | その場で読み込みを止めて実行 | 書いた順 |
| `<script defer src>` | HTML を最後まで読んでから | **書いた順** |
| `<script async src>` | 読み込めたらすぐ | ばらばら |

`defer` を使うと、(1) 本文の `.math-*` 要素がすべて揃ってから実行され、(2) `katex.min.js` → `katex-init.js` の順が保証される。だから `katex-init.js` は「`katex` が定義されているか」「DOM が揃ったか」を待つ処理を書かなくてよい。

---

## この step で決めたこと

| 論点 | 決定 | 理由 |
|---|---|---|
| JS の配置 | **CDN（jsDelivr）から読む。バージョンを URL に固定し、SRI を付ける**（Shotaro が選択） | テンプレートに数行足すだけで済む。リポジトリに数 MB の JS を入れない。SRI で改ざんされた JS は実行されない |
| 数式の渡し方 | **エンジンが `<span class="math-inline/display">` で囲み、小さな JS が `katex.render` を呼ぶ**（Shotaro が選択） | 「どこが数式か」の判定が step4 で作ったエンジンの判定（コード・要素の境界）だけで決まる |
| URL の終わり | **GFM の規則＋ASCII 以外の文字で終わる**（Shotaro が選択） | 日本語の文章で URL の後ろにスペースを入れなくても、日本語が URL に混ざらない |
| 読み込む範囲 | **数式・図があるページだけ**（Shotaro が選択） | 図のないページで mermaid.js（約 5.7MB）を読まない。テストで「入る・入らない」を確かめられる |
| ディスプレイ数式の要素 | **`<span>`**（`<div>` にしない） | `<p>` の中に `<div>` は置けない |
| 数式の中身 | **区切り記号を外し、HTML エスケープして出す** | KaTeX に渡すのは TeX だけ。JS は `textContent` で読むので、エスケープは戻る |
| mermaid の要素 | **`<div class="mermaid">`。中身は HTML エスケープ** | AGENTS.md の仕様。mermaid.js は文字参照を戻してから解釈する |
| mermaid の判定 | **情報文字列の最初の語が `mermaid`** | ` ```mermaid title ` も図にする。`mermaidjs` は図にしない |
| mermaid.js のファイル | **`dist/mermaid.min.js`（全部入りの1ファイル）** | SRI が1つで全部のコードを守れる（案の比較を参照） |
| mermaid の配色 | **OS がダークモードなら `dark` テーマ** | `style.css` の `prefers-color-scheme` と合わせる |
| 初期化の JS | **`static/katex-init.js`・`static/mermaid-init.js` に置く**（テンプレートに直接書かない） | step6 の `copy_static` でそのままコピーされる。step7 の serve は `static/` を監視しているので、JS の修正もすぐ反映される |
| 自動リンクの位置 | **Text の結合の後、`#tag` の前** | 結合前だと `_` などで URL が途切れる。tag より前なら、URL の中の `#frag` がタグにならない（`tag.rs` はリンクの中を飛ばす） |
| 自動リンクのイベント | **`Start(Link)` / `Text` / `End(Link)` の3つ**（`InlineHtml` にしない） | href と表示テキストのエスケープを `push_html` に任せられる。`tag.rs` が「リンクの中」と分かる |

### 案の比較: JS の配置（Shotaro が選択した論点）

| 観点 | **A. CDN（採用）** | B. `static/` に同梱 | C. ビルド時に描画 |
|---|---|---|---|
| エンジンの変更 | テンプレートに数行 | `copy_static`・監視をサブディレクトリ対応に | KaTeX を動かす JS エンジンを Rust に組み込む |
| リポジトリの大きさ | 増えない | 数 MB 増える（mermaid.min.js だけで約 5.7MB） | 増えない（依存は増える） |
| オフライン | 図・数式が描画されない（本文は読める） | 描画される | 数式は描画される（mermaid は結局 JS が要る） |
| 改ざんへの備え | SRI | 自分のリポジトリにある | ― |
| バージョンを上げる手間 | URL と integrity を書き換える | ファイルを入れ替える | クレートを上げる |

### 案の比較: 数式の渡し方（Shotaro が選択した論点）

| 観点 | **A. エンジンが要素で囲む（採用）** | B. auto-render に任せる |
|---|---|---|
| 「どこが数式か」の判定 | エンジンだけ | エンジン（wikilink などを守るため）と auto-render の**二重** |
| 判定が食い違う例 | 起きない | `$$ a` + 空行 + `b $$`: エンジンは数式とみなさない（step4）が、auto-render は段落をまたいで探すことがある |
| Rust の変更 | `math.rs` の出力を変える | ほぼなし |
| JS | 10 行ほど | auto-render の設定（区切りの指定）だけ |
| テスト | 「span で囲まれる」を Rust のテストで確かめられる | ブラウザでしか確かめられない |

### 案の比較: URL の終わり（Shotaro が選択した論点）

| 本文 | **A. GFM＋ASCII 以外で止める（採用）** | B. GFM そのまま | C. 空白区切りだけ |
|---|---|---|---|
| `https://a.jp/です。` | `https://a.jp/` | `https://a.jp/です。` | `https://a.jp/です。` |
| `see https://a.jp/.` | `https://a.jp/` | `https://a.jp/` | `https://a.jp/.` |
| `(https://a.jp/)` | `https://a.jp/` | `https://a.jp/` | `(https://a.jp/)` の `)` まで |
| 生の日本語を含む URL | 日本語の手前で切れる | 全体 | 全体 |
| 実装 | 中 | 中 | 小 |

生の日本語を含む URL（`https://ja.wikipedia.org/wiki/東京`）は途中で切れる。その場合は `[東京](https://ja.wikipedia.org/wiki/東京)` か `<https://...>` で書く（どちらも pulldown-cmark がリンクにし、この層は触らない）。

### 案の比較: 読み込む範囲（Shotaro が選択した論点）

| 観点 | **A. 使うページだけ（採用）** | B. 全ページ |
|---|---|---|
| 変更 | `Rendered` に2つのフラグ・テンプレートで `{% if %}` | `base.html.jinja` に書くだけ |
| 図のないページ | JS を読まない | mermaid.js（約 5.7MB、初回だけ）を読む |
| テスト | 「入る・入らない」を確かめられる | ― |

### 案の比較: mermaid.js のどのファイルを読むか

| 観点 | **A. `mermaid.min.js`（採用）** | B. `mermaid.esm.min.mjs` |
|---|---|---|
| 形式 | 全部入りの1ファイル（`<script>` で読む） | 入口だけ約 30KB。図の種類ごとのファイルを、必要になったときに追加で読む（ES モジュール） |
| 大きさ | 約 5.7MB（ブラウザがキャッシュするので2回目からは読まない） | 小さい |
| SRI | 1つの integrity で全コードを守れる | 入口にしか付けられない（後から読むファイルは確かめられない） |

ローカルで自分が見るだけなので、大きさより「SRI で全部守れる」方を取る。

---

## 進め方（TDD）

| 手順 | 内容 | 期待する結果 |
|---|---|---|
| 0 | ブランチを切る | `engine/step8-mermaid-math-autolink` にいる |
| 1 | `lib.rs` に `autolink`・`mermaid` を登録 | ― |
| 2 | **Red**: `autolink.rs`（中身が空の版）とテスト | ― |
| 3 | **Red**: `mermaid.rs`（中身が空の版）とテスト | ― |
| 4 | **Red**: `markdown.rs` に `has_math`・`has_mermaid` を足し、空の層をつなぐ | ― |
| 5 | **Red**: 数式の出力が変わるテストを書き換える（`math.rs`・`tag.rs`・`wikilink.rs`） | ― |
| 6 | **Red**: `render.rs` のテスト・統合テストを足して実行 | `--lib` で **31 件失敗**（129 件成功）、`--test build_html` で **2 件失敗** |
| 7 | **Green**: `autolink.rs`・`mermaid.rs`・`math.rs`・`markdown.rs`・`render.rs` を実装 | ― |
| 8 | **Green**: テンプレート・初期化の JS・CSS | lib **160 件**・統合テスト全件成功 |
| 9 | 実ノートで確認 | 数式・図が描かれ、URL がクリックできる |
| 10 | clippy / fmt / コミット / PR | 警告なし |

---

## 手順0: ブランチを切る

```sh
cd ~/ghq/github.com/jacoloves/my-note
git switch master
git pull --ff-only          # PR #7（step7）のマージを取り込む
git switch -c engine/step8-mermaid-math-autolink
git status -sb              # ## engine/step8-mermaid-math-autolink と表示されること
cd engine
```

---

## 手順1: lib.rs にモジュールを登録する

### `engine/src/lib.rs`（`pub mod autolink;` と `pub mod mermaid;` を追加。アルファベット順）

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
pub mod watch;
pub mod wikilink;

```

---

## 手順2（Red）: autolink.rs を、中身が空の版とテストで作る

`resolve_autolinks` はイベントをそのまま返し、`find_urls` は何も見つけない。テストはこの時点で完成形を書く。

### `engine/src/autolink.rs`（新規作成 — Red 版）

```rust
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

use pulldown_cmark::Event;

/// イベント列の中の生の URL を、リンクのイベントに書き換える。（Red: まだ何もしない）
pub fn resolve_autolinks<'a>(events: impl IntoIterator<Item = Event<'a>>) -> Vec<Event<'a>> {
    events.into_iter().collect()
}

/// 文字列の中の URL を探し、その範囲（バイト位置）を出現順に返す。（Red: まだ何も見つけない）
pub fn find_urls(_text: &str) -> Vec<Range<usize>> {
    Vec::new()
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

```

#### テストの観点

| テスト | 確かめること |
|---|---|
| `finds_http_and_https_urls` | 2つのスキーム。ポート番号付きの `127.0.0.1:3000` も |
| `stops_at_whitespace_and_non_ascii` | `です`（スペースなし）と、スペースの後の `。` のどちらでも URL が終わる |
| `stops_at_full_width_punctuation` | 全角の `）` `、` で終わる |
| `trims_trailing_punctuation` / `keeps_punctuation_in_the_middle` | 句読点は末尾だけ外す。`?q=1,2&x=y#frag` の途中の `.` `,` `?` `#` は残す |
| `trims_only_unbalanced_closing_paren` / `trims_paren_and_punctuation_repeatedly` | `)` の対応。`)` と `.` が混ざった `(https://a.jp/).` |
| `stops_at_less_than` | `<` で終わる（GFM の規則） |
| `ignores_url_after_alphanumeric` / `ignores_scheme_without_host` | 語の途中・`https://` だけの文字列はリンクにしない |
| `finds_urls_separated_by_japanese_comma` | `、` で区切って並べた URL を別々に見つける |
| `links_bare_url` | 実ノート（`govbot-japan.md`）と同じ形 |
| `escapes_ampersand_in_url` | `&` が href・表示テキストの両方で `&amp;` になる（`push_html` に任せた結果） |
| `links_url_with_underscores` | pulldown-cmark が `_` で切った Text が、結合されて1つの URL になる |
| `fragment_in_url_is_not_a_tag` | URL の `#frag` がタグにならない（層の順番のテスト） |
| `does_not_link_inside_existing_links` / `does_not_link_inside_code` / `does_not_link_inside_math` | 既存のリンク・コード・数式の中はそのまま |

---

## 手順3（Red）: mermaid.rs を、中身が空の版とテストで作る

### `engine/src/mermaid.rs`（新規作成 — Red 版）

```rust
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

use pulldown_cmark::Event;

/// イベント列の中の mermaid のコードブロックを、`<div class="mermaid">` に書き換える。
/// （Red: まだ何もしない）
pub fn resolve_mermaid<'a>(events: impl IntoIterator<Item = Event<'a>>) -> (Vec<Event<'a>>, bool) {
    (events.into_iter().collect(), false)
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
    fn keeps_other_code_blocks() {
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

```

#### テストの観点

| テスト | 確かめること |
|---|---|
| `converts_mermaid_block_to_div` | `div.mermaid` になり、`-->` の `>` がエスケープされる。`has_mermaid` が true |
| `accepts_info_string_with_extra_words` / `requires_exact_language_name` | 情報文字列の最初の語で判定する |
| `keeps_other_code_blocks` | ほかの言語は今までどおり `<pre><code>` |
| `does_not_convert_syntax_inside_diagram` | 図の中の `[[...]]`・`#tag`・URL・`$$` を変換しない（AGENTS.md の仕様）。`"` はエスケープされない（本文のエスケープは `<` `>` `&` だけ。属性値ではないので問題ない） |
| `keeps_converting_text_around_diagram` | 図の前後の本文のタグは変換される（状態が戻る） |
| `converts_mermaid_block_inside_list` | リストの中（インデントしたフェンス）でも変換する |

---

## 手順4（Red）: markdown.rs に has_math・has_mermaid を足し、空の層をつなぐ

テストが `rendered.has_math` / `rendered.has_mermaid` を使うので、先にフィールドを足しておく（Red では `has_math` は常に false）。

### `engine/src/markdown.rs`（変更箇所のみ）

先頭のモジュールコメントと `use` を置き換える:

```rust
//! Markdown 本文を HTML に変換する（パイプラインの pass2）。
//!
//! `events` と `push_html` の間に、独自記法の変換層を差し込む。
//! - 数式を KaTeX に渡す要素にし、不透明にする（`math.rs`）。後ろの層が数式の中を変換しないようにするため、最初に行う
//! - step8: mermaid のコードブロックを `<div class="mermaid">` にする（`mermaid.rs`）
//! - step3: `[[wikilink]]`（`wikilink.rs`）
//! - step8: 生の URL をリンクにする（`autolink.rs`）
//! - step4: `#tag`（`tag.rs`）

use std::collections::HashMap;

use pulldown_cmark::{Event, Options, Parser, TextMergeStream, html};

use crate::autolink::resolve_autolinks;
use crate::math::protect_math;
use crate::mermaid::resolve_mermaid;
use crate::tag::resolve_tags;
use crate::wikilink::{WikiLinks, resolve_wikilinks};
```

`Rendered` の `tags` の後ろに2つ足す:

```rust
    /// タグ（正規化した名前。出現順。重複を含む）。step5 のタグページで使う。
    pub tags: Vec<String>,
    /// 数式があるか。あるページだけ KaTeX を読み込む（step8）。
    pub has_math: bool,
    /// mermaid の図があるか。あるページだけ mermaid.js を読み込む（step8）。
    pub has_mermaid: bool,
}
```

`Converted` の `tags` の後ろにも2つ足す:

```rust
    /// 見つかったタグ。
    tags: Vec<String>,
    /// 数式があったか。
    has_math: bool,
    /// mermaid の図があったか。
    has_mermaid: bool,
}
```

`options()` のコメントの最後の行を書き換える:

```rust
/// 数式は ENABLE_MATH を使わず、`math.rs` で扱う（理由は `math.rs` の先頭のコメント）。
```

`convert` を、コメントごと置き換える（Red 版）:

```rust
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
/// 7. `#tag` をタグページへのリンクにする（`tag.rs`）
fn convert<'a>(source: &'a str, titles: &HashMap<String, String>) -> Converted<'a> {
    let parsed: Vec<_> = Parser::new_ext(source, options())
        .into_offset_iter()
        .collect();
    let protected = protect_math(parsed, source);
    // Red: 数式があるかはまだ調べない。
    let has_math = false;
    let (diagrams, has_mermaid) = resolve_mermaid(protected);
    let (linked, wikilinks) = resolve_wikilinks(diagrams, titles);
    let merged = TextMergeStream::new(linked.into_iter());
    let autolinked = resolve_autolinks(merged);
    let (events, tags) = resolve_tags(autolinked);

    Converted {
        events,
        wikilinks,
        tags,
        has_math,
        has_mermaid,
    }
}
```

`render_markdown` の最後の `Rendered { ... }` に2行足す:

```rust
    Rendered {
        html: html_out,
        links: converted.wikilinks.links,
        broken_links: converted.wikilinks.broken,
        tags: converted.tags,
        has_math: converted.has_math,
        has_mermaid: converted.has_mermaid,
    }
```

---

## 手順5（Red）: 数式の出力が変わるテストを書き換える

数式の出力が「書いたとおりの文字列」から「`<span class="math-*">` で囲んだ TeX」に変わるので、step3・step4 で書いたテストの期待値も変わる。

### `engine/src/math.rs`（`// ---- 数式を不透明にする（protect_math） ----` から、ファイルの最後までを置き換える）

```rust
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
    fn does_not_touch_math_delimiters_in_code() {
        assert_eq!(
            html("`\\(x\\)` と `$$`\n"),
            "<p><code>\\(x\\)</code> と <code>$$</code></p>\n"
        );
    }

    /// 段落をまたぐ `$$` は数式にせず、段落の構造を壊さない
    #[test]
    fn keeps_paragraphs_when_range_crosses_them() {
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
```

### `engine/src/tag.rs`（`does_not_convert_inside_math` の期待値を1行書き換える）

```diff
         assert_eq!(
             html("$$ #tag $$ と \\(#tag\\)\n"),
-            "<p>$$ #tag $$ と \\(#tag\\)</p>\n"
+            "<p><span class=\"math-display\"> #tag </span> と <span class=\"math-inline\">#tag</span></p>\n"
         );
```

### `engine/src/wikilink.rs`（数式の4つのテストの期待値を書き換える）

```rust
    /// 独立した行の `$$` で囲んだディスプレイ数式の中は変換しない
    #[test]
    fn does_not_convert_inside_display_math_block() {
        assert_eq!(
            html("$$\n[[moc]]\n$$\n"),
            "<p><span class=\"math-display\">\n[[moc]]\n</span></p>\n"
        );
    }

    /// 1行の `$$ ... $$` の中も変換しない（ラベル付き・強調入りでも元の文字列のまま）
    #[test]
    fn does_not_convert_inside_inline_display_math() {
        assert_eq!(
            html("$$ [[moc|**太字**]] $$\n"),
            "<p><span class=\"math-display\"> [[moc|**太字**]] </span></p>\n"
        );
    }

    /// `\(...\)` のインライン数式の中も変換しない
    #[test]
    fn does_not_convert_inside_inline_math() {
        assert_eq!(
            html("\\([[moc]]\\)\n"),
            "<p><span class=\"math-inline\">[[moc]]</span></p>\n"
        );
    }

    /// 数式の外の wikilink は、同じ行に数式があっても変換する
    #[test]
    fn converts_wikilink_next_to_math() {
        assert_eq!(
            html("\\(x\\) と [[moc]]\n"),
            "<p><span class=\"math-inline\">x</span> と <a href=\"moc.html\">MOC</a></p>\n"
        );
    }
```

（`does_not_convert_inside_inline_math` のコメントの「（`\` も消えない）」は、区切り記号を外すようになったので消す）

---

## 手順6（Red）: render.rs のテストと統合テストを足して、失敗を確かめる

### `engine/src/render.rs`（`mod tests` の `note_without_dates_passes_none` の後ろに追加）

```rust
    /// 数式・mermaid の有無を渡す（テンプレートで KaTeX・mermaid.js を読み込むかを決める）
    #[test]
    fn note_passes_math_and_mermaid_flags() {
        let site = Site::build(vec![
            note("m", "数式", None, "\\(x\\)"),
            note("d", "図", None, "```mermaid\ngraph TD\n```"),
            note("p", "本文だけ", None, "本文"),
        ]);
        let r = renderer(
            "note.html.jinja",
            "{% if has_math %}math{% endif %}|{% if has_mermaid %}mermaid{% endif %}",
        );
        let flags = |slug: &str| r.note(&site, site.page(slug).unwrap()).unwrap();

        assert_eq!(flags("m"), "math|");
        assert_eq!(flags("d"), "|mermaid");
        assert_eq!(flags("p"), "|");
    }
```

Red の時点では `has_math` をテンプレートに渡していないので、`UndefinedBehavior::Strict`（step6）により「未定義の変数」のエラーで失敗する。

### `engine/tests/fixtures/site/leaf-b.md`（全体を書き換え）

数式・URL・mermaid を足す。タグとリンクは変えないので、`build_site.rs` の集計のテストには影響しない。

````markdown
# 葉B

`[[hub]]` はコードなのでリンクにならない。

数式 \(x^2\) と https://example.com/ 。

```mermaid
graph TD
  A --> B
```

#rust
````

### `engine/tests/build_site.rs`・`engine/tests/build_html.rs`（先頭のコメントの leaf-b の行を書き換える。両方とも）

```rust
//! - leaf-b.md … コードの中にだけ [[hub]] を書く。数式・URL・mermaid の図がある。#rust
```

### `engine/tests/build_html.rs`（`writes_all_pages` の一覧に2つ足し、テストを1つ追加）

`writes_all_pages` の配列の `"style.css",` の後ろ:

```rust
        "style.css",
        "katex-init.js",
        "mermaid-init.js",
    ] {
```

`note_page_has_body_dates_and_backlinks` の後ろに追加:

```rust
/// 数式・図のあるページだけが KaTeX・mermaid.js を読み込み、本文は描画用の要素になる
#[test]
fn note_page_loads_katex_and_mermaid_only_when_used() {
    let out = out_dir("katex_mermaid");
    build(&out).unwrap();

    let leaf_b = read(out.join("leaf-b.html"));
    for expected in [
        // <head> の読み込み（CDN のライブラリと、static/ からコピーした初期化の JS）
        "/katex.min.css\"",
        "/katex.min.js\"",
        "src=\"katex-init.js\"",
        "/mermaid.min.js\"",
        "src=\"mermaid-init.js\"",
        // 本文
        "<span class=\"math-inline\">x^2</span>",
        "<div class=\"mermaid\">graph TD\n  A --&gt; B\n</div>",
        "<a href=\"https://example.com/\">https://example.com/</a> 。",
    ] {
        assert!(
            leaf_b.contains(expected),
            "{expected} がありません\n{leaf_b}"
        );
    }

    // 数式も図もないページは、どちらも読み込まない。
    let hub = read(out.join("hub.html"));
    assert!(!hub.contains("katex"), "{hub}");
    assert!(!hub.contains("mermaid"), "{hub}");
}
```

### 実行（Red の確認）

```sh
cargo test --lib
# test result: FAILED. 129 passed; 31 failed; ...
#   （autolink 14 件・mermaid 5 件・math 6 件・wikilink 4 件・tag 1 件・render 1 件。
#     「変換しない」ことを確かめるテスト（does_not_link_inside_code など）は Red 版でもたまたま通る）
cargo test --test build_html
# test result: FAILED. 5 passed; 2 failed; ...
#   （writes_all_pages と note_page_loads_katex_and_mermaid_only_when_used）
```

---

## 手順7（Green）: Rust 側を実装する

### `engine/src/autolink.rs`（`#[cfg(test)]` より上をすべて置き換える。テストはそのまま）

```rust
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
    // 直前が英数字なら、語の途中なので URL ではない。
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

    // スキームの直後（ホスト名の先頭）は英数字でなければならない。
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

```

#### 解説（上から順に）

| 箇所 | 説明 |
|---|---|
| `resolve_autolinks` の `skip_depth` | `tag.rs` と同じ形。リンク・画像・コードブロックの中にいる深さを数え、0 のときだけ URL を探す。`<https://a>`（CommonMark の自動リンク）もパーサが `Start(Link)` にするので、ここで飛ばされる |
| `push_text_with_links` | URL がなければ Text をそのまま流す（多くの Text は URL を含まないので、コピーしない）。URL があれば前・URL・後ろに切り分ける |
| `LinkType::Autolink` | `push_html` は `link_type` を見ないので何でも同じ HTML になるが、「自動リンク」だと分かる種類にしておく |
| `dest_url` と表示テキストに同じ文字列 | `push_html` が href は `escape_href`、表示テキストは HTML エスケープで、それぞれ正しくエスケープする（`escapes_ampersand_in_url` のテスト） |
| `find_urls` | 「次のスキームの位置を探す → `url_end` で URL か確かめる」を繰り返す。`SCHEMES` の両方で `find` して `min` を取ると、文字列の前の方にある方から処理できる |
| `None => pos = start + 1` | URL ではなかった（`xhttps://` など）とき、1バイト進めて探し直す。スキームは ASCII なので、1バイト先も文字の境界 |
| `url_end` の直前の文字 | `text[..start].chars().next_back()` で直前の1文字を取る（日本語でも文字単位で取れる）。英数字なら語の途中なので URL にしない |
| ホスト名の先頭が英数字 | `https://` だけ・`http://.` を除く。GFM はドメインの形まで調べるが、そこまではしない |
| `is_url_char` | `is_ascii_graphic` は ASCII の `!`〜`~`（空白・制御文字を含まない）。これで「空白・制御文字・ASCII 以外の文字で終わる」がまとめて書ける |
| `trim_trailing` の `loop` | 句読点を外した結果 `)` が末尾に来ることがある（`(https://a.jp/).`）ので、外すものがなくなるまで繰り返す |
| `)` の対応 | URL の中の `(` と `)` の数を比べ、`)` の方が多いときだけ末尾の `)` を外す。`A_(B)` のような Wikipedia の URL を壊さない |
| `url.len() - 1` | 外す文字はすべて ASCII（1バイト）なので、1バイト縮めても文字の境界のまま。ASCII 以外の文字は `is_url_char` で URL に入らないので、ここに来ない |

### `engine/src/mermaid.rs`（`#[cfg(test)]` より上をすべて置き換える。テストはそのまま）

```rust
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

```

#### 解説

| 箇所 | 説明 |
|---|---|
| `diagram: Option<String>` | 状態機械の状態。`None` = mermaid の外、`Some(集めた文字列)` = 中。`wikilink.rs` は状態を enum にしたが、ここは「中なら文字列を持つ」だけなので `Option` で足りる |
| `match (&mut diagram, event)` | 状態とイベントの組で分ける。`&mut` にしているのは、中身の `String` に `push_str` するため |
| `if is_mermaid(&kind)` | match のガード。mermaid でないコードブロックは最後の `(_, event)` に落ちて、そのまま流れる |
| Text を集める | pulldown-cmark はコードブロックの中身を行ごとの Text に分けて送ってくることがあるので、End まで集めてから1つにする |
| `Event::Html` | ブロックレベルの生の HTML。`InlineHtml` と違い、`push_html` は段落で囲まない |
| `escape_html` | `math.rs` のものを使う（`pub(crate)` にする）。pulldown-cmark と同じエスケープになる |
| `found = true` | 1つでも図があれば true。テンプレートで mermaid.js を読み込むかに使う |

### `engine/src/math.rs`（4か所を書き換える）

**(1) 先頭のモジュールコメント**の、「そこで変換層の**最初**に、」から「`ENABLE_MATH` を使わない理由」のリストの最後までを置き換える:

```rust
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
```

**(2) `protect_math`** のコメントとシグネチャ、最後の `out` を書き換える（ループの中は変えない）:

```rust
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
    // …（ここから for ループの終わりまでは今までどおり）…

    let has_math = !math.is_empty();
    (out, has_math)
}
```

**(3) `emit_math`** の `escape_html(` を `math_element(` に変え、その下に `math_element` を追加する:

```rust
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
```

**(4) `escape_html`** を `pub(crate)` にする（`mermaid.rs` から使うため）:

```rust
/// 文字列を HTML の本文としてエスケープする（`<` → `&lt;` など）。
///
/// pulldown-cmark はエスケープ関数を公開していないので、
/// Text イベント1つを `push_html` に通して、ライブラリと同じエスケープを使う。
/// `mermaid.rs` でも使う。
pub(crate) fn escape_html(text: &str) -> String {
```

#### 解説

| 箇所 | 説明 |
|---|---|
| `has_math = !math.is_empty()` | `math` は `math_ranges` が求めた数式の範囲。範囲が1つでもあれば、その数式は必ずどこかの Text に含まれていて `emit_math` で出されるので、「範囲がある = 数式を出した」になる |
| `math_element` の `open` / `close` | `$$` は `$$` で、`\(` は `\)` で閉じる。`math_ranges` が区切りごと範囲にしているので、前後を区切りの長さだけ切り落とせば TeX になる |
| `pub(crate)` | クレートの中からだけ見える。ライブラリの外（統合テストや main.rs）には公開しない |

### `engine/src/markdown.rs`（Red 版の `convert` の2行を1行に戻す）

```diff
-    let protected = protect_math(parsed, source);
-    // Red: 数式があるかはまだ調べない。
-    let has_math = false;
+    let (protected, has_math) = protect_math(parsed, source);
```

### `engine/src/render.rs`（`Renderer::note` の `context!` に2行足す）

```rust
                // 本文は自前の変換層が作った HTML なので、エスケープしない（safe にする）。
                body => Value::from_safe_string(page.rendered.html.clone()),
                backlinks => backlinks,
                // 数式・図があるページだけ、KaTeX・mermaid.js を読み込むのに使う（step8）。
                has_math => page.rendered.has_math,
                has_mermaid => page.rendered.has_mermaid,
            },
```

この時点で `cargo test --lib` は全件通る（160 件）。統合テストの2件はテンプレートと JS がまだなので失敗のまま。

---

## 手順8（Green）: テンプレート・初期化の JS・CSS

### `engine/templates/base.html.jinja`（全体を書き換え）

`<head>` の最後に、ページごとに足すもののための `head` ブロックを作る。ほかのページ（一覧・タグ）は上書きしないので空のまま。

```jinja
{#- 全ページ共通の骨組み。各ページは extends して title と main のブロックを埋める。
    head ブロックは、ページごとに <head> へ足すもの（ノートの KaTeX・mermaid.js）に使う。
    root はルートへの相対パス（"" か "../"）。CSS とナビのリンクに使う。 -#}
<!DOCTYPE html>
<html lang="ja">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{% block title %}{% endblock %} | my-note</title>
<link rel="stylesheet" href="{{ root }}style.css">
{% block head %}{% endblock %}
</head>
<body>
<header class="site-header">
<a class="site-name" href="{{ root }}index.html">my-note</a>
<nav><a href="{{ root }}tags.html">タグ一覧</a></nav>
</header>
<main>
{% block main %}{% endblock %}
</main>
</body>
</html>
```

### `engine/templates/note.html.jinja`（全体を書き換え）

```jinja
{#- ノート1件のページ。タイトルの <h1> は body に含まれる（step1 の決定）ので、ここでは出さない。 -#}
{% extends "base.html.jinja" %}
{% block title %}{{ title }}{% endblock %}
{#- 数式・図があるページだけ、描画用のライブラリを CDN から読む（step8）。
    - バージョンを URL に固定し、integrity（SRI）で中身が変わっていないことをブラウザに確かめさせる。
      バージョンを上げるときは、integrity も新しいファイルのハッシュに書き換える（手順は describe/step8）
    - defer: HTML を読み終えてから、書いた順に実行する。katex.min.js → katex-init.js の順が保証される -#}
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
{% endblock %}
{% block main %}
<article class="note">
{% if created or updated %}
<p class="note-dates">
{%- if created %}作成 <time>{{ created }}</time>{% endif %}
{%- if created and updated %} / {% endif %}
{%- if updated %}更新 <time>{{ updated }}</time>{% endif -%}
</p>
{% endif %}
{{ body }}
</article>
{% if backlinks %}
<section class="backlinks">
<h2>🔗 リンクされているノート</h2>
<ul>
{% for link in backlinks %}
<li><a href="{{ link.slug }}.html">{{ link.title }}</a></li>
{% endfor %}
</ul>
</section>
{% endif %}
{% endblock %}
```

#### 解説

| 箇所 | 説明 |
|---|---|
| `{% block head %}` | `base.html.jinja` の空の `head` ブロックを上書きする。`has_math` / `has_mermaid` を渡すのは `Renderer::note` だけなので、このブロックはノートのテンプレートにだけ書く（一覧のテンプレートに書くと、Strict で未定義エラーになる） |
| `integrity` | 手順を「予備知識: CDN・バージョン固定・SRI」に書いた方法で、このマシンで計算した値（2026-12-12） |
| `{{ root }}katex-init.js` | 初期化の JS は `static/` から `public/` 直下にコピーされる。ノートのページは `public/` 直下なので `root` は `""` |

### `engine/static/katex-init.js`（新規作成）

```js
// 数式を KaTeX で描画する（step8）。数式のあるノートのページだけが読み込む。
//
// エンジン（math.rs）は数式を次の要素にして出力する。中身は区切り記号を除いた TeX:
//   \(x^2\)  → <span class="math-inline">x^2</span>
//   $$x^2$$  → <span class="math-display">x^2</span>
//
// note.html.jinja で katex.min.js の後ろに defer で読み込むので、
// ここが実行されるときには HTML の読み込みが終わり、katex も定義されている。
"use strict";

document.querySelectorAll(".math-inline, .math-display").forEach((element) => {
  // textContent は HTML のエスケープ（&lt; など）を戻した文字列なので、書いたとおりの TeX になる。
  katex.render(element.textContent, element, {
    // math-display なら、中央寄せの独立した行として描く。
    displayMode: element.classList.contains("math-display"),
    // TeX の書き間違いで例外を投げず、その数式だけ赤字で元の TeX を表示する
    // （1つの誤りで、ページの残りの数式が描画されなくなるのを防ぐ）。
    throwOnError: false,
  });
});
```

### `engine/static/mermaid-init.js`（新規作成）

```js
// mermaid の図を描画する（step8）。図のあるノートのページだけが読み込む。
//
// エンジン（mermaid.rs）は ```mermaid のコードブロックを <div class="mermaid">…</div> にして出力する。
// note.html.jinja で mermaid.min.js の後ろに defer で読み込むので、
// ここが実行されるときには HTML の読み込みが終わり、mermaid も定義されている。
"use strict";

// OS がダークモードなら暗い配色で描く（style.css の prefers-color-scheme と合わせる）。
const dark = window.matchMedia("(prefers-color-scheme: dark)").matches;

// startOnLoad: false にして、描画のタイミングを run() で自分で決める
// （読み込み時の自動描画と二重に走らないようにするため）。
mermaid.initialize({ startOnLoad: false, theme: dark ? "dark" : "default" });
mermaid.run({ querySelector: ".mermaid" });
```

#### 解説

| 箇所 | 説明 |
|---|---|
| `"use strict"` | 宣言していない変数への代入などをエラーにする |
| `querySelectorAll(...).forEach` | `NodeList` は `forEach` を持つ |
| `element.textContent` | 要素の中の文字列。`&lt;` は `<` に戻っている。`innerHTML` を使うとエスケープされたままの文字列になり、KaTeX に `&lt;` が渡ってしまう |
| `startOnLoad: false` ＋ `mermaid.run` | `mermaid.min.js` は既定で「ページの読み込みが終わったら描く」。`initialize` でテーマを決めてから自分で `run` を呼び、描くタイミングを1回にはっきりさせる |
| `matchMedia("(prefers-color-scheme: dark)")` | CSS の `@media (prefers-color-scheme: dark)` と同じ条件を JS で調べる |

### `engine/static/style.css`（ファイルの末尾に追加）

```css
/* 数式（math.rs が付ける class。katex-init.js が KaTeX で描き直す）
   長い式で本文の幅を突き抜けないよう、ディスプレイ数式は横にスクロールさせる。 */
.math-display { display: block; overflow-x: auto; overflow-y: hidden; }

/* mermaid の図（mermaid.rs が付ける class。mermaid-init.js が SVG に描き直す） */
.mermaid { margin: 1rem 0; text-align: center; overflow-x: auto; }
```

### 実行（Green の確認）

```sh
cargo test
# test result: ok. 160 passed; ...   ← lib（step7 の 133 件 ＋ autolink 18 件 ＋ mermaid 7 件 ＋ math 1 件 ＋ render 1 件）
# test result: ok. 0 passed; ...     ← main.rs
# test result: ok. 7 passed; ...     ← build_html
# test result: ok. 3 passed; ...     ← build_site
# test result: ok. 4 passed; ...     ← load_notes
# test result: ok. 2 passed; ...     ← render_markdown
# test result: ok. 3 passed; ...     ← serve_http
```

---

## 手順9: 実ノートで確認する

### HTML を確かめる

```sh
cargo run -- build
# 42 件のノート・52 件のタグページを書き出しました

# KaTeX を読み込むのは数式のある3件だけ
grep -l 'katex.min.js' ../public/*.html
# ../public/bit-full-search.html
# ../public/ecdsa-p256.html
# ../public/github-actions-billing.html

# mermaid.js を読み込むのは図のある 12 件
grep -l 'mermaid.min.js' ../public/*.html | wc -l
# 12

# 生の URL がリンクになり、全角の「。」は含まれない
grep -o '<a href="https://www.govbot[^<]*</a>..' ../public/govbot-japan.html
# <a href="https://www.govbot.go.jp/">https://www.govbot.go.jp/</a> 。

# 数式は区切り記号を外した TeX が span に入る（表のセルの中も）
grep -o '<span class="math-[a-z]*">[^<]*</span>' ../public/ecdsa-p256.html | head -3
# <span class="math-inline">p</span>
# <span class="math-display">y^2 \equiv x^3 - 3x + b \pmod p, \quad p = 2^{256} - 2^{224} + 2^{192} + 2^{96} - 1</span>
# <span class="math-inline">G</span>
```

### ブラウザで

```sh
cargo run -- serve
open http://127.0.0.1:3000/ecdsa-p256.html
open http://127.0.0.1:3000/b-tree.html
open http://127.0.0.1:3000/govbot-japan.html
```

| ページ | 見るところ |
|---|---|
| `ecdsa-p256` | 数式が組版されている（ディスプレイ数式は中央寄せの独立した行）。表の `\(r \| s\)` も |
| `github-actions-billing` | `\text{実行料金}` の日本語も描かれる |
| `b-tree` | 図が SVG で描かれる。OS をダークモードにすると図も暗い配色になる |
| `govbot-japan` | URL がクリックできる |
| 開発者ツールの Console | エラーがない（SRI の不一致なら `Failed to find a valid digest in the 'integrity' attribute` と出る） |

このマシンのヘッドレス Chrome で試した結果（`--dump-dom` で JS 実行後の DOM を取り出して数えた）:

| ページ | `.math-*` の数 | KaTeX が描いた数（`class="katex"`） | `katex-error` |
|---|---|---|---|
| `ecdsa-p256` | 28 | 28 | 0 |
| `bit-full-search` | 4 | 4 | 0 |
| `github-actions-billing` | 1 | 1 | 0 |

`b-tree` の `div.mermaid` は `<svg>` に置き換わり、`data-processed="true"` が付いていた。

### オフラインのとき

Wi-Fi を切って開くと、数式は TeX の文字列のまま、図は定義の文字列のまま表示される（本文は読める）。これは CDN を選んだときに受け入れた動き。

---

## 手順10: clippy / fmt / コミット / PR

```sh
cargo fmt --check
cargo clippy --all-targets    # warning が 0 件であること
cargo test

cd ..
git add engine/src engine/tests engine/templates engine/static describe/step0-design.md describe/step8-mermaid-math-autolink.md
git status -sb    # public/ が含まれていないこと（.gitignore 済み）
git commit -m "engine: step8 mermaid・数式（KaTeX）を閲覧時に描画し、生の URL を自動でリンクにする"
git push -u origin engine/step8-mermaid-math-autolink
gh pr create --base master
```

---

## この step で決めなかったこと（後の step へ）

| 論点 | 今の扱い | どこで扱うか |
|---|---|---|
| `www.` で始まる自動リンク | リンクにしない | 使いたくなったら（`SCHEMES` に足すだけでは済まない。href に `http://` を補う必要がある） |
| 生の日本語を含む URL | 日本語の手前で切れる | `[...](...)` か `<...>` で書く。困ったら規則を見直す |
| X の投稿 URL の埋め込み | ただのリンク | 後の step（AGENTS.md「ステータスURLは単独の行に貼り（エンジンが埋め込みに変換する予定）」） |
| オフラインでの描画 | されない | 困ったら `static/` に同梱する案 B に切り替える（`copy_static`・監視のサブディレクトリ対応が要る） |
| CDN のバージョンの更新 | 手で URL と integrity を書き換える | 年に1回くらい見直す |
| ビルド時の描画（JS なしで数式が見える） | しない | 静的ホスティングで公開するときに検討 |
| `$` 1つのインライン数式 | 数式にしない（AGENTS.md は `\(...\)`） | 仕様を変えるときに |
| mermaid の構文エラー | mermaid.js がエラーの図を描く。ビルドでは検出しない | 必要になったら |

## 次の step

step0 の step 一覧はここまで。残りの候補は、ブラウザの自動リロード（step7 で見送り）、X の投稿の埋め込み、frontmatter の `updated` を自動で書き換えるサブコマンドと pre-commit フック（AGENTS.md「将来はエンジンのサブコマンドと pre-commit フックで自動化する予定」）。
