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
- [Conventions - Rust By Example](https://doc.rust-lang.org/rust-by-example/cargo/conventions.html)

#rust #cargo
