# step1: cargo 初期化・エラー型・ノートの読み込み（note.rs）

設計全体は [step0-design.md](step0-design.md) を参照。

## この step のゴール

- `engine/` に Rust プロジェクトを作る
- `notes/src/*.md` を読み込み、**slug・タイトル・created/updated・本文** を取り出せるようにする（パイプラインの pass1）
- 壊れたノートは「何が・原因・対処」付きのエラーで止まる
- 完了時: `cargo run` で既存ノートの一覧が表示される

```mermaid
flowchart LR
  F[notes/src/moc.md] -->|load_note: ファイル読込| S[文字列]
  S -->|parse_note| V{slug 検査}
  V --> N[BOM除去・CRLF→LF]
  N --> SP[split_frontmatter<br/>--- 〜 --- を切り出し]
  SP --> PF[parse_frontmatter<br/>created / updated]
  SP --> T[extract_title<br/># タイトル]
  PF --> R[Note 構造体]
  T --> R
```

## 進め方（TDD）

| 手順 | 内容 | 期待する結果 |
| --- | --- | --- |
| 1 | cargo プロジェクト作成・依存追加 | `cargo build` が通る |
| 2 | エラー型 `error.rs`・`lib.rs` | コンパイルが通る |
| 3 | **Red**: `note.rs` に型・関数の枠（中身は `todo!()`）とテストを書く | `cargo test` で 11 件失敗 |
| 4 | **Green**: 実装を書く | 11 件成功 |
| 5 | 統合テスト（実ファイル読込） | 4 件成功 |
| 6 | `main.rs` で一覧表示 | `cargo run` でノート一覧 |
| 7 | clippy / fmt / コミット | 警告なし |

---

## 手順1: cargo プロジェクトを作る

リポジトリ直下で実行する。

```sh
cd ~/ghq/github.com/jacoloves/my-note

# engine/ ディレクトリに、パッケージ名 my-note-engine のプロジェクトを作る。
# 親が既に git リポジトリなので、cargo は新しい .git を作らない。
cargo new engine --name my-note-engine

cd engine

# エラー型の定義を簡潔にする thiserror を追加（semver 範囲 "2" で入る）
cargo add thiserror@2
```

`engine/Cargo.toml` が次のようになっていることを確認する。

```toml
[package]
name = "my-note-engine"
version = "0.1.0"
edition = "2024"

[dependencies]
thiserror = "2"
```

- `edition = "2024"`: Rust 1.85 以降で使える最新エディション（手元は 1.92）。
- `thiserror = "2"`: 「2.x.y の最新」を意味する semver 範囲指定。実際に使うバージョン（検証時は 2.0.21）は `Cargo.lock` に記録され、**Cargo.lock もコミットする**（step0 の決定）。
- パッケージ名のハイフンは、Rust のコード中ではアンダースコアになる（`my_note_engine`）。

---

## 手順2: エラー型と lib.rs

### `engine/src/lib.rs`（新規作成）

```rust
//! my-note のレンダリングエンジン（ライブラリ部分）。
//!
//! main.rs（CLI）はこのライブラリを呼ぶだけの薄い層にし、
//! ロジックはすべてここに置いてテストしやすくする。

pub mod error;
pub mod note;
```

### `engine/src/error.rs`（新規作成）

```rust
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
```

#### 解説: thiserror が何をしているか

`#[derive(Error)]` と `#[error("...")]` から、次のコードが自動生成される。

```rust
// 自動生成されるもののイメージ（手で書く必要はない）
impl std::fmt::Display for NoteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NoteError::InvalidSlug { slug } => write!(f, "ファイル名が kebab-case ではありません: {:?}...", slug),
            // ...各バリアント分
        }
    }
}
impl std::error::Error for NoteError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            NoteError::Io { source, .. } => Some(source), // #[source] を付けたフィールド
            _ => None,
        }
    }
}
```

