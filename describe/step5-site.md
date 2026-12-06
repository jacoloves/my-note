# step5: サイト索引・バックリンク・タグ集計（site.rs）

設計全体は [step0-design.md](step0-design.md) を参照。前提は [step4-tag.md](step4-tag.md) まで完了し、master にマージ済みであること。

## この step のゴール

- 全ノートを HTML にし（pass2）、その結果を集計する `Site` を `site.rs` に作る
  - slug → ページの索引（`Site::page`）
  - バックリンク: リンク先 → リンク元の一覧（`Site::backlinks_of`）。重複なし・自己リンクなし・slug 順
  - タグ: タグ名 → ノートの一覧（`Site::tags`）。タグ名順・重複なし・slug 順
  - 存在しないリンク: どのノートに書かれていたか付きで一覧にする（`Site::broken_links`）
- `main.rs` にあった slug → タイトルの表を `site::titles` に移す
- CLI: `cargo run -- <dir> <slug>` で、HTML の後ろにバックリンクとタグを表示する
- HTML ファイルの書き出し・タグページの HTML は step6（`render.rs`）。この step はデータを作るところまで
- 完了時: `cargo run -- ../notes/src salesforce-jwt-bearer-flow` の末尾に「🔗 リンクされているノート」が5件並ぶ

```mermaid
flowchart LR
  N["Vec&lt;Note&gt;<br/>(load_notes)"] --> S["Site::build"]
  S --> T["titles()<br/>slug → タイトル"]
  T --> R["render_markdown<br/>（ノートごと）"]
  R --> P["pages: Vec&lt;Page&gt;<br/>Note + Rendered"]
  P --> I["index<br/>slug → 添字"]
  P --> B["collect_backlinks<br/>links を逆向きに"]
  P --> G["collect_tags<br/>tags を集計"]
  P --> X["collect_broken_links"]
  B --> SITE["Site"]
  G --> SITE
  X --> SITE
  I --> SITE
  P --> SITE
```

## 予備知識: 実ノートで分かったこと（28件の時点）

| 観察 | 数 | 影響 |
|---|---|---|
| 同じノートへのリンクを1ノート内で2回以上書いている | 10ノート以上（例: `salesforce-auth-moc.md` は4種類を重複リンク） | **重複を除かないと、バックリンクに同じノートが何度も並ぶ** |
| 自分自身へのリンク | 0件 | 今は起きないが、ハブノートで書く可能性はある → 除外しておく |
| タグの種類 | 38種類 | タグ一覧ページは名前順に並べたい → `BTreeMap` |
| 存在しないノートへのリンク | 0件 | 警告の仕組みは統合テストのフィクスチャで確かめる |

## この step で決めたこと

| 論点 | 決定 | 理由 |
|---|---|---|
| API の形 | **案A: `Site` 構造体1つ。`Site::build(notes)` が pass2 と集計をまとめて行う** | step6 の `render.rs` は `&Site` を受け取るだけで済む。「どの順で何を呼ぶか」の知識が `site.rs` に閉じる。I/O なしでテストできる |
| 不採用: 案B（自由関数の集まり） | ― | 呼び出し順の知識が `main.rs`・`render.rs` に散らばる |
| 不採用: 案C（案A＋集計を `Rendered` に依存しない小関数に分ける） | ― | テストは細かくなるが、今の規模では `Site::build` 経由のテストで十分 |
| `titles` の置き場所 | **`site::titles(&[Note])`（自由関数）** | `Site` を作る前に使う（`self` が要らない）ので関連関数にしない。統合テスト `render_markdown.rs` からも使う |
| バックリンクの重複 | **同じリンク元は1件にする** | 上の実ノートの観察 |
| 自己リンク | **バックリンクに含めない** | 自分のページに自分が「リンクされているノート」として出るのは無意味 |
| 並び順 | **slug 順**（バックリンク・タグごとのノート一覧とも） | `load_notes` の順と同じで決定的。テストしやすい。タイトル順は日本語の並びが直感とずれる、`updated` 順は `None` の扱いが要る |
| バックリンクの表の型 | **`HashMap<String, Vec<String>>`**（slug で引くだけ） | 順に取り出す必要がない。値の `Vec` は slug 順 |
| タグの表の型 | **`BTreeMap<String, Vec<String>>`** | タグ一覧ページ（step6）でタグ名順に並べるため。キーを順に取り出せる |
| リンクされていないノート | **表にキーを持たない。`backlinks_of` が空スライスを返す** | 呼び出し側で `Option` を剥がさずに済む |
| 存在しないリンク | **エラーにせず `broken_links` に集める。同じノート内の重複は除く** | 書きかけのノートでビルドを止めない（step3 と同じ方針）。警告の表示は `main.rs` が決める |
| `Rendered` の `links`/`tags` | **重複を含んだまま変えない**。重複除去は `Page::links()`/`Page::tags()` で行う | step3/4 のテストと責務（「見つかった順にすべて」）を変えない |
| 重複除去のやり方 | **`HashSet::insert` の戻り値で「初出」だけ残す**（出現順を保つ） | `sort` + `dedup` だと出現順が失われる。件数が少ないので `HashSet` で十分 |
| 渡された `notes` の順序 | **`build` の中で slug 順に並べ直す** | テストや将来の呼び出し元で順不同に渡されても結果が変わらない |
| slug からページを引く | **`index: HashMap<String, usize>`（slug → `pages` の添字）。private** | step2 で「step5 で索引を作る」とした宿題。`pages` を `Vec` のまま持てるので、slug 順の列挙と高速な検索を両立できる |
| CLI の警告 | **全ノート分の存在しないリンクを毎回警告する** | step5 からは表示するノート以外も HTML にするため |

### 案の比較

| 観点 | 案A: Site 構造体 | 案B: 自由関数 | 案C: A＋小関数 |
|---|---|---|---|
| 呼び出し側の簡単さ | `Site::build(notes)` の1行 | 3〜4個の関数を正しい順に呼ぶ | 案Aと同じ |
| 知識の集約 | `site.rs` に閉じる | `main.rs`・`render.rs` に散る | `site.rs` に閉じる |
| テストの粒度 | `Site::build` 経由（ノートを文字列で作る） | 関数ごと | 最も細かい |
| コード量 | 中 | 小 | 大 |
| step6（render.rs）との相性 | `&Site` を渡すだけ | 引数が増える | 案Aと同じ |

## 進め方（TDD）

