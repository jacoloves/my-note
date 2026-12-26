---
created: 2026-12-21
updated: 2026-12-26
---

# Haskell の IOUArray

`IOUArray` は、`IO` の中で書き換えられる unboxed（値をポインタ経由でなく直接並べる）な配列。`array` パッケージの [[haskell-data-array-io|Data.Array.IO]] にある。`IOUArray i e` の `i` が添字（`Ix` のインスタンス）、`e` が要素。

```haskell
import Data.Array.IO (IOUArray, getElems)
import Data.Array.MArray (newArray, readArray, writeArray)

main :: IO ()
main = do
  -- 添字の範囲は (下限, 上限) で、両端を含む
  arr <- newArray (0, 9) 0 :: IO (IOUArray Int Int)
  writeArray arr 3 10
  x <- readArray arr 3
  writeArray arr 3 (x + 1)
  readArray arr 3 >>= print
  getElems arr >>= print
```

## IOArray との違い

| 型 | 要素の持ち方 | 評価 | 使える要素型 |
|---|---|---|---|
| `IOArray` | boxed（ポインタ） | 非正格 | 何でも |
| `IOUArray` | unboxed | 正格 | `Int` `Word` `Double` `Float` `Bool` `Char`、`Int8`〜`Int64` などの決まった型 |

`IOUArray` はサンクを要素に持てないので、書き込む値は評価される。タプルや自作の型は入れられない。遅延させた値を入れたい場合は `IOArray`。

## 主な操作

`MArray` クラスの関数なので、`IOArray` や `STUArray` でも同じ名前で使える。

| 関数 | 内容 |
|---|---|
| `newArray (l, u) v` | 全要素を `v` にして作る |
| `newListArray (l, u) xs` | リストから作る |
| `readArray a i` / `writeArray a i v` | 読み書き |
| `modifyArray' a i f` | `f` を適用して書き戻す（正格）。`array` 0.5.6.0 から（手元の GHC 9.2.8 の `array` にはない） |
| `getBounds a` | 添字の範囲 |
| `getElems a` / `getAssocs a` | 要素をリストで取り出す |
| `freeze a` | コピーして不変の配列（`UArray` など）にする |

`newArray` などは、どの配列型を作るのかを型推論で決められないことがある。上の例のように型注釈を付ける。

`readArray` と `writeArray` は範囲を検査し、範囲外の添字はエラーになる。

## Bool はビット詰め

`Bool` の配列は1要素1ビットで持つ（64bit 環境なら64要素で8バイト）。書き込みは「ワードを読む → ビットを変える → ワードを書く」で、アトミックではない。複数スレッドから同じワードに入る別の要素へ書くと、片方の更新が消える可能性がある（実装からの推測）。

## STUArray との関係

`STUArray s` は `ST` モナド版。`IOUArray` の中身は `STUArray RealWorld`。外から見て純粋な関数の中で書き換えたいだけなら、`STUArray` と `runSTUArray` を使うと結果が `UArray` で返る。

qualified import については [[haskell-import-qualified]]。`Int` の集合を持つだけなら [[haskell-intset|IntSet]] もある（こちらは不変）。添字が `0..n` の訪問済みフラグのように範囲が決まっていて密なら、`IOUArray Int Bool` が向く。

リストから一度に集計するだけなら、不変の配列を作る [[haskell-accumarray|accumArray]] で足りる。

#haskell #データ構造

## 出典

- [Data.Array.IO - array](https://hackage.haskell.org/package/array/docs/Data-Array-IO.html)
- [Data.Array.MArray - array](https://hackage.haskell.org/package/array/docs/Data-Array-MArray.html)
- [Data.Array.ST - array](https://hackage.haskell.org/package/array/docs/Data-Array-ST.html)
- [Data/Array/Base.hs（Bool のビット詰めと範囲検査）](https://github.com/haskell/array/blob/master/Data/Array/Base.hs)
- [Data/Array/IO/Internals.hs（IOUArray の定義）](https://github.com/haskell/array/blob/master/Data/Array/IO/Internals.hs)
