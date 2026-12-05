# step4: `#tag` をタグページへのリンクにする（tag.rs）＋ 数式を不透明にする（math.rs）

設計全体は [step0-design.md](step0-design.md) を参照。前提は [step3-wikilink.md](step3-wikilink.md)（手順8のレビュー対応を含む）まで完了し、master にマージ済みであること。

## この step のゴール

- 本文中の `#tag` を `<a class="tag" href="tags/<tag>.html">#tag</a>` にする（AGENTS.md の `#tag` の仕様どおり）
- 数式（`$$...$$` / `\(...\)`）を変換層の**最初**で「不透明」にし、wikilink・tag が数式の中を変換しないようにする
  - ついでに、`\(` の `\` が消える問題（step3 で step8 に回した宿題）も直る
- `Rendered` に `tags`（正規化したタグ名の一覧）を追加する（step5 のタグページで使う）
- 完了時: `cargo run -- ../notes/src cdn-basics` の末尾が `<a class="tag" href="tags/cdn.html">#cdn</a> …` になっている

```mermaid
flowchart LR
  B["Note::body"] --> P["Parser<br/>into_offset_iter<br/>(Event, Range)"]
  P --> M["protect_math<br/>(math.rs)<br/>数式 → InlineHtml"]
  M --> W["resolve_wikilinks<br/>(wikilink.rs)"]
  T["titles"] --> W
  W --> X[TextMergeStream]
  X --> G["resolve_tags<br/>(tag.rs)"]
  G --> H[html::push_html]
  W -->|"links / broken_links"| R[Rendered]
  G -->|tags| R
  H --> R
```

## 予備知識: パーサのイベントで分かったこと（pulldown-cmark 0.13.6）

| 入力 | 結合前（位置情報あり） | 結合後 |
|---|---|---|
| `#claude_code #ai-agent 文末。#戦国時代` | 1つの Text | 同じ |
| `\#c`（エスケープ） | Text `#c `（範囲 10..13。`\` は範囲外） | `#c `（エスケープされていたことは分からない） |
| `点 \(x\) と #tag` | Text `点 ` / `(x` / `) と #tag` に分かれる | `点 (x) と #tag`（**`\(` が消え、数式の範囲が分からない**） |
| `[#x](u)` / `**#bold**` | Link の中 / Strong の中の Text | 同じ |

- 結合後の Text からは数式の範囲が分からない → **数式は結合より前（位置情報があるうち）に処理する**。
- pulldown-cmark は HTML エスケープ関数を公開していない（`pulldown-cmark-escape` は内部依存）→ Text イベント1つを `push_html` に通してエスケープする。依存クレートは増やさない。
- `#moc` タグと `moc.md`、`#blacksmith` タグと `blacksmith.md` のように、タグ名とノートの slug が同じものがある → タグページはノートと別の場所（`tags/`）に置く。

## この step で決めたこと

| 論点 | 決定 | 理由 |
|---|---|---|
| 数式の扱い | **案2: 変換層の最初で、数式を元の文字列を持つ `InlineHtml` に置き換える** | 後ろの層（wikilink・tag・step8 の URL 自動リンク）が数式を気にしなくてよい。コードの中をパーサが不透明にするのと同じ考え方。`\(` の `\` も残る |
| 不採用: 案1（結合後の Text を走査） | ― | 数式の中を除外できない |
| 不採用: 案3（結合前の Text を位置付きで走査） | ― | 層ごとに数式の判定が散らばる。タグが Text の切れ目をまたぐ場合の扱いが要る |
| wikilink.rs の数式判定（step3 手順8 の `InMath`） | **削除する** | 数式が Link として届かなくなるので不要。wikilink.rs は位置情報を受け取らない元の形に戻る |
| 段落などをまたぐ `$$` | **数式とみなさない** | 置き換えると段落の開き・閉じのイベントが消えて HTML が壊れるため |
| タグの URL | **`tags/<tag>.html`** | ノートの `slug.html` と衝突しない |
| タグの表示 | **書いたまま（`#AI`）。URL と一覧は正規化した名前（`ai`）** | 本文の見た目を変えない |
| 日本語タグの href | **生のまま（`tags/キャッシュ.html`）** | ブラウザは `file://` でも扱える |
| タグの HTML | **`InlineHtml` で `<a class="tag" …>` を直接書く** | `Tag::Link` では class を付けられない。タグの文字に `<>&"` は含まれないのでエスケープ不要 |
| 変換しない場所 | **コード・コードブロック・数式・リンク（wikilink を含む）・画像** | `<a>` の入れ子は HTML として不正。画像の中身は alt 属性になる |
| 「直前が英数字」の判定 | **ASCII の英数字だけ**（`is_ascii_alphanumeric`） | AGENTS.md の「英数字」。`日本語#tag` はタグになる |
| `regex` クレート | **使わない（`char` を1つずつ見る）** | 後読み非対応（step0 の決定）。依存も増やさない |

