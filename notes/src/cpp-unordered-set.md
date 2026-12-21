---
created: 2026-12-21
updated: 2026-12-21
---

# C++のunordered_set

`std::unordered_set`は、重複しない値を順序なしで持つ集合（C++11）。内部はハッシュテーブルで、値はハッシュ値で決まるバケットに入る。ヘッダは`<unordered_set>`。

```cpp
#include <iostream>
#include <string>
#include <unordered_set>

int main() {
    std::unordered_set<std::string> s{"rust", "cpp"};

    // insert は {イテレータ, 挿入できたか} を返す
    auto [it, inserted] = s.insert("cpp");
    std::cout << inserted << '\n'; // 0（すでにある）

    // 存在確認。contains は C++20 から
    if (s.contains("rust")) std::cout << "found\n";
    // C++17 以前
    if (s.find("rust") != s.end()) std::cout << "found\n";

    s.erase("rust");

    // 反復の順序は不定
    for (const auto& x : s) std::cout << x << '\n';
}
```

## 宣言

```cpp
template<
    class Key,
    class Hash = std::hash<Key>,
    class KeyEqual = std::equal_to<Key>,
    class Allocator = std::allocator<Key>
> class unordered_set;
```

## 計算量

| 操作 | 平均 | 最悪 |
|---|---|---|
| 検索（`find`、`contains`） | O(1) | O(n) |
| 挿入（`insert`、`emplace`） | O(1) | O(n) |
| キー指定の削除（`erase(key)`） | O(1) | O(n) |
| `rehash`、`reserve` | O(n) | O(n²) |

## 要素は書き換えられない

イテレータ経由でも要素は変更できない。値が変わるとハッシュ値が変わり、入っているバケットと合わなくなるため。変えたいときは削除して入れ直すか、C++17の`extract`でノードを取り出し、値を変えて`insert`で戻す。

```cpp
auto node = s.extract("cpp");
if (!node.empty()) {
    node.value() = "c++";
    s.insert(std::move(node));
}
```

## rehashとreserve

要素数が`max_load_factor() * bucket_count()`を超える挿入で、バケットを増やして並べ直す（rehash）。`max_load_factor()`の初期値は1.0。

| 関数 | 引数の意味 |
|---|---|
| `reserve(n)` | n個の要素が入る大きさにする |
| `rehash(n)` | バケット数をn以上にする |

入れる数が分かっているなら、先に`reserve`すると途中のrehashを避けられる。

## イテレータと参照の無効化

| 操作 | イテレータ |
|---|---|
| 読み取り、`swap` | 無効にならない |
| `insert`、`emplace` | rehashが起きたときだけ全部無効 |
| `erase` | 消した要素のものだけ無効 |
| `clear`、`rehash`、`reserve`、`operator=` | 無効になる |

要素への参照とポインタは、rehashでイテレータが無効になっても生きている。無効になるのは、その要素を消したとき。

## 自作の型を入れる

ハッシュ関数と等値比較の両方が必要。`KeyEqual`で等しい2つの値は、同じハッシュ値を返さなければならない。

```cpp
#include <cstddef>
#include <functional>
#include <unordered_set>

struct Point {
    int x;
    int y;
    bool operator==(const Point&) const = default; // C++20
};

struct PointHash {
    std::size_t operator()(const Point& p) const {
        std::size_t h1 = std::hash<int>{}(p.x);
        std::size_t h2 = std::hash<int>{}(p.y);
        // 単純な h1 ^ h2 は (1,2) と (2,1) が衝突するので、混ぜ方を非対称にする
        return h1 ^ (h2 + 0x9e3779b9 + (h1 << 6) + (h1 >> 2));
    }
};

std::unordered_set<Point, PointHash> visited;
```

## std::setとの比較

| 観点 | `std::unordered_set` | `std::set` |
|---|---|---|
| 内部構造 | ハッシュテーブル | 平衡二分探索木（一般的な実装は赤黒木） |
| 検索・挿入・削除 | 平均 O(1) | O(log n) |
| 反復の順序 | 不定 | 昇順 |
| 範囲検索（`lower_bound`など） | 向かない | できる |
| キーの条件 | ハッシュと等値比較 | 大小比較 |

順序や範囲が要るなら`std::set`、存在確認が主なら`std::unordered_set`。Rustでの順序あり・なしの使い分けは[[rust-btreemap|BTreeMapとHashMap]]と同じ考え方。

#cpp #データ構造

## 出典

- [std::unordered_set - cppreference](https://en.cppreference.com/w/cpp/container/unordered_set)
- [std::unordered_set::insert - cppreference](https://en.cppreference.com/w/cpp/container/unordered_set/insert)
- [std::unordered_set::reserve - cppreference](https://en.cppreference.com/w/cpp/container/unordered_set/reserve)
- [std::set - cppreference](https://en.cppreference.com/w/cpp/container/set)
- [C++ draft: unord.req.general](https://eel.is/c++draft/unord.req.general)
- [C++ draft: unord.set.cnstr](https://eel.is/c++draft/unord.set.cnstr)
