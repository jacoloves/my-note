---
created: 2026-12-06
updated: 2026-12-06
---

# Rustの構造体リテラルの評価順

構造体リテラル（struct expression）`S { a: x, b: y }`のフィールドの式は、**ソースに書いた順に左から右へ**評価される。構造体の定義でフィールドを宣言した順ではない。

The Rust Referenceの「Evaluation order of operands」は、構造体式を含む複数の式について次のように定めている。

> Expressions taking multiple operands are evaluated left to right as written in the source code.

フィールドは定義と違う順で書いてもよい（"in any order"）。評価はそのとき書いた順になる。

## ムーブと借用が混ざると順序が効く

あるフィールドで値を[[rust-ownership|ムーブ]]し、別のフィールドで同じ値を[[rust-reference|借用]]して計算する場合、ムーブを後に書く必要がある。

```rust
struct Summary {
    count: usize,
    names: Vec<String>,
}

fn summarize(names: Vec<String>) -> Summary {
    Summary {
        count: names.len(), // 先に借用して計算する
        names,              // 最後にムーブする（names: names の省略記法）
    }
}
```

`names,`を先に書くと、ムーブした後の`names`を`names.len()`で借用することになり、コンパイルエラー（E0382: borrow of moved value）になる。

```rust
Summary {
    names,              // ここでムーブ
    count: names.len(), // ムーブ後の借用 → エラー
}
```

先に`let count = names.len();`のようにローカル変数へ取り出しておけば、フィールドの順序を気にしなくて済む。

## 実例: 自作エンジンの`Site::build`

ノートのレンダリングエンジン（step5）で、`pages`を借用して集計した結果と`pages`そのものを同じ構造体に入れた。

```rust
Site {
    backlinks: collect_backlinks(&pages),
    tags: collect_tags(&pages),
    broken_links: collect_broken_links(&pages),
    pages, // 借用するフィールドをすべて書いてから、最後にムーブする
    index,
}
```

フィールドの宣言順は`pages`が先頭だが、リテラルでは最後に書いている。

## 分かっていないこと

- `..base`（functional update syntax）の`base`がいつ評価されるか、Referenceの構造体式のページには書かれていない。書かれているのは「指定しなかったフィールドを`base`からムーブまたはコピーする」ことだけ。
- フィールドの評価の途中で`?`などにより抜けた場合、作りかけのフィールドがどの順で破棄されるか。フォーラムでは「逆順に破棄される」と説明されているが、Referenceの記述は確認できていない。

## 出典

- [The Rust Reference: Expressions — Evaluation order of operands](https://doc.rust-lang.org/reference/expressions.html#evaluation-order-of-operands)
- [The Rust Reference: Struct expressions](https://doc.rust-lang.org/reference/expressions/struct-expr.html)
- [Struct initialization, order of evaluation（Rust Users Forum）](https://users.rust-lang.org/t/struct-initialization-order-of-evaluation/51514)

`Site { ... }`の例はコンパイルして確かめた（step5の検証）。`Summary`の例と、順序を誤ったときのエラーは手元でコンパイルして確かめてはいない。

#rust