## 進め方（TDD）

| 手順 | 内容 | 期待する結果 |
|---|---|---|
| 0 | ブランチの確認 | `engine/step4-tag` にいる |
| 1 | `lib.rs` に `tag` モジュールを登録 | ― |
| 2 | **Red**: `math.rs` に `protect_math` の素通し版とテスト、`tag.rs` に素通し版とテストを書く | （手順3まで写すまでコンパイルできない） |
| 3 | 配管: `wikilink.rs` から数式判定を外し、`markdown.rs` を新しいパイプラインにする | `cargo test --lib` で 21 件失敗 |
| 4 | **Green**: `protect_math` と `resolve_tags` を実装する | lib 74 件成功 |
| 5 | 実ノートで確認 | タグ行と `\(` だけが変わる |
| 6 | clippy / fmt / コミット / PR | 警告なし |

---

## 手順0: ブランチの確認

`engine/step4-tag` は作成済み（step3 をマージした master から切ってある）。

```sh
cd ~/ghq/github.com/jacoloves/my-note
git switch engine/step4-tag
git status -sb    # ## engine/step4-tag と表示されること
```

依存クレートは増やさない。

---

## 手順1: lib.rs にモジュールを登録する

### `engine/src/lib.rs`（`pub mod tag;` を追加）

```rust
//! my-note のレンダリングエンジン（ライブラリ部分）。
//!
//! main.rs（CLI）はこのライブラリを呼ぶだけの薄い層にし、
//! ロジックはすべてここに置いてテストしやすくする。

pub mod error;
pub mod markdown;
pub mod math;
pub mod note;
pub mod tag;
pub mod wikilink;
```

---

## 手順2（Red）: 素通しの実装とテストを書く

`protect_math` と `resolve_tags` は「動くが何もしない」素通し版にし、テストの期待値との差が見えるようにする（step2・step3 と同じ進め方）。
この時点ではまだ `markdown.rs` が新しい関数を呼んでいない（`Rendered::tags` もない）ので、**手順3まで写してから** `cargo test` する。

### `engine/src/math.rs`（全体を書き換え — Red 版）

step3 手順8 の `math.rs` からの変更点:

1. モジュールの説明を「数式の範囲を調べる」から「数式を不透明にする」に書き換える。
2. `protect_math`（素通し版）を追加する。
3. テストを追加する: `math_ranges` に「要素の境界をまたぐ範囲」の2件、`protect_math` に7件（`render_markdown` を通して HTML で確認する）。

```rust
//! 数式（`$$...$$` / `\(...\)`）を「不透明」にする（変換層の最初の段）。
//!
//! AGENTS.md の仕様では、数式の中の `[[...]]` や `#tag` は解釈しない。
//! ところが pulldown-cmark は（`ENABLE_MATH` を有効にしない限り）数式を知らないので、
//! - `$$ [[moc]] $$` の `[[moc]]` を wikilink の Link イベントにする
//! - `\(` を CommonMark のエスケープとして扱い、`(` にしてしまう
//! - `$$a*b*c$$` の `*b*` を強調にしてしまう
//!
//! そこで変換層の**最初**に、数式の部分のイベントを、元の文字列をそのまま持つ
//! 1つの `InlineHtml` イベントに置き換える。`Text` ではなくなるので、後ろの層
//! （wikilink・tag・step8 の URL 自動リンク）は数式を気にしなくてよくなる。
//! コードの中をパーサが `Code` / コードブロックとして不透明に扱うのと同じ考え方。
//!
//! 数式の範囲は、イベントではなく**ソース文字列**を走査して求める
//! （イベント上では `\(` が `(` になっていて区別できないため）。
//!
//! `ENABLE_MATH` を使わない理由:
//! - `\(...\)` に対応していない（`$...$` / `$$...$$` のみ）
//! - AGENTS.md にない `$x$`（インライン数式）まで有効になってしまう
//! - HTML の出力が `<span class="math ...">` に変わる（KaTeX 用の出力は step8 で決める）

