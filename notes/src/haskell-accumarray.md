---
created: 2026-12-22
updated: 2026-12-26
---

# Haskell の accumArray

`accumArray` は、`(添字, 値)` のリストから配列を作るとき、**同じ添字の値を関数で畳み込む**関数。ヒストグラムや、添字ごとのグループ分けに使う。[[haskell-data-array|Data.Array]] にある。

```haskell
accumArray :: Ix i => (e -> a -> e) -> e -> (i, i) -> [(i, a)] -> Array i e
--                    ^畳み込む関数  ^初期値 ^添字の範囲   ^(添字, 値)のリスト
```

## 例

```haskell
import Data.Array

-- 出現回数を数える（ヒストグラム）
count :: [Int] -> Array Int Int
count xs = accumArray (+) 0 (0, 4) [(x, 1) | x <- xs]

-- 添字ごとに値を集める
group :: [(Int, Char)] -> Array Int String
group kvs = accumArray (flip (:)) [] (0, 2) kvs
```

```text
count [1, 3, 1, 4, 1]    → array (0,4) [(0,0),(1,3),(2,0),(3,1),(4,1)]
group [(0,'a'), (2,'b'), (0,'c')]
                         → array (0,2) [(0,"ca"),(1,""),(2,"b")]
```

`group` の結果が `"ca"` と逆順なのは、`flip (:)` が先頭に足していくため。

## 畳み込みの順序

各添字は初期値から始まり、リストに現れる順に、1つずつ関数を適用する。添字 `i` の値が `a1, a2, a3` なら、結果は `f (f (f z a1) a2) a3`。Haskell 2010 Report の定義は次のとおり。

```haskell
accumArray f z b = accum f (array b [(i, z) | i <- range b])
```

## array との違い

| 観点 | `array` | `accumArray` |
|---|---|---|
| 同じ添字が複数ある | Report では未定義（bottom）。GHC では最後の値 | 全部を関数で畳み込む |
| 指定されなかった添字 | 未定義（アクセスするとエラー） | 初期値 |
| 再帰的な定義（要素が配列自身を参照） | できる | 一般にはできない |

## 評価

- 関数を適用した結果は、書き込むときに WHNF まで評価される（GHC のソースの `let !combined`）。
- 初期値は評価されない。
- 結果が WHNF までなので、`(+)` のような正格な関数なら、サンクは溜まらない。`flip (:)` のように要素の中身を触らない関数では、要素の中身は評価されないまま残る。

## 範囲外の添字

範囲外の添字がリストに1つでもあると、エラーになる。範囲を絞りたいなら、リスト側で `inRange` で弾く。公式のヒストグラムの例もこの形。

```haskell
hist bnds is = accumArray (+) 0 bnds [(i, 1) | i <- is, inRange bnds i]
```

下限が上限より大きい範囲は、空の配列になる。

## UArray 版

`Data.Array.Unboxed` の `UArray` でも、`Data.Array.IArray` の同名の関数として使える。型は `UArray Int Int` のように書く。

```haskell
import Data.Array.Unboxed

countU :: [Int] -> UArray Int Int
countU xs = accumArray (+) 0 (0, 4) [(x, 1) | x <- xs]
```

要素が unboxed になるので、数を数えるだけならこちらが省メモリ。ただし要素は正格で、使える型も決まっている。[[haskell-iouarray|IOUArray]] の不変版にあたる。

## 計算量

ドキュメントには書かれていない。実装を見ると、要素数 n の配列を1回確保し、リスト（長さ m）を1回なめて、各要素で添字の計算と更新をしているので、O(n + m) 程度と思われる（これは推測）。

#haskell #データ構造

## 出典

- [Data.Array - array](https://hackage.haskell.org/package/array/docs/Data-Array.html)
- [Haskell 2010 Report: Chapter 14 Data.Array](https://www.haskell.org/onlinereport/haskell2010/haskellch14.html)
- [GHC.Internal.Arr（accumArray の実装）](https://hackage-content.haskell.org/package/ghc-internal-9.1402.0/docs/src/GHC.Internal.Arr.html)
