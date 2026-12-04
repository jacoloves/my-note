---
created: 2026-12-04
updated: 2026-12-04
---

# Rustの`unwrap()`（中身を取り出し、なければpanic）

`Option<T>`と`Result<T, E>`から中身の`T`を取り出すメソッド。取り出せない場合はpanicする。

| 型 | 成功 | panicする場合 |
|---|---|---|
| `Option<T>` | `Some(v)` → `v` | `None` |
| `Result<T, E>` | `Ok(v)` → `v` | `Err(e)`（`e`の内容がメッセージに出る） |

`Result::unwrap`はエラーを表示するので`E: Debug`が必要。

`match`で書くとおおよそこうなる。

```rust
let v = match opt {
    Some(v) => v,
    None => panic!("値がない"),
};
```

panicは回復できないエラー向けの仕組みなので、標準ライブラリのドキュメントは`unwrap`の使用を一般には勧めていない。

## `expect()`

panic時のメッセージを指定できる版。推奨は「**なぜ値があるはずなのか**」を書くこと（前提条件スタイル）。"should"を使うと書きやすい。

```rust
let path = std::env::var("IMPORTANT_PATH")
    .expect("env variable `IMPORTANT_PATH` should be set by `wrapper_script.sh`");
```

エラー内容を言い直すスタイル（「環境変数が読めない」など）もあるが、元のエラーと情報が重複しがち。

## 使ってよい場面

The Rust Programming Languageが挙げているもの。

- **サンプルコード・プロトタイプ** — エラー処理を後回しにする目印になる。
- **テスト** — 失敗したらテストが落ちるのが正しい挙動。
- **コンパイラより人間のほうが情報を持っている** — `Err`にならないと保証できる場合。

```rust
use std::net::IpAddr;

let home: IpAddr = "127.0.0.1"
    .parse()
    .expect("Hardcoded IP address should be valid");
```

不正な入力やレート制限のように、失敗が想定されるものは`Result`で返す。panicは契約違反や壊れた状態に使う。

## 代わりの書き方

| 書き方 | 失敗時 | 使いどころ |
|---|---|---|
| `?` | 呼び出し元に返す | 失敗を上に任せる |
| `match` / `if let` / `let ... else` | 自分で分岐 | その場で処理する |
| `unwrap_or(x)` | `x`を使う | 安い固定値がある |
| `unwrap_or_else(f)` | `f`の結果を使う | 代替値の生成にコストがある |
| `unwrap_or_default()` | `T::default()` | `T: Default`で既定値でよい |

`unwrap_or`の引数は**成功時でも評価される**。`unwrap_or_else`は失敗時だけ呼ばれる。

```rust
let a = opt.unwrap_or(expensive()); // Some でも expensive() が走る
let b = opt.unwrap_or_else(|| expensive()); // None のときだけ
// Result の unwrap_or_else はエラーを受け取れる
let c = res.unwrap_or_else(|e| {
    eprintln!("失敗: {e}");
    0
});
```

`?`で返すエラー型を自分で定義するなら[[rust-thiserror|thiserror]]が使える。

## 名前が似ているもの

- `unwrap_err()` / `expect_err()` — 逆に`Err`の中身を取り出す。`Ok`ならpanic（`T: Debug`が必要）。
- `unwrap_unchecked()` — `unsafe`。確認をしないので、`None` / `Err`に対して呼ぶと**未定義動作**。

## Clippyで検出する

`unwrap_used` / `expect_used`というlintがある。`restriction`グループなので既定では無効。

```toml
# Cargo.toml
[lints.clippy]
unwrap_used = "deny"
```

テストでは許可したい場合は`clippy.toml`で指定する（どちらも既定は`false`）。

```toml
# clippy.toml
allow-unwrap-in-tests = true
allow-expect-in-tests = true
```

#rust

## 出典

- [Option - Rust標準ライブラリ](https://doc.rust-lang.org/std/option/enum.Option.html)
- [Result - Rust標準ライブラリ](https://doc.rust-lang.org/std/result/enum.Result.html)
- [std::error（Common Message Styles）](https://doc.rust-lang.org/std/error/index.html)
- [To panic! or Not to panic! - The Rust Programming Language](https://doc.rust-lang.org/book/ch09-03-to-panic-or-not-to-panic.html)
- [Clippy lint configuration](https://github.com/rust-lang/rust-clippy/blob/master/book/src/lint_configuration.md)
- [Clippy methods lint ソース](https://github.com/rust-lang/rust-clippy/blob/master/clippy_lints/src/methods/mod.rs)