- `{path}` は `PathBuf` だが、thiserror は `Path`/`PathBuf` を特別扱いして `.display()` 相当で表示してくれる。
- `{slug:?}` は Debug 表示（`"Rust"` のように引用符付き）。空文字や全角文字が混じったときに見分けやすい。
- `field: &'static str`: 値は `"created"` か `"updated"` という**プログラム中の文字列リテラル**だけなので、`String` を確保せず `&'static str` で十分。

---

## 手順3（Red）: 枠とテストを書いて失敗させる

### `engine/src/note.rs`（新規作成 — Red 版）

関数の中身は `todo!()`（呼ばれたら panic する「未実装」マクロ）にしておき、先にテストを書く。

```rust
//! ノート1件の読み込みと解析（pass1）。

use std::path::Path;

use crate::error::NoteError;

/// 解析済みのノート1件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub slug: String,
    pub title: String,
    pub created: Option<String>,
    pub updated: Option<String>,
    pub body: String,
}

/// 文字列からノートを解析する。（Red: まだ未実装）
pub fn parse_note(_slug: &str, _source: &str) -> Result<Note, NoteError> {
    todo!("step1 の Green で実装する")
}

/// ファイルからノートを読み込む。（Red: まだ未実装）
pub fn load_note(_path: &Path) -> Result<Note, NoteError> {
    todo!("step1 の Green で実装する")
}

/// ディレクトリ直下の *.md を全て読み込む。（Red: まだ未実装）
pub fn load_notes(_dir: &Path) -> Result<Vec<Note>, NoteError> {
    todo!("step1 の Green で実装する")
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- 正常系 ----

    /// frontmatter 付きのノートを解析できる
    #[test]
    fn parses_note_with_frontmatter() {
        let source =
            "---\ncreated: 2026-12-01\nupdated: 2026-12-03\n---\n# エバーグリーンノート\n\n本文\n";
        let note = parse_note("evergreen-notes", source).unwrap();

        assert_eq!(note.slug, "evergreen-notes");
        assert_eq!(note.title, "エバーグリーンノート");
        assert_eq!(note.created.as_deref(), Some("2026-12-01"));
        assert_eq!(note.updated.as_deref(), Some("2026-12-03"));
        assert_eq!(note.body, "# エバーグリーンノート\n\n本文\n");
    }

    /// frontmatter が無くても解析できる
    #[test]
    fn parses_note_without_frontmatter() {
        let note = parse_note("no-fm", "# タイトル\n本文\n").unwrap();

        assert_eq!(note.title, "タイトル");
        assert_eq!(note.created, None);
        assert_eq!(note.updated, None);
        assert_eq!(note.body, "# タイトル\n本文\n");
    }

    /// CRLF 改行と BOM を正規化する
    #[test]
    fn normalizes_crlf_and_bom() {
        let source = "\u{FEFF}---\r\ncreated: 2026-12-01\r\n---\r\n# タイトル\r\n";
        let note = parse_note("crlf", source).unwrap();

        assert_eq!(note.created.as_deref(), Some("2026-12-01"));
        assert_eq!(note.title, "タイトル");
        assert_eq!(note.body, "# タイトル\n");
    }

    /// タイトル前の空行は無視する
    #[test]
    fn skips_blank_lines_before_title() {
        let note = parse_note("blank", "---\n---\n\n\n# タイトル\n").unwrap();
        assert_eq!(note.title, "タイトル");
    }

    /// 未知の frontmatter キーは無視する
    #[test]
    fn ignores_unknown_frontmatter_keys() {
        let source = "---\ncreated: 2026-12-01\ntags: rust\n---\n# T\n";
        let note = parse_note("unknown-key", source).unwrap();
        assert_eq!(note.created.as_deref(), Some("2026-12-01"));
    }

    // ---- 異常系 ----

    /// kebab-case でない slug はエラー
    #[test]
    fn rejects_non_kebab_case_slug() {
        for slug in ["", "Rust", "rust_ownership", "-rust", "rust-", "ラスト"] {
            let err = parse_note(slug, "# T\n").unwrap_err();
            assert!(
                matches!(err, NoteError::InvalidSlug { .. }),
                "slug={slug:?} で InvalidSlug にならなかった: {err:?}"
            );
        }
    }

    /// 閉じていない frontmatter はエラー
    #[test]
    fn rejects_unclosed_frontmatter() {
        let err = parse_note("unclosed", "---\ncreated: 2026-12-01\n# T\n").unwrap_err();
        assert!(
            matches!(err, NoteError::FrontmatterNotClosed { .. }),
            "{err:?}"
        );
    }

    /// コロンの無い frontmatter 行は行番号付きでエラー
    #[test]
    fn reports_line_number_for_frontmatter_line_without_colon() {
        let err = parse_note("syntax", "---\ncreated: 2026-12-01\noops\n---\n# T\n").unwrap_err();
        match err {
            NoteError::FrontmatterSyntax { line_no, line, .. } => {
                assert_eq!(line_no, 3);
                assert_eq!(line, "oops");
            }
            other => panic!("FrontmatterSyntax を期待したが {other:?}"),
        }
    }

    /// 日付形式が不正ならエラー
    #[test]
    fn rejects_invalid_date_format() {
        for value in ["2026/12/01", "2026-1-01", "20261201", "2026-12-01 10:00"] {
            let source = format!("---\nupdated: {value}\n---\n# T\n");
            let err = parse_note("bad-date", &source).unwrap_err();
            assert!(
                matches!(
                    err,
                    NoteError::InvalidDate {
                        field: "updated",
                        ..
                    }
                ),
                "value={value:?} で InvalidDate にならなかった: {err:?}"
            );
        }
    }

    /// タイトル行が無ければエラー
    #[test]
    fn rejects_missing_title() {
        for body in ["本文だけ\n", "## 見出し2\n", "#タイトル\n", "# \n", ""] {
            let err = parse_note("no-title", body).unwrap_err();
            assert!(
                matches!(err, NoteError::MissingTitle { .. }),
                "body={body:?} で MissingTitle にならなかった: {err:?}"
            );
        }
    }

    /// エラーメッセージに原因と対処が含まれる
    #[test]
    fn error_message_includes_cause_and_remedy() {
        let message = parse_note("no-title", "本文\n").unwrap_err().to_string();
        assert!(message.contains("no-title.md"), "{message}");
        assert!(message.contains("原因"), "{message}");
        assert!(message.contains("対処"), "{message}");
    }
}
```