use std::ops::Range;

use pulldown_cmark::{Event, Tag};

/// ディスプレイ数式の区切り（開き・閉じとも同じ）。
const DISPLAY_DELIM: &str = "$$";
/// インライン数式の開き。
const INLINE_OPEN: &str = "\\(";
/// インライン数式の閉じ。
const INLINE_CLOSE: &str = "\\)";

/// 数式の部分のイベントを、元の文字列を持つ `InlineHtml` に置き換える。
///
/// - `events`: `source` を `Parser::into_offset_iter` で解析したイベントと、そのソース上の範囲。
/// - `source`: 解析した Markdown 本文。
/// - 戻り値: 置き換えた後のイベント列（後ろの層は位置情報を使わないので、範囲は捨てる）。
///
/// 数式の中身は HTML エスケープして出すので、見た目は書いたとおりの文字列になる
/// （`\(` の `\` も残る）。KaTeX で描画するための出力は step8 で決める。
pub fn protect_math<'a>(events: Vec<(Event<'a>, Range<usize>)>, source: &'a str) -> Vec<Event<'a>> {
    // Red: まだ何もしない（位置情報を捨てて、イベントをそのまま返す）。
    let _ = source;
    events.into_iter().map(|(event, _)| event).collect()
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

    // ---- 数式を不透明にする（protect_math） ----

    /// `$$...$$` は書いたとおりの文字列で出す
    #[test]
    fn keeps_display_math_as_written() {
        assert_eq!(html("前 $$x^2$$ 後\n"), "<p>前 $$x^2$$ 後</p>\n");
    }

    /// 複数行の `$$...$$` も書いたとおりに出す
    #[test]
    fn keeps_multiline_display_math_as_written() {
        assert_eq!(html("$$\na + b\n$$\n"), "<p>$$\na + b\n$$</p>\n");
    }

    /// `\(...\)` の `\` を消さない（エスケープとして扱わない）
    #[test]
    fn keeps_backslashes_of_inline_math() {
        assert_eq!(
            html("点 \\(Q = dG\\) と \\(d\\)\n"),
            "<p>点 \\(Q = dG\\) と \\(d\\)</p>\n"
        );
    }

    /// 数式の中の Markdown 記法（強調）を解釈しない
    #[test]
    fn does_not_interpret_markup_inside_math() {
        assert_eq!(html("$$a*b*c$$\n"), "<p>$$a*b*c$$</p>\n");
    }

    /// 数式の中の HTML の特殊文字はエスケープする
    #[test]
    fn escapes_special_chars_inside_math() {
        assert_eq!(html("\\(a < b\\)\n"), "<p>\\(a &lt; b\\)</p>\n");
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
}
```

### `engine/src/tag.rs`（新規作成 — Red 版）

```rust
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

use pulldown_cmark::Event;

/// イベント列の中の `#tag` を、タグページへのリンクに書き換える。
///
/// - 戻り値: 書き換えたイベント列と、見つかったタグ（正規化した名前。出現順。重複を含む）。
///   タグは step5 でタグページを作るのに使う。
pub fn resolve_tags<'a>(
    events: impl IntoIterator<Item = Event<'a>>,
) -> (Vec<Event<'a>>, Vec<String>) {
    // Red: まだ何もしない（イベントをそのまま返し、タグの一覧は空）。
    (events.into_iter().collect(), Vec::new())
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
            "<p>$$ #tag $$ と \\(#tag\\)</p>\n"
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
```

#### テストの観点

| 分類 | テスト | 確かめること |
|---|---|---|
| タグにする | `converts_tag_to_link` / `converts_multiple_tags_including_japanese` | 基本形・日本語・複数 |
| | `allows_digits_underscore_and_hyphen_after_first_char` | `#ai-agent` `#claude_code` `#web3` |
| | `lowercases_ascii_but_keeps_written_form_for_display` | `#AI` → href は `ai`、表示は `#AI` |
| | `converts_tag_after_punctuation` / `stops_tag_at_punctuation` | `文末。#tag`、`#a、#b` |
| | `converts_tag_in_heading` / `converts_tag_in_emphasis` / `converts_tag_after_link` | 見出し・強調の中、リンクの後ろ |
| | `records_tags_in_order` | `Rendered::tags` は出現順・重複あり |
| タグにしない | `does_not_convert_tag_starting_with_digit_or_underscore` | `#1234` `#_x` |
| | `does_not_convert_after_alphanumeric` | `foo#bar` `C#と` `F#言語` `page#frag` |
| | `does_not_convert_lone_hash` / `does_not_treat_heading_marker_as_tag` | `#` だけ、見出しの `# ` |
| | `does_not_convert_inside_code` / `does_not_convert_inside_math` | コード・コードブロック・数式 |
| | `does_not_convert_inside_link` / `..._wikilink_label` / `..._image_alt` | `<a>` の入れ子・alt 属性を防ぐ |

---

## 手順3: 配管（wikilink.rs と markdown.rs）

### `engine/src/wikilink.rs`（数式判定を外す）

step3 手順8 で入れた「数式の中の wikilink」の処理を取り除き、位置情報を受け取らない元の形に戻す。数式は前段の `protect_math` が `InlineHtml` にするので、wikilink.rs には Link として届かない。

変更点（下の差分の `-` 行を消し、`+` 行を足す）:

1. モジュールの説明（17〜18行目）を書き換える。
2. `use std::ops::Range;` を消す。
3. `State::InMath` を消す。
4. `resolve_wikilinks` のドキュメントから `events` / `source` / `math` の説明を消し、引数を `events: impl IntoIterator<Item = Event<'a>>` と `titles` の2つに戻す。
5. `for (event, range) in events` を `for event in events` に戻し、`InMath` 関連の match の腕を3つ消す。
6. `is_inside` 関数を消す。
7. テスト2件の期待値を変える: `\(` の `\` が消えなくなったため（`<p>([[moc]])</p>` → `<p>\\([[moc]]\\)</p>` など）。

```diff
@@ -15,9 +15,8 @@
 //! - ラベルがない `[[foo]]` は、表示テキストをノートのタイトルに差し替える
 //!
-//! ただし数式（`$$...$$` / `\(...\)`）の中の `[[...]]` は変換せず、元の文字列のまま残す
-//! （AGENTS.md の仕様。数式の範囲は `math.rs` が求める）。
+//! 数式（`$$...$$` / `\(...\)`）の中の `[[...]]` は変換しない（AGENTS.md の仕様）。
+//! 数式は前段の `math.rs` が `Text` ではないイベントに置き換えるので、ここには Link として届かない。
 
 use std::collections::HashMap;
-use std::ops::Range;
 
 use pulldown_cmark::{CowStr, Event, LinkType, Tag, TagEnd};
@@ -48,13 +47,8 @@ enum State {
         skip_label: bool,
     },
-    /// 数式の中の wikilink の中。Start で元の文字列を出したので、End までの中身はすべて捨てる。
-    InMath,
 }
 
 /// イベント列の中の wikilink を、ノートへのリンクに書き換える。
 ///
