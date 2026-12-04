//! エンジン全体で使うエラー型。
//!
//! 各エラーメッセージは「何が起きたか / 原因 / 対処」の3点を含める。
//! ノートを書いた本人（自分）がメッセージだけ見て直せることを目標にする。

use std::path::PathBuf;

use thiserror::Error;

/// ノートの読み込み・解析で起きるエラー。
#[derive(Debug, Error)]
pub enum NoteError {
    /// ファイル・ディレクトリの読み込みに失敗した（存在しない・権限がない・UTF-8 でない等）。
    #[error(
        "ファイルを読み込めませんでした: {path}\n  原因: {source}\n  対処: パスが存在し、読み取り権限があり、UTF-8 で保存されているか確認してください。"
    )]
    Io {
        path: PathBuf,
        // #[source] を付けると std::error::Error::source() で元のエラーを辿れる。
        #[source]
        source: std::io::Error,
    },

    /// ファイル名(slug)が kebab-case ではない。
    #[error(
        "ファイル名が kebab-case ではありません: {slug:?}\n  原因: ファイル名(slug)は URL の一部になるため、英小文字・数字・ハイフンのみ使えます（先頭・末尾のハイフンは不可）。\n  対処: `rust-ownership.md` のような名前に変更してください。"
    )]
    InvalidSlug { slug: String },

    /// `---` で始まる frontmatter に閉じの `---` がない。
    #[error(
        "{slug}.md: frontmatter が閉じられていません\n  原因: 1行目が `---` ですが、終わりの `---` 行が見つかりません。\n  対処: frontmatter の最後に `---` だけの行を追加してください。"
    )]
    FrontmatterNotClosed { slug: String },

    /// frontmatter の行が `key: value` 形式ではない。
    #[error(
        "{slug}.md: {line_no} 行目の frontmatter を解釈できません: {line:?}\n  原因: frontmatter の各行は `key: value` 形式である必要があります。\n  対処: `created: 2026-12-03` のように書き直してください。"
    )]
    FrontmatterSyntax {
        slug: String,
        line_no: usize,
        line: String,
    },

    /// created / updated の日付形式が YYYY-MM-DD ではない。
    #[error(
        "{slug}.md: {field} の日付形式が不正です: {value:?}\n  原因: 日付は YYYY-MM-DD 形式（例: 2026-12-03）である必要があります。\n  対処: 月日をゼロ埋めした形式で書き直してください。"
    )]
    InvalidDate {
        slug: String,
        field: &'static str,
        value: String,
    },

    /// frontmatter の直後に `# タイトル` 行がない。
    #[error(
        "{slug}.md: タイトル行が見つかりません\n  原因: frontmatter の直後（空行を除く最初の行）は `# タイトル` である必要があります。\n  対処: 本文の先頭に `# タイトル` を追加してください。"
    )]
    MissingTitle { slug: String },
}
