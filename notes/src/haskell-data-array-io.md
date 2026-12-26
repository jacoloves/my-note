---
created: 2026-12-26
updated: 2026-12-26
---

# Haskell の Data.Array.IO

`Data.Array.IO` は、`IO` モナドの中で書き換えられる**ミュータブルな配列**を提供する `array` パッケージのモジュール。型は2つ。

| 型 | 要素の持ち方 | 評価 |
|---|---|---|
| `IOArray i e` | boxed | 非正格 |
| `IOUArray i e` | unboxed | 正格 |

`IOUArray` の `e` に使えるのは決まった型だけ（`Int` `Double` `Bool` など）。詳しい違いは [[haskell-iouarray]]。

## 操作は Data.Array.MArray にある

このモジュールは `Data.Array.MArray` を丸ごと再エクスポートする（ドキュメントの Synopsis に `module Data.Array.MArray`）。読み書きの関数はそちらに定義されている。`Data.Array.IO` を import すれば、`MArray` の関数も一緒に使える。

| 関数 | 内容 |
|---|---|
| `newArray (lo, hi) x` | 全要素が `x` の配列を作る |
| `newArray_ (lo, hi)` | 初期値を決めずに作る |
| `readArray arr i` | 添字 `i` の値を読む |
| `writeArray arr i x` | 添字 `i` に書く |
| `getBounds arr` | `(下限, 上限)` |
| `getElems arr` | 値のリスト |
| `freeze arr` | イミュータブルな配列にコピーする |
| `thaw arr` | イミュータブルな配列から可変配列にコピーする |

```haskell
import Data.Array.IO

main :: IO ()
main = do
  arr <- newArray (0, 4) 0 :: IO (IOUArray Int Int)
  writeArray arr 2 7
  readArray arr 2 >>= print   -- 7
  getElems arr >>= print      -- [0,0,7,0,0]
```

型注釈（`:: IO (IOUArray Int Int)`）が要る。`newArray` は `MArray` クラスのメソッドなので、配列の種類を型で指定する必要がある。

## 使いどころ

- 書き換えを何度も繰り返す処理。[[haskell-data-array|Data.Array]] の `//` は毎回新しい配列を作る。
- 値の更新を [[haskell-control-monad|forM_ などのループ]] で回す。

純粋な関数として使いたいときは、`freeze` でイミュータブルな配列に変えて返す（`Data.Array.ST` の `runSTUArray` を使う手もある。[[haskell-iouarray]] の出典を参照）。

## I/O 用の関数

`hGetArray` と `hPutArray` は、`IOUArray Int Word8` とファイルハンドルの間でバイト列を直接読み書きする。

```haskell
hGetArray :: Handle -> IOUArray Int Word8 -> Int -> IO Int
hPutArray :: Handle -> IOUArray Int Word8 -> Int -> IO ()
```

バイナリの入出力用。文字列の入力を速く読みたいだけなら、[[haskell-bytestring-char8]] の方が扱いやすい（推測）。

## 範囲外の添字

`readArray` / `writeArray` は範囲を検査する。検査を省く `unsafeRead` / `unsafeWrite`（`Data.Array.Base`。添字は先頭からのオフセット）もある。範囲外のときの挙動は未定義のはずなので、普段は使わない（推測）。

#haskell

## 出典

- [Data.Array.IO - array](https://hackage.haskell.org/package/array/docs/Data-Array-IO.html)
- [Data.Array.MArray - array](https://hackage.haskell.org/package/array/docs/Data-Array-MArray.html)