| 手順 | 内容 | 期待する結果 |
|---|---|---|
| 0 | ブランチの確認 | `engine/step5-site` にいる |
| 1 | `lib.rs` に `site` モジュールを登録 | ― |
| 2 | **Red**: `site.rs`（集計関数は空を返す版）とテスト、統合テスト `build_site.rs` とフィクスチャを書く | `cargo test --lib` で 10 件失敗、`--test build_site` で 3 件失敗 |
| 3 | **Green**: `unique` と3つの `collect_*` を実装する | lib 90 件・統合テスト全件成功 |
| 4 | `tests/render_markdown.rs` で `site::titles` を使う | 全件成功 |
| 5 | `main.rs` を `Site` を使う形に書き換える | ― |
| 6 | 実ノートで確認 | HTML は step4 と同一。末尾にバックリンクとタグ |
| 7 | clippy / fmt / コミット / PR | 警告なし |

---

## 手順0: ブランチの確認

`engine/step5-site` は作成済み（step4 をマージした master から切ってある）。

```sh
cd ~/ghq/github.com/jacoloves/my-note
git switch engine/step5-site
git status -sb    # ## engine/step5-site と表示されること
```

---

## 手順1: lib.rs にモジュールを登録する

### `engine/src/lib.rs`（`pub mod site;` を追加）

```rust
//! my-note のレンダリングエンジン（ライブラリ部分）。
//!
//! main.rs（CLI）はこのライブラリを呼ぶだけの薄い層にし、
//! ロジックはすべてここに置いてテストしやすくする。

pub mod error;
pub mod markdown;
pub mod math;
pub mod note;
pub mod site;
pub mod tag;
pub mod wikilink;
```

- `pub mod site;` で `src/site.rs` をモジュールとして読み込む。`pub` なので `main.rs` や `tests/` から `my_note_engine::site::Site` として使える。
- 並びはアルファベット順（`note` の次）。

---

## 手順2（Red）: 空を返す実装とテストを書く

`Site::build` の「全ノートを HTML にする」部分（配管）は先に書き、集計する4つの関数だけを空を返す版にする。
こうすると、配管のテスト（ページの並び・slug で引く・wikilink の解決）は通り、集計のテストだけが落ちる。

### `engine/src/site.rs`（新規作成 — Red 版）

