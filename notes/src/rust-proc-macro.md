---
created: 2026-12-05
updated: 2026-12-05
---

# Rustの手続きマクロ（コードを受け取ってコードを返す関数）

手続きマクロ（procedural macro）は、コンパイル時に実行されるRustの関数。トークン列（`TokenStream`）を受け取り、トークン列を返す。

## 3つの種類

| 種類 | 呼び出し方 | 定義する属性 | 関数の形 | 入力のコード |
|---|---|---|---|---|
| 関数風 | `name!(...)` | `#[proc_macro]` | `fn(TokenStream) -> TokenStream` | 呼び出し全体が出力に置き換わる |
| derive | `#[derive(Name)]` | `#[proc_macro_derive(Name)]` | `fn(TokenStream) -> TokenStream` | 残る。出力は後ろに追加される |
| 属性 | `#[name(...)]` | `#[proc_macro_attribute]` | `fn(TokenStream, TokenStream) -> TokenStream` | アイテムが出力に置き換わる |

- 属性マクロの第1引数は属性の括弧の中身（なければ空）、第2引数は属性を付けたアイテム。
- derive を付けられるのは struct、enum、union だけ（[[rust-derive|derive]]）。

```mermaid
flowchart LR
    S["ソースコード"] -->|TokenStream| M["手続きマクロ<br/>（コンパイル時に実行）"]
    M -->|TokenStream| E["展開後のコード"]
    E --> C["コンパイル"]
```

## 定義する場所

`proc-macro`型の専用クレートが必要で、関数はクレートのルートに`pub`で置く。定義したクレート自身では使えない。

```toml
[lib]
proc-macro = true

[dependencies]
syn = "3"
quote = "1"
```

## syn と quote

`TokenStream`を直接扱う代わりに、次のクレートを組み合わせる。

| クレート | 役割 |
|---|---|
| `syn` | トークン列を構文木（`DeriveInput`、`Item`、`Expr`など）にパースする |
| `quote` | `quote!`でコードの形のままトークン列を組み立てる。`#var`で値を埋め込む |
| `proc-macro2` | `proc_macro`の型のラッパー。単体テストや`build.rs`など、マクロの外でも使える。`syn`と`quote`の土台 |

型名を返すメソッドを生やすderiveの例。

```rust
// マクロ側のクレート
use proc_macro::TokenStream;
use quote::quote;
use syn::{parse_macro_input, DeriveInput};

#[proc_macro_derive(TypeName)]
pub fn type_name_derive(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = &input.ident; // 型の名前
    // ジェネリック型にも対応できるように分解する
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();

    quote! {
        impl #impl_generics #name #ty_generics #where_clause {
            pub fn type_name() -> &'static str {
                ::core::stringify!(#name)
            }
        }
    }
    .into()
}
```

```rust
// 使う側のクレート
#[derive(TypeName)]
struct User;

assert_eq!(User::type_name(), "User");
```

## ヘルパー属性

derive マクロは`attributes(...)`で、フィールドやバリアントに書ける属性を宣言できる。それ自体は何もしない目印で、マクロが読み取って使う。[[rust-thiserror|thiserror]]の`#[error]`や`#[from]`がこれ。

```rust
#[proc_macro_derive(MyTrait, attributes(helper))]
```

## 注意点

- **非衛生的（unhygienic）** — 出力は呼び出し元にそのまま書いたのと同じ扱いになる。呼び出し元の名前と衝突しないように、`::core::option::Option`のような絶対パスや、被りにくい名前を使う。
- **エラーの返し方** — `panic`するか、`compile_error!`の呼び出しを出力すると、コンパイルエラーになる。無限ループは検出されず、コンパイラが止まらなくなる。
- **実行権限** — コンパイラと同じ権限で動き、ファイルなどにアクセスできる。`build.rs`と同じセキュリティ上の注意が要る。

## 展開結果を見る（cargo-expand）

```sh
cargo install cargo-expand
cargo expand              # クレート全体を展開
cargo expand path::to::module
```

実際に展開した記録は[[rust-proc-macro-experiment|手続きマクロの実験]]。

展開結果をテキストにする過程で情報が落ちるので、デバッグ補助として使う。展開後のコードがコンパイルできる保証や、同じ動作をする保証はない。

#rust

## 出典

- [Procedural Macros - The Rust Reference](https://doc.rust-lang.org/reference/procedural-macros.html)
- [syn - docs.rs](https://docs.rs/syn/latest/syn/)
- [quote - docs.rs](https://docs.rs/quote/latest/quote/)
- [proc-macro2 - docs.rs](https://docs.rs/proc-macro2/latest/proc_macro2/)
- [cargo-expand](https://github.com/dtolnay/cargo-expand)
