---
created: 2026-12-29
updated: 2026-12-29
---

# Rustの`src/bin/`（Cargoのバイナリ自動検出）

`src/bin/`に`.rs`ファイルを置くだけで、Cargoが追加のバイナリとして認識する。フォルダを作る専用コマンドはなく、普通に`mkdir`でよい。`Cargo.toml`の編集も不要。

## ディレクトリ構成

```text
my-project/
├── Cargo.toml
└── src/
    ├── main.rs          # デフォルトのバイナリ（パッケージ名と同じ名前）
    ├── lib.rs           # あれば、ライブラリ crate
    └── bin/             # 追加のバイナリ置き場
        ├── tool_a.rs        # → バイナリ名 tool_a
        └── tool_b/          # → バイナリ名 tool_b（ディレクトリ名）
            ├── main.rs
            └── helper.rs
```

- `src/main.rs`がデフォルトのバイナリ。`cargo new <name>`が最初に作る。
- `src/bin/*.rs`は1ファイル1バイナリ。バイナリ名はファイル名。
- 複数ファイルにしたいときは`src/bin/<名前>/main.rs`と補助モジュールを置く。バイナリ名はディレクトリ名になる。

## パッケージの作り方（`cargo new`と`cargo init`）

どちらも`Cargo.toml`・`src/main.rs`・`.gitignore`など同じ種類のものを作る。違いは作る場所だけで、どちらを使うべきという決まりはない。

| | `cargo new <name>` | `cargo init` |
|---|---|---|
| 作る場所 | 新しいディレクトリ`<name>/`を作り、その中に置く | すでにあるディレクトリ（通常はカレント）に置く |
| 典型的な流れ | `cargo new foo && cd foo` | `mkdir foo && cd foo && cargo init` |
| 向く場面 | 空の状態から新規に始める。既存リポジトリ内に別crateを足す | `ghq`やcloneで作った既存のリポジトリ、すでにファイルがあるディレクトリ |

`--lib`や`--vcs none`などのオプションは両方で使える。`ghq`でリポジトリを先に作る運用なら`cargo init`が流れに合う（これは違いからの推測。公式の推奨ではない）。

## ビルドと実行

```bash
cargo run                  # main.rs のバイナリ
cargo run --bin tool_a     # src/bin/tool_a.rs のバイナリ
cargo build --bins         # すべてのバイナリをビルド
```

バイナリが複数あるときは`--bin <名前>`で指定する。省略時の対象は`Cargo.toml`の`default-run`で決められる。

## 自動検出を使わない場合

別の場所に置きたいときや名前を変えたいときは、`Cargo.toml`に`[[bin]]`を書く。

```toml
[[bin]]
name = "foo"
path = "src/tools/foo.rs"
```

自動検出そのものを止める`autobins = false`もある。

## 注意

- `target/debug/`や`target/release/`にできる実行ファイルはビルド成果物。ソースを置く`src/bin/`とは別物。
- 「`src/bin/`直下のファイルしか見ない」と書く第三者の記事があったが、公式ガイドはサブディレクトリの`main.rs`も認識すると説明している。公式を採用した。

## 出典

- [Package Layout - The Cargo Book](https://doc.rust-lang.org/cargo/guide/project-layout.html)
- [Cargo Targets - The Cargo Book](https://doc.rust-lang.org/cargo/reference/cargo-targets.html)
- [The Manifest Format（default-run）- The Cargo Book](https://doc.rust-lang.org/cargo/reference/manifest.html)
- [cargo build（--bins）- The Cargo Book](https://doc.rust-lang.org/cargo/commands/cargo-build.html)
- [Cargo new vs. cargo init - Rust users forum](https://users.rust-lang.org/t/cargo-new-vs-cargo-init/40794)
- [cargo-init(1) - man page](https://man.archlinux.org/man/extra/rust/cargo-init.1.en)
- [cargo-new(1) - man page](https://manpages.debian.org/testing/cargo/cargo-new.1.en.html)
- [Conventions - Rust By Example](https://doc.rust-lang.org/rust-by-example/cargo/conventions.html)

#rust #cargo
