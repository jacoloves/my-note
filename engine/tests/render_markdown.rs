//! 統合テスト: ファイルから読んだノートの本文を HTML にする（pass1 → pass2）。

use std::collections::HashMap;
use std::path::PathBuf;

use my_note_engine::markdown::render_markdown;
use my_note_engine::note::{load_note, load_notes};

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
    let titles: HashMap<String, String> = notes
        .iter()
        .map(|note| (note.slug.clone(), note.title.clone()))
        .collect();

    let rendered = render_markdown("[[beta]] と [[gamma]]\n", &titles);

    assert_eq!(
        rendered.html,
        "<p><a href=\"beta.html\">ベータ</a> と <span class=\"wikilink-broken\">gamma</span></p>\n"
    );
    assert_eq!(rendered.links, ["beta"]);
    assert_eq!(rendered.broken_links, ["gamma"]);
}
