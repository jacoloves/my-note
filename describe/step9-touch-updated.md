# step9: frontmatter の updated を自動で書き換える（touch.rs・touch サブコマンド・pre-commit フック）

設計全体は [step0-design.md](step0-design.md) を参照。前提は [step8-mermaid-math-autolink.md](step8-mermaid-math-autolink.md) まで完了し、master にマージ済みであること（PR #8）。

## この step のゴール

- CLI に `touch` サブコマンドを追加: `cargo run -- touch <YYYY-MM-DD> <file>...`
  - 各ノートの frontmatter の `updated` を、渡した日付に書き換える
  - `created`・`updated` の行がなければ足す。frontmatter そのものがなければ作る
  - それ以外の行（本文・未知のキー・空行・BOM・改行コード）は1バイトも変えない
  - 壊れたノート（閉じていない frontmatter・不正な日付・タイトルなし）は書き換えずにエラーにする
- pre-commit フックから呼ぶスクリプト `engine/hooks/touch-updated.sh` を追加
  - ステージされた `notes/src/*.md` だけを対象にし、書き換えた内容をステージし直す
  - 壊れたノートがあれば、コミットを止める
- `setting.sh` がフックを登録する（既存の git-secrets のフックは残す）
- AGENTS.md の「当面は手で書く」「将来は自動化する予定」を、実際の動きに合わせて書き直す
- 完了時: ノートを直してコミットすると、`updated を 2026-12-13 にしました: notes/src/foo.md` と表示され、コミットされたノートの `updated` が当日になっている

```mermaid
sequenceDiagram
  participant U as git commit
  participant H as .git/hooks/pre-commit
  participant S as engine/hooks/touch-updated.sh
  participant E as cargo run -- touch
  participant G as git-secrets
  U->>H: コミットの直前に実行
  H->>S: 2行目で呼ぶ
  S->>S: git diff --cached でステージされた notes/src/*.md を選ぶ
  S->>E: touch "$(date +%F)" <ファイル...>
  E->>E: parse_note で検査 → updated の行を書き換え
  E-->>S: 失敗なら終了コード 1
  S->>S: git add で書き換えをステージし直す
  S-->>H: 失敗なら exit 1（コミットを止める）
  H->>G: 3行目以降（今までどおり）
```

---

## 予備知識

### git のフック（hooks）

git は、コミットなどの決まったタイミングで `.git/hooks/<名前>` の実行ファイルを呼ぶ。この step で使うのは `pre-commit`。

| 性質 | 中身 |
|---|---|
| いつ呼ばれるか | `git commit` がコミットを作る**直前**（コミットメッセージの入力より前） |
| 止め方 | フックが 0 以外の終了コードで終わると、コミットは作られない |
| 飛ばし方 | `git commit --no-verify`（`-n`）でフックを呼ばずにコミットする |
| 作業ディレクトリ | リポジトリの直下（ワーキングツリーの最上位）で実行される |
| バージョン管理 | `.git/hooks/` は**リポジトリに含まれない**。clone しても入らないので、各マシンで入れる必要がある |

このマシンの `.git/hooks/pre-commit` には、すでに git-secrets（認証情報らしき文字列のコミットを止めるツール）が入っている:

```sh
cat .git/hooks/pre-commit
# #!/usr/bin/env bash
# git secrets --pre_commit_hook -- "$@"
```

これを消したり、呼ばれなくしたりしないことが、この step の制約になる（「案の比較: フックの登録方法」を参照）。

### シェルスクリプトの終了コードは「最後のコマンドの終了コード」

`set -e` のないシェルスクリプトは、途中のコマンドが失敗しても先へ進み、**最後に実行したコマンドの終了コード**で終わる。今の pre-commit は `git secrets ...` が最後の行なので、git-secrets が失敗するとフックも失敗し、コミットが止まる。

ここで末尾に1行足すと、git-secrets の失敗は無視され、足した行の結果でフックの成否が決まってしまう。だから差し込む位置は「1行目（`#!...`）の直後」にする。

### ステージされたファイルの一覧: `git diff --cached --name-only --diff-filter`

```sh
git diff --cached --name-only --diff-filter=ACMR -- 'notes/src/*.md'
```

| 部分 | 意味 |
|---|---|
| `--cached` | インデックス（ステージ）と HEAD の差分。つまり「次のコミットに入る変更」 |
| `--name-only` | ファイル名だけを1行ずつ出す |
| `--diff-filter=ACMR` | 追加（A）・コピー（C）・変更（M）・名前の変更（R）だけ。削除（D）は書き換えようがないので除く |
| `-- 'notes/src/*.md'` | パス指定（pathspec）。シェルに展開させないよう `'...'` で囲み、git に解釈させる |

### 部分的にステージされたファイル

`git add -p` などで、ファイルの変更の一部だけをステージできる。そのファイルをフックが書き換えて `git add` し直すと、**ステージしていなかった残りの変更までコミットに入ってしまう**。この step では、そういうファイルがあればコミットを止める（「案の比較: 部分ステージ」を参照）。

```sh
git diff --name-only -- <ファイル...>   # ワーキングツリーとインデックスの差分（ステージしていない変更）があるファイル
```

### 「今日」の日付と時刻帯

Rust の標準ライブラリで取れる現在時刻（`SystemTime::now()`）は UNIX 時刻（UTC 基準の秒数）で、**ローカルの時刻帯（JST）を知る手段がない**。UTC のまま日付にすると、日本時間の 0〜9 時は前日になる。