実行して **11 件すべて失敗する** ことを確認する。

```sh
cargo test --lib
# test result: FAILED. 0 passed; 11 failed; ...
```

#### 解説: テストの書き方

| 書き方 | 意味 |
| --- | --- |
| `#[cfg(test)] mod tests` | `cargo test` のときだけコンパイルされるモジュール。通常ビルドには含まれない |
| `use super::*;` | 親モジュール（note.rs）の private 関数も含めて全部使えるようにする |
| `.unwrap()` / `.unwrap_err()` | テストでは「Ok/Err でなければ panic＝テスト失敗」でよいので使ってよい（本体コードでは使わない） |
| `matches!(err, NoteError::InvalidSlug { .. })` | enum のバリアントだけを判定する。`{ .. }` は中身を無視する指定 |
| `.as_deref()` | `Option<String>` を `Option<&str>` に変換し、`Some("2026-12-01")` と比較できるようにする |
| `for slug in [...]` | 似たケースをまとめて検査（テーブル駆動テスト）。失敗時にどの入力かわかるよう、メッセージに `{slug:?}` を入れる |
| 英語の関数名＋日本語の `///` コメント | 関数名は英語の snake_case で「何を検証するか」を表す（`rejects_missing_title` など）。日本語の説明は直前の `///` ドキュメントコメントに書く |

---

## 手順4（Green）: 実装する

`engine/src/note.rs` の **`#[cfg(test)]` より上の部分** を、次の内容に置き換える（テストモジュールはそのまま残す）。

```rust
//! ノート1件の読み込みと解析（pass1）。
//!
//! Markdown ファイルから次の情報を取り出す:
//! - slug: ファイル名から拡張子を除いたもの（URL になる）
//! - frontmatter: `created` / `updated`（YYYY-MM-DD）
//! - title: frontmatter 直後の `# タイトル` 行
//! - body: frontmatter を除いた Markdown 本文（タイトル行を含む）

