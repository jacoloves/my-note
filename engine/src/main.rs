//! my-note エンジンの CLI。
//!
//! step9 時点の使い方（build・serve・確認用の表示は engine/ で実行する）:
//! - `cargo run -- serve [<dir>] [<out>] [<port>]` … 全ノートを `<out>` に書き出して http://127.0.0.1:<port>/ で配信し、
//!   ノート・テンプレート・CSS が変わるたびに書き出し直す（省略時は `../notes/src` → `../public`、ポート 3000）
//! - `cargo run -- build [<dir>] [<out>]`        … 全ノートを HTML にして `<out>` に書き出す
//!   （省略時は `../notes/src` → `../public`。テンプレートと CSS は engine/templates/・engine/static/）
//! - `cargo run -- touch <YYYY-MM-DD> <file>...` … 各ノートの frontmatter の updated をその日付に書き換える
//!   （created・frontmatter がなければ足す。pre-commit フック engine/hooks/touch-updated.sh から呼ぶ）
//! - `cargo run` / `cargo run -- <dir>`         … ノート一覧と、タグの種類数を表示
//! - `cargo run -- <dir> <slug>`                … そのノートの本文を HTML にして表示し、
//!   続けてバックリンク（🔗 リンクされているノート）とタグを表示
//!
//! どの場合も、存在しないノートへの `[[...]]` があれば全ノート分を標準エラー出力に警告する。

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use my_note_engine::error::TouchError;
use my_note_engine::note::{is_date_format, load_notes};
use my_note_engine::render::{BuildSummary, Renderer, write_site};
use my_note_engine::server::{bind, parse_port, serve};
use my_note_engine::site::{Page, Site};
use my_note_engine::touch::touch_file;
use my_note_engine::watch::watch;

/// ノートのディレクトリの既定値（engine/ から見たパス）。
const DEFAULT_NOTES_DIR: &str = "../notes/src";
/// 出力先の既定値（engine/ から見たパス。.gitignore 済み）。
const DEFAULT_OUT_DIR: &str = "../public";
/// serve の待ち受けポートの既定値。
const DEFAULT_PORT: u16 = 3000;
/// serve が変更を確かめる間隔。
const POLL_INTERVAL: Duration = Duration::from_millis(500);

fn main() -> ExitCode {
    // 先頭（プログラム名）を飛ばして、引数を集める。
    let args: Vec<String> = std::env::args().skip(1).collect();

    // 第1引数が build ならサブコマンド。それ以外は step5 までと同じ「確認用の表示」。
    match args.first().map(String::as_str) {
        Some("build") => run_build(&args[1..]),
        Some("serve") => run_serve(&args[1..]),
        Some("touch") => run_touch(&args[1..]),
        _ => run_show(&args),
    }
}

/// `build [<dir>] [<out>]`: 全ノートを HTML ファイルとして書き出す。
fn run_build(args: &[String]) -> ExitCode {
    let dir = PathBuf::from(args.first().map_or(DEFAULT_NOTES_DIR, String::as_str));
    let out = PathBuf::from(args.get(1).map_or(DEFAULT_OUT_DIR, String::as_str));

    match build(&dir, &out) {
        Some(summary) => {
            println!(
                "{} に {} 件のノート・{} 件のタグページを書き出しました\n  確認: open {}",
                out.display(),
                summary.notes,
                summary.tags,
                out.join("index.html").display()
            );
            ExitCode::SUCCESS
        }
        None => ExitCode::FAILURE,
    }
}

/// `serve [<dir>] [<out>] [<port>]`: 書き出して配信し、変更があれば書き出し直す（Ctrl+C まで戻らない）。
fn run_serve(args: &[String]) -> ExitCode {
    let dir = PathBuf::from(args.first().map_or(DEFAULT_NOTES_DIR, String::as_str));
    let out = PathBuf::from(args.get(1).map_or(DEFAULT_OUT_DIR, String::as_str));

    // ポートが使えないなら、ビルドする前に止める。
    let listener = match args
        .get(2)
        .map_or(Ok(DEFAULT_PORT), |v| parse_port(v))
        .and_then(bind)
    {
        Ok(listener) => listener,
        Err(err) => {
            eprintln!("エラー: {err}");
            return ExitCode::FAILURE;
        }
    };

    // ビルド中は配信を待たせるためのロック。監視スレッドと配信（このスレッド）で共有する。
    // 守るデータはなく、「今ビルドしているか」の排他だけに使うので中身は ()。
    let build_lock = Arc::new(Mutex::new(()));

    // 起動時に1回書き出す。失敗しても止めない（ノートを直して保存すれば、監視スレッドが書き出し直す）。
    rebuild(&dir, &out);

    let engine_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let watched = vec![
        dir.clone(),
        engine_dir.join("templates"),
        engine_dir.join("static"),
    ];
    let lock = Arc::clone(&build_lock);
    let (watch_dir, watch_out) = (dir.clone(), out.clone());
    thread::spawn(move || {
        watch(&watched, POLL_INTERVAL, || {
            println!("変更を検知しました。書き出し直します");
            let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
            rebuild(&watch_dir, &watch_out);
        })
    });

    // listener.local_addr() は bind したアドレス。失敗しうるのは OS 側の異常だけなので、表示は既定値で代える。
    let addr = listener
        .local_addr()
        .map_or_else(|_| format!("127.0.0.1:{DEFAULT_PORT}"), |a| a.to_string());
    println!(
        "http://{addr}/ で配信しています（{} の変更を {}ms ごとに確認します。Ctrl+C で終了）",
        dir.display(),
        POLL_INTERVAL.as_millis()
    );
    serve(&listener, &out, &build_lock)
}