```sh
date -u +%F   # UTC の日付（日本時間の 0〜9 時は前日）
date +%F      # ローカル（JST）の日付。%F は %Y-%m-%d と同じ
```

この step では、日付はエンジンの外（フックの `date +%F`）で決めて、引数で渡す（「案の比較: 日付の取り方」を参照）。

### この step で使う Rust の機能

| 機能 | 例 | 意味 |
|---|---|---|
| `str::split_inclusive('\n')` | `"a\nb\n"` → `"a\n"`, `"b\n"` | 改行を**残したまま**行に分ける。そのまま `push_str` すれば元の改行コード（LF / CRLF）が保たれる |
| `str::trim_end_matches(['\n', '\r'])` | `"---\r\n"` → `"---"` | 末尾の `\n` と `\r` を、いくつでも外す（配列は「どれか1文字」のパターン） |
| `Iterator::by_ref()` | `for line in lines.by_ref() { ... break; }` | イテレータを消費せずに借りて回す。`break` した後も、残りを同じ `lines` から続けて読める |
| `bool::then_some(x)` | `(a != b).then_some(a)` | true なら `Some(x)`、false なら `None` |
| thiserror の `#[error(transparent)]` + `#[from]` | `Note(#[from] NoteError)` | 包んだエラーのメッセージをそのまま表示し、`?` で `NoteError` から自動で変換する |

---

## この step で決めたこと

| 論点 | 決定 | 理由 |
|---|---|---|
| 日付の取り方 | **呼び出し側が `date +%F` で決めて引数で渡す**（推奨案で書いた） | 依存を増やさずに JST の日付が取れる。エンジンは純粋関数のままでテストしやすい |
| 書き換え方 | **行単位で `updated:` の行だけを置き換える** | 未知のキー・空白・改行コードなど、書き換えたくないものに触れない |
| フックの登録方法 | **既存の `.git/hooks/pre-commit` の2行目に、呼び出しを1行差し込む（`setting.sh` が行う）**（推奨案で書いた） | git-secrets のフックがそのまま動き、失敗したときにコミットを止める動きも変わらない |
| 部分ステージ | **そのファイルがあればコミットを止める**（推奨案で書いた） | ステージしていない変更が、黙ってコミットに入ることがない |
| 壊れたノート | **書き換えずにエラーにし、フックがコミットを止める** | `build` で初めて気づくより早い。書き換えで壊れ方がひどくなることもない |
| cargo がない環境 | **警告して、コミットは止めない** | エンジンをビルドできない環境で、ノートのコミットまでできなくなるのを避ける |
| 対象 | **ステージされた `notes/src/*.md` の追加・コピー・変更・名前の変更** | 削除されたノートは書き換えようがない |
| すでに今日の日付のノート | **書き込まない（ファイルの更新時刻も変えない）** | 手で書いたエージェントのノートや、1日に何度もコミットしたときに余計な書き込みをしない |
| `created` がない | **今日の日付で足す** | 新規ノートで書き忘れても、コミット時に AGENTS.md の形にそろう |
| サブコマンド名 | **`touch`** | Unix の `touch`（更新時刻を今にする）と同じ感覚で覚えられる |
| モジュール | **新しく `touch.rs` を作る。日付の形式の判定は `note.rs` の `is_date_format` を公開して共有する** | frontmatter の検査と書き換えの「日付の形」が食い違わない |

### 案の比較: 日付の取り方

| 観点 | **A. 呼び出し側が渡す（採用）** | B. 日付のクレートを足す（`jiff`・`chrono` など） | C. `SystemTime` から自前で計算 |
|---|---|---|---|
| JST の日付 | `date +%F` が正しく出す | クレートが OS の時刻帯を読む | **UTC になる**（日本時間の 0〜9 時は前日）。時刻帯を読むのは自前では難しい |
| 依存 | 増えない | 増える（step0 の「依存を増やさない」方針から外れる） | 増えない |
| テスト | 日付を引数で固定できる | 「今日」を差し替える仕組みが別に要る | 同左 |
| 手で使うとき | `cargo run -- touch "$(date +%F)" ...` と日付を打つ | 日付を省略できる | 日付を省略できる |

手で `touch` を使うことはほとんどなく、主な呼び出し元はフックなので、引数で渡す手間は気にならない。

### 案の比較: 書き換え方

| 観点 | **A. 行単位で置き換える（採用）** | B. `Note` を読んで frontmatter を作り直す |
|---|---|---|
| 未知のキー（`tags: rust` など） | 残る | `Note` が持たないので**消える** |
| キーの順序・空行・空白 | そのまま | 作り直した形になる |
| BOM・CRLF | 保てる | 正規化されて変わる |
| 実装 | `updated:` の行を探して置き換えるだけ | 出力の形を決める必要がある |

### 案の比較: フックの登録方法

| 観点 | **A. 既存の pre-commit に1行差し込む（採用）** | B. `core.hooksPath` でリポジトリ内の `.githooks/` を使う | C. pre-commit フレームワーク（Python 製のツール） |
|---|---|---|---|
| git-secrets | そのまま動く | `.git/hooks/` が**読まれなくなる**ので、`.githooks/` 側からも git-secrets を呼ぶ必要がある（commit-msg も） | 設定ファイルに書けば動く |
| フック本体のバージョン管理 | 本体（`touch-updated.sh`）はリポジトリにある。`.git/hooks/` には呼び出しの1行だけ | フックそのものをリポジトリで管理できる | 設定ファイルで管理できる |
| 入れる手順 | `./setting.sh`（すでに各マシンで実行している） | `git config core.hooksPath .githooks` | Python と pre-commit のインストールが要る |
| 依存 | 増えない | 増えない | 増える |