use std::fs;
use std::path::Path;

use crate::error::NoteError;

/// 解析済みのノート1件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    /// ファイル名（拡張子なし）。例: `rust-ownership`
    pub slug: String,
    /// `# ` を除いたタイトル。
    pub title: String,
    /// 作成日。frontmatter がなければ None。
    pub created: Option<String>,
    /// 更新日。frontmatter がなければ None。
    pub updated: Option<String>,
    /// frontmatter を除いた本文（タイトル行を含む）。
    pub body: String,
}

/// 文字列からノートを解析する（ファイル I/O を含まない純粋関数）。
///
/// I/O と解析を分けておくと、テストでファイルを用意せずに済む。
pub fn parse_note(slug: &str, source: &str) -> Result<Note, NoteError> {
    validate_slug(slug)?;

    // BOM を除去し、Windows の改行(\r\n)を \n に揃える。
    // 以降の処理は \n だけを前提にできる。
    let without_bom = source.strip_prefix('\u{FEFF}').unwrap_or(source);
    let normalized = without_bom.replace("\r\n", "\n");

    let (frontmatter, body) = split_frontmatter(slug, &normalized)?;

    // frontmatter が無いノートも許す（created/updated は None）。
    let (created, updated) = match frontmatter {
        Some(fm) => parse_frontmatter(slug, fm)?,
        None => (None, None),
    };

    let title = extract_title(slug, body)?;

    Ok(Note {
        slug: slug.to_string(),
        title,
        created,
        updated,
        body: body.to_string(),
    })
}

/// ファイルからノートを読み込む。slug はファイル名（拡張子なし）。
pub fn load_note(path: &Path) -> Result<Note, NoteError> {
    // ファイル名が UTF-8 でない場合は空文字にし、validate_slug で InvalidSlug にする。
    let slug = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default();

    let source = fs::read_to_string(path).map_err(|source| NoteError::Io {
        path: path.to_path_buf(),
        source,
    })?;

    parse_note(slug, &source)
}

/// ディレクトリ直下の `*.md` を全て読み込み、slug 順に並べて返す。
///
/// 1件でも壊れていれば最初のエラーで止める（壊れたノートに気づけるようにするため）。
pub fn load_notes(dir: &Path) -> Result<Vec<Note>, NoteError> {
    let io_err = |source| NoteError::Io {
        path: dir.to_path_buf(),
        source,
    };

    let mut notes = Vec::new();
    for entry in fs::read_dir(dir).map_err(io_err)? {
        let path = entry.map_err(io_err)?.path();
        // 拡張子が .md のファイルだけを対象にする（サブディレクトリ等は無視）。
        if path.is_file() && path.extension().is_some_and(|ext| ext == "md") {
            notes.push(load_note(&path)?);
        }
    }

    // read_dir の順序は OS 依存なので、出力を安定させるため slug でソートする。
    notes.sort_by(|a, b| a.slug.cmp(&b.slug));
    Ok(notes)
}

/// slug が kebab-case（英小文字・数字・ハイフン、先頭末尾はハイフン不可）か検査する。
fn validate_slug(slug: &str) -> Result<(), NoteError> {
    let valid_chars = slug
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    let valid = !slug.is_empty() && valid_chars && !slug.starts_with('-') && !slug.ends_with('-');

    if valid {
        Ok(())
    } else {
        Err(NoteError::InvalidSlug {
            slug: slug.to_string(),
        })
    }
}

