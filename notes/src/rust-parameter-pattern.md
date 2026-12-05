---
created: 2026-12-06
updated: 2026-12-06
---

# Rustの関数引数のパターン

関数の引数の位置にはパターンを書ける。構造体パターンの`..`を使うと、使わないフィールドを省略できる。

```rust
struct Config {
    name: String,
    port: u16,
    debug: bool,
}

// port だけを取り出し、残りのフィールドは .. で省略する
fn show_port(Config { port, .. }: &Config) {
    println!("{port}"); // port の型は &u16
}
```

呼び出し側は`show_port(&config)`のように、構造体を丸ごと渡す。

## 省略できるもの・できないもの

`..`で省けるのはパターン内のフィールドや要素だけ。引数の型注釈は省けない。

| 書き方 | 可否 | 意味 |
|---|---|---|
| `fn f(Config { port, .. }: Config)` | ○ | 残りのフィールドを無視 |
| `fn f(Config { .. }: Config)` | ○ | 何も束縛しない |
| `fn f((first, ..): (i32, i32, i32))` | ○ | タプルの残りを無視 |
| `fn f(_: Config)` | ○ | 引数全体を無視 |
| `fn f(Config { port, .. })` | × | 型注釈は必須 |
| `fn f(..)` | × | 引数リストは省略できない |

## 注意点

- 引数に書けるのは反駁不可能（必ずマッチする）なパターンだけ。`Some(x): Option<i32>`はコンパイルエラーになる。
- 別モジュールの非公開フィールドは名前で取り出せない。外部クレートの`#[non_exhaustive]`な構造体は`..`が必須。
- `Config { name, .. }: Config`のように値で受けて`String`などを束縛すると、呼び出し側の値は[[rust-ownership|ムーブ]]される。残したい場合は`&Config`で受ける（[[rust-reference|参照と借用]]）。
- `..`があると、後でフィールドが増えてもコンパイルエラーにならない。全フィールドの処理を保証したい場合は全部列挙する。

## 使い分け

| 方式 | 長所 | 短所 |
|---|---|---|
| 引数で分解する | 使うフィールドがシグネチャで分かる | フィールドが多いとシグネチャが長い |
| `config: &Config`で受ける | シンプルで、構造体全体も使える | 何を使うかは本文を読まないと分からない |
| `port: u16`だけを受ける | 依存が最小でテストしやすい | 呼び出し側で取り出す必要がある |

## 出典

- [The Rust Reference: Patterns](https://doc.rust-lang.org/reference/patterns.html)
- [Rust By Example: destructure structures](https://doc.rust-lang.org/rust-by-example/flow_control/match/destructuring/destructure_structures.html)

コード例は手元でコンパイルして確かめてはいない。

#rust