### 案の比較: 部分ステージ

| 観点 | **A. 止める（採用）** | B. インデックスの中身だけを書き換える | C. 気にせず `git add` する |
|---|---|---|---|
| 結果 | 「全部 add するか stash して」と表示して止める | ステージした分だけに `updated` が入る | ステージしていない変更までコミットに入る |
| 実装 | `git diff --name-only` の1行 | `git show :path` → 書き換え → `git hash-object -w` → `git update-index --cacheinfo`。ワーキングツリー側も別に書き換える | なし |
| 起きる頻度 | ノートで `git add -p` はまず使わない | ― | ― |

---

## 進め方（TDD）

| 手順 | 内容 | 期待する結果 |
|---|---|---|
| 0 | ブランチを切る | `engine/step9-touch-updated` にいる |
| 1 | `note.rs`: 日付の形式の判定を `is_date_format` に切り出す（リファクタリング） | lib **160 件**成功のまま |
| 2 | `error.rs` に `TouchError` を追加 | ― |
| 3 | `lib.rs` に `touch` を登録 | ― |
| 4 | **Red**: `touch.rs`（中身が空の版）とテスト | `--lib` で **11 件失敗**（161 件成功） |
| 5 | **Red**: 統合テスト `tests/touch_file.rs` | `--test touch_file` で **3 件失敗** |
| 6 | **Green**: `touch.rs` を実装 | lib **172 件**・統合テスト全件成功 |
| 7 | `main.rs` に `touch` サブコマンドを追加し、実ノートの複製で確認 | `updated` の行だけが変わる |
| 8 | フック本体 `engine/hooks/touch-updated.sh` と `setting.sh` | ― |
| 9 | AGENTS.md・step0 を更新 | ― |
| 10 | clippy / fmt / コミット | 警告なし |
| 11 | 一時的な clone でフックを確かめてから、本物に入れる | コミットしたノートの `updated` が当日になる |
| 12 | PR | ― |

---

## 手順0: ブランチを切る

```sh
cd ~/ghq/github.com/jacoloves/my-note
git switch master
git pull --ff-only          # PR #8（step8）のマージを取り込む
git switch -c engine/step9-touch-updated
git status -sb              # ## engine/step9-touch-updated と表示されること
cd engine
```

---

## 手順1: note.rs の日付の判定を is_date_format に切り出す

`touch` に渡す日付の検査にも同じ判定を使うので、`validate_date` の中にあった判定を公開の関数に切り出す。動きは変わらないリファクタリングなので、テストは今の 160 件がそのまま通る。

### `engine/src/note.rs`（`validate_date` を書き換え、その直後に `is_date_format` を追加）

```rust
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
```

```sh
cargo test --lib
# test result: ok. 160 passed; ...
```

---

## 手順2: error.rs に TouchError を追加する

### `engine/src/error.rs`（ファイルの末尾に追加）

```rust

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
```

#### 解説

- **`InvalidToday`**: 日付の引数の誤り。ノートの誤りではないので、`NoteError::InvalidDate`（slug と field を持つ）とは別にする。
- **`Note(#[from] NoteError)`**: ノートの読み込み・検査のエラーを包む。`#[from]` があるので、`touch.rs` の中で `parse_note(...)?` と書くだけで `TouchError::Note` に変換される。`transparent` なので、表示は `NoteError` のメッセージそのまま（`foo.md: frontmatter が閉じられていません ...`）。
- **`Write`**: 書き込みの失敗。`NoteError::Io` のメッセージは「読み込めませんでした」なので、使い回さずに分ける。

---

## 手順3: lib.rs に touch を登録する

### `engine/src/lib.rs`（`pub mod touch;` を追加。アルファベット順）

```rust
//! my-note のレンダリングエンジン（ライブラリ部分）。
//!
//! main.rs（CLI）はこのライブラリを呼ぶだけの薄い層にし、
//! ロジックはすべてここに置いてテストしやすくする。

pub mod autolink;
pub mod error;
pub mod markdown;
pub mod math;
pub mod mermaid;
pub mod note;
pub mod render;
pub mod server;
pub mod site;
pub mod tag;
pub mod touch;
pub mod watch;
pub mod wikilink;
```

---

## 手順4（Red）: touch.rs を、中身が空の版とテストで作る

`touch_source` は何も書き換えず（`None`）、`touch_file` は何もしない（`false`）。テストはこの時点で完成形を書く。

### `engine/src/touch.rs`（新規作成 — Red 版）

```rust
//! frontmatter の `updated` を指定した日付に書き換える（Red 版）

use std::path::Path;

use crate::error::TouchError;

/// ノートの文字列の `updated` を `today` にした文字列を返す。（Red: まだ何もしない）
pub fn touch_source(
    _slug: &str,
    _source: &str,
    _today: &str,
) -> Result<Option<String>, TouchError> {
    Ok(None)
}

/// ファイルのノートの `updated` を `today` に書き換える。（Red: まだ何もしない）
pub fn touch_file(_path: &Path, _today: &str) -> Result<bool, TouchError> {
    Ok(false)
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
```

