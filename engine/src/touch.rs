//! frontmatter の `updated` を指定した日付に書き換える（touch サブコマンドと pre-commit フック用）。
//!
//! 書き換えの規則:
//! - `updated:` の行があれば、値を日付に置き換える
//! - frontmatter に `created:` / `updated:` の行がなければ、閉じの `---` の直前に足す
//! - frontmatter そのものがなければ、先頭に `created` と `updated` の両方を入れて作る
//! - それ以外の行（本文・未知のキー・空行）は1バイトも変えない。BOM と改行コード（LF / CRLF）も保つ
//!
//! 書き換える前に parse_note で検査し、壊れたノートは書き換えずにエラーにする。
//! pre-commit フックから呼ぶので、壊れたノートのコミットを止める役目も兼ねる。

use std::{fs, path::Path};

use crate::error::{NoteError, TouchError};
use crate::note::{is_date_format, parse_note};

/// ノートの文字列の `updated` を `today` にした文字列を返す（ファイル I/O を含まない純粋関数）。
///
/// 書き換えても中身が変わらない（すでに `today` で、`created` もある）ときは None を返す。
/// 呼び出し側は None なら書き込まない（ファイルの更新時刻も変えない）。
pub fn touch_source(slug: &str, source: &str, today: &str) -> Result<Option<String>, TouchError> {
    if !is_date_format(today) {
        return Err(TouchError::InvalidToday {
            value: today.to_string(),
        });
    }

    // 壊れたノート（閉じていない frontmatter・不正な日付・タイトルなし等）は書き換えない。
    // 結果の Note は使わない。検査だけが目的。
    parse_note(slug, source)?;

    // BOM は外して処理し、最後に付け直す。
    let (bom, text) = match source.strip_prefix('\u{FEFF}') {
        Some(rest) => ("\u{FEFF}", rest),
        None => ("", source),
    };
    // 足す行の改行は、ファイルの改行コードに合わせる。
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };

    let touched = if text.starts_with("---\n") || text.starts_with("---\r\n") {
        rewrite_frontmatter(text, today, nl)
    } else {
        // frontmatter がない: 新しく作る（作成日も分からないので today にする）。
        format!("---{nl}created: {today}{nl}updated: {today}{nl}---{nl}{text}")
    };

    let touched = format!("{bom}{touched}");
    Ok((touched != source).then_some(touched))
}

/// frontmatter のあるノートの `updated` を書き換え、足りない `created` / `updated` を足す。
///
/// parse_note で検査済みなので、閉じの `---` が必ずあることを前提にしてよい。
fn rewrite_frontmatter(text: &str, today: &str, nl: &str) -> String {
    // 足す行の分だけ少し大きめに確保する。
    let mut out = String::with_capacity(text.len() + 64);
    // split_inclusive は改行を残して行を返すので、そのまま push_str すれば元の改行コードが保たれる。
    let mut lines = text.split_inclusive('\n');

    // 1行目は開きの `---`。
    if let Some(open) = lines.next() {
        out.push_str(open);
    }

    let mut has_created = false;
    let mut has_updated = false;
    for line in lines.by_ref() {
        // 比較用に、行末の改行（\n と \r）を外した中身を作る。
        let content = line.trim_end_matches(['\n', '\r']);

        if content == "---" {
            // 閉じの `---`: 足りない行を、閉じの直前に足す。
            if !has_created {
                out.push_str(&format!("created: {today}{nl}"));
            }
            if !has_updated {
                out.push_str(&format!("updated: {today}{nl}"));
            }
            out.push_str(line);
            break;
        }

        // キーの判定は parse_frontmatter と同じ（最初の `:` の前を trim する）。
        match content.split_once(':').map(|(key, _)| key.trim()) {
            Some("updated") => {
                out.push_str(&format!("updated: {today}{nl}"));
                has_updated = true;
            }
            Some("created") => {
                out.push_str(line);
                has_created = true;
            }
            _ => out.push_str(line),
        }
    }

    // 閉じの `---` より後ろ（本文）は、そのまま続ける。
    for line in lines {
        out.push_str(line);
    }
    out
}