```rust
//! サイト全体の索引を作る（pass2 の集計）。
//!
//! 全ノートを HTML にし（`markdown.rs`）、その結果を集計して次のものを作る:
//! - slug → ページの索引（ノートを slug で引く）
//! - バックリンク: リンク先 slug → リンク元 slug の一覧（「🔗 リンクされているノート」）
//! - タグ: タグ名 → そのタグを持つノートの slug の一覧（タグページ）
//! - 存在しないノートへのリンクの一覧（警告の表示に使う）
//!
//! I/O を含まない。ファイルの読み込みは `note.rs`、HTML ファイルの書き出しは step6 の `render.rs` が行う。

use std::collections::{BTreeMap, HashMap};

use crate::markdown::{Rendered, render_markdown};
use crate::note::Note;

/// ノート1件と、それを HTML にした結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// 読み込んだノート（pass1 の結果）。
    pub note: Note,
    /// 本文を HTML にした結果（pass2 の結果）。
    pub rendered: Rendered,
}

impl Page {
    /// このノートからリンクしているノートの slug（重複を除く。最初に出てきた順）。
    pub fn links(&self) -> Vec<&str> {
        unique(&self.rendered.links)
    }

    /// このノートのタグ（正規化した名前。重複を除く。最初に出てきた順）。
    pub fn tags(&self) -> Vec<&str> {
        unique(&self.rendered.tags)
    }
}

/// 存在しないノートへのリンク1件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrokenLink {
    /// リンクを書いたノートの slug。
    pub from: String,
    /// `[[...]]` に書かれたリンク先（存在しない slug）。
    pub target: String,
}

/// サイト全体（全ノートと、その集計結果）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Site {
    /// 全ページ（slug 順）。
    pub pages: Vec<Page>,
    /// リンク先 slug → リンク元 slug の一覧（slug 順・重複なし・自分自身を除く）。
    /// リンクされていないノートはキーを持たない（`backlinks_of` を使うと空で返る）。
    pub backlinks: HashMap<String, Vec<String>>,
    /// タグ名 → そのタグを持つノートの slug の一覧（slug 順・重複なし）。
    /// BTreeMap なので、タグ名の順に取り出せる（タグ一覧ページで使う）。
    pub tags: BTreeMap<String, Vec<String>>,
    /// 存在しないノートへのリンク（ノートの slug 順 → 出現順。同じノート内の重複は除く）。
    pub broken_links: Vec<BrokenLink>,
    /// slug → `pages` の添字。`page` で slug からページを引くのに使う。
    index: HashMap<String, usize>,
}

impl Site {
    /// 全ノートを HTML にし、バックリンク・タグ・存在しないリンクを集計する。
    ///
    /// `notes` の順序は問わない（中で slug 順に並べ直す）。
    /// 存在しないリンクはエラーにせず `broken_links` に集める（警告を出すかは呼び出し側が決める）。
    pub fn build(mut notes: Vec<Note>) -> Site {
        // load_notes は slug 順で返すが、テストなどで順不同に渡されても結果が変わらないようにする。
        notes.sort_by(|a, b| a.slug.cmp(&b.slug));

        // wikilink の解決には全ノートのタイトルが要るので、HTML にする前に表を作る。
        let titles = titles(&notes);

        let pages: Vec<Page> = notes
            .into_iter()
            .map(|note| {
                let rendered = render_markdown(&note.body, &titles);
                Page { note, rendered }
            })
            .collect();

        let index = pages
            .iter()
            .enumerate()
            .map(|(i, page)| (page.note.slug.clone(), i))
            .collect();

        Site {
            backlinks: collect_backlinks(&pages),
            tags: collect_tags(&pages),
            broken_links: collect_broken_links(&pages),
            pages,
            index,
        }
    }

    /// slug でページを引く。存在しなければ None。
    pub fn page(&self, slug: &str) -> Option<&Page> {
        self.index.get(slug).map(|&i| &self.pages[i])
    }

    /// `slug` のノートにリンクしているノートの slug 一覧（slug 順）。なければ空。
    pub fn backlinks_of(&self, slug: &str) -> &[String] {
        self.backlinks.get(slug).map_or(&[], Vec::as_slice)
    }
}

/// 全ノートの slug → タイトルの表。wikilink の解決（存在確認と表示テキスト）に使う。
pub fn titles(notes: &[Note]) -> HashMap<String, String> {
    notes
        .iter()
        .map(|note| (note.slug.clone(), note.title.clone()))
        .collect()
}

/// 重複を除き、最初に出てきた順に並べた一覧を返す。
fn unique(_items: &[String]) -> Vec<&str> {
    // Red: 手順3で実装する。
    Vec::new()
}

/// 全ページの links を逆向きにたどり、リンク先 → リンク元の表を作る。
///
/// `pages` は slug 順なので、リンク元を順に push すれば一覧も slug 順になる。
/// 1ページの中のリンクは `Page::links` で重複を除いてあるので、同じリンク元が2回入ることはない。
fn collect_backlinks(_pages: &[Page]) -> HashMap<String, Vec<String>> {
    // Red: 手順3で実装する。
    HashMap::new()
}

/// 全ページの tags を集計し、タグ名 → ノートの slug の表を作る。
///
/// `collect_backlinks` と同じく、slug 順のページを順に push するので一覧は slug 順になる。
fn collect_tags(_pages: &[Page]) -> BTreeMap<String, Vec<String>> {
    // Red: 手順3で実装する。
    BTreeMap::new()
}

/// 全ページの broken_links を、どのノートに書かれていたか付きで1つの一覧にする。
fn collect_broken_links(_pages: &[Page]) -> Vec<BrokenLink> {
    // Red: 手順3で実装する。
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::note::parse_note;

    /// テスト用のノートを作る。本文はタイトル行（`# <slug>`）＋ `body`。
    fn note(slug: &str, body: &str) -> Note {
        parse_note(slug, &format!("# {slug}\n\n{body}\n")).unwrap()
    }

    /// テスト用の Site を作る。
    fn site(notes: Vec<Note>) -> Site {
        Site::build(notes)
    }

    // ---- 索引 ----

    /// slug → タイトルの表を作れる
    #[test]
    fn titles_maps_slug_to_title() {
        let notes = vec![note("a", ""), note("b", "")];

        let titles = titles(&notes);

        assert_eq!(titles.len(), 2);
        assert_eq!(titles["a"], "a");
    }

    /// 渡した順序によらず、ページは slug 順に並ぶ
    #[test]
    fn sorts_pages_by_slug() {
        let site = site(vec![note("c", ""), note("a", ""), note("b", "")]);

        let slugs: Vec<&str> = site.pages.iter().map(|p| p.note.slug.as_str()).collect();
        assert_eq!(slugs, ["a", "b", "c"]);
    }

    /// slug でページを引ける。存在しなければ None
    #[test]
    fn finds_page_by_slug() {
        let site = site(vec![note("a", ""), note("b", "")]);

        assert_eq!(site.page("b").map(|p| p.note.slug.as_str()), Some("b"));
        assert!(site.page("zzz").is_none());
    }

    /// 他のノートのタイトルを使って wikilink を解決している
    #[test]
    fn renders_wikilinks_with_titles_of_all_notes() {
        let site = site(vec![note("a", "[[b]]"), note("b", "")]);

        let html = &site.page("a").unwrap().rendered.html;
        assert!(html.contains("<a href=\"b.html\">b</a>"), "{html}");
    }

    // ---- バックリンク ----

    /// リンク先から見て、リンク元の一覧が引ける
    #[test]
    fn collects_backlinks() {
        let site = site(vec![note("a", "[[c]]"), note("b", "[[c]]"), note("c", "")]);

        assert_eq!(site.backlinks_of("c"), ["a", "b"]);
    }

    /// どこからもリンクされていないノートは空
    #[test]
    fn backlinks_of_unlinked_note_is_empty() {
        let site = site(vec![note("a", "")]);

        assert!(site.backlinks_of("a").is_empty());
        // 存在しない slug でも panic しない。
        assert!(site.backlinks_of("zzz").is_empty());
    }

    /// 同じノートから同じ先へ2回リンクしても、バックリンクは1件
    #[test]
    fn dedups_backlinks_from_same_note() {
        let site = site(vec![note("a", "[[b]] と [[b|もう一度]]"), note("b", "")]);

        assert_eq!(site.backlinks_of("b"), ["a"]);
    }

    /// 自分自身へのリンクはバックリンクに含めない
    #[test]
    fn excludes_self_links_from_backlinks() {
        let site = site(vec![note("a", "[[a]] と [[b]]"), note("b", "[[a]]")]);

        assert_eq!(site.backlinks_of("a"), ["b"]);
    }

    /// 渡した順序によらず、バックリンクは slug 順
    #[test]
    fn backlinks_are_in_slug_order() {
        let site = site(vec![note("z", "[[t]]"), note("m", "[[t]]"), note("t", "")]);

        assert_eq!(site.backlinks_of("t"), ["m", "z"]);
    }

    /// 存在しないノートへのリンクは、バックリンクの表に入らない
    #[test]
    fn broken_links_are_not_backlinks() {
        let site = site(vec![note("a", "[[ghost]]")]);

        assert!(site.backlinks.is_empty());
    }

    // ---- タグ ----

    /// タグ → ノートの一覧が引ける
    #[test]
    fn collects_tags() {
        let site = site(vec![note("a", "#rust #cli"), note("b", "#rust")]);

        assert_eq!(site.tags["rust"], ["a", "b"]);
        assert_eq!(site.tags["cli"], ["a"]);
    }

    /// タグ名の順に取り出せる（BTreeMap）
    #[test]
    fn tags_are_in_name_order() {
        let site = site(vec![note("a", "#web #ai #cdn")]);

        let names: Vec<&str> = site.tags.keys().map(String::as_str).collect();
        assert_eq!(names, ["ai", "cdn", "web"]);
    }

    /// 同じノートで同じタグを2回書いても1件。表記ゆれ（`#AI` と `#ai`）も1つにまとまる
    #[test]
    fn dedups_tags_in_same_note() {
        let site = site(vec![note("a", "#ai と #AI")]);

        assert_eq!(site.tags["ai"], ["a"]);
        assert_eq!(site.page("a").unwrap().tags(), ["ai"]);
    }

    /// コードの中の `#tag` は集計されない（tag.rs の変換結果をそのまま使っている）
    #[test]
    fn ignores_tags_in_code() {
        let site = site(vec![note("a", "`#code` #real")]);

        let names: Vec<&str> = site.tags.keys().map(String::as_str).collect();
        assert_eq!(names, ["real"]);
    }

    // ---- 存在しないリンク ----

    /// 存在しないリンクを、書いたノート付きで集める（同じノート内の重複は除く）
    #[test]
    fn collects_broken_links_with_source_note() {
        let site = site(vec![
            note("a", "[[ghost]] [[ghost]] [[b]]"),
            note("b", "[[phantom]]"),
        ]);

        assert_eq!(
            site.broken_links,
            [
                BrokenLink {
                    from: "a".to_string(),
                    target: "ghost".to_string(),
                },
                BrokenLink {
                    from: "b".to_string(),
                    target: "phantom".to_string(),
                },
            ]
        );
    }

    // ---- Page のメソッド ----

    /// ページのリンク先は重複を除き、最初に出てきた順
    #[test]
    fn page_links_are_unique_in_first_appearance_order() {
        let site = site(vec![
            note("a", "[[c]] [[b]] [[c]]"),
            note("b", ""),
            note("c", ""),
        ]);

        assert_eq!(site.page("a").unwrap().links(), ["c", "b"]);
    }
}
```

#### 構造の解説

- **`Page`**: `Note`（pass1）と `Rendered`（pass2）の組。step6 のテンプレートは1ページを描くのにこの両方を使う（タイトル・日付は `Note`、本文は `Rendered`）。
  - `Page::links()` / `Page::tags()`: `Rendered` の一覧から重複を除いたもの。戻り値の `Vec<&str>` は `self.rendered` の中の文字列を**借用**している（コピーしない）。省略されたライフタイムは「`&self` と同じだけ生きる」。
- **`BrokenLink`**: 「どのノートに」「どのリンク先を」書いたかの組。step3 の `broken_links` はノート単位だったが、サイト全体で1つの一覧にするので `from` が要る。
- **`Site` のフィールド**
  - `pages` / `backlinks` / `tags` / `broken_links` は `pub`（`render.rs` や `main.rs` が読む）。
  - `index` は **private**。`pages` と食い違うと壊れるので、外から書き換えられないようにする。外からは `page()` で引く。
  - private なフィールドがあるので、`Site { ... }` の構造体リテラルは `site.rs` の外では書けない。**外から `Site` を作る方法は `Site::build` だけ**になる（索引と集計が必ず揃う）。
- **`Site::build(mut notes: Vec<Note>)`**
  - `Vec<Note>` を**所有権ごと受け取る**（`&[Note]` ではない）。`Page` の中に `Note` をそのまま移せるので、`clone` が要らない。`main.rs` は `load_notes` の結果をもう使わないので、渡してしまってよい。
  - `mut` は `sort_by` で並べ替えるため（引数のパターンで `mut` を付けられる。`rust-function-argument-patterns` ノート参照）。
  - `titles(&notes)` を**先に**作る理由: `[[...]]` の解決には全ノートのタイトルが要る。ノートを1件ずつ HTML にするより前に、全件分の表がなければならない（step0 の「pass1 で全ノートを先に読む」）。
  - `notes.into_iter().map(|note| { ... Page { note, rendered } })`: `into_iter` で `Note` を1件ずつ**ムーブ**で取り出し、`Page` に移す。`&note.body` を借用して HTML を作ってから、`note` 自体を `Page` にムーブする（借用は `render_markdown` の呼び出しで終わっているのでムーブできる）。
  - `index`: `enumerate()` で (添字, ページ) を取り出し、`(slug, 添字)` の組を `collect` で `HashMap` にする。`collect` は代入先の型（フィールドの型 `HashMap<String, usize>`）から作るコレクションを推論する。
  - 構造体リテラルの**フィールドの順序**: `backlinks`〜`broken_links` を `pages` より**先に**書いている。`collect_*(&pages)` は `pages` を借用し、`pages,`（省略記法 = `pages: pages`）は `pages` をムーブする。Rust は構造体リテラルのフィールドを**書いた順に評価する**ので、`pages,` を先に書くとムーブ後の借用になりコンパイルエラーになる。
- **`page(&self, slug)`**: `self.index.get(slug)` は `Option<&usize>`。`.map(|&i| &self.pages[i])` の `|&i|` はクロージャ引数のパターンで `&usize` を剥がして `usize` を取り出す。
  - `index.get(slug)` に `&str` を渡せるのは、`String: Borrow<str>` だから（`HashMap<String, _>` を `&str` で引ける）。
- **`backlinks_of(&self, slug) -> &[String]`**: `self.backlinks.get(slug)` は `Option<&Vec<String>>`。`map_or(&[], Vec::as_slice)` で、なければ空スライス `&[]`、あれば `&Vec<String>` → `&[String]` に変換する。
- **`titles(notes: &[Note])`**: step3 で `main.rs` に書いていたものをここに移した。`&[Note]` で借用するのは、`Site::build` の中でこのあと `notes` をムーブで使うから。
- **Red の4関数**: 引数名の先頭の `_` は「使っていない引数」の印（未使用の警告を抑える）。手順3で `_` を外して実装する。
- `use std::collections::{BTreeMap, HashMap};`: Red 版では `HashSet` はまだ使わないので書かない（書くと未使用 import の警告になる）。手順3で追加する。

#### テストの観点

| グループ | テスト | 確かめること | Red で |
|---|---|---|---|
| 索引 | `titles_maps_slug_to_title` | slug → タイトル | 成功 |
| | `sorts_pages_by_slug` | 渡す順によらず slug 順 | 成功 |
| | `finds_page_by_slug` | `page` で引ける／なければ `None` | 成功 |
| | `renders_wikilinks_with_titles_of_all_notes` | 他のノートのタイトルで wikilink を解決 | 成功 |
| バックリンク | `collects_backlinks` | リンク先 → リンク元 | **失敗** |
| | `backlinks_of_unlinked_note_is_empty` | リンクされていない／存在しない slug は空 | 成功 |
| | `dedups_backlinks_from_same_note` | 同じノートからの2回のリンクは1件 | **失敗** |
| | `excludes_self_links_from_backlinks` | 自己リンクを除く | **失敗** |
| | `backlinks_are_in_slug_order` | 渡す順によらず slug 順 | **失敗** |
| | `broken_links_are_not_backlinks` | 存在しない先は表に入らない | 成功 |
| タグ | `collects_tags` | タグ → ノート | **失敗** |
| | `tags_are_in_name_order` | タグ名順 | **失敗** |
| | `dedups_tags_in_same_note` | 重複・表記ゆれ（`#AI`/`#ai`）を1件に | **失敗** |
| | `ignores_tags_in_code` | コードの中は集計しない | **失敗** |
| 存在しないリンク | `collects_broken_links_with_source_note` | 書いたノート付き・ノート内重複なし | **失敗** |
| Page | `page_links_are_unique_in_first_appearance_order` | 重複除去しつつ出現順を保つ | **失敗** |

