//! my-note エンジンの CLI。
//!
//! step1 時点では、ノートのディレクトリを読み込んで一覧を表示するだけ。
//! build / serve サブコマンドは後の step で追加する。

use std::path::PathBuf;
use std::process::ExitCode;

use my_note_engine::note::load_notes;

fn main() -> ExitCode {
    // 第1引数でノートのディレクトリを指定できる。省略時は engine/ から見た ../notes/src。
    let dir = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("../notes/src"));

    match load_notes(&dir) {
        Ok(notes) => {
            for note in &notes {
                println!(
                    "{}\t{}\t(created: {}, updated: {})",
                    note.slug,
                    note.title,
                    note.created.as_deref().unwrap_or("-"),
                    note.updated.as_deref().unwrap_or("-"),
                );
            }
            println!("{} 件のノートを読み込みました", notes.len());
            ExitCode::SUCCESS
        }
        Err(err) => {
            // panic させず、詳細なメッセージを表示して終了コード 1 で終える。
            eprintln!("エラー: {err}");
            ExitCode::FAILURE
        }
    }
}
