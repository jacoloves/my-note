//! 統合テスト: ファイルから読んだノートの本文を HTML にする（pass1 → pass2）。

use std::path::PathBuf;

use my_note_engine::markdown::render_markdown;
use my_note_engine::note::load_note;

/// 読み込んだノートの本文（frontmatter を除く）を HTML にできる
#[test]
fn renders_body_of_loaded_note() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/notes/alpha.md");
    let note = load_note(&path).unwrap();

    let html = render_markdown(&note.body);

    // frontmatter（--- created: ... ---）は HTML に出てこない。
    assert_eq!(html, "<h1>アルファ</h1>\n<p>テスト用ノート。</p>\n")
}
