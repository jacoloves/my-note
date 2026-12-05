---
created: 2026-12-04
updated: 2026-12-05
---

# Rustの`thiserror`（エラー型の定型コードを生成するderive）

`thiserror::Error`は、標準の`std::error::Error`の実装を生成する[[rust-derive|deriveマクロ]]。自分でエラー型を定義するときに使う。

```toml
[dependencies]
thiserror = "2"
```

## 何が便利か

エラー型をまともに作るには、本来次の実装が要る。

| 必要な実装 | 役割 | thiserrorでの書き方 |
|---|---|---|
| `Display` | エラーメッセージ | `#[error("...")]` |
| `Error::source()` | 原因のエラーを辿る | `#[source]`、または`source`という名前のフィールド |
| `From<T>` | `?`で自動変換する | `#[from]` |

手書きした場合:

```rust
use std::{error::Error, fmt, io};

#[derive(Debug)]
enum ConfigError {
    Io(io::Error),
    MissingKey(String),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(_) => write!(f, "設定ファイルの読み込みに失敗"),
            Self::MissingKey(k) => write!(f, "キー {k} がない"),
        }
    }
}

impl Error for ConfigError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            Self::MissingKey(_) => None,
        }
    }
}

impl From<io::Error> for ConfigError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}
```

thiserrorなら同じことがこれで済む。

```rust
use thiserror::Error;

#[derive(Debug, Error)]
enum ConfigError {
    #[error("設定ファイルの読み込みに失敗")]
    Io(#[from] std::io::Error),

    #[error("キー {0} がない")]
    MissingKey(String),
}

fn load(path: &std::path::Path) -> Result<String, ConfigError> {
    let text = std::fs::read_to_string(path)?; // io::Error → ConfigError::Io
    Ok(text)
}
```

## なぜ重用されるのか

- **定型コードが消える** — バリアントを増やすとき、定義とメッセージを1か所に書くだけでよい。
- **公開APIに現れない** — 生成されるのは普通の`std::error::Error`実装。利用者はthiserrorを意識せず、手書き実装との切り替えも破壊的変更にならない。
- **呼び出し側が分岐できる** — 自分で定義したenumがそのまま返るので、`match`で原因ごとに処理を変えられる。
- **原因の連鎖が残る** — `source()`が繋がるので、上位のエラーから根本原因まで辿れる。

[[rust-unwrap|unwrap()]]でpanicさせず、`?`で呼び出し元に返すときのエラー型になる。

「公開APIに現れない」はドキュメントの記述。他の3点は機能から整理した解釈。

## 属性

### `#[error("...")]`

| 書き方 | 展開 |
|---|---|
| `{var}` | `self.var`を`Display`で出力 |
| `{0}` | `self.0`を`Display`で出力 |
| `{var:?}` | `Debug`で出力 |

追加の引数には式も書ける。引数内でフィールドを参照するときは`.var`、`.0`と書く。

```rust
#[error("不正な値 {0} (上限 {max})", max = i32::MAX)]
TooLarge(u32),
```

`Path` / `PathBuf`のフィールドは`Display`を実装していないが、`{path}`と書けば内部で`display()`が呼ばれる（[[rust-pathbuf|PathBuf]]）。

```rust
#[error("{path} が読めない")]
Read {
    path: std::path::PathBuf,
    source: std::io::Error, // 名前が source なので原因扱い
},
```

### `#[from]`と`#[source]`

- `#[source]`は`source()`が返すフィールドを指定する。
- `#[from]`は`From`実装を生成し、`#[source]`も兼ねる。
- `#[from]`を付けたバリアントには、原因（と任意でbacktrace）以外のフィールドを持たせられない。

パスなどの文脈情報を持たせたい場合は`#[from]`を使わず、`map_err`で詰める。

```rust
let text = std::fs::read_to_string(&path)
    .map_err(|source| ConfigError::Read { path: path.clone(), source })?;
```

同じ元の型に対する`From`は1つしか実装できないので、`io::Error`を操作ごとに区別したい場合もこの形になる。

### `#[error(transparent)]`

`Display`と`source()`を内側のエラーにそのまま委譲する。「その他」バリアントに使う。

```rust
#[error(transparent)]
Other(#[from] anyhow::Error),
```

公開型を不透明なラッパーにして、内部のenumを後から自由に変える使い方もある。

```rust
#[derive(Error, Debug)]
#[error(transparent)]
pub struct PublicError(#[from] ErrorRepr); // ErrorRepr は非公開
```

### backtrace

型名が`Backtrace`のフィールドは自動で検出され、`Error::provide()`で提供される。`provide()`を使う機能なので nightly が必要。

## anyhowとの使い分け

| | thiserror | anyhow |
|---|---|---|
| 目的 | 専用のエラー型を定義する | どんなエラーもまとめて扱う |
| 呼び出し側の分岐 | `match`できる | ダウンキャストが必要 |
| 主な用途 | ライブラリ的なコード | アプリケーション的なコード |

基準は「呼び出し側に何のエラーかを伝えたいか」。

#rust

## 出典

- [thiserror - docs.rs](https://docs.rs/thiserror/latest/thiserror/)
- [thiserror README](https://github.com/dtolnay/thiserror)
- [thiserror src/display.rs](https://github.com/dtolnay/thiserror/blob/master/src/display.rs)