/// 先頭の `---` 〜 `---` を frontmatter として切り出す。
///
/// 戻り値は (frontmatter の中身, 本文)。frontmatter が無ければ (None, 全文)。
/// 返す &str は引数 source の一部を指す（コピーしない）ので、ライフタイム 'a で結びつける。
fn split_frontmatter<'a>(
    slug: &str,
    source: &'a str,
) -> Result<(Option<&'a str>, &'a str), NoteError> {
    // 1行目が `---` でなければ frontmatter なし。
    let Some(rest) = source.strip_prefix("---\n") else {
        return Ok((None, source));
    };

    // 閉じの `---` 行を探す。split_inclusive は改行を残して行を返すので、
    // 各行の長さを足していけば rest の中でのバイト位置(offset)がわかる。
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end_matches('\n') == "---" {
            let frontmatter = &rest[..offset];
            let body = &rest[offset + line.len()..];
            return Ok((Some(frontmatter), body));
        }
        offset += line.len();
    }

    Err(NoteError::FrontmatterNotClosed {
        slug: slug.to_string(),
    })
}

/// frontmatter の中身を `key: value` として解釈し、(created, updated) を返す。
///
/// 未知のキーは将来の拡張（tags など）のために無視する。
fn parse_frontmatter(
    slug: &str,
    frontmatter: &str,
) -> Result<(Option<String>, Option<String>), NoteError> {
    let mut created = None;
    let mut updated = None;

    for (index, line) in frontmatter.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }

        let Some((key, value)) = line.split_once(':') else {
            return Err(NoteError::FrontmatterSyntax {
                slug: slug.to_string(),
                // ファイル上の行番号: 1行目が `---` なので、index(0始まり) + 2。
                line_no: index + 2,
                line: line.to_string(),
            });
        };

        let value = value.trim();
        match key.trim() {
            "created" => created = Some(validate_date(slug, "created", value)?),
            "updated" => updated = Some(validate_date(slug, "updated", value)?),
            _ => {}
        }
    }

    Ok((created, updated))
}

/// 日付が YYYY-MM-DD 形式か検査する。
///
/// 形式だけを見る（2026-13-45 のような存在しない日付は通す）。
/// 日付ライブラリへの依存を増やさないための割り切り。
fn validate_date(slug: &str, field: &'static str, value: &str) -> Result<String, NoteError> {
    let bytes = value.as_bytes();
    let valid = bytes.len() == 10
        && bytes.iter().enumerate().all(|(i, b)| match i {
            4 | 7 => *b == b'-',
            _ => b.is_ascii_digit(),
        });

    if valid {
        Ok(value.to_string())
    } else {
        Err(NoteError::InvalidDate {
            slug: slug.to_string(),
            field,
            value: value.to_string(),
        })
    }
}

