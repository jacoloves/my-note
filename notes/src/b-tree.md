---
created: 2026-12-06
updated: 2026-12-06
---

# B木

B木（B-Tree）は、1つのノードに複数のキーを持つ平衡探索木。Rustでは[[rust-btreemap|BTreeMap]]の内部構造に使われている。

```mermaid
flowchart TD
    R["30 | 60"] --> A["10 | 20"]
    R --> B["40 | 50"]
    R --> C["70 | 80 | 90"]
```

- ノード内のキーは昇順に並ぶ。
- キーがk個ある内部ノードは、子をk+1個持つ。子はキーで区切られた範囲を分担する。
- すべての葉が同じ深さにある。
- 検索・挿入・削除は O(log n)。

## 挿入と分割

ノードがあふれるときは、中央付近のキーを親に上げてノードを2つに分ける。次は「最大3キー」に簡略化した例。

```text
[10 | 20 | 30] に 40 を挿入

         [20]
        /    \
     [10]    [30 | 40]
```

分割が根まで伝わると、新しい根ができて木が1段高くなる。木が上に伸びるので、葉の深さは揃ったままになる。

## 削除

ノードのキーが下限を下回る場合は、隣のノードから親を経由して借りるか、隣のノードと併合する。

## 複数のキーを詰める利点

- 1回のノード読み込みで多くのキーを比較でき、木が低くなる。
- キーが連続した領域に並ぶので、CPUキャッシュが効きやすい。
- データベースの索引にもB木系の構造が使われる（PostgreSQL、MySQLのInnoDBなど）。

#データ構造

## 出典

- [BTreeMap - Rust標準ライブラリ](https://doc.rust-lang.org/std/collections/struct.BTreeMap.html)
- [B-Tree Indexes - PostgreSQL Documentation](https://www.postgresql.org/docs/16/btree-implementation.html)
- [The Physical Structure of an InnoDB Index - MySQL Reference Manual](https://dev.mysql.com/doc/refman/en/innodb-physical-structure.html)
