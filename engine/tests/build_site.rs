//! 統合テスト: ディレクトリから読んだ全ノートでサイトの索引を作る（pass1 → pass2 → 集計）。
//!
//! テスト用のノートは tests/fixtures/site/ に置いてある:
//! - hub.md    … leaf-a（2回）と leaf-b にリンク。#moc
//! - leaf-a.md … hub と、存在しない missing にリンク。X の投稿の URL がある。#rust #moc
//! - leaf-b.md … コードの中にだけ [[hub]] を書く。数式・URL・mermaid の図がある。#rust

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