/// `touch <YYYY-MM-DD> <file>...`: 各ノートの frontmatter の updated を、その日付に書き換える。
///
/// 1件失敗しても残りは続け、最後に失敗があれば終了コード 1 で終える（pre-commit フックがコミットを止める）。
fn run_touch(args: &[String]) -> ExitCode {
    let Some((today, files)) = args.split_first() else {
        eprintln!(
            "エラー: touch に日付が渡されていません\n  原因: `touch <YYYY-MM-DD> <file>...` の形で、日付とノートのパスが必要です。\n  対処: `cargo run -- touch \"$(date +%F)\" ../notes/src/foo.md` のように実行してください。"
        );
        return ExitCode::FAILURE;
    };
    // 日付の誤りはどのノートでも同じなので、ノートごとに出さず、先に1回だけ確かめる。
    if !is_date_format(today) {
        let err = TouchError::InvalidToday {
            value: today.clone(),
        };
        eprintln!("エラー: {err}");
        return ExitCode::FAILURE;
    }

    let mut failed = 0;
    for file in files {
        match touch_file(Path::new(file), today) {
            Ok(true) => println!("updated を {today} にしました: {file}"),
            // すでに today のノートは、何も表示しない。
            Ok(false) => {}
            Err(err) => {
                eprintln!("エラー: {err}");
                failed += 1;
            }
        }
    }

    if failed == 0 {
        ExitCode::SUCCESS
    } else {
        eprintln!(
            "{} 件中 {failed} 件のノートを書き換えられませんでした",
            files.len()
        );
        ExitCode::FAILURE
    }
}

/// serve 用: 書き出して、結果を1行で表示する（失敗したらエラーを表示するだけ）。
fn rebuild(dir: &Path, out: &Path) {
    if let Some(summary) = build(dir, out) {
        println!(
            "{} 件のノート・{} 件のタグページを書き出しました",
            summary.notes, summary.tags
        );
    }
}

/// ノートを読み込み、テンプレートで HTML にして `out` に書き出す（build と serve で共通）。
///
/// 失敗したらエラーを表示して None を返す。
fn build(dir: &Path, out: &Path) -> Option<BuildSummary> {
    // テンプレートと CSS はエンジンの一部なので、実行した場所によらず engine/ を基準にする。
    // CARGO_MANIFEST_DIR はコンパイル時に埋め込まれる engine/ の絶対パス。
    // 埋め込むのは「場所」だけで、中身は実行のたびに読むので、デザインの変更に再コンパイルは要らない。
    let engine_dir = Path::new(env!("CARGO_MANIFEST_DIR"));

    let site = load_site(dir)?;

    let result = Renderer::from_dir(&engine_dir.join("templates"))
        .and_then(|renderer| write_site(&site, &renderer, &engine_dir.join("static"), out));

    match result {
        Ok(summary) => Some(summary),
        Err(err) => {
            eprintln!("エラー: {err}");
            None
        }
    }
}

/// `[<dir>] [<slug>]`: ノート一覧、または1件の HTML を標準出力に表示する（step5 までの動作）。
fn run_show(args: &[String]) -> ExitCode {
    // 第1引数でノートのディレクトリを指定できる。
    let dir = PathBuf::from(args.first().map_or(DEFAULT_NOTES_DIR, String::as_str));
    // 第2引数: HTML を表示したいノートの slug（省略可）。
    let slug = args.get(1);

    let Some(site) = load_site(&dir) else {
        return ExitCode::FAILURE;
    };

    match slug {
        None => {
            print_index(&site);
            ExitCode::SUCCESS
        }
        Some(slug) => match site.page(slug) {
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

/// ノートを読み込んで Site を作り、存在しないリンクを警告する。
///
/// 読み込みに失敗したらエラーを表示して None を返す（呼び出し側は終了コード 1 で終える）。
fn load_site(dir: &Path) -> Option<Site> {
    let notes = match load_notes(dir) {
        Ok(notes) => notes,
        Err(err) => {
            // panic させず、詳細なメッセージを表示する。
            eprintln!("エラー: {err}");
            return None;
        }
    };

    // pass2: 全ノートを HTML にし、バックリンク・タグ・存在しないリンクを集計する。
    let site = Site::build(notes);

    // 存在しないノートへのリンクは警告にとどめる（build も止めない）。
    warn_broken_links(&site, dir);
    Some(site)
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
