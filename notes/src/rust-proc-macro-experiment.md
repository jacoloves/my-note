---
created: 2026-12-05
updated: 2026-12-05
---

# 手続きマクロの実験（deriveを自作して展開結果を見る）

[[rust-proc-macro|手続きマクロ]]の動きを、自作の`TypeName` deriveで確かめた記録。

## 環境

- macOS (aarch64)、rustc / cargo 1.92.0（stable）
- syn 3.0.10、quote 1.0.47、proc-macro2 1.0.107
- cargo-expand 1.0.127

## 素材

```
pm/
├── Cargo.toml          # workspace（members = ["type-name-derive", "app"]）
├── type-name-derive/   # proc-macro = true。依存は syn = "3", quote = "1"
└── app/                # type-name-derive を path 依存
```

マクロ本体は[[rust-proc-macro]]の`TypeName`と同じ。使う側:

```rust
use type_name_derive::TypeName;

#[derive(TypeName)]
struct User;

#[derive(TypeName)]
struct Wrapper<T>(T);

fn main() {
    println!("{}", User::type_name());
    println!("{}", Wrapper::<i32>::type_name());
    let _ = Wrapper(1).0;
    let _ = User;
}
```

`cargo run -p app`の出力:

```
User
Wrapper
```

## 躓いた点

`cargo install cargo-expand`は、最新の 1.0.129 が rustc 1.96 以上を要求して失敗した。バージョンを指定して解決。

```sh
cargo install cargo-expand --version 1.0.127 --locked
```

## 展開結果

`cargo expand -p app`（nightlyツールチェーンは入れずに実行できた）。抜粋:

```rust
struct User;
impl User {
    pub fn type_name() -> &'static str {
        "User"
    }
}
struct Wrapper<T>(T);
impl<T> Wrapper<T> {
    pub fn type_name() -> &'static str {
        "Wrapper"
    }
}
```

標準の`#[derive(Debug, Clone)]`を`struct Wrapper<T>(T);`に付けた場合:

```rust
struct Wrapper<T>(T);
#[automatically_derived]
impl<T: ::core::fmt::Debug> ::core::fmt::Debug for Wrapper<T> {
    #[inline]
    fn fmt(&self, f: &mut ::core::fmt::Formatter) -> ::core::fmt::Result {
        ::core::fmt::Formatter::debug_tuple_field1_finish(f, "Wrapper", &&self.0)
    }
}
#[automatically_derived]
impl<T: ::core::clone::Clone> ::core::clone::Clone for Wrapper<T> {
    #[inline]
    fn clone(&self) -> Wrapper<T> {
        Wrapper(::core::clone::Clone::clone(&self.0))
    }
}
```

## 失敗させてみる

union と、バリアントのないenumにも`TypeName`はそのまま使えた（`U E`と出力）。

定義したクレート自身で使うとエラー:

```
error: can't use a procedural macro from the same crate that defines it
```

マクロ内で型名が`User`のときに`panic!`させると、derive の位置を指すコンパイルエラーになる:

```
error: proc-macro derive panicked
  = help: message: User には使えません
```

このとき`impl`が生成されないので、`User::type_name`が見つからないエラー（E0599）も続けて出た。

## 読み取れること

- 元の定義は残り、`impl`が直後に追加される。
- `stringify!(#name)`は展開結果では文字列リテラル`"User"`になっている。
- `split_for_impl()`でジェネリック型にも`impl<T>`が付く。自作マクロは書いた通りの境界しか付かない。
- [[rust-derive|標準のderive]]は型パラメータに`T: Debug` / `T: Clone`の境界を付ける。

#rust
