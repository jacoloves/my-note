//! 統合テスト: 本物のテンプレート（engine/templates/）でサイトを書き出す（pass1 → pass2 → pass3）。
//!
//! ノートは build_site.rs と同じ tests/fixtures/site/ を使う:
//! - hub.md    … leaf-a（2回）と leaf-b にリンク。#moc
//! - leaf-a.md … hub と、存在しない missing にリンク。X の投稿の URL がある。#rust #moc
//! - leaf-b.md … コードの中にだけ [[hub]] を書く。数式・URL・mermaid の図がある。#rust
//!
//! 出力先は cargo が統合テスト用に用意する一時ディレクトリ（CARGO_TARGET_TMPDIR、target/tmp）。
//! テストは並列に走るので、テストごとに別の名前のディレクトリを使う。

use std::fs;
use std::path::{Path, PathBuf};

use my_note_engine::error::RenderError;
use my_note_engine::note::load_notes;
use my_note_engine::render::{BuildSummary, Renderer, write_site};
use my_note_engine::site::Site;

/// engine/ の絶対パス。
fn engine_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// テストごとの出力先。前回の実行の残りがあれば消しておく。
fn out_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    dir
}

/// fixtures/site のノートを、本物のテンプレートと CSS で `out` に書き出す。
fn build(out: &Path) -> Result<BuildSummary, RenderError> {
    let site = Site::build(load_notes(&engine_dir().join("tests/fixtures/site")).unwrap());
    let renderer = Renderer::from_dir(&engine_dir().join("templates"))?;
    write_site(&site, &renderer, &engine_dir().join("static"), out)
}

/// ファイルを文字列で読む。
fn read(path: PathBuf) -> String {
    fs::read_to_string(&path).unwrap_or_else(|err| panic!("{}: {err}", path.display()))
}

/// 期待するファイルがすべて書き出され、件数が返る
#[test]
fn writes_all_pages() {
    let out = out_dir("writes_all_pages");

    let summary = build(&out).unwrap();

    assert_eq!(summary, BuildSummary { notes: 3, tags: 2 });
    for file in [
        ".my-note-build",
        "hub.html",
        "leaf-a.html",
        "leaf-b.html",
        "index.html",
        "tags.html",
        "tags/moc.html",
        "tags/rust.html",
        "style.css",
        "katex-init.js",
        "mermaid-init.js",
        "x-init.js",
    ] {
        assert!(out.join(file).is_file(), "{file} がありません");
    }
}

/// ノートのページに本文・日付・バックリンクが入る
#[test]
fn note_page_has_body_dates_and_backlinks() {
    let out = out_dir("note_page");
    build(&out).unwrap();

    let html = read(out.join("hub.html"));

    assert!(html.contains("<title>ハブ | my-note</title>"), "{html}");
    assert!(html.contains("<h1>ハブ</h1>"), "{html}");
    assert!(html.contains("<time>2026-12-06</time>"), "{html}");
    // leaf-a から hub へのリンクが、バックリンクとして出る。
    assert!(
        html.contains("<li><a href=\"leaf-a.html\">葉A</a></li>"),
        "{html}"
    );
    assert!(html.contains("href=\"style.css\""), "{html}");
}

/// 数式・図のあるページだけが KaTeX・mermaid.js を読み込み、本文は描画用の要素になる
#[test]
fn note_page_loads_katex_and_mermaid_only_when_used() {
    let out = out_dir("katex_mermaid");
    build(&out).unwrap();

    let leaf_b = read(out.join("leaf-b.html"));
    for expected in [
        // <head> の読み込み（CDN のライブラリと、static/ からコピーした初期化の JS）
        "/katex.min.css\"",
        "/katex.min.js\"",
        "src=\"katex-init.js\"",
        "/mermaid.min.js\"",
        "src=\"mermaid-init.js\"",
        // 本文
        "<span class=\"math-inline\">x^2</span>",
        "<div class=\"mermaid\">graph TD\n  A --&gt; B\n</div>",
        "<a href=\"https://example.com/\">https://example.com/</a> 。",
    ] {
        assert!(
            leaf_b.contains(expected),
            "{expected} がありません\n{leaf_b}"
        );
    }

    // 数式も図もないページは、どちらも読み込まない
    let hub = read(out.join("hub.html"));
    assert!(!hub.contains("katex"), "{hub}");
    assert!(!hub.contains("mermaid"), "{hub}");
}

/// X の投稿のあるページだけが widgets.js を読み込み、本文は埋め込みの blockquote になる
#[test]
fn note_page_loads_x_widgets_only_when_used() {
    let out = out_dir("x_widgets");
    build(&out).unwrap();

    let leaf_a = read(out.join("leaf-a.html"));
    for expected in [
        // <head> の読み込み
        "<meta name=\"twitter:dnt\" content=\"on\">",
        "src=\"x-init.js\"",
        "src=\"https://platform.x.com/widgets.js\"",
        // 本文
        "<blockquote class=\"twitter-tweet\" data-dnt=\"true\"><p><a href=\"https://x.com/jack/status/20\">",
    ] {
        assert!(
            leaf_a.contains(expected),
            "{expected} がありません\n{leaf_a}"
        );
    }

    // 投稿のないページは読み込まない
    for slug in ["hub", "leaf-b"] {
        let html = read(out.join(format!("{slug}.html")));
        assert!(!html.contains("widgets.js"), "{html}");
    }
}

/// タグページは tags/ の中にあるので、ノートと CSS へのリンクに ../ が付く
#[test]
fn tag_page_links_to_parent_dir() {
    let out = out_dir("tag_page");
    build(&out).unwrap();

    let html = read(out.join("tags/rust.html"));

    assert!(
        html.contains("<a href=\"../leaf-a.html\">葉A</a>"),
        "{html}"
    );
    assert!(
        html.contains("<a href=\"../leaf-b.html\">葉B</a>"),
        "{html}"
    );
    assert!(html.contains("href=\"../style.css\""), "{html}");
}

/// 作り直すときに、前回のビルドの残り（今はないノートのページ）を消す
#[test]
fn rebuild_removes_stale_files() {
    let out = out_dir("rebuild");
    build(&out).unwrap();
    fs::write(out.join("deleted-note.html"), "前回の残り").unwrap();

    build(&out).unwrap();

    assert!(!out.join("deleted-note.html").exists());
    assert!(out.join("hub.html").is_file());
}

/// 印のない、空でないディレクトリは消さずにエラーにする
#[test]
fn refuses_to_clear_unknown_dir() {
    let out = out_dir("unknown_dir");
    fs::create_dir_all(&out).unwrap();
    fs::write(out.join("keep.txt"), "大事なファイル").unwrap();

    let err = build(&out).unwrap_err();

    assert!(matches!(err, RenderError::UnsafeOutDir { .. }), "{err}");
    assert!(
        out.join("keep.txt").is_file(),
        "消してはいけないファイルが消えた"
    );
}

/// テンプレートのディレクトリがなければ、パス付きのエラーにする
#[test]
fn missing_template_dir_is_error() {
    let err = Renderer::from_dir(Path::new("/no/such/templates"))
        .err()
        .unwrap();

    assert!(
        matches!(&err, RenderError::TemplateIo { path, .. } if path.ends_with("base.html.jinja")),
        "{err}"
    );
}