- テスト用のノートは `parse_note` で文字列から作る（`note("a", "[[b]]")`）。ファイルを用意しなくてよいのは、step1 で I/O と解析を分けておいたおかげ。
- `note` 関数はタイトルを slug と同じにする（`# a`）。wikilink のテストで表示テキストが予想しやすい。
- `#web #ai #cdn` のように本文の行頭に `#` を書いても、`#` の直後に空白がないので Markdown の見出しにはならない。

### `engine/tests/fixtures/site/`（新規作成 — 統合テスト用のノート3件）

`tests/fixtures/notes/`（step1 から使っている）とは別のディレクトリにする。`notes/` の件数・内容を前提にした `load_notes.rs` のテストを壊さないため。

`engine/tests/fixtures/site/hub.md`

```markdown
---
created: 2026-12-06
updated: 2026-12-06
---
# ハブ

[[leaf-a]] と [[leaf-b]] を束ねる。[[leaf-a|もう一度]]

#moc
```

`engine/tests/fixtures/site/leaf-a.md`

```markdown
# 葉A

[[hub]] から来た。[[missing]] はまだない。

#rust #moc
```

`engine/tests/fixtures/site/leaf-b.md`

```markdown
# 葉B

`[[hub]]` はコードなのでリンクにならない。

#rust
```