#### テストの観点

| テスト | 確かめること |
|---|---|
| `replaces_updated_with_today` | 基本形。`updated` の値だけが変わり、本文も含めてほかはそのまま |
| `keeps_unknown_keys_and_blank_lines` | 未知のキー・空行・`created:2026-12-01`（空白なし）を変えない。`  updated:  ...`（前後の空白）も `updated` の行と判定し、`updated: <日付>` の形に直す |
| `does_not_touch_updated_line_in_body` | 閉じの `---` より後ろは本文。本文に `updated:` があっても触らない |
| `inserts_updated_before_closing_line` | `updated` がなければ、閉じの `---` の直前に足す |
| `fills_empty_frontmatter` | `created` も `updated` もなければ、両方を足す |
| `adds_frontmatter_when_missing` | frontmatter がなければ作る（`parse_note` は frontmatter なしも許すため） |
| `keeps_bom_and_crlf` | BOM と CRLF を保ち、足す行も CRLF にする |
| `result_parses_back_with_today` | 書き換えた結果を `parse_note` で読み直すと、`updated` が今日で `created` もある |
| `returns_none_when_already_today` | すでに今日なら None（書き込まない） |
| `rejects_invalid_today` | 日付の引数の形式の誤り |
| `rejects_broken_note` | `parse_note` のエラーになるノートは書き換えない |
| `error_message_includes_cause_and_remedy` | 「何が・原因・対処」がメッセージに入る（step1 からの方針） |

`returns_none_when_already_today` は、Red 版が常に None を返すので、たまたま通る。

```sh
cargo test --lib
# test result: FAILED. 161 passed; 11 failed; ...
#   （失敗するのは touch::tests の 11 件。returns_none_when_already_today だけは Red 版でもたまたま通る）
```

---

## 手順5（Red）: 統合テスト tests/touch_file.rs を作る

実ファイルを書き換える `touch_file` を確かめる。ファイルは `CARGO_TARGET_TMPDIR`（`target/tmp`）に作る（`build_html.rs` と同じやり方）。

### `engine/tests/touch_file.rs`（新規作成）

```rust
//! 統合テスト: 実ファイルの frontmatter の updated を書き換える touch_file の動作確認。
//!
//! ファイルは cargo が統合テスト用に用意する一時ディレクトリ（CARGO_TARGET_TMPDIR、target/tmp）に作る。
//! テストは並列に走るので、テストごとに別の名前のディレクトリを使う。

use std::fs;
use std::path::PathBuf;

use my_note_engine::error::{NoteError, TouchError};
use my_note_engine::touch::touch_file;

/// テストで使う「今日」。
const TODAY: &str = "2026-12-13";

/// テストごとの作業ディレクトリを空の状態で作り、そのパスを返す。
fn work_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("touch")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// updated を書き換えてファイルに保存し、2回目は何もしない
#[test]
fn rewrites_file_once() {
    let path = work_dir("rewrite").join("rust-ownership.md");
    fs::write(
        &path,
        "---\ncreated: 2026-12-01\nupdated: 2026-12-03\n---\n# 所有権\n",
    )
    .unwrap();

    assert!(touch_file(&path, TODAY).unwrap(), "1回目は書き換える");
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "---\ncreated: 2026-12-01\nupdated: 2026-12-13\n---\n# 所有権\n"
    );

    assert!(!touch_file(&path, TODAY).unwrap(), "2回目は何もしない");
}

/// kebab-case でないファイル名は書き換えずにエラー
#[test]
fn rejects_non_kebab_case_file_name() {
    let path = work_dir("bad_slug").join("Rust_Ownership.md");
    let source = "---\nupdated: 2026-12-03\n---\n# T\n";
    fs::write(&path, source).unwrap();

    let err = touch_file(&path, TODAY).unwrap_err();
    assert!(
        matches!(err, TouchError::Note(NoteError::InvalidSlug { .. })),
        "{err:?}"
    );
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        source,
        "ファイルは変えない"
    );
}

/// 存在しないファイルは読み込みのエラー
#[test]
fn reports_missing_file() {
    let path = work_dir("missing").join("missing.md");

    let err = touch_file(&path, TODAY).unwrap_err();
    assert!(
        matches!(err, TouchError::Note(NoteError::Io { .. })),
        "{err:?}"
    );
}
```

```sh
cargo test --test touch_file
# test result: FAILED. 0 passed; 3 failed; ...
```

---

## 手順6（Green）: touch.rs を実装する

### `engine/src/touch.rs`（`#[cfg(test)]` より上をすべて置き換える。テストはそのまま）

```rust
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

```

#### 解説（上から順に）

**`touch_source`**

