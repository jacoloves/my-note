//! ノート1件の読み込みと解析（pass1）。
//!
//! Markdown ファイルから次の情報を取り出す:
//! - slug: ファイル名から拡張子を除いたもの（URL になる）
//! - frontmatter: `created` / `updated`（YYYY-MM-DD）
//! - title: frontmatter 直後の `# タイトル` 行
//! - body: frontmatter を除いた Markdown 本文（タイトル行を含む）

use std::{fs, path::Path};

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
    if is_date_format(value) {
        Ok(value.to_string())
    } else {
        Err(NoteError::InvalidDate {
            slug: slug.to_string(),
            field,
            value: value.to_string(),
        })
    }
}

/// 文字列が YYYY-MM-DD 形式か（数字4桁・`-`・数字2桁・`-`・数字2桁）を返す。
///
/// 形式だけを見る（2026-13-45 のような存在しない日付は通す）。
/// frontmatter の検査（validate_date）と、touch の日付の引数の検査（touch.rs）で共有する。
pub fn is_date_format(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 10
        && bytes.iter().enumerate().all(|(i, b)| match i {
            4 | 7 => *b == b'-',
            _ => b.is_ascii_digit(),
        })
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
        )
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

    #[test]
    fn error_message_includes_cause_and_remedy() {
        let message = parse_note("no-title", "本文\n").unwrap_err().to_string();
        assert!(message.contains("no-title.md"), "{message}");
        assert!(message.contains("原因"), "{message}");
        assert!(message.contains("対処"), "{message}");
    }
}