- `hub.md`: `leaf-a` に2回リンク（重複除去の確認）。frontmatter あり。
- `leaf-a.md`: 存在しない `missing` へのリンク（警告の確認）。frontmatter なし。
- `leaf-b.md`: コードの中にだけ `[[hub]]` を書く（バックリンクにならないことの確認）。

### `engine/tests/build_site.rs`（新規作成）

```rust
//! 統合テスト: ディレクトリから読んだ全ノートでサイトの索引を作る（pass1 → pass2 → 集計）。
//!
//! テスト用のノートは tests/fixtures/site/ に置いてある:
//! - hub.md    … leaf-a（2回）と leaf-b にリンク。#moc
//! - leaf-a.md … hub と、存在しない missing にリンク。#rust #moc
//! - leaf-b.md … コードの中にだけ [[hub]] を書く。#rust

use std::path::PathBuf;

use my_note_engine::note::load_notes;
use my_note_engine::site::{BrokenLink, Site};

/// tests/fixtures/site/ から Site を作る。
fn build() -> Site {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/site");
    Site::build(load_notes(&dir).unwrap())
}

/// ファイルから読んだノートでバックリンクを集計できる
#[test]
fn builds_backlinks_from_files() {
    let site = build();

    assert_eq!(site.backlinks_of("hub"), ["leaf-a"]);
    assert_eq!(site.backlinks_of("leaf-a"), ["hub"]);
    assert_eq!(site.backlinks_of("leaf-b"), ["hub"]);
}

/// ファイルから読んだノートでタグを集計できる
#[test]
fn builds_tag_index_from_files() {
    let site = build();

    let names: Vec<&str> = site.tags.keys().map(String::as_str).collect();
    assert_eq!(names, ["moc", "rust"]);
    assert_eq!(site.tags["moc"], ["hub", "leaf-a"]);
    assert_eq!(site.tags["rust"], ["leaf-a", "leaf-b"]);
}

/// 存在しないリンクを、書いたノート付きで集める
#[test]
fn collects_broken_links_from_files() {
    let site = build();

    assert_eq!(
        site.broken_links,
        [BrokenLink {
            from: "leaf-a".to_string(),
            target: "missing".to_string(),
        }]
    );
}
```

- `use my_note_engine::site::{BrokenLink, Site};`: 統合テストはクレートの**外**からライブラリを使う。`pub` なものしか見えないので、`Site` の `index` には触れられない（触れる必要もない）。

### 実行（Red の確認）

```sh
cd engine
cargo test --lib
# test result: FAILED. 80 passed; 10 failed; ...
cargo test --test build_site
# test result: FAILED. 0 passed; 3 failed; ...
```

#### Red で失敗する 10 件（lib）

```
site::tests::backlinks_are_in_slug_order
site::tests::collects_backlinks
site::tests::collects_broken_links_with_source_note
site::tests::collects_tags
site::tests::dedups_backlinks_from_same_note
site::tests::dedups_tags_in_same_note
site::tests::excludes_self_links_from_backlinks
site::tests::ignores_tags_in_code
site::tests::page_links_are_unique_in_first_appearance_order
site::tests::tags_are_in_name_order
```

---

## 手順3（Green）: 重複除去と3つの集計を実装する

### `engine/src/site.rs`（Green 版。テスト部分 `#[cfg(test)] mod tests` 以下は Red 版のまま）

