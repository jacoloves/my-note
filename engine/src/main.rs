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
use my_note_engine::site::{self, Page, Site};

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