| 行 | 役割 |
|---|---|
| `if !is_date_format(today)` | 日付の引数を最初に確かめる。壊れた日付をノートに書き込まないため |
| `parse_note(slug, source)?;` | 検査だけをする。`?` で `NoteError` が `TouchError::Note` に変わる（`#[from]`）。結果を捨てるのは、書き換えは元の文字列に対して行単位でするから（`Note` から作り直すと未知のキーなどが消える） |
| `strip_prefix('\u{FEFF}')` | BOM があれば外す。`parse_note` も BOM を外してから frontmatter を探すので、同じ前提にそろえる |
| `let nl = ...` | 1か所でも CRLF があれば、足す行も CRLF にする。LF と CRLF が混ざったファイルは CRLF とみなす（混ざったノートはない想定） |
| `text.starts_with("---\n") \|\| ...("---\r\n")` | frontmatter があるか。`parse_note` は CRLF を LF にしてから `"---\n"` で判定しているので、ここでは両方を見る |
| `format!("---{nl}created: ...")` | frontmatter がないノート。作成日は分からないので今日にする（AGENTS.md の「新規なら両方を当日」と同じ） |
| `(touched != source).then_some(touched)` | 変わっていなければ None。「すでに今日か」を別に判定せず、**作った結果と比べる**だけで済ませている。判定の漏れ（`created` だけない、など）が起きない |

**`rewrite_frontmatter`**

| 行 | 役割 |
|---|---|
| `split_inclusive('\n')` | 行を改行付きで取り出す。`lines()` だと改行が消えて、LF か CRLF か分からなくなる |
| `lines.next()` で開きの `---` | 1行目は `starts_with` で `---` と確かめ済み |
| `for line in lines.by_ref()` | 閉じの `---` まで回す。`by_ref` なので、`break` した後の本文を同じ `lines` から読める |
| `trim_end_matches(['\n', '\r'])` | 判定用に改行を外す。出力には元の `line` を使う |
| `content == "---"` | 閉じの行。足りない行をこの直前に足す。`parse_note` の `split_frontmatter` も「改行を外して `---` と一致」で閉じを探しているので、同じ行を閉じとみなす |
| `split_once(':').map(\|(key, _)\| key.trim())` | `parse_frontmatter` と同じキーの取り出し方。`  updated  : x` も `updated` になる |
| `Some("updated")` | 値を今日にした行に置き換える。元の行の空白の付け方は保たない（`updated: <日付>` の形に直す） |
| `Some("created")` | 行はそのまま。あったことだけを覚える |
| 最後の `for line in lines` | 本文をそのまま足す。本文の `updated:` は触らない |

`String::with_capacity(text.len() + 64)` は、足す行（最大で `created: ...` と `updated: ...` の2行、それぞれ20バイトほど）の分だけ余分に確保して、途中で確保し直さないようにするため。なくても動く。

**`touch_file`**

| 行 | 役割 |
|---|---|
| `file_stem()...unwrap_or_default()` | `load_note` と同じ slug の取り方。kebab-case でないファイル名は `parse_note` の `InvalidSlug` になる |
| `NoteError::Io` | 読み込みの失敗は `load_note` と同じエラーにする（`?` で `TouchError::Note` になる） |
| `fs::write` | 書き換えたときだけ書き込む。書き込みの失敗は `TouchError::Write` |

```sh
cargo test
# test result: ok. 172 passed; ...   ← lib（step8 の 160 件 ＋ touch 12 件）
# test result: ok. 0 passed; ...     ← main.rs
# test result: ok. 7 passed; ...     ← build_html
# test result: ok. 3 passed; ...     ← build_site
# test result: ok. 4 passed; ...     ← load_notes
# test result: ok. 2 passed; ...     ← render_markdown
# test result: ok. 3 passed; ...     ← serve_http
# test result: ok. 3 passed; ...     ← touch_file
```

---

## 手順7: main.rs に touch サブコマンドを追加する

### `engine/src/main.rs`（4か所を書き換える）

**① 先頭のコメント**（`step7 時点の使い方` の行を書き換え、`build` の説明の後ろに `touch` を足す）

```rust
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
```

**② use**（`my_note_engine` の use を、次のように書き換える）

```rust
use my_note_engine::error::TouchError;
use my_note_engine::note::{is_date_format, load_notes};
use my_note_engine::render::{BuildSummary, Renderer, write_site};
use my_note_engine::server::{bind, parse_port, serve};
use my_note_engine::site::{Page, Site};
use my_note_engine::touch::touch_file;
use my_note_engine::watch::watch;
```

**③ `main` の match**（`serve` の次に1行足す）

```rust
    match args.first().map(String::as_str) {
        Some("build") => run_build(&args[1..]),
        Some("serve") => run_serve(&args[1..]),
        Some("touch") => run_touch(&args[1..]),
        _ => run_show(&args),
    }
```

**④ `run_touch`**（`/// serve 用: 書き出して、結果を1行で表示する` の `rebuild` 関数の直前に追加）

```rust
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
```

#### 解説

- **`args.split_first()`**: 先頭（日付）と残り（ファイルの一覧）に分ける。引数が1つもなければ None なので、使い方を表示して終える。ファイルが0件なら何もせず成功で終える（フックは対象がなければ呼ばないが、呼ばれても困らない）。
- **先に日付を確かめる**: `touch_source` も日付を確かめるが、ここで確かめないと、45件のノートを渡したときに同じエラーが45回出る。
- **1件失敗しても続ける**: 壊れたノートが複数あるとき、1回のコミットで全部を知らせるため。書き換えに成功したノートはファイルが変わるが、コミットは止まるので、直して `git commit` し直せばフックがもう一度ステージする。
- **パスは実行した場所から見たもの**: `cargo run` は、実行した場所をそのまま作業ディレクトリにしてバイナリを動かす。フックはリポジトリ直下から `notes/src/foo.md` を渡し、手で使うときは engine/ から `../notes/src/foo.md` を渡す。

### 実ノートの複製で確かめる

本物のノートは書き換えず、複製に対して動かす。

