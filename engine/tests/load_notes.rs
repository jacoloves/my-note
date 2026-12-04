//! 統合テスト: 実ファイルを読み込む load_note / load_notes の動作確認。
//!
//! テスト用のノートは tests/fixtures/notes/ に置いてある。
//! CARGO_MANIFEST_DIR（engine/ の絶対パス）を基準にするので、
//! どのディレクトリから cargo test を実行しても同じパスになる。

use std::path::PathBuf;

use my_note_engine::error::NoteError;
use my_note_engine::note::{load_note, load_notes};

/// tests/fixtures/notes/ の絶対パス。
fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/notes")
}

/// ファイルから1件読み込める
#[test]
fn loads_single_note_from_file() {
    let note = load_note(&fixtures_dir().join("alpha.md")).unwrap();

    assert_eq!(note.slug, "alpha");
    assert_eq!(note.title, "アルファ");
    assert_eq!(note.created.as_deref(), Some("2026-12-01"));
}

/// ディレクトリ内の .md を slug 順に読み込む
#[test]
fn loads_md_files_in_slug_order() {
    let notes = load_notes(&fixtures_dir()).unwrap();
    let slugs: Vec<&str> = notes.iter().map(|n| n.slug.as_str()).collect();

    // ignored.txt は .md ではないので読み込まれない。
    assert_eq!(slugs, ["alpha", "beta"]);
}

/// 存在しないファイルは Io エラー
#[test]
fn returns_io_error_for_missing_file() {
    let err = load_note(&fixtures_dir().join("does-not-exist.md")).unwrap_err();
    assert!(matches!(err, NoteError::Io { .. }), "{err:?}")
}

/// 存在しないディレクトリは Io エラー
#[test]
fn returns_io_error_for_missing_directory() {
    let err = load_notes(&fixtures_dir().join("no-such-dir")).unwrap_err();
    assert!(matches!(err, NoteError::Io { .. }), "{err:?}");
}