/// ファイルのノートの `updated` を `today` に書き換える。
///
/// 書き換えたら true、すでに `today` で何もしなかったら false を返す。
pub fn touch_file(path: &Path, today: &str) -> Result<bool, TouchError> {
    // slug は load_note と同じく、ファイル名から拡張子を除いたもの（UTF-8 でなければ空文字 → InvalidSlug）。
    let slug = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default();

    let source = fs::read_to_string(path).map_err(|source| NoteError::Io {
        path: path.to_path_buf(),
        source,
    })?;

    match touch_source(slug, &source, today)? {
        Some(touched) => {
            fs::write(path, touched).map_err(|source| TouchError::Write {
                path: path.to_path_buf(),
                source,
            })?;
            Ok(true)
        }
        None => Ok(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // Red 版の本体は parse_note を use していないので、テストで明示する。
    use crate::note::parse_note;

    /// テストで使う「今日」。
    const TODAY: &str = "2026-12-13";

    /// 書き換えた結果の文字列を返す（変わらなかったらテストを失敗させる）。
    fn touched(source: &str) -> String {
        touch_source("note", source, TODAY)
            .unwrap()
            .expect("書き換わるはずが None だった")
    }

    // ---- 書き換える ----

    /// updated の値を today に置き換え、ほかの行はそのまま残す
    #[test]
    fn replaces_updated_with_today() {
        let source = "---\ncreated: 2026-12-01\nupdated: 2026-12-03\n---\n# T\n\n本文\n";
        assert_eq!(
            touched(source),
            "---\ncreated: 2026-12-01\nupdated: 2026-12-13\n---\n# T\n\n本文\n"
        );
    }

    /// 未知のキー・空行・キーの前後の空白も、updated 以外は変えない
    #[test]
    fn keeps_unknown_keys_and_blank_lines() {
        let source = "---\ntags: rust\n\ncreated:2026-12-01\n  updated:  2026-12-03\n---\n# T\n";
        assert_eq!(
            touched(source),
            "---\ntags: rust\n\ncreated:2026-12-01\nupdated: 2026-12-13\n---\n# T\n"
        );
    }

    /// 本文の中の `updated:` という行は書き換えない
    #[test]
    fn does_not_touch_updated_line_in_body() {
        let source =
            "---\ncreated: 2026-12-01\nupdated: 2026-12-03\n---\n# T\n\nupdated: 2000-01-01\n";

        assert_eq!(
            touched(source),
            "---\ncreated: 2026-12-01\nupdated: 2026-12-13\n---\n# T\n\nupdated: 2000-01-01\n"
        );
    }

    /// updated の行がなければ、閉じの `---` の直前に足す
    #[test]
    fn inserts_updated_before_closing_line() {
        let source = "---\ncreated: 2026-12-01\n---\n# T\n";
        assert_eq!(
            touched(source),
            "---\ncreated: 2026-12-01\nupdated: 2026-12-13\n---\n# T\n"
        );
    }

    /// 空の frontmatter には created と updated の両方を足す
    #[test]
    fn fills_empty_frontmatter() {
        assert_eq!(
            touched("---\n---\n# T\n"),
            "---\ncreated: 2026-12-13\nupdated: 2026-12-13\n---\n# T\n"
        );
    }

    /// frontmatter がなければ、先頭に作る
    #[test]
    fn adds_frontmatter_when_missing() {
        assert_eq!(
            touched("# T\n\n本文\n"),
            "---\ncreated: 2026-12-13\nupdated: 2026-12-13\n---\n# T\n\n本文\n"
        );
    }

    /// CRLF のファイルは CRLF のまま、BOM も残す（足す行も CRLF）
    #[test]
    fn keeps_bom_and_crlf() {
        let source = "\u{FEFF}---\r\ncreated: 2026-12-01\r\n---\r\n# T\r\n";
        assert_eq!(
            touched(source),
            "\u{FEFF}---\r\ncreated: 2026-12-01\r\nupdated: 2026-12-13\r\n---\r\n# T\r\n"
        );
    }

    /// 書き換えた結果は parse_note で読め、updated が today になる
    #[test]
    fn result_parses_back_with_today() {
        for source in [
            "---\nupdated: 2026-12-03\n---\n# T\n",
            "# T\n",
            "---\n---\n# T\n",
        ] {
            let note = parse_note("note", &touched(source)).unwrap();
            assert_eq!(note.updated.as_deref(), Some(TODAY), "{source:?}");
            assert!(note.created.is_some(), "{source:?}");
        }
    }

    // ---- 書き換えない ----

    /// すでに today で created もあれば None（何もしない）
    #[test]
    fn returns_none_when_already_today() {
        let source = "---\ncreated: 2026-12-01\nupdated: 2026-12-13\n---\n# T\n";
        assert_eq!(touch_source("note", source, TODAY).unwrap(), None);
    }

    // ---- エラー ----

    /// today が YYYY-MM-DD でなければエラー
    #[test]
    fn rejects_invalid_today() {
        for today in ["", "2026/12/13", "2026-12-1", "20261213"] {
            let err = touch_source("note", "# T\n", today).unwrap_err();
            assert!(
                matches!(err, TouchError::InvalidToday { .. }),
                "today={today:?} で InvalidToday にならなかった: {err:?}"
            );
        }
    }

    /// 壊れたノートは書き換えずに、parse_note のエラーを返す
    #[test]
    fn rejects_broken_note() {
        let cases = [
            "---\ncreated: 2026-12-01\n# T\n",      // 閉じていない frontmatter
            "---\nupdated: 2026/12/03\n---\n# T\n", // 不正な日付
            "---\n---\n本文だけ\n",                 // タイトルがない
        ];
        for source in cases {
            let err = touch_source("note", source, TODAY).unwrap_err();
            assert!(matches!(err, TouchError::Note(_)), "{source:?}: {err:?}");
        }
    }

    /// エラーメッセージに原因と対処が入る
    #[test]
    fn error_message_includes_cause_and_remedy() {
        let message = touch_source("note", "# T\n", "today")
            .unwrap_err()
            .to_string();
        assert!(message.contains("\"today\""), "{message}");
        assert!(message.contains("原因"), "{message}");
        assert!(message.contains("対処"), "{message}");
    }
}
