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
    fn collect_backlinks() {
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
    fn collect_tags() {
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
