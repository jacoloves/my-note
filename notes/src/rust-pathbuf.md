---
created: 2026-12-04
updated: 2026-12-09
---

# Rustの`PathBuf`（所有する可変なパス）

`std::path::PathBuf`は、[[rust-ownership|所有権]]を持つ可変なパス型。[[rust-reference|借用]]側の`std::path::Path`と対になる。

| 所有・可変 | 借用 | 中身 |
|---|---|---|
| `String` | `str` | UTF-8 が保証された文字列 |
| `OsString` | `OsStr` | OS のネイティブ文字列（UTF-8 とは限らない） |
| `PathBuf` | `Path` | パス（内部は`OsString` / `OsStr`） |

`PathBuf`は`Deref<Target = Path>`を実装しているので、`Path`のメソッドはすべて`PathBuf`から呼べる。

## 使い分け

- 引数で受け取るだけなら`&Path`か`impl AsRef<Path>`（`&str`、`String`、`PathBuf`をそのまま渡せる）。
- 構造体に保持する、組み立てて返す場合は`PathBuf`。

```rust
use std::path::{Path, PathBuf};

// 受け取りは AsRef<Path>、返すのは所有型の PathBuf
fn config_path(home: impl AsRef<Path>) -> PathBuf {
    home.as_ref().join(".config").join("app.toml")
}
```

## 作り方

```rust
let a = PathBuf::from("/tmp/file.txt");
let b: PathBuf = ["/tmp", "dir", "file.txt"].iter().collect();

let mut c = PathBuf::from("/tmp");
c.push("file.txt"); // /tmp/file.txt
```

`collect()`は内部で`push`を繰り返すので、下記の`push`の注意点がそのまま当てはまる。

## 変更するメソッド

| メソッド | 動作 | 戻り値 |
|---|---|---|
| `push(p)` | 末尾に`p`を追加 | なし |
| `pop()` | 親ディレクトリに切り詰める。親がなければ何もしない | `bool` |
| `set_file_name(n)` | 最後の要素を差し替える。ファイル名がなければ`push`と同じ | なし |
| `set_extension(e)` | 拡張子を追加・置換。`""`なら削除。ファイル名がなければ何もしない | `bool` |
| `add_extension(e)` | 拡張子を後ろに足す（Rust 1.91 以降） | `bool` |

`join`、`with_file_name`、`with_extension`は、元を変えずに新しい`PathBuf`を返す版。

## 落とし穴

### 絶対パスを`push` / `join`すると置き換わる

```rust
let p = Path::new("/etc").join("/bin/sh");
assert_eq!(p, PathBuf::from("/bin/sh")); // /etc は消える
```

外部入力を連結する場合は注意。`..`もそのまま連結されるので、`join`だけではベースディレクトリの外に出ることを防げない（パストラバーサル）。URL から来たパスなら、`%2E%2E` のようにエンコードで隠した `..` もあるので、[[percent-encoding|デコードしてから検査する]]。`push`は引数内の区切り文字も検査しない。

Windows では、プレフィックスのないルート（`\windows`）は元のプレフィックス（`C:`など）だけを残して置き換え、ルートのないプレフィックスは全体を置き換える。

### `set_extension`は最後の拡張子だけを見る

```rust
let p = Path::new("foo.tar.gz");
assert_eq!(p.extension().unwrap(), "gz");
assert_eq!(p.file_stem().unwrap(), "foo.tar");
assert_eq!(p.with_extension("xz"), PathBuf::from("foo.tar.xz"));
```

- `.config`のようなドット始まりだけのファイル名は、拡張子なし扱い。
- 引数にパス区切り文字が含まれると panic する。

### 比較はコンポーネント単位

```rust
// 重複した区切りと末尾の区切りは無視される
assert_eq!(Path::new("a//b/"), Path::new("a/b"));

// starts_with は文字列の前方一致ではない
assert!(Path::new("/etc/passwd").starts_with("/etc"));
assert!(!Path::new("/etc/passwd").starts_with("/e"));
```

`..`は解決されないので、`a/c`と`a/b/../c`は別のパス。途中の`.`は取り除かれるが、先頭の`./`は残る。

ファイルシステム上で`..`やシンボリックリンクを解決するには`canonicalize()`を使う（パスが実在しないとエラー）。

### 文字列への変換は失敗しうる

`to_str()`の`None`を[[rust-unwrap|unwrap()]]すると、UTF-8でないパスでpanicする。

| メソッド | 戻り値 | UTF-8 でない場合 |
|---|---|---|
| `to_str()` | `Option<&str>` | `None` |
| `to_string_lossy()` | `Cow<str>` | `U+FFFD`に置換 |
| `display()` | 表示用の型 | 表示時に置換されることがある |

`PathBuf`は`Display`を実装していないので、`println!("{}", path.display())`のように書く。
[[rust-thiserror|thiserror]]の`#[error("...")]`内では例外的に`{path}`と直接書ける。

### `exists()`はエラーも`false`になる

権限エラーなどでも`false`を返す。区別したい場合は`try_exists()`（`io::Result<bool>`）を使う。どちらも確認後に状態が変わる可能性（TOCTOU）は残る。

#rust

## 出典

- [PathBuf - Rust標準ライブラリ](https://doc.rust-lang.org/std/path/struct.PathBuf.html)
- [Path - Rust標準ライブラリ](https://doc.rust-lang.org/std/path/struct.Path.html)
- [std/path.rs ソース](https://doc.rust-lang.org/stable/src/std/path.rs.html)
