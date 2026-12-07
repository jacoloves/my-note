---
created: 2026-12-08
updated: 2026-12-08
---

# foldl と foldl' のメモリ使用量を比べる実験

## 目的

[[haskell-foldl-strict|foldl']] の効果と、タプルを累積値にしたときの WHNF の影響を、メモリ使用量で確かめる。

## 環境と素材

- GHC 9.2.8（`foldl'` は `Data.List` から import する）
- 物理メモリ 16 GiB の macOS
- 1 から 10,000,000 までを畳み込む `Main.hs`

```haskell
{-# LANGUAGE BangPatterns #-}
module Main (main) where

import Data.List (foldl')
import System.Environment (getArgs)

-- 簡略版の foldl'
myFoldl' :: (b -> a -> b) -> b -> [a] -> b
myFoldl' f = go
  where
    go !acc []     = acc
    go !acc (x:xs) = go (f acc x) xs

-- 正格フィールドを持つ累積値
data Acc = Acc !Int !Int

main :: IO ()
main = do
  [mode, ns] <- getArgs
  let n = read ns :: Int
      xs = [1 .. n]
  case mode of
    "foldl"   -> print (foldl (+) 0 xs)
    "foldl'"  -> print (foldl' (+) 0 xs)
    "my"      -> print (myFoldl' (+) 0 xs)
    "tuple"   -> print (foldl' (\(s, c) x -> (s + x, c + 1)) (0 :: Int, 0 :: Int) xs)
    "bang"    -> print (foldl' (\(s, c) x -> let !s' = s + x
                                                 !c' = c + 1
                                             in (s', c'))
                               (0 :: Int, 0 :: Int) xs)
    "strict"  -> case foldl' (\(Acc s c) x -> Acc (s + x) (c + 1)) (Acc 0 0) xs of
                   Acc s c -> print (s, c)
    _         -> putStrLn "unknown mode"
```

## 手順

```bash
# -O0 と -O2 の2通りでビルドする
ghc -O0 -rtsopts -outputdir build-O0 -o main-O0 Main.hs
ghc -O2 -rtsopts -outputdir build-O2 -o main-O2 Main.hs

# -s で実行時の統計を出す
./main-O0 foldl 10000000 +RTS -s

# -K1m でスタックの上限を 1MB に絞る
./main-O0 foldl 10000000 +RTS -K1m
```

## 結果

maximum residency（GC 時点で生きていたデータの最大量）と total memory in use。各1回の測定。

| モード | -O0 residency | -O0 total | -O2 residency | -O2 total |
|---|---|---|---|---|
| `foldl` | 619 MB | 1159 MiB | 44 KB | 6 MiB |
| `foldl'` | 44 KB | 6 MiB | 44 KB | 6 MiB |
| `my` | 44 KB | 6 MiB | 44 KB | 6 MiB |
| `tuple` | 727 MB | 1593 MiB | 360 MB | 713 MiB |
| `bang` | 44 KB | 6 MiB | 44 KB | 6 MiB |
| `strict` | 44 KB | 6 MiB | 44 KB | 6 MiB |

実行時間（Total time）は、`-O0` の `foldl` が 2.30 秒、`foldl'` が 0.15 秒。`-O2` の `tuple` が 1.08 秒、`bang` が 0.07 秒。

`+RTS -K1m` を付けた場合（試したのは3モード）。

| モード | -O0 | -O2 |
|---|---|---|
| `foldl` | Stack space overflow | 成功 |
| `foldl'` | 成功 | 成功 |
| `tuple` | Stack space overflow | Stack space overflow |

## 読み取れること

- `-O0` の `foldl` は、サンクが積み上がってメモリを大きく使う。ただし既定の設定ではエラーにならず完走した。
- この `foldl (+)` は、`-O2` なら `foldl'` と同じメモリ使用量になった。
- `foldl'` を使っても、累積値がタプルだと `-O2` でもサンクが残った。このプログラムでは、中身を明示的に評価させる必要があった。
- 中身の評価は、`let !s' = ...` でも正格フィールドでも同じ効果だった。

#haskell #遅延評価