/// 本文の最初の空でない行が `# タイトル` であれば、タイトルを返す。
fn extract_title(slug: &str, body: &str) -> Result<String, NoteError> {
    let first_line = body.lines().find(|line| !line.trim().is_empty());

    match first_line.and_then(|line| line.strip_prefix("# ")) {
        Some(title) if !title.trim().is_empty() => Ok(title.trim().to_string()),
        _ => Err(NoteError::MissingTitle {
            slug: slug.to_string(),
        }),
    }
}
```

```sh
cargo test --lib
# test result: ok. 11 passed; 0 failed; ...
```

### 解説: 1関数ずつ

#### `parse_note` — 全体の司令塔

- `validate_slug(slug)?;` の `?` は「`Err` ならその場で呼び出し元へ return、`Ok` なら中身を取り出す」。エラー処理の `if err != nil { return err }`（Go）を1文字で書ける。
- `strip_prefix('\u{FEFF}')`: BOM（Windows のメモ帳などが先頭に付ける不可視文字）があれば除く。`unwrap_or(source)` で「無ければ元のまま」。
- `replace("\r\n", "\n")`: ここで新しい `String` を作る（`normalized`）。以降の関数はこの `String` を借用（`&normalized`）して使う。
- 最後に `to_string()` で借用（`&str`）から所有（`String`）に変換して `Note` に詰める。`Note` は関数を抜けた後も生き続けるので、借用のままでは持てない。

#### `load_note` — I/O だけを担当

- `file_stem()`: `notes/src/moc.md` → `moc`。戻り値は `Option<&OsStr>`（OS のファイル名は UTF-8 とは限らないため）。
- `.and_then(|s| s.to_str())`: UTF-8 に変換できれば `Some(&str)`。
- `.unwrap_or_default()`: `None` なら `""`。空文字は `validate_slug` で `InvalidSlug` になるので、panic せずにエラーとして扱える。
- `map_err(|source| NoteError::Io { ... })`: `std::io::Error` を自前のエラー型に包み直す。**どのファイルで失敗したか（path）を追加**するのが目的（io::Error 単体にはパスが含まれない）。

#### `load_notes` — ディレクトリ単位

- `let io_err = |source| ...`: 同じ `map_err` を2回使うのでクロージャにまとめた。
- `is_some_and(|ext| ext == "md")`: `Option` が `Some` かつ条件を満たすときだけ true。`Some(x) if x == "md"` の短縮形。
- **fail-fast（最初のエラーで止める）を選んだ理由**: 壊れたノートを含んだまま HTML を作ると、リンク切れなどの二次的な問題が起きて原因を追いにくい。代替案は下の比較表。

#### `split_frontmatter` — ライフタイムの出番

- `<'a>` と `&'a str`: 「戻り値の `&str` は引数 `source` の一部を指している」ことをコンパイラに伝える。これで**コピーせずに**本文の部分文字列を返せる。`slug` の方には `'a` を付けていない＝戻り値とは無関係、という意味にもなる。
- `let Some(rest) = ... else { return ...; };`（let-else 構文）: パターンに合わなければ else 節で早期 return。ネストが深くならない。
- `split_inclusive('\n')`: `lines()` と違い改行を残すので、`line.len()` を足していくとバイト位置が正確に求まる。`&rest[..offset]` のスライスはバイト位置で指定するため、この工夫が必要。
- `trim_end_matches('\n') == "---"`: 末尾に改行がない最終行（`---` でファイルが終わる場合）にも対応する。

#### `parse_frontmatter`

- YAML パーサを使わず `split_once(':')` で自作した。frontmatter は `created`/`updated` の2キーだけなので、依存クレートを増やすほどではない（step0「依存を勝手に増やさない」）。
- `line_no: index + 2`: エラーメッセージにファイル上の行番号を出して、すぐ直せるようにする。

#### `validate_date`

- `as_bytes()` でバイト列として検査する。日付は ASCII だけなので、`chars()` より単純に位置で判定できる。
- `match i { 4 | 7 => ..., _ => ... }`: 5文字目と8文字目（0始まりで 4 と 7）は `-`、それ以外は数字。

#### `extract_title`

- `lines().find(...)`: 空でない最初の行を探す。
- `strip_prefix("# ")`: `#` で始まる行だけがタイトル。`#タイトル`（スペースなし）や `## 見出し` は CommonMark でも h1 ではないので、仕様と一致する。
- `Some(title) if !title.trim().is_empty()`: match ガード。`#` だけの空タイトルを弾く。

---

## 手順5: 統合テスト（実ファイルを読む）

`load_note` / `load_notes` は実ファイルを読むので、`tests/` 配下に統合テストとして書く。テスト用のノートは fixture（固定のテストデータ）として置く。

```sh
mkdir -p tests/fixtures/notes
```

### `engine/tests/fixtures/notes/alpha.md`

```markdown
---
created: 2026-12-01
updated: 2026-12-02
---
# アルファ

テスト用ノート。
```

### `engine/tests/fixtures/notes/beta.md`

```markdown
# ベータ

frontmatter なしのテスト用ノート。
```

### `engine/tests/fixtures/notes/ignored.txt`

```text
md ではないので読み込まれない
```

### `engine/tests/load_notes.rs`

```rust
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
    assert!(matches!(err, NoteError::Io { .. }), "{err:?}");
}

/// 存在しないディレクトリは Io エラー
#[test]
fn returns_io_error_for_missing_directory() {
    let err = load_notes(&fixtures_dir().join("no-such-dir")).unwrap_err();
    assert!(matches!(err, NoteError::Io { .. }), "{err:?}");
}
```

```sh
cargo test
# unittests src/lib.rs   ... 11 passed
# tests/load_notes.rs    ...  4 passed
```

