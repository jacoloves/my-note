---
created: 2026-12-26
updated: 2026-12-26
---

# Haskell の Control.Monad

`Control.Monad` は、`Functor` / `Monad` / `MonadPlus` クラスと、モナドを扱う便利な関数を集めた `base` のモジュール。

`mapM` `mapM_` `sequence` `sequence_` `=<<` は `Prelude` にも入っているが、`forM_` `when` `replicateM` などは `Control.Monad` から import する必要がある。

```haskell
import Control.Monad (forM_, when, unless, replicateM, foldM)
```

## 名前の規則

ドキュメントに書かれている命名規則。

| 付いているもの | 意味 | 例 |
|---|---|---|
| 末尾の `_` | 結果を捨てて `m ()` にする | `sequence` と `sequence_` |
| 先頭の `m` | 既存の関数をモナド版に一般化する | `filter` と `mfilter` |
| 末尾の `M` | リスト関数のモナド版 | `filterM` `foldM` `zipWithM` |

## よく使う関数

### 繰り返し

| 関数 | 型 | やること |
|---|---|---|
| `forM_` | `t a -> (a -> m b) -> m ()` | `mapM_` の引数を逆にしたもの（[[haskell-mapm-underscore]] 参照） |
| `forM` | `t a -> (a -> m b) -> m (t b)` | `mapM` の引数を逆にしたもの |
| `replicateM` | `Int -> m a -> m [a]` | 処理を n 回実行し、結果をリストで返す |
| `replicateM_` | `Int -> m a -> m ()` | 同じく、結果を捨てる |
| `forever` | `f a -> f b` | 処理を無限に繰り返す |

```haskell
n <- readLn :: IO Int
xs <- replicateM n (fmap read getLine) :: IO [Int]  -- n 行を読んで Int のリストにする
```

`replicateM 3 getLine` は3行読んで、結果の3つの文字列をリストで返す（ドキュメントの例）。入力を n 行読む場面でよく使う。

### 条件

| 関数 | 型 | やること |
|---|---|---|
| `when` | `Bool -> f () -> f ()` | 条件が `True` のときだけ実行 |
| `unless` | `Bool -> f () -> f ()` | `when` の逆 |
| `guard` | `Bool -> f ()` | `False` なら失敗させる（`Alternative` が必要） |

`guard True = pure ()`、`guard False = empty`。`Maybe` やリストの `do` の中で、条件に合わない候補を落とすのに使う。

```haskell
safeDiv :: Int -> Int -> Maybe Int
safeDiv x y = do
  guard (y /= 0)  -- y が 0 なら Nothing になる
  pure (x `div` y)
```

### 畳み込み

`foldM` は `foldl` のモナド版で、左から右へ順に処理する。

```haskell
foldM f a1 [x1, x2]
-- 次と同じ
do a2 <- f a1 x1
   f a2 x2
```

結果を捨てる `foldM_` もある。右から左にしたいときは、リストを逆にする（ドキュメントの注意）。

### その他

| 関数 | 型 | やること |
|---|---|---|
| `void` | `f a -> f ()` | 結果を `()` に置き換える |
| `join` | `m (m a) -> m a` | モナドの入れ子を1段減らす |
| `filterM` | `(a -> m Bool) -> [a] -> m [a]` | `filter` のモナド版 |
| `zipWithM_` | `(a -> b -> m c) -> [a] -> [b] -> m ()` | `zipWith` のモナド版で、結果を捨てる |
| `>=>` | `(a -> m b) -> (b -> m c) -> a -> m c` | モナドを返す関数の合成 |

`join [[1, 2, 3], [4, 5, 6]]` は `[1,2,3,4,5,6]`、`join (Just (Just 3))` は `Just 3`（ドキュメントの例）。

## 関連

- `forM_` と並べて `Data.Foldable` の `for_` / `traverse_` がある。違いは [[haskell-mapm-underscore]] にまとめた。
- [[haskell-iouarray|IOUArray]] のような可変配列を順に更新するときは、`forM_ [0 .. n - 1] $ \i -> ...` のように `forM_` で回す。

#haskell

## 出典

- [Control.Monad - base](https://hackage.haskell.org/package/base/docs/Control-Monad.html)