```sh
tmp=$(mktemp -d)
cp ../notes/src/*.md "$tmp"

cargo run -q -- touch "$(date +%F)" "$tmp"/*.md | wc -l
# 45        ← 全件書き換えた（今日の日付のノートがあれば、その分だけ減る）

# updated の行以外は変わっていない（0 になること）
diff -r ../notes/src "$tmp" | grep '^[<>]' | grep -v 'updated: ' | wc -l
# 0

# 2回目は何もしない
cargo run -q -- touch "$(date +%F)" "$tmp"/*.md | wc -l
# 0

# 日付の誤りは1回だけ表示して終了コード 1
cargo run -q -- touch 2026/12/13 "$tmp"/*.md; echo "exit=$?"
# エラー: 日付を解釈できません: "2026/12/13"
#   原因: touch に渡す日付は YYYY-MM-DD 形式（例: 2026-12-13）である必要があります。
#   対処: `cargo run -- touch "$(date +%F)" ../notes/src/foo.md` のように、date コマンドの出力を渡してください。
# exit=1

rm -r "$tmp"
```

---

## 手順8: フック本体と setting.sh

### `engine/hooks/touch-updated.sh`（新規作成）

```sh
#!/bin/sh
# ============================================================
# pre-commit フックから呼ぶスクリプト
#   - ステージされたノート（notes/src/*.md）の frontmatter の updated を今日の日付にし、
#     書き換えた内容をステージし直す
#   - 中身の書き換えはエンジンの touch サブコマンドが行う（このスクリプトは対象を選ぶだけ）
#   - 壊れたノート（frontmatter が不正・タイトルがない等）があれば、コミットを止める
# ============================================================
set -eu   # -e: コマンド失敗で即終了 / -u: 未定義変数参照でエラー

# git はフックをリポジトリ直下で実行するが、手で実行したときのために直下へ移動する。
cd "$(git rev-parse --show-toplevel)"

# 対象: ステージされた変更のうち、追加(A)・コピー(C)・変更(M)・名前の変更(R)された notes/src の .md。
# 削除(D)されたノートは書き換えようがないので除く。
# ノートのファイル名は kebab-case（空白を含まない）なので、改行区切りのまま単語分割して使う。
files=$(git diff --cached --name-only --diff-filter=ACMR -- 'notes/src/*.md')
if [ -z "$files" ]; then
  exit 0
fi

# cargo がない環境（エンジンをビルドできない）では、コミットを止めずに警告だけ出す。
if ! command -v cargo >/dev/null 2>&1; then
  echo "警告: cargo が見つからないため、ノートの updated を書き換えませんでした" >&2
  echo "  対処: frontmatter の updated を手で今日の日付にしてください。" >&2
  exit 0
fi

# ステージしていない変更も持つノートがあれば止める。
# 書き換えた後に git add すると、ステージしていなかった変更までコミットに入ってしまうため。
# shellcheck disable=SC2086 # files は意図して単語分割する
partial=$(git diff --name-only -- $files)
if [ -n "$partial" ]; then
  echo "エラー: ステージしていない変更があるノートの updated は書き換えられません:" >&2
  echo "$partial" | sed 's/^/  /' >&2
  echo "  原因: 書き換えた後のステージで、ステージしていない変更までコミットに入ってしまいます。" >&2
  echo "  対処: そのノートの変更をすべて git add するか、git stash で退避してからコミットしてください。" >&2
  exit 1
fi

# date +%F はローカルの時刻での YYYY-MM-DD（日本時間の 0〜9 時でも当日になる）。
# shellcheck disable=SC2086
cargo run --quiet --manifest-path engine/Cargo.toml -- touch "$(date +%F)" $files

# 書き換えた内容をステージし直す（書き換えなかったファイルを add しても何も変わらない）。
# shellcheck disable=SC2086
git add -- $files
```

```sh
chmod +x hooks/touch-updated.sh   # 実行権限（git も実行権限ごと記録する）
```

#### 解説

| 部分 | 役割 |
|---|---|
| `#!/bin/sh` と `set -eu` | `setting.sh` と同じ書き方。`cargo run` が失敗（壊れたノート）したら、`-e` でここで終了コード 1 になり、コミットが止まる |
| `cd "$(git rev-parse --show-toplevel)"` | パスをリポジトリ直下から見たものにそろえる。`git diff --name-only` の出力も直下から見たパス |
| `files=$(git diff --cached ...)` | 対象のノート。なければ何もせずに成功で終える（ノート以外のコミットでは cargo を動かさない） |
| `command -v cargo` | cargo がなければ警告だけで通す。会社のマシンなど、Rust のない環境でノートだけコミットしても困らないように |
| `partial=$(git diff --name-only -- $files)` | ステージしていない変更があるノート。あれば止める（「案の比較: 部分ステージ」） |
| `$files` をクォートしない | 改行区切りの一覧を、ファイルごとの引数に分けるため。ノートのファイル名は kebab-case（`parse_note` が検査する）なので空白を含まない。`# shellcheck disable=SC2086` は、ShellCheck（シェルスクリプトの静的解析ツール）に「わざとクォートしていない」と伝える注釈 |
| `cargo run --quiet --manifest-path engine/Cargo.toml` | リポジトリ直下から engine/ をビルドして実行する。`--quiet` は `Compiling ...` などの cargo の表示を消す（エンジンの表示は出る）。初回はビルドに時間がかかる |
| `git add -- $files` | 書き換えをステージし直す。`git commit -a` や `git commit <パス>` のときも、git は一時的なインデックスを環境変数 `GIT_INDEX_FILE` で渡すので、フックの `git add` はそちらに入り、コミットに反映される（手順11で確かめる） |