-/// - `events`: イベントと、そのソース上の範囲（`Parser::into_offset_iter` の出力）。
-/// - `source`: 解析した Markdown 本文。数式の中の wikilink を元の文字列に戻すのに使う。
-/// - `math`: 数式の範囲（`math::math_ranges` の出力）。
 /// - `titles`: 全ノートの slug → タイトル（pass1 で作る）。
 /// - 戻り値: 書き換えたイベント列と、見つかった wikilink の一覧。
@@ -63,7 +57,5 @@ enum State {
 /// （コード内はパーサが `Code` / コードブロックとして扱うので、そもそも Link にならない）。
 pub fn resolve_wikilinks<'a>(
-    events: impl IntoIterator<Item = (Event<'a>, Range<usize>)>,
-    source: &'a str,
-    math: &[Range<usize>],
+    events: impl IntoIterator<Item = Event<'a>>,
     titles: &HashMap<String, String>,
 ) -> (Vec<Event<'a>>, WikiLinks) {
@@ -72,18 +64,6 @@ pub fn resolve_wikilinks<'a>(
     let mut state = State::Outside;
 
-    for (event, range) in events {
+    for event in events {
         match (&state, event) {
-            // ---- 数式の中の wikilink: 変換せず、元の文字列（`[[...]]`）を Text にする ----
-            (
-                State::Outside,
-                Event::Start(Tag::Link {
-                    link_type: LinkType::WikiLink { .. },
-                    ..
-                }),
-            ) if is_inside(&range, math) => {
-                out.push(Event::Text(CowStr::Borrowed(&source[range])));
-                state = State::InMath;
-            }
-
             // ---- wikilink の始まり ----
             (
@@ -128,11 +108,4 @@ pub fn resolve_wikilinks<'a>(
             }
 
-            // ---- 数式の中の wikilink の終わり: 中身は Start で出したので何も出さない ----
-            // wikilink の中にリンクは入れ子にならないので、最初の End(Link) が対応する End。
-            (State::InMath, Event::End(TagEnd::Link)) => state = State::Outside,
-
-            // ---- 数式の中の wikilink の中身（ラベルの Text や強調など）は捨てる ----
-            (State::InMath, _) => {}
-
             // ---- wikilink の終わり ----
             (State::Inside { broken, .. }, Event::End(TagEnd::Link)) => {
@@ -161,10 +134,4 @@ pub fn resolve_wikilinks<'a>(
 }
 
-/// `range`（wikilink のソース上の範囲）が、どれかの数式の範囲に含まれるか。
-fn is_inside(range: &Range<usize>, math: &[Range<usize>]) -> bool {
-    math.iter()
-        .any(|m| m.start <= range.start && range.end <= m.end)
-}
-
 /// wikilink のリンク先（`dest_url`）から slug を取り出す。
 ///
@@ -322,9 +289,8 @@ mod tests {
     }
 
-    /// `\(...\)` のインライン数式の中も変換しない
-    /// （`\(` の `\` が消えるのは CommonMark のエスケープによるもの。step8 で扱う）
+    /// `\(...\)` のインライン数式の中も変換しない（`\` も消えない）
     #[test]
     fn does_not_convert_inside_inline_math() {
-        assert_eq!(html("\\([[moc]]\\)\n"), "<p>([[moc]])</p>\n");
+        assert_eq!(html("\\([[moc]]\\)\n"), "<p>\\([[moc]]\\)</p>\n");
     }
 
@@ -334,5 +300,5 @@ mod tests {
         assert_eq!(
             html("\\(x\\) と [[moc]]\n"),
-            "<p>(x) と <a href=\"moc.html\">MOC</a></p>\n"
+            "<p>\\(x\\) と <a href=\"moc.html\">MOC</a></p>\n"
         );
     }
```

### `engine/src/markdown.rs`（全体を書き換え）

変更点:

1. `Rendered` に `tags` を追加する。
2. 変換層の結果をまとめる `Converted` 構造体を追加する（イベント列・wikilink・タグの3つを返すため。タプルだと何が何か分かりにくい）。
3. `events` 関数を `convert` に改名し、パイプラインを「位置付きで解析 → `protect_math` → `resolve_wikilinks` → `TextMergeStream` → `resolve_tags`」にする。
4. `math_ranges` は `protect_math` の中で呼ぶので、`markdown.rs` からは使わない（`use std::ops::Range;` も不要）。

```rust
//! Markdown 本文を HTML に変換する（パイプラインの pass2）。
//!
//! `events` と `push_html` の間に、独自記法の変換層を差し込む。
//! - 数式を不透明にする（`math.rs`）。後ろの層が数式の中を変換しないようにするため、最初に行う
//! - step3: `[[wikilink]]`（`wikilink.rs`）
//! - step4: `#tag`（`tag.rs`）
//! - step8: mermaid / 数式の描画 / URL 自動リンク

use std::collections::HashMap;

use pulldown_cmark::{Event, Options, Parser, TextMergeStream, html};

use crate::math::protect_math;
use crate::tag::resolve_tags;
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
    /// タグ（正規化した名前。出現順。重複を含む）。step5 のタグページで使う。
    pub tags: Vec<String>,
}

/// 変換層を通した結果（イベント列と、途中で見つかったもの）。
struct Converted<'a> {
    /// `push_html` に渡すイベント列。
    events: Vec<Event<'a>>,
    /// 見つかった wikilink。
    wikilinks: WikiLinks,
    /// 見つかったタグ。
    tags: Vec<String>,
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
/// 2. 数式の部分を、元の文字列を持つ1つのイベントに置き換える（`math.rs`）。
///    位置が要るのはここだけ（数式の範囲はソース文字列から求める）
/// 3. wikilink をリンクにする（`wikilink.rs`）
/// 4. 隣り合う Text イベントを結合する。pulldown-cmark は `[` や `]` のたびに Text を
///    細切れにする（例: `[b] と [c]` → `[` `b` `]` ` と ` ...）ので、
///    `#tag` を1つの文字列の中から探せるようにする
/// 5. `#tag` をタグページへのリンクにする（`tag.rs`）
fn convert<'a>(source: &'a str, titles: &HashMap<String, String>) -> Converted<'a> {
    let parsed: Vec<_> = Parser::new_ext(source, options())
        .into_offset_iter()
        .collect();
    let protected = protect_math(parsed, source);
    let (linked, wikilinks) = resolve_wikilinks(protected, titles);
    let merged = TextMergeStream::new(linked.into_iter());
    let (events, tags) = resolve_tags(merged);

    Converted {
        events,
        wikilinks,
        tags,
    }
}

/// Markdown 文字列を HTML 文字列に変換する。
///
/// - `source`: `Note::body`（frontmatter を除いた本文）を想定する。
/// - `titles`: 全ノートの slug → タイトル。wikilink の存在確認と表示テキストに使う。
///
/// I/O を含まない純粋関数。存在しないリンク先の警告も表示せず、`broken_links` で返す。
pub fn render_markdown(source: &str, titles: &HashMap<String, String>) -> Rendered {
    let converted = convert(source, titles);

    let mut html_out = String::new();
    html::push_html(&mut html_out, converted.events.into_iter());

    Rendered {
        html: html_out,
        links: converted.wikilinks.links,
        broken_links: converted.wikilinks.broken,
        tags: converted.tags,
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
        convert(source, &HashMap::new())
            .events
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
```

#### 解説

- **位置情報が要るのは `protect_math` だけ**: 数式の範囲はソース文字列から求めるので、位置が要る。数式を `InlineHtml` に置き換えてしまえば、後ろの層は位置を使わない。そのため `protect_math` は `Vec<Event>`（範囲なし）を返し、wikilink.rs は step3 本来の形に戻せる。
- **`TextMergeStream` は wikilink の後・tag の前**: wikilink は Link イベントを見るので結合の前後どちらでもよい。tag は「1つの Text の中から探す」ので結合の後。
- **`Converted` を private にする**: 外に出すのは `Rendered` だけ。`Converted` はテスト（`texts`）と `render_markdown` の共通部分を括り出すためのもの。

```sh
cd engine
cargo test --lib
# test result: FAILED. 53 passed; 21 failed; ...
```

#### Red で失敗する 21 件

| モジュール | 失敗するテスト | 理由 |
|---|---|---|
| `math` | `ignores_range_across_paragraphs` / `ignores_range_across_inline_element` | `math_ranges` がまだ要素の境界を見ていない |
| | `keeps_backslashes_of_inline_math` / `does_not_interpret_markup_inside_math` / `escapes_special_chars_inside_math` | `protect_math` が素通し |
| `tag` | タグにする 10 件 ＋ `does_not_convert_inside_math`（`tags` が空であることは成り立つが、HTML の `\(` が消える） | `resolve_tags` が素通し |
| `wikilink` | 数式の中のテスト 5 件 | `InMath` を消したので、`protect_math` が動くまで数式の中もリンクになる |

成功するもの（`does_not_convert_after_alphanumeric` など「タグにしない」テスト、`keeps_display_math_as_written` など）は、素通しでも成り立つ。Green で「変換しすぎていないか」を見張るテスト。

---

## 手順4（Green）: protect_math と resolve_tags を実装する

### `engine/src/math.rs`（Green 版。テスト部分 `#[cfg(test)] mod tests` 以下は Red 版のまま）

変更点: `use` 行（`CowStr` と `html` を追加）、`protect_math` の実装、`split_text` / `emit_math` / `escape_html` / `contains` / `crosses_element` の追加、`math_ranges` で `crosses_element` を呼ぶ。

```rust
//! 数式（`$$...$$` / `\(...\)`）を「不透明」にする（変換層の最初の段）。
//!
//! AGENTS.md の仕様では、数式の中の `[[...]]` や `#tag` は解釈しない。
//! ところが pulldown-cmark は（`ENABLE_MATH` を有効にしない限り）数式を知らないので、
//! - `$$ [[moc]] $$` の `[[moc]]` を wikilink の Link イベントにする
//! - `\(` を CommonMark のエスケープとして扱い、`(` にしてしまう
//! - `$$a*b*c$$` の `*b*` を強調にしてしまう
//!
//! そこで変換層の**最初**に、数式の部分のイベントを、元の文字列をそのまま持つ
//! 1つの `InlineHtml` イベントに置き換える。`Text` ではなくなるので、後ろの層
//! （wikilink・tag・step8 の URL 自動リンク）は数式を気にしなくてよくなる。
//! コードの中をパーサが `Code` / コードブロックとして不透明に扱うのと同じ考え方。
//!
//! 数式の範囲は、イベントではなく**ソース文字列**を走査して求める
//! （イベント上では `\(` が `(` になっていて区別できないため）。
//!
//! `ENABLE_MATH` を使わない理由:
//! - `\(...\)` に対応していない（`$...$` / `$$...$$` のみ）
//! - AGENTS.md にない `$x$`（インライン数式）まで有効になってしまう
//! - HTML の出力が `<span class="math ...">` に変わる（KaTeX 用の出力は step8 で決める）

use std::ops::Range;

use pulldown_cmark::{CowStr, Event, Tag, html};

/// ディスプレイ数式の区切り（開き・閉じとも同じ）。
const DISPLAY_DELIM: &str = "$$";
/// インライン数式の開き。
const INLINE_OPEN: &str = "\\(";
/// インライン数式の閉じ。
const INLINE_CLOSE: &str = "\\)";

/// 数式の部分のイベントを、元の文字列を持つ `InlineHtml` に置き換える。
///
/// - `events`: `source` を `Parser::into_offset_iter` で解析したイベントと、そのソース上の範囲。
/// - `source`: 解析した Markdown 本文。
/// - 戻り値: 置き換えた後のイベント列（後ろの層は位置情報を使わないので、範囲は捨てる）。
///
/// 数式の中身は HTML エスケープして出すので、見た目は書いたとおりの文字列になる
/// （`\(` の `\` も残る）。KaTeX で描画するための出力は step8 で決める。
pub fn protect_math<'a>(events: Vec<(Event<'a>, Range<usize>)>, source: &'a str) -> Vec<Event<'a>> {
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

    out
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
        out.push(Event::InlineHtml(CowStr::from(escape_html(
            &source[math[i].clone()],
        ))));
    }
}

/// 文字列を HTML の本文としてエスケープする（`<` → `&lt;` など）。
///
/// pulldown-cmark はエスケープ関数を公開していないので、
/// Text イベント1つを `push_html` に通して、ライブラリと同じエスケープを使う。
fn escape_html(text: &str) -> String {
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

// #[cfg(test)] mod tests { ... } は Red 版のまま
```

#### 解説

- **`protect_math` の2種類のイベント**:
  - 元の文字列そのままの Text（`text == source[range]`）は、数式の境界で切り分けられる。`前 $$x$$ 後` は1つの Text なので、`前 ` / 数式 / ` 後` の3つに分ける。
  - それ以外（実体参照 `&amp;` の Text `&`、改行、数式の中の Link や強調の Start/End）は、丸ごと数式の中なら捨てる。
  - `\(` のエスケープは Text `(`（範囲は `(` の1文字だけ）になる。元の文字列と一致するので `split_text` に入り、丸ごと数式の中なので何も出さずに捨てられる。`\` 自体はどのイベントの範囲にも入らないが、数式の範囲（`\(` から `\)` まで）には含まれるので、`InlineHtml` の中に元の文字列として出る。
- **`emitted`**: 数式1つが複数のイベントにまたがる（`\(x\)` は Text `(x` と `)` …）ので、最初に触れたイベントの位置で1回だけ `InlineHtml` を出す。
- **`crosses_element`**: Start イベントの範囲は要素全体（段落なら段落全体）。数式と「一部だけ重なる」要素があれば、置き換えると Start/End の片方だけが消えて HTML が壊れる。そういう範囲は数式とみなさない。
- **`escape_html`**: `InlineHtml` は `push_html` がエスケープせずに出すので、自分でエスケープする。`\(a < b\)` の `<` がタグとして解釈されるのを防ぐ。

### `engine/src/tag.rs`（Green 版。テスト部分 `#[cfg(test)] mod tests` 以下は Red 版のまま）

```rust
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

// #[cfg(test)] mod tests { ... } は Red 版のまま
```

#### 解説

- **`skip_depth`**: リンク・画像・コードブロックは入れ子になりうる（リンクの中に画像など）ので、bool ではなく深さで持つ。Start で +1、End で -1。`saturating_sub` は End が多すぎても負にならない保険。
- **`match &event` → `match event` の2段**: 1段目は参照で見て深さを更新するだけ、2段目で所有権を取って出力する。1段で書くと、Start/End を `out.push` する腕が増えて読みにくくなる。
- **`find_tags` の `prev`**: 「`#` の直前が英数字か」を見るために1つ前の文字を持つ。タグを読み終えたら、タグの最後の文字を `prev` にする（`#a#b` の2つ目はタグにならない）。
- **文字列の先頭**: 直前は別のイベント（強調の開きやリンクの終わり）なので、「直前が英数字ではない」とみなす。`**#tag**` や `[a](u) #tag` がタグになる。
- **`is_alphabetic`**: Unicode の「文字」。漢字・かな・カタカナ・長音記号（`ー`）も含む。数字（全角を含む）・`_`・記号・絵文字は含まない。

```sh
cargo test --lib
# test result: ok. 74 passed; 0 failed; ...
cargo test
# 統合テストも含めて全件成功（tests/ は変更不要。Rendered にフィールドが増えただけ）
```

---

## 手順5: 実ノートで確認する

```sh
cargo run -- ../notes/src cdn-basics | tail -1
# <p><a class="tag" href="tags/cdn.html">#cdn</a> <a class="tag" href="tags/キャッシュ.html">#キャッシュ</a> <a class="tag" href="tags/web.html">#web</a></p>

cargo run -- ../notes/src ecdsa-p256 | grep '素数'
# <p>素数 \(p\) を法とする次の曲線上の点を使う。</p>     ← \( が残る
```

検証時の結果（step3 マージ時点の master との比較。全 24 ノート）:

- 各ノートで変わるのは、末尾のタグの行だけ（1行）。
- `ecdsa-p256` は、それに加えて `\(...\)` を含む 12 行で `\` が残るようになった。
- `rust-proc-macro` の `#[proc_macro]` や `#name`（コード内）は変わらない。
- 見つかったタグは 35 種類（`#salesforce` `#rust` `#キャッシュ` `#画像配信` など）。誤認識はなし。

---

## 手順6: clippy / fmt / コミット / PR

```sh
cargo fmt
cargo clippy --all-targets -- -D warnings   # 警告なし
cargo test                                  # 全件成功

cd ..
git add engine/src/lib.rs engine/src/markdown.rs engine/src/math.rs engine/src/tag.rs engine/src/wikilink.rs describe/step4-tag.md
git commit -m "engine: step4 #tag をタグページへのリンクに変換し、数式を不透明にする"
git push -u origin engine/step4-tag
gh pr create --base master --title "engine: step4 #tag をタグページへのリンクに変換し、数式を不透明にする"
```

---

## この step で決めなかったこと（後の step へ）

| 論点 | いまの挙動 | 決める step |
|---|---|---|
| タグページの生成 | `tags/<tag>.html` へのリンクを張るだけ（ページはまだない） | step5（`site.rs`） |
| タグの重複 | 同じタグを2回書けば2回記録する | step5（タグ集計） |
| タグページからノートへのリンク | `tags/` の中なので `../slug.html` になる | step6（テンプレート） |
| 日本語タグの URL | href は生のまま。serve ではブラウザがパーセントエンコードして送ってくる | step7（serve でデコードする） |
| `\#tag`（エスケープ） | タグになる（結合後の Text からはエスケープが分からない）。今のノートでは使っていない | 必要になったら |
| `/#frag`（スラッシュの直後の `#`） | タグになる。URL 自動リンク（step8）でリンクになれば、リンクの中なので変換されない | step8 |
| 存在しない wikilink のラベル内のタグ | `<span>` の中なので変換する（HTML としては正しい） | ― |
| 数式の描画 | 書いたとおりの文字列を `InlineHtml` で出すだけ | step8（KaTeX） |
| 要素をまたぐ `$$` | 数式とみなさず、普通の Text のまま | step8 で必要なら |

## 次の step

step5: サイト索引・バックリンク・タグページ（`site.rs`）。全ノートの `Rendered::links` を逆向きにたどってバックリンクを作り、`Rendered::tags` を集計してタグ → ノート一覧を作る。`main.rs` にある slug → タイトルの表を `site.rs` に移す。
