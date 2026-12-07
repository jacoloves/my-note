---
created: 2026-12-06
updated: 2026-12-08
---

# Rustの参照と借用

`&`は主に参照（reference）を表す。参照は[[rust-ownership|所有権]]を持たずに値を指すポインタで、参照を作ることを借用（borrow）と呼ぶ。

```rust
fn length(s: &String) -> usize {  // 型の & : String への参照を受け取る
    s.len()
}

fn main() {
    let name = String::from("rust");
    let n = length(&name);        // 式の & : name への参照を作る
    println!("{name} {n}");       // 所有権は移っていないので、まだ使える
}
```

## 書く場所で変わる`&`の意味

| 場所 | 例 | 意味 |
|---|---|---|
| 型 | `x: &i32` | `i32`への参照型 |
| 式 | `&value` | 参照を作る |
| パターン | `let &n = &5;` | 参照を外して中の値を取り出す（`n`は`i32`） |
| 2項演算子 | `a & b` | ビットAND（参照とは無関係。[[bit-operation]]） |

構造体への参照を、`&`を含まない構造体パターンで受けると、束縛される変数は参照になる（[[rust-parameter-pattern|関数引数のパターン]]）。

## `&T`と`&mut T`

| 種類 | 読み取り | 書き換え | 同時に持てる数 |
|---|---|---|---|
| `&T`（共有参照） | ○ | 原則× | いくつでも |
| `&mut T`（可変参照） | ○ | ○ | 1つだけ（その間は`&T`も使えない） |

`Cell`や`Mutex`のように、`&T`経由で中身を変えられる型もある。

## 生ポインタとの違い

| 項目 | 参照`&T` | 生ポインタ`*const T` |
|---|---|---|
| null | ならない | なり得る |
| 指す先の有効性 | 借用チェッカーが保証 | 保証なし |
| 参照外し | 安全 | `unsafe`が必要 |
| 主な用途 | 普段のコード全般 | FFIや低レベルな処理 |

参照の先の値は`*r`で取り出す。メソッド呼び出しでは自動で参照が外れる。

## 出典

- [The Rust Book: References and Borrowing](https://doc.rust-lang.org/book/ch04-02-references-and-borrowing.html)
- [The Rust Reference: Pointer types](https://doc.rust-lang.org/reference/types/pointer.html)

コード例は手元でコンパイルして確かめてはいない。

#rust
