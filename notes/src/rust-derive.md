---
created: 2026-12-05
updated: 2026-12-06
---

# Rustの`derive`（トレイト実装の自動生成）

`#[derive(...)]`は、型の定義を元にトレイト実装などのコードをコンパイル時に生成させる属性。付けられるのは struct、enum、union だけ。

```rust
#[derive(Debug, Clone, PartialEq)]
struct Point {
    x: i32,
    y: i32,
}

let a = Point { x: 1, y: 2 };
let b = a.clone();        // Clone
assert_eq!(a, b);         // PartialEq（比較）と Debug（失敗時の表示）
println!("{b:?}");        // Debug → Point { x: 1, y: 2 }
```

## 標準で使えるderive

| トレイト | できること | 生成される実装の動き | 前提 |
|---|---|---|---|
| `Debug` | `{:?}`で表示 | 型の中身をデバッグ表示する | |
| `Clone` | `.clone()`で複製 | 各フィールドの`clone`を呼ぶ | 全フィールドが`Clone` |
| `Copy` | 代入や引数渡しで[[rust-ownership|ムーブ]]せずコピー | メソッドはない（目印のトレイト） | 全フィールドが`Copy`、型が`Clone` |
| `PartialEq` | `==` `!=` | structは全フィールドが等しければ等しい。enumは同じバリアント同士が等しい（中身も比較する） | 全フィールドが`PartialEq` |
| `Eq` | 完全な同値関係であることの表明 | メソッドはない | `PartialEq` |
| `PartialOrd` | `<` `>` など | フィールドを定義順に比較 | `PartialEq` |
| `Ord` | 全順序（`sort()`、[[rust-btreemap|BTreeMap]]のキーなど） | `PartialOrd`と同じ順序 | `PartialOrd`と`Eq` |
| `Hash` | `HashMap`/`HashSet`のキー | 各フィールドのハッシュを組み合わせる | 全フィールドが`Hash` |
| `Default` | `T::default()` | 各フィールドの`default`を呼ぶ | 全フィールドが`Default`（structの場合） |

- `f64`は`NaN != NaN`なので`Eq`を実装していない。`f64`を持つ型は`Eq`も`Ord`もderiveできない。
- `PartialOrd`/`Ord`では、**定義の順番が比較結果になる**。フィールドやバリアントを並べ替えると挙動が変わる。

```rust
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Level {
    Low,  // 先に書いた方が小さい
    High,
}

assert!(Level::Low < Level::High);
```

### enumの`Default`

どれを既定値にするかを`#[default]`で指定する（Rust 1.62 以降）。指定できるのは値を持たないバリアント（unit variant）で、`#[non_exhaustive]`が付いたバリアントは不可。

```rust
#[derive(Default)]
enum Mode {
    #[default]
    Normal,
    Verbose,
}
```

## ジェネリック型の境界

derive が生成する実装には、型パラメータへの境界が付く。

```rust
#[derive(Clone)]
struct Wrapper<T>(T);

// 生成されるのはおおよそこれ
impl<T: Clone> Clone for Wrapper<T> { /* ... */ }
```

`Wrapper<T>`が`Clone`になるのは、`T`が`Clone`のときだけ。

境界はフィールドの型ではなく型パラメータに付くので、不要な制約になることがある。次の例では、関数ポインタ`fn() -> T`は`T`に関係なくコピーできるのに、`T: Copy` / `T: Clone`が要求される。避けるには手で`impl`を書く。

```rust
#[derive(Copy, Clone)]
struct Generate<T>(fn() -> T);
```

## 自作のderive

標準以外の derive は[[rust-proc-macro|手続きマクロ]]で作られる。[[rust-thiserror|thiserror]]の`Error`はその一例。

#rust

## 出典

- [derive - The Rust Reference](https://doc.rust-lang.org/reference/attributes/derive.html)
- [Procedural Macros - The Rust Reference](https://doc.rust-lang.org/reference/procedural-macros.html)
- [Appendix C: Derivable Traits - The Rust Programming Language](https://doc.rust-lang.org/book/appendix-03-derivable-traits.html)
- [Clone - Rust標準ライブラリ](https://doc.rust-lang.org/std/clone/trait.Clone.html)
- [Default - Rust標準ライブラリ](https://doc.rust-lang.org/std/default/trait.Default.html)