```rust
//! サイト全体の索引を作る（pass2 の集計）。
//!
//! 全ノートを HTML にし（`markdown.rs`）、その結果を集計して次のものを作る:
//! - slug → ページの索引（ノートを slug で引く）
//! - バックリンク: リンク先 slug → リンク元 slug の一覧（「🔗 リンクされているノート」）
//! - タグ: タグ名 → そのタグを持つノートの slug の一覧（タグページ）
//! - 存在しないノートへのリンクの一覧（警告の表示に使う）
//!
//! I/O を含まない。ファイルの読み込みは `note.rs`、HTML ファイルの書き出しは step6 の `render.rs` が行う。

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::markdown::{Rendered, render_markdown};
use crate::note::Note;

/// ノート1件と、それを HTML にした結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// 読み込んだノート（pass1 の結果）。
    pub note: Note,
    /// 本文を HTML にした結果（pass2 の結果）。
    pub rendered: Rendered,
}

impl Page {
    /// このノートからリンクしているノートの slug（重複を除く。最初に出てきた順）。
    pub fn links(&self) -> Vec<&str> {
        unique(&self.rendered.links)
    }

    /// このノートのタグ（正規化した名前。重複を除く。最初に出てきた順）。
    pub fn tags(&self) -> Vec<&str> {
        unique(&self.rendered.tags)
    }
}

/// 存在しないノートへのリンク1件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrokenLink {
    /// リンクを書いたノートの slug。
    pub from: String,
    /// `[[...]]` に書かれたリンク先（存在しない slug）。
    pub target: String,
}

/// サイト全体（全ノートと、その集計結果）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Site {
    /// 全ページ（slug 順）。
    pub pages: Vec<Page>,
    /// リンク先 slug → リンク元 slug の一覧（slug 順・重複なし・自分自身を除く）。
    /// リンクされていないノートはキーを持たない（`backlinks_of` を使うと空で返る）。
    pub backlinks: HashMap<String, Vec<String>>,
    /// タグ名 → そのタグを持つノートの slug の一覧（slug 順・重複なし）。
    /// BTreeMap なので、タグ名の順に取り出せる（タグ一覧ページで使う）。
    pub tags: BTreeMap<String, Vec<String>>,
    /// 存在しないノートへのリンク（ノートの slug 順 → 出現順。同じノート内の重複は除く）。
    pub broken_links: Vec<BrokenLink>,
    /// slug → `pages` の添字。`page` で slug からページを引くのに使う。
    index: HashMap<String, usize>,
}

impl Site {
    /// 全ノートを HTML にし、バックリンク・タグ・存在しないリンクを集計する。
    ///
    /// `notes` の順序は問わない（中で slug 順に並べ直す）。
    /// 存在しないリンクはエラーにせず `broken_links` に集める（警告を出すかは呼び出し側が決める）。
    pub fn build(mut notes: Vec<Note>) -> Site {
        // load_notes は slug 順で返すが、テストなどで順不同に渡されても結果が変わらないようにする。
        notes.sort_by(|a, b| a.slug.cmp(&b.slug));

        // wikilink の解決には全ノートのタイトルが要るので、HTML にする前に表を作る。
        let titles = titles(&notes);

        let pages: Vec<Page> = notes
            .into_iter()
            .map(|note| {
                let rendered = render_markdown(&note.body, &titles);
                Page { note, rendered }
            })
            .collect();

        let index = pages
            .iter()
            .enumerate()
            .map(|(i, page)| (page.note.slug.clone(), i))
            .collect();

        Site {
            backlinks: collect_backlinks(&pages),
            tags: collect_tags(&pages),
            broken_links: collect_broken_links(&pages),
            pages,
            index,
        }
    }

    /// slug でページを引く。存在しなければ None。
    pub fn page(&self, slug: &str) -> Option<&Page> {
        self.index.get(slug).map(|&i| &self.pages[i])
    }

    /// `slug` のノートにリンクしているノートの slug 一覧（slug 順）。なければ空。
    pub fn backlinks_of(&self, slug: &str) -> &[String] {
        self.backlinks.get(slug).map_or(&[], Vec::as_slice)
    }
}

/// 全ノートの slug → タイトルの表。wikilink の解決（存在確認と表示テキスト）に使う。
pub fn titles(notes: &[Note]) -> HashMap<String, String> {
    notes
        .iter()
        .map(|note| (note.slug.clone(), note.title.clone()))
        .collect()
}

/// 重複を除き、最初に出てきた順に並べた一覧を返す。
fn unique(items: &[String]) -> Vec<&str> {
    let mut seen = HashSet::new();
    items
        .iter()
        .map(String::as_str)
        // insert は「新しく入ったら true」を返すので、2回目以降は捨てられる。
        .filter(|item| seen.insert(*item))
        .collect()
}

/// 全ページの links を逆向きにたどり、リンク先 → リンク元の表を作る。
///
/// `pages` は slug 順なので、リンク元を順に push すれば一覧も slug 順になる。
/// 1ページの中のリンクは `Page::links` で重複を除いてあるので、同じリンク元が2回入ることはない。
fn collect_backlinks(pages: &[Page]) -> HashMap<String, Vec<String>> {
    let mut backlinks: HashMap<String, Vec<String>> = HashMap::new();
    for page in pages {
        let from = &page.note.slug;
        for target in page.links() {
            // 自分自身へのリンクはバックリンクとして意味がないので数えない。
            if target == from {
                continue;
            }
            backlinks
                .entry(target.to_string())
                .or_default()
                .push(from.clone());
        }
    }
    backlinks
}

/// 全ページの tags を集計し、タグ名 → ノートの slug の表を作る。
///
/// `collect_backlinks` と同じく、slug 順のページを順に push するので一覧は slug 順になる。
fn collect_tags(pages: &[Page]) -> BTreeMap<String, Vec<String>> {
    let mut tags: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for page in pages {
        for tag in page.tags() {
            tags.entry(tag.to_string())
                .or_default()
                .push(page.note.slug.clone());
        }
    }
    tags
}

/// 全ページの broken_links を、どのノートに書かれていたか付きで1つの一覧にする。
fn collect_broken_links(pages: &[Page]) -> Vec<BrokenLink> {
    pages
        .iter()
        .flat_map(|page| {
            unique(&page.rendered.broken_links)
                .into_iter()
                .map(|target| BrokenLink {
                    from: page.note.slug.clone(),
                    target: target.to_string(),
                })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    // （Red 版のまま）
}
```

#### 解説（Red 版からの変更点）

- `use std::collections::{BTreeMap, HashMap, HashSet};`: `HashSet` を追加。
- **`unique`**
  - `seen.insert(item)` は「新しく入れたら `true`、既にあったら `false`」を返す。`filter` に渡すと、**初めて出てきたものだけ**が残る。`sort` + `dedup` と違い、出現順が保たれる。
  - `seen` は `HashSet<&str>`。要素は `items` の中の文字列を借用しているだけで、コピーしない。
  - `.filter(|item| seen.insert(*item))`: `filter` のクロージャは要素への参照（`&&str`）を受け取るので、`*item` で `&str` に戻して入れる。クロージャが `seen` を書き換えるので `FnMut` になる（`filter` は `FnMut` を受け取れる）。
- **`collect_backlinks`**
  - 外側のループは `pages`（slug 順）。リンク元を順に `push` するので、各リンク先の一覧は**ソートしなくても slug 順**になる。
  - 内側は `page.links()`（重複除去済み）なので、同じリンク元が2回入らない。
  - `target == from`: `&str` と `&String` の比較。標準ライブラリの「`A: PartialEq<B>` なら `&A == &B` も比べられる」という実装と、`str: PartialEq<String>` の実装があるので、そのまま比べられる。
  - `entry(key).or_default()`: キーがなければ空の `Vec` を入れてから、その `&mut Vec` を返す。「なければ作って追加」を1行で書く定番。
  - 存在しない先へのリンクは `Rendered::links` に入っていない（step3 で `broken_links` に分けてある）ので、ここでは考えなくてよい。