### `setting.sh`（2か所を書き換える）

**① 先頭のコメント**（「何度実行しても同じ結果になる（冪等）」の行の前に1行足す）

```sh
#   - ノートの updated を書き換える pre-commit フックを登録する
#   - 何度実行しても同じ結果になる（冪等）
```

**② ファイルの末尾に追加**

```sh

# ------------------------------------------------------------
# pre-commit フックに、ノートの updated を書き換えるスクリプトを登録する
#   - .git/hooks/ はリポジトリに含まれない（clone しても入らない）ので、ここで入れる
#   - 既存の pre-commit（git-secrets など）は残し、2行目に呼び出しを1行差し込む
#     （末尾に足すと、既存の最後のコマンドの失敗がスクリプトの終了コードにならず、無視されてしまう）
# ------------------------------------------------------------
hook=$(git rev-parse --git-path hooks/pre-commit)
# 差し込む行。`|| exit 1` で、ノートが壊れていたらコミットを止める。
call='"$(git rev-parse --show-toplevel)/engine/hooks/touch-updated.sh" || exit 1'

if [ ! -f "$hook" ]; then
  # フックがまだない: 新しく作る
  printf '#!/bin/sh\n%s\n' "$call" > "$hook"
elif ! grep -qF 'engine/hooks/touch-updated.sh' "$hook"; then
  # フックはあるが未登録: 1行目（#!...）の直後に差し込む
  tmp="$hook.tmp"
  { head -n 1 "$hook"; echo "$call"; tail -n +2 "$hook"; } > "$tmp"
  mv "$tmp" "$hook"
fi
# mv で作り直したファイルは実行権限がないので、毎回付け直す
chmod +x "$hook"
echo "✅ pre-commit: $hook から engine/hooks/touch-updated.sh を呼びます"
```

#### 解説

| 部分 | 役割 |
|---|---|
| `git rev-parse --git-path hooks/pre-commit` | フックのパス（通常は `.git/hooks/pre-commit`）を git に聞く。`.git` がファイルになる worktree などでも正しいパスになる |
| `call='...'` | 差し込む1行。シングルクォートなので `$(...)` はここでは展開されず、**フックが動くときに**展開される。どこに clone しても動く |
| `\|\| exit 1` | `touch-updated.sh` が失敗したら、git-secrets の行まで進まずにフックを失敗で終える |
| `[ ! -f "$hook" ]` | フックがない環境（git-secrets を入れていないマシン）では、新しく作る |
| `grep -qF 'engine/hooks/touch-updated.sh'` | すでに登録済みなら何もしない。`setting.sh` を何度実行しても1行だけになる（冪等） |
| `{ head -n 1; echo; tail -n +2; } > "$tmp"` | 1行目（`#!/usr/bin/env bash`）・差し込む行・2行目以降、の順に書き出す。`sed -i` の書き方は macOS（BSD）と Linux（GNU）で違うので使わない |
| `chmod +x "$hook"` | `mv` した新しいファイルは、リダイレクトで作ったので実行権限がない。権限がないフックは git に無視される |

---

## 手順9: AGENTS.md と step0 を更新する

### `AGENTS.md`（「作成日・更新日（frontmatter）」の箇条書き2行を置き換える）

置き換える前:

```markdown
- **当面はノートを作成・更新したエージェント（人間を含む）が手で書く。** 新規なら両方を当日にし、既存ノートの更新では`updated`だけを当日に書き換える。
- 将来はエンジンのサブコマンドと pre-commit フックで自動化する予定。
```

置き換えた後:

```markdown
- 新規なら両方を当日にし、既存ノートの更新では`updated`だけを当日に書き換える。ノートを作成・更新したエージェント（人間を含む）が手で書いてよい。
- `setting.sh` で入れる pre-commit フック（`engine/hooks/touch-updated.sh`）が、コミットするノートの`updated`を当日に書き換える（`created`や frontmatter がなければ足す）。手で書き忘れても、フックの入った環境ではコミット時にそろう。すでに当日なら何もしない。
- frontmatter が壊れたノートは、フックがコミットを止める。エラーメッセージの「対処」に従って直す。
```

### `AGENTS.md`（「関連ファイル」の `setting.sh` の行を書き換える）

```markdown
- `setting.sh` — リポジトリ限定の git user 設定と、pre-commit フックの登録
```

### `describe/step0-design.md`（step 一覧の表の最後に1行足す）

```markdown
| 9 | frontmatter の `updated` の自動更新（`touch.rs`・`touch` サブコマンド・pre-commit フック） | 書き換えない行が変わらない・壊れたノートで止まる |
```

---

## 手順10: clippy / fmt / コミット

```sh
cargo fmt --check
cargo clippy --all-targets    # warning が 0 件であること
cargo test

cd ..
git add engine/src engine/tests engine/hooks setting.sh AGENTS.md describe/step0-design.md describe/step9-touch-updated.md
git status -sb    # public/ が含まれていないこと（.gitignore 済み）
git commit -m "engine: step9 frontmatter の updated を書き換える touch サブコマンドと pre-commit フックを追加"
```

