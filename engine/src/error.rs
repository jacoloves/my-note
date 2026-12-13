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

/// HTML の書き出し（pass3）で起きるエラー。
#[derive(Debug, Error)]
pub enum RenderError {
    /// テンプレートファイルを読み込めなかった（存在しない・権限がない・UTF-8 でない等）。
    #[error(
        "テンプレートを読み込めませんでした: {path}\n  原因: {source}\n  対処: engine/templates/ にこのファイルがあるか確認してください（render.rs の TEMPLATE_NAMES に並ぶ全ファイルが必要です）。"
    )]
    TemplateIo {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    /// テンプレートの構文エラー、または描画中のエラー（未定義の変数など）。
    // `{source:#}` は minijinja のエラーを「該当行と ^^^ の印」付きで表示する（代替表示）。
    #[error(
        "テンプレート {name} を処理できませんでした\n  原因: {source:#}\n  対処: 上に示された行の構文と、変数名が render.rs の渡す変数と一致しているかを確認してください。"
    )]
    Template {
        name: String,
        #[source]
        source: minijinja::Error,
    },

    /// 出力先のファイル・ディレクトリを作れなかった。
    #[error(
        "ファイルを書き出せませんでした: {path}\n  原因: {source}\n  対処: 出力先の親ディレクトリが存在し、書き込み権限があるか確認してください。"
    )]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    /// 出力先が空でなく、前回のビルドの印もない（消してよいディレクトリか分からない）。
    #[error(
        "出力先を作り直せません: {path}\n  原因: 空ではなく、前回のビルドで作った印（.my-note-build）もありません。丸ごと消すと、関係のないファイルまで消える恐れがあるので止めました。\n  対処: 出力先のパスが正しいか確認してください。正しければ、中身を確認してから手で削除し、もう一度実行してください。"
    )]
    UnsafeOutDir { path: PathBuf },

    /// エンジンが使うページと同じ名前のノートがある。
    #[error(
        "{slug}.md: このファイル名はノートに使えません\n  原因: {slug}.html はエンジンが作るページ（index.html: ノート一覧 / tags.html: タグ一覧）と同じ名前になり、上書きしてしまいます。\n  対処: ファイル名を変えてください（例: {slug}-note.md）。"
    )]
    ReservedSlug { slug: String },
}

/// serve サブコマンド（HTTP サーバ）の起動で起きるエラー。
#[derive(Debug, Error)]
pub enum ServerError {
    /// ポート番号として解釈できない引数が渡された。
    #[error(
        "ポート番号を解釈できません: {value:?}\n  原因: ポート番号は 1〜65535 の整数である必要があります。\n  対処: `cargo run -- serve ../notes/src ../public 3001` のように数字で指定してください。"
    )]
    InvalidPort { value: String },

    /// 指定したアドレス・ポートで待ち受けを始められなかった。
    #[error(
        "{addr} で待ち受けを始められませんでした\n  原因: {source}\n  対処: 別の serve が動いていないか `lsof -i :{port}` で確認するか、`cargo run -- serve ../notes/src ../public 3001` のように別のポートを指定してください。"
    )]
    Bind {
        addr: String,
        port: u16,
        #[source]
        source: std::io::Error,
    },
}

/// touch サブコマンド（frontmatter の updated の書き換え）で起きるエラー。
#[derive(Debug, Error)]
pub enum TouchError {
    /// 書き込む日付が YYYY-MM-DD 形式ではない。
    #[error(
        "日付を解釈できません: {value:?}\n  原因: touch に渡す日付は YYYY-MM-DD 形式（例: 2026-12-13）である必要があります。\n  対処: `cargo run -- touch \"$(date +%F)\" ../notes/src/foo.md` のように、date コマンドの出力を渡してください。"
    )]
    InvalidToday { value: String },

    /// 書き換える前のノートが壊れている（読み込めない・frontmatter が不正・タイトルがない等）。
    // transparent: NoteError のメッセージ（何が・原因・対処）をそのまま表示する。
    #[error(transparent)]
    Note(#[from] NoteError),

    /// 書き換えた内容をファイルに書き込めなかった。
    #[error(
        "ファイルを書き込めませんでした: {path}\n  原因: {source}\n  対処: ファイルに書き込み権限があるか、ディスクに空きがあるか確認してください。"
    )]
    Write {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}
