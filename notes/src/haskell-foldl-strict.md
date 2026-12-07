---
created: 2026-12-08
updated: 2026-12-08
---

# Haskell の foldl'（正格な左畳み込み）

`foldl'` は、途中の累積値をその都度評価しながら進む左畳み込み。`'`（プライム）は「正格版」の名前によく使われる。

```haskell
import Data.List (foldl')

total :: Int
total = foldl' (+) 0 [1 .. 1000000]
```

GHC 9.10（base-4.20）からは `Prelude` もエクスポートしているので、そのバージョン以降は import なしで使える。

## foldl との違い

遅延評価では、`foldl` は足し算をすぐに実行せず、「あとで計算する式」（サンク）を積み上げることがある。

```text
foldl (+) 0 [1,2,3]
  → サンク (((0 + 1) + 2) + 3) ができ、最後にまとめて評価する

foldl' (+) 0 [1,2,3]
  → 累積値が 0 → 1 → 3 → 6 と、1歩ごとに評価される
```

要素が多いと、サンクの分だけメモリを消費し、スタックオーバーフローになることもある。`-O` を付けると、GHC の正格性解析がサンクを作らないコードにできる場合がある。

## 仕組み

簡略化すると次の形（base の実際の実装は、最適化のために書き方が異なる）。

```haskell
{-# LANGUAGE BangPatterns #-}

myFoldl' :: (b -> a -> b) -> b -> [a] -> b
myFoldl' f = go
  where
    -- !acc の「!」で、パターンマッチの時点で累積値を評価させる
    go !acc []     = acc
    go !acc (x:xs) = go (f acc x) xs
```

## 評価されるのは WHNF まで

WHNF（弱頭部正規形）は、一番外側のコンストラクタが分かるところまでの評価。累積値がタプルだと、外側の `(,)` だけが評価され、中身はサンクのまま残りうる。

```haskell
-- 合計と件数の中身には、サンクが積み上がりうる
foldl' (\(s, c) x -> (s + x, c + 1)) (0, 0) xs

-- 新しいタプルを作る前に、中身を評価させる（BangPatterns）
foldl' (\(s, c) x -> let !s' = s + x
                         !c' = c + 1
                     in (s', c'))
       (0, 0) xs
```

正格フィールド（`data Acc = Acc !Int !Int`）を持つ型を累積値にする方法もある。

[[haskell-foldl-strict-experiment|メモリ使用量を比べた実験]]では、タプルを累積値にした版は `-O2` でもサンクが残った。

## 使い分け

| 観点 | `foldr` | `foldl` | `foldl'` |
|---|---|---|---|
| 結合の向き | 右 | 左 | 左 |
| 累積値の評価 | 演算子しだい | 遅延 | 正格（WHNF） |
| 無限リスト | 演算子が第2引数を必要としないことがあれば扱える | 扱えない | 扱えない |
| 向いている用途 | リストを作る、途中で打ち切る | リストではあまり使わない | 合計・件数など、1つの値にまとめる |

## 出典

- [Data.Foldable（base）](https://hackage.haskell.org/package/base/docs/Data-Foldable.html)
- [HaskellWiki: Foldr Foldl Foldl'](https://wiki.haskell.org/Foldr_Foldl_Foldl')
- [HaskellWiki: Stack overflow](https://wiki.haskell.org/Stackoverflow)
- [HaskellWiki: Performance/Strictness](https://wiki.haskell.org/Performance/Strictness)
- [Prelude.foldl' migration guide](https://discourse.haskell.org/t/prelude-foldl-migration-guide/6950)

#haskell #遅延評価