- **`collect_tags`**: `collect_backlinks` と同じ形。`BTreeMap` なのでキー（タグ名）は自動的に名前順に並ぶ。
- **`collect_broken_links`**
  - `flat_map`: 1ページから0件以上の `BrokenLink` を作り、全ページ分を1列につなげる。
  - 内側の `map(|target| BrokenLink { from: page.note.slug.clone(), .. })` は、`flat_map` の外へ返すイテレータの中で `page` を使う。`move` を付けなくてもコンパイルできるのは、Rust 2021 以降のクロージャが「変数 `page` そのもの」ではなく「使っているパス `page.note.slug`」だけを取り込むから。`page` は `&Page` なので、取り込まれるのは `pages` の中の `slug` への参照になり、ローカル変数 `page` より長く生きられる。

### 実行（Green の確認）

```sh
cargo test
# lib:          test result: ok. 90 passed; 0 failed; ...
# build_site:   test result: ok. 3 passed; 0 failed; ...
# load_notes / render_markdown も全件成功
```

---

## 手順4: 統合テストで `site::titles` を使う

step3 で `tests/render_markdown.rs` に直接書いていた「slug → タイトルの表」を、`site::titles` に置き換える。

### `engine/tests/render_markdown.rs`（全体）

```rust
//! 統合テスト: ファイルから読んだノートの本文を HTML にする（pass1 → pass2）。

use std::collections::HashMap;
use std::path::PathBuf;

use my_note_engine::markdown::render_markdown;
use my_note_engine::note::{load_note, load_notes};
use my_note_engine::site::titles;

/// テスト用ノートのディレクトリ。
fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/notes")
}

/// 読み込んだノートの本文（frontmatter を除く）を HTML にできる
#[test]
fn renders_body_of_loaded_note() {
    let note = load_note(&fixtures_dir().join("alpha.md")).unwrap();

    let html = render_markdown(&note.body, &HashMap::new()).html;

    // frontmatter（--- created: ... ---）は HTML に出てこない。
    assert_eq!(html, "<h1>アルファ</h1>\n<p>テスト用ノート。</p>\n");
}

/// 読み込んだノート一覧から作った slug → タイトルで、wikilink を解決できる
#[test]
fn resolves_wikilinks_with_titles_of_loaded_notes() {
    let notes = load_notes(&fixtures_dir()).unwrap();
    let titles = titles(&notes);

    let rendered = render_markdown("[[beta]] と [[gamma]]\n", &titles);

    assert_eq!(
        rendered.html,
        "<p><a href=\"beta.html\">ベータ</a> と <span class=\"wikilink-broken\">gamma</span></p>\n"
    );
    assert_eq!(rendered.links, ["beta"]);
    assert_eq!(rendered.broken_links, ["gamma"]);
}
```

- 変更は `use my_note_engine::site::titles;` の追加と、`let titles = titles(&notes);` の1行だけ。
- `use std::collections::HashMap;` は残す。1つ目のテストの `HashMap::new()`（空の表）で使っている。
- `let titles = titles(&notes);`: 左辺の変数 `titles` が右辺の関数 `titles` を**隠す**（shadowing）が、右辺は変数を作る前に評価されるので問題ない。

```sh
cargo test --test render_markdown
# test result: ok. 2 passed; ...
```

---

## 手順5: main.rs を Site を使う形に書き換える

### `engine/src/main.rs`（全体を書き換え）

```rust
//! my-note エンジンの CLI。
//!
//! step5 時点の使い方:
//! - `cargo run` / `cargo run -- <dir>`         … ノート一覧と、タグの種類数を表示
//! - `cargo run -- <dir> <slug>`                … そのノートの本文を HTML にして表示し、
//!   続けてバックリンク（🔗 リンクされているノート）とタグを表示
//!
//! どちらの場合も、存在しないノートへの `[[...]]` があれば全ノート分を標準エラー出力に警告する。
//! build / serve サブコマンドは後の step で追加する。

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use my_note_engine::note::load_notes;
use my_note_engine::site::{Page, Site};

fn main() -> ExitCode {
    // 先頭（プログラム名）を飛ばして、引数を順に取り出す。
    let mut args = std::env::args().skip(1);
    // 第1引数でノートのディレクトリを指定できる。省略時は engine/ から見た ../notes/src。
    let dir = args
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("../notes/src"));
    // 第2引数: HTML を表示したいノートの slug（省略可）。
    let slug = args.next();

    let notes = match load_notes(&dir) {
        Ok(notes) => notes,
        Err(err) => {
            // panic させず、詳細なメッセージを表示して終了コード 1 で終える。
            eprintln!("エラー: {err}");
            return ExitCode::FAILURE;
        }
    };

    // pass2: 全ノートを HTML にし、バックリンク・タグ・存在しないリンクを集計する。
    let site = Site::build(notes);

    // 存在しないノートへのリンクは警告にとどめる（終了コードは 0 のまま）。
    // step5 からは全ノートを HTML にするので、表示するノートに関係なく全件を警告する。
    warn_broken_links(&site, &dir);

    match slug {
        None => {
            print_index(&site);
            ExitCode::SUCCESS
        }
        Some(slug) => match site.page(&slug) {
            Some(page) => {
                print_page(&site, page);
                ExitCode::SUCCESS
            }
            None => {
                eprintln!(
                    "エラー: slug `{slug}` のノートが見つかりませんでした\n  原因: {} に {slug}.md がありません\n  対処: slug を省略して実行し、一覧から正しい slug を確認してください。",
                    dir.display()
                );
                ExitCode::FAILURE
            }
        },
    }
}

/// 存在しないノートへのリンクを、1件ずつ標準エラー出力に警告する。
fn warn_broken_links(site: &Site, dir: &Path) {
    for broken in &site.broken_links {
        eprintln!(
            "警告: {}.md の [[{}]] のリンク先が見つかりません\n  原因: {} に {}.md がありません\n  対処: slug の綴りを確認するか、{}.md を作成してください。",
            broken.from,
            broken.target,
            dir.display(),
            broken.target,
            broken.target
        );
    }
}

/// slug なし: ノート一覧（step1 と同じ形式）と、件数・タグの種類数を表示する。
fn print_index(site: &Site) {
    for page in &site.pages {
        let note = &page.note;
        println!(
            "{}\t{}\t(created: {}, updated: {})",
            note.slug,
            note.title,
            note.created.as_deref().unwrap_or("-"),
            note.updated.as_deref().unwrap_or("-"),
        );
    }
    println!(
        "{} 件のノート・{} 種類のタグを読み込みました",
        site.pages.len(),
        site.tags.len()
    );
}

/// slug あり: 本文の HTML と、バックリンク・タグを表示する。
fn print_page(site: &Site, page: &Page) {
    print!("{}", page.rendered.html);

    // HTML の後ろに、確認用のテキストとして続ける（step6 でテンプレートに置き換える）。
    println!("\n--- 🔗 リンクされているノート ---");
    for from in site.backlinks_of(&page.note.slug) {
        // バックリンクの slug は Site に存在するノートから集めたものなので、必ず引ける。
        let title = site.page(from).map_or("", |p| p.note.title.as_str());
        println!("{from}\t{title}");
    }

    println!("--- タグ ---");
    for tag in page.tags() {
        // そのタグを持つノートの件数も表示する（タグページに並ぶ件数）。
        let count = site.tags.get(tag).map_or(0, Vec::len);
        println!("#{tag}\t({count} 件)");
    }
}
```

