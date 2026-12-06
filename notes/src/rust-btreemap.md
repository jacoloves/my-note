---
created: 2026-12-06
updated: 2026-12-06
---

# RustのBTreeMap

`std::collections::BTreeMap`は、キーが常に順番に並んでいるマップ。内部構造は[[b-tree|B木]]。

```rust
use std::collections::BTreeMap;

fn main() {
    let mut m = BTreeMap::new(); // キーには Ord が必要
    m.insert(30, "c");
    m.insert(10, "a");
    m.insert(20, "b");

    // 挿入順に関係なく、キー順（10, 20, 30）で取り出せる
    for (k, v) in &m {
        println!("{k}: {v}");
    }

    // 範囲検索（15以上30以下）
    for (k, v) in m.range(15..=30) {
        println!("range {k}: {v}");
    }

    // 最小と最大
    println!("{:?}", m.first_key_value()); // Some((10, "a"))
    println!("{:?}", m.last_key_value());  // Some((30, "c"))

    // entry API: キーがなければ作り、その値に追記する
    let mut tags: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    tags.entry("rust").or_default().push("rust-ownership");
}
```

自作の型をキーにするときは、`Ord`などを[[rust-derive|derive]]する。

## HashMapとの比較

| 観点 | `BTreeMap` | `HashMap` |
|---|---|---|
| 内部構造 | B木 | ハッシュテーブル |
| 取得・挿入・削除 | O(log n) | 平均 O(1) |
| 反復の順序 | キー順 | 不定 |
| 範囲検索、最小・最大 | 得意 | 全走査が必要 |
| キーの条件 | `Ord` | `Hash + Eq` |

順序や範囲が必要なら`BTreeMap`、キーで引くだけなら`HashMap`。出力順を実行のたびに同じにしたい場合も`BTreeMap`が使える。

## 内部実装

標準ライブラリ（`alloc/src/collections/btree/`）の値。実装の詳細なので、将来変わり得る。

| 項目 | 値 |
|---|---|
| `B` | 6 |
| 1ノードの最大キー数（`CAPACITY = 2 * B - 1`） | 11 |
| 内部ノードの子の最大数 | 12 |
| 根以外のノードの最小キー数（`B - 1`） | 5 |
| ノード内の探索 | 線形探索 |

ノード内は先頭から順に比較する。比較回数は二分探索より多くなるが、要素が小さく比較が安い場合は、連続した配列の線形探索で十分に速い。公式ドキュメントには、探索方法を今後見直す可能性も書かれている。

#rust #データ構造

## 出典

- [BTreeMap - Rust標準ライブラリ](https://doc.rust-lang.org/std/collections/struct.BTreeMap.html)
- [node.rs（`B`と`CAPACITY`の定義）](https://doc.rust-lang.org/src/alloc/collections/btree/node.rs.html)
- [search.rs（ノード内の探索）](https://doc.rust-lang.org/src/alloc/collections/btree/search.rs.html)