- `tests/*.rs` は**外部のクレートとして**ライブラリを使う（`use my_note_engine::...`）。pub な API だけが見えるので、「外から使ったときに正しく動くか」を確かめられる。
- `env!("CARGO_MANIFEST_DIR")`: コンパイル時に埋め込まれる `engine/` の絶対パス。相対パスだと実行ディレクトリ次第で壊れる。
- 一時ディレクトリを作る `tempfile` クレートを使う方法もあるが、fixture をリポジトリに置く方が依存を増やさずに済み、中身も目で見て確認できる。

---

## 手順6: main.rs で一覧表示

### `engine/src/main.rs`（cargo new が作った内容を置き換え）

```rust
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
```

```sh
cargo run
# evergreen-notes エバーグリーンノート (created: 2026-12-03, updated: 2026-12-03)
# moc MOC（Map of Content / ハブノート） (created: 2026-12-03, updated: 2026-12-03)
# 2 件のノートを読み込みました

cargo run -- /nope    # エラー表示の確認
# エラー: ファイルを読み込めませんでした: /nope
#   原因: No such file or directory (os error 2)
#   対処: パスが存在し、読み取り権限があり、UTF-8 で保存されているか確認してください。
echo $?   # → 1
```

- `fn main() -> ExitCode`: `main` が `Result` を返す書き方もあるが、その場合エラーが Debug 形式（`Io { path: ..., source: ... }`）で表示されてしまう。`ExitCode` を返して自分で `eprintln!("{err}")`（Display 形式）すれば、thiserror で書いた日本語メッセージがそのまま表示される。
- `unwrap_or_else(|| ...)`: `unwrap_or(...)` と違い、`None` のときだけクロージャを実行する（引数がある場合は無駄な `PathBuf` を作らない）。

---

## 手順7: 仕上げとコミット

```sh
cargo fmt              # 公式スタイルに整形
cargo clippy --all-targets   # lint。警告ゼロを確認
cargo test             # 15 件すべて成功

cd ..
git add engine/ describe/
git status             # engine/target/ が含まれていないこと（.gitignore 済み）、Cargo.lock が含まれていることを確認
git commit -m "engine: step1 ノートの読み込みと frontmatter/タイトル抽出"
```

---

## 設計判断のトレードオフ

| 論点 | 採用 | 代替案 | 採用理由 |
| --- | --- | --- | --- |
| frontmatter の解析 | `split_once(':')` で自作 | `serde_yaml` 等の YAML パーサ | キーが2つだけ。依存を増やさず、エラーメッセージも自分で制御できる。キーが増えて入れ子などが必要になったら切り替える |
| 日付の検査 | 形式（YYYY-MM-DD）だけを見る | `chrono` / `time` で実在する日付か検査 | 依存を増やさないため。日付で並べ替えるのは文字列比較で十分（ゼロ埋め形式なので辞書順＝日付順） |
| 日付の型 | `Option<String>` | `NaiveDate` 等の日付型 | 同上。表示とソートにしか使わない |
| frontmatter が無い場合 | `None` を許す | エラーにする／ファイルの更新時刻で補う（regen-index.pl の方式） | 書き始めのノートで止まらないようにする。補完が必要なら site.rs（step5）で扱う |
| 壊れたノートがあったとき | 最初のエラーで止める（fail-fast） | 全件のエラーを集めて最後にまとめて報告 | 実装が単純。ノートが増えて「一度に全部知りたい」となったら、`Vec<NoteError>` を集める方式に変える |
| 解析と I/O | `parse_note`（純粋関数）と `load_note`（I/O）に分離 | 1つの関数で両方 | 単体テストにファイルが要らない。step7 の serve でも再利用しやすい |
| タイトルを本文に含めるか | `body` にタイトル行を残す | 本文から取り除く | regen-index.pl と同じ扱い。テンプレートで二重表示になる場合は step6 で調整する |

## 次の step

step2: pulldown-cmark を追加し、`body` を HTML に変換する（細切れの Text イベントを結合する処理を含む）。
