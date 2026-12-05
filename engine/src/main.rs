//! my-note エンジンの CLI。
//!
//! step3 時点の使い方:
//! - `cargo run` / `cargo run -- <dir>`         … ノート一覧を表示
//! - `cargo run -- <dir> <slug>`                … そのノートの本文を HTML にして表示
//!   （存在しないノートへの `[[...]]` があれば、標準エラー出力に警告を出す）
//!
//! build / serve サブコマンドは後の step で追加する。

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::ExitCode;

use my_note_engine::markdown::render_markdown;
use my_note_engine::note::load_notes;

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

    match slug {
        // slug なし: step1 と同じく一覧を表示する。
        None => {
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
        // slug あり: そのノートの本文を HTML にして表示する。
        Some(slug) => match notes.iter().find(|note| note.slug == slug) {
            Some(note) => {
                // wikilink の解決に使う「slug → タイトル」の表（step5 で site.rs に移す）。
                let titles: HashMap<String, String> = notes
                    .iter()
                    .map(|note| (note.slug.clone(), note.title.clone()))
                    .collect();

                let rendered = render_markdown(&note.body, &titles);
                print!("{}", rendered.html);

                // 存在しないノートへのリンクは警告にとどめる（HTML は出力済み・終了コードは 0）。
                for target in &rendered.broken_links {
                    eprintln!(
                        "警告: {slug}.md の [[{target}]] のリンク先が見つかりません\n  原因: {} に {target}.md がありません\n  対処: slug の綴りを確認するか、{target}.md を作成してください。",
                        dir.display()
                    );
                }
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
