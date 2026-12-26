---
created: 2026-12-22
updated: 2026-12-26
---

# Haskell の mapM_

`mapM_` は、リストなどの各要素にモナドの処理を順に実行し、**結果は捨てる**関数。副作用だけが目的のときに使う。`Prelude` に入っているので import は要らない。

```haskell
mapM_ :: (Foldable t, Monad m) => (a -> m b) -> t a -> m ()
```

```haskell
main :: IO ()
main = do
  mapM_ print [1, 2, 3 :: Int]      -- 1行ずつ 1, 2, 3 を表示
  mapM_ putStrLn ["a", "b"]
```

## mapM との違い

| 関数 | 型 | 結果 |
|---|---|---|
| `mapM` | `(a -> m b) -> t a -> m (t b)` | 各処理の結果を、元の形に並べて返す |
| `mapM_` | `(a -> m b) -> t a -> m ()` | 捨てて `()` を返す |

名前の `_` は「結果を無視する」の意味。`print` のように `IO ()` を返す処理に `mapM` を使うと、`[()]` というゴミのリストができる。

## 定義

GHC の `Data.Foldable` のソース。

```haskell
mapM_ f = foldr c (return ())
  where c x k = f x >> k
```

`foldr` で、要素ごとに「`f x` を実行してから、残りの処理 `k` を実行する」をつないでいる。空なら `return ()` だけ。

| 要素 | 展開 |
|---|---|
| `[]` | `return ()` |
| `[x1, x2]` | `f x1 >> (f x2 >> return ())` |

`>>` は結果を捨てて次へ進む演算子なので、この形で結果が捨てられる。

## 関連する関数

| 関数 | 型の違い |
|---|---|
| `forM_` | `mapM_` の引数を逆にしたもの（`forM_ = flip mapM_`）。リストが先、処理が後 |
| `traverse_` | `Monad` の代わりに `Applicative` で足りる。定義は `>>` の代わりに `*>` |
| `for_` | `traverse_` の引数を逆にしたもの |
| `sequence_` | 処理のリストをそのまま順に実行する（`t (m a) -> m ()`） |

`forM_` は、処理が長いときに `do` の形で書きやすい。

```haskell
import Control.Monad (forM_)

main :: IO ()
main =
  forM_ (zip [1 :: Int ..] ["a", "b", "c"]) $ \(i, s) -> do
    putStr (show i ++ ": ")
    putStrLn s
```

`forM_` と `traverse_` などは [[haskell-control-monad|Control.Monad]] や `Data.Foldable` から import する（`mapM_` と `sequence_` は `Prelude` にもある）。

## リスト以外にも使える

型が `Foldable t` なので、`foldr` できるものなら何でも渡せる。`Maybe` は `Nothing` なら0回、`Just x` なら1回、処理を実行する。

```haskell
mapM_ print (Just (1 :: Int)) -- 1回表示
mapM_ print (Nothing :: Maybe Int) -- 何も表示しない
```

## 無限リスト

定義が `foldr` で、残りの処理 `k` は必要になるまで評価されない。`mapM_ print [1 ..]` は、1つ実行しては次を作るので、終わらないが、メモリに全部を溜めることはない（定義からの推測で、動かして確かめてはいない）。

#haskell

## 出典

- [Data.Foldable - base](https://hackage.haskell.org/package/base/docs/Data-Foldable.html)
- [Data.Traversable - base](https://hackage.haskell.org/package/base/docs/Data-Traversable.html)
- [GHC.Internal.Data.Foldable（mapM_ の定義）](https://gitlab.haskell.org/ghc/ghc/-/blob/master/libraries/ghc-internal/src/GHC/Internal/Data/Foldable.hs)
