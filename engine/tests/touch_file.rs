//! 統合テスト: 実ファイルの frontmatter の updated を書き換える touch_file の動作確認。
//!
//! ファイルは cargo が統合テスト用に用意する一時ディレクトリ（CARGO_TARGET_TMPDIR、target/tmp）に作る。
//! テストは並列に走るので、テストごとに別の名前のディレクトリを使う。

use std::fs;
use std::path::PathBuf;

use my_note_engine::error::{NoteError, TouchError};
use my_note_engine::touch::touch_file;

/// テストで使う「今日」。
const TODAY: &str = "2026-12-13";

/// テストごとの作業ディレクトリを空の状態で作り、そのパスを返す。
fn work_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("touch")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// updated を書き換えてファイルに保存し、2回目は何もしない
#[test]
fn rewrites_file_once() {
    let path = work_dir("rewrite").join("rust-ownership.md");
    fs::write(
        &path,
        "---\ncreated: 2026-12-01\nupdated: 2026-12-03\n---\n# 所有権\n",
    )
    .unwrap();

    assert!(touch_file(&path, TODAY).unwrap(), "1回目は書き換える");
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "---\ncreated: 2026-12-01\nupdated: 2026-12-13\n---\n# 所有権\n"
    );

    assert!(!touch_file(&path, TODAY).unwrap(), "2回目は何もしない");
}

/// kebab-case でないファイル名は書き換えずにエラー
#[test]
fn rejects_non_kebab_case_file_name() {
    let path = work_dir("bad_slug").join("Rust_Ownership.md");
    let source = "---\nupdated: 2026-12-03\n---\n# T\n";
    fs::write(&path, source).unwrap();

    let err = touch_file(&path, TODAY).unwrap_err();
    assert!(
        matches!(err, TouchError::Note(NoteError::InvalidSlug { .. })),
        "{err:?}"
    );
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        source,
        "ファイルは変えない"
    );
}

/// 存在しないファイルは読み込みのエラー
#[test]
fn reports_missing_file() {
    let path = work_dir("missing").join("missing.md");

    let err = touch_file(&path, TODAY).unwrap_err();
    assert!(
        matches!(err, TouchError::Note(NoteError::Io { .. })),
        "{err:?}"
    );
}
