---
created: 2026-12-26
updated: 2026-12-26
---

# Haskell の Data.Array

`Data.Array` は、`array` パッケージにある**イミュータブルで非正格（boxed）な配列** `Array i e` を扱うモジュール。`i` が添字の型（`Ix` のインスタンス）、`e` が要素の型。`Data.Ix`（`range` `inRange` など）も一緒にエクスポートするので、別に import しなくてよい。

```haskell
import Data.Array

a :: Array Int Char
a = listArray (0, 2) "abc"

a ! 1       -- 'b'
bounds a    -- (0,2)
elems a     -- "abc"
```

## 配列の作り方

| 関数 | 型 | 内容 |
|---|---|---|
| `array` | `(i, i) -> [(i, e)] -> Array i e` | `(添字, 値)` のリストから作る |
| `listArray` | `(i, i) -> [e] -> Array i e` | 添字順の値のリストから作る |
| `accumArray` | `(e -> a -> e) -> e -> (i, i) -> [(i, a)] -> Array i e` | 同じ添字の値を畳み込んで作る（[[haskell-accumarray]]） |

- 第1引数の `(i, i)` は **(下限, 上限)** で、両端を含む。1始まりの長さ10の配列は `(1, 10)`、10×10の行列は `((1, 1), (10, 10))`。
- `array` で添字が範囲外だと、配列が undefined（bottom）になる。同じ添字が2回出たとき、Haskell 2010 では undefined だが、GHC の実装では**リストの最後の値**になる。
- `array` で指定しなかった添字の値は undefined（bottom）で、読むとエラーになる。

## 読み出し

| 関数 | 内容 |
|---|---|
| `a ! i` | 添字 `i` の値 |
| `bounds a` | 作ったときの `(下限, 上限)` |
| `indices a` | 添字のリスト（昇順） |
| `elems a` | 値のリスト（添字順） |
| `assocs a` | `(添字, 値)` のリスト（添字順） |

## 更新

`//` と `accum` は、**元の配列を書き換えずに、新しい配列を返す**。

```haskell
a // [(1, 'x')]            -- 添字1だけ置き換えた配列
accum (+) arr [(0, 5)]     -- 添字0に5を足した配列
```

ドキュメントには、`m // [((i, i), 0) | i <- [1 .. n]]` で行列の対角成分を0にする例がある。`accumArray f z b = accum f (array b [(i, z) | i <- range b])` という関係もある。

1要素の更新でも配列全体をコピーするはず（イミュータブルなので）。回数が多い更新には、[[haskell-data-array-io|Data.Array.IO]] の可変配列を使う（推測。コピーのコスト自体は確かめていない）。

## 非正格（lazy）であること

`array` は添字には正格だが、**値には非正格**。そのため、配列の要素が同じ配列の別の要素を参照する再帰が書ける。ドキュメントの例。

```haskell
a = array (1, 100) ((1, 1) : [(i, i * a ! (i - 1)) | i <- [2 .. 100]])
```

動的計画法をこの形で書ける。一方で `accumArray` は、累積関数の結果に対して正格なので、この再帰には向かない。

## IArray との関係

`Data.Array.IArray` は、同じ名前の関数をより一般的な型で提供するモジュール。`UArray`（unboxed）などでも同じ関数が使える。使うときは `Data.Array` ではなく `Data.Array.IArray` を import する（両方 import すると名前が衝突する）。`accumArray` の `UArray` での例は [[haskell-accumarray]]。

## 配列の種類の比較

| 型 | モジュール | 可変 | 要素 |
|---|---|---|---|
| `Array` | `Data.Array` | しない | boxed・非正格 |
| `UArray` | `Data.Array.Unboxed` | しない | unboxed・正格 |
| `IOArray` | `Data.Array.IO` | する | boxed・非正格 |
| `IOUArray` | `Data.Array.IO` | する | unboxed・正格（[[haskell-iouarray]]） |

#haskell

## 出典

- [Data.Array - array](https://hackage.haskell.org/package/array/docs/Data-Array.html)
- [Haskell 2010 Report: Chapter 14 Data.Array](https://www.haskell.org/onlinereport/haskell2010/haskellch14.html)