#### 解説（step4 からの変更点）

- **`Site::build(notes)`**: `notes` をムーブで渡す。以降 `notes` は使えない（使う必要もない）。slug → タイトルの表は `Site::build` の中で作るので、`main.rs` から `HashMap` が消えた。
- **`warn_broken_links`**: step4 までは「表示するノートの」存在しないリンクだけを警告していた。step5 からは全ノートを HTML にするので、どのノートを表示するかに関係なく全件を警告する。メッセージの書式（何が・原因・対処）は step3 と同じ。
- **`match site.page(&slug)`**: step4 の `notes.iter().find(...)`（線形探索）を、`Site` の索引で引く形にした（step2 の宿題）。
- **`print_index`**: 一覧の形式は step1 から変えない。最後の行にタグの種類数を足した。
- **`print_page(site, page)`**: 引数で `&Page` を受け取る（呼び出し側で見つけたものを渡すので、もう一度引かなくてよい）。
  - バックリンクのタイトルは `site.page(from)` で引く。`map_or("", ...)` は「見つからなければ空文字」。バックリンクの slug は存在するノートから集めたので実際には必ず見つかるが、`unwrap` で panic させないようにしている。
  - タグの件数: `site.tags.get(tag)` は `Option<&Vec<String>>`。`map_or(0, Vec::len)` で件数にする。
  - `println!("\n--- 🔗 ...")` の先頭の `\n`: HTML の最後は改行で終わるので、空行を1つ挟んで見やすくする。この表示は step6 でテンプレートに置き換える確認用のもの。
- `use std::path::{Path, PathBuf};`: `warn_broken_links` が `&Path` を受け取るので `Path` を追加。`&PathBuf` ではなく `&Path` で受けるのは、`&String` ではなく `&str` で受けるのと同じ理由（どちらからでも渡せる）。

---

## 手順6: 実ノートで確認する

```sh
cargo run -- ../notes/src | tail -1
# 28 件のノート・38 種類のタグを読み込みました
#   （存在しないリンクがなければ、警告は出ない）

cargo run -- ../notes/src salesforce-jwt-bearer-flow | sed -n '/--- 🔗/,$p'
# --- 🔗 リンクされているノート ---
# dataloader-cli-oauth	DataLoader CLI の OAuth 化（SOAP API login() 廃止対応）
# ecdsa-p256	ECDSA P-256（楕円曲線P-256を使うデジタル署名）
# salesforce-auth-moc	Salesforce 連携認証 MOC
# salesforce-external-client-app	Salesforce の外部クライアントアプリケーション（External Client App）
# salesforce-oauth-username-password-flow	Salesforce の OAuth Username-Password フロー
# --- タグ ---
# #salesforce	(6 件)
# #oauth	(5 件)
# #jwt	(1 件)
```

- `salesforce-auth-moc.md` は `[[salesforce-jwt-bearer-flow]]` を複数回書いているが、バックリンクには1件だけ出る。
- 件数・タグの数はノートを書き足すと変わる（上は 2026-12-06 時点の 28 件）。
- HTML 部分は step4 と同じ（全28ノートで step4 の出力と一致することを確認済み）。

---

## 手順7: clippy / fmt / コミット / PR

```sh
cargo fmt
cargo clippy --all-targets -- -D warnings   # 警告なし
cargo test                                  # 全件成功

cd ..
git add engine/src/lib.rs engine/src/site.rs engine/src/main.rs \
        engine/tests/build_site.rs engine/tests/render_markdown.rs engine/tests/fixtures/site \
        describe/step5-site.md
git commit -m "engine: step5 サイト索引・バックリンク・タグ集計（site.rs）"
git push -u origin engine/step5-site
gh pr create --base master --title "engine: step5 サイト索引・バックリンク・タグ集計（site.rs）"
```

---

## この step で決めなかったこと（後の step へ）

| 論点 | いまの挙動 | 決める step |
|---|---|---|
| HTML ファイルの書き出し（`public/`） | まだしない。CLI で標準出力に表示するだけ | step6（`render.rs`） |
| タグページ・タグ一覧ページの HTML | `Site::tags` にデータがあるだけ | step6（テンプレート） |
| バックリンクの見た目 | CLI で slug とタイトルを表示するだけ | step6（テンプレート） |
| ノート一覧（index.html）の並び順 | slug 順 | step6 で必要なら `updated` 順を検討 |
| frontmatter がないノートの日付補完 | `None` のまま（step1 の宿題） | step6 で表示が必要になったら |
| 存在しないリンクの警告の重複 | 同じノート内は1件。別のノートからなら別々に警告する | ― |
| 変更のあったノートだけ再計算する | 毎回全件を作り直す（28件なら一瞬） | step7（serve）で遅ければ |

## 次の step

step6: minijinja テンプレート・CSS（`render.rs`）。`&Site` を受け取り、`public/<slug>.html`（本文＋バックリンク＋タグ）・`public/tags/<tag>.html`・`public/index.html` を書き出す。