この時点では、まだフックを入れていない（このコミットにノートは含まれないので、入れていても何もしない）。

---

## 手順11: 一時的な clone でフックを確かめてから、本物に入れる

本物の `.git/hooks/pre-commit` を触る前に、このブランチを一時的な場所に clone して、そこで試す。

```sh
tmp=$(mktemp -d)
git clone -q --branch engine/step9-touch-updated . "$tmp/my-note"
cd "$tmp/my-note"

# clone には .git/hooks/pre-commit がない（サンプルだけ）ので、git-secrets の代わりの行を入れておく
printf '#!/usr/bin/env bash\necho "（ここで git-secrets が動く）"\n' > .git/hooks/pre-commit

./setting.sh
./setting.sh > /dev/null      # 2回目を実行しても、差し込まれるのは1行だけ
cat .git/hooks/pre-commit
# #!/usr/bin/env bash
# "$(git rev-parse --show-toplevel)/engine/hooks/touch-updated.sh" || exit 1
# echo "（ここで git-secrets が動く）"
```

### 試すこと

最初のコミットでは、フックの `cargo run` が clone の中でエンジンをビルドするので、少し時間がかかる（`--quiet` なので何も表示されずに待つ）。

```sh
# ① 普通のコミット: updated が今日になってコミットされる
echo "追記" >> notes/src/moc.md
git add notes/src/moc.md
git commit -qm "test: updated"
# updated を 2026-12-13 にしました: notes/src/moc.md
# （ここで git-secrets が動く）
git show HEAD:notes/src/moc.md | sed -n 3p
# updated: 2026-12-13

# ② すでに今日なら何もしない（表示もない）
echo "追記2" >> notes/src/moc.md
git commit -qam "test: already today"
# （ここで git-secrets が動く）

# ③ 部分ステージは止まる
echo "追記3" >> notes/src/moc.md
git add notes/src/moc.md
echo "追記4" >> notes/src/moc.md
git commit -qm "test: partial"; echo "exit=$?"
# エラー: ステージしていない変更があるノートの updated は書き換えられません:
#   notes/src/moc.md
#   原因: ...
# exit=1
git checkout -- notes/src/moc.md && git reset -q --hard

# ④ 壊れたノートは止まる
printf -- '---\ncreated: 2026-12-01\n# 壊れたノート\n' > notes/src/broken.md
git add notes/src/broken.md
git commit -qm "test: broken"; echo "exit=$?"
# エラー: broken.md: frontmatter が閉じられていません
#   原因: 1行目が `---` ですが、終わりの `---` 行が見つかりません。
#   対処: frontmatter の最後に `---` だけの行を追加してください。
# 1 件中 1 件のノートを書き換えられませんでした
# exit=1

# ⑤ git-secrets の行が失敗したら、今までどおりコミットが止まる
git reset -q --hard && rm -f notes/src/broken.md
sed -i '' 's/^echo .*/false/' .git/hooks/pre-commit     # 3行目を必ず失敗する false にする
echo "追記5" >> notes/src/moc.md
git commit -qam "test: secrets"; echo "exit=$?"
# exit=1
```

（`notes/src/moc.md` を例にしたが、どのノートでもよい。`2026-12-13` は実行した日の日付になる）

確かめ終わったら、一時的な clone を消す。

```sh
cd ~/ghq/github.com/jacoloves/my-note
rm -rf "$tmp"
```

### 本物に入れる

```sh
cat .git/hooks/pre-commit          # 入れる前の中身（git-secrets の行）を見ておく
./setting.sh
cat .git/hooks/pre-commit
# #!/usr/bin/env bash
# "$(git rev-parse --show-toplevel)/engine/hooks/touch-updated.sh" || exit 1
# git secrets --pre_commit_hook -- "$@"
```

会社のマシンなど、ほかの clone でも、このブランチがマージされた後に `./setting.sh` を実行し直す。

---

## 手順12: PR

```sh
git push -u origin engine/step9-touch-updated
gh pr create --base master
```

---

## この step で決めなかったこと（後の step へ）

| 論点 | 今の扱い | どこで扱うか |
|---|---|---|
| `git commit <パス>` の後の `git status` | コミットは正しいが、本物のインデックスに書き換え前の内容が残り、`MM` と表示される（`git add` すればそろう） | 困ったら。部分ステージの案 B（インデックスを直接書き換える）と一緒に検討する |
| 部分ステージ | コミットを止める | `git add -p` を使いたくなったら案 B |
| リンクを足しただけの変更 | ほかの変更と同じく `updated` が変わる（AGENTS.md の「既存ノートにリンクを張る」でも変わる） | 「内容の更新だけ」にしたくなったら、`--no-verify` で飛ばすか、対象の判定を考える |
| フックを入れていない環境 | 手で書く（今までどおり） | ― |
| GitHub の Web 画面からの編集 | フックは動かない | 必要なら GitHub Actions で検査する |
| `updated` の値の空白の付け方 | `updated: <日付>` の形に直す | ― |
| フックの初回のビルド時間 | 初回の `cargo run` はエンジン全体をビルドする | 気になったら `cargo build --release` したバイナリを直接呼ぶ |

## 次の step

残りの候補は、ブラウザの自動リロード（step7 で見送り）と、X の投稿の埋め込み（AGENTS.md「ステータスURLは単独の行に貼り（エンジンが埋め込みに変換する予定）」）。
