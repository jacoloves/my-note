---
created: 2026-12-26
updated: 2026-12-26
---

# Haskell の Data.Maybe

`Data.Maybe` は、`Maybe` 型を扱う関数を集めた `base` のモジュール。`Maybe` 型そのもの（`Nothing` / `Just`）と `maybe` 関数は `Prelude` にも入っているので、import が要るのは `fromMaybe` などそれ以外。

`Maybe a` は「`a` の値が1つあるか、空か」を表す型。ドキュメントは、`error` のような乱暴な手段を使わずに、エラーや例外的な場合を扱う方法だと説明している。

```haskell
data Maybe a = Nothing | Just a
```

## 関数の一覧

| 関数 | 型 | やること |
|---|---|---|
| `maybe` | `b -> (a -> b) -> Maybe a -> b` | `Nothing` なら第1引数、`Just x` なら `f x` |
| `fromMaybe` | `a -> Maybe a -> a` | `Nothing` ならデフォルト値、`Just x` なら `x` |
| `isJust` / `isNothing` | `Maybe a -> Bool` | コンストラクタの判定 |
| `fromJust` | `Maybe a -> a` | `Just` の中身を取り出す。`Nothing` ならエラー |
| `listToMaybe` | `[a] -> Maybe a` | 先頭の要素。空リストなら `Nothing` |
| `maybeToList` | `Maybe a -> [a]` | `Nothing` なら `[]`、`Just x` なら `[x]` |
| `catMaybes` | `[Maybe a] -> [a]` | `Just` の中身だけを集める |
| `mapMaybe` | `(a -> Maybe b) -> [a] -> [b]` | 変換しつつ、`Nothing` になった要素を捨てる |

## fromMaybe と maybe

`fromMaybe` は「失敗したらこの値」というデフォルト値の指定に使う。

```haskell
import Data.Maybe (fromMaybe)
import Text.Read (readMaybe)

fromMaybe 0 (readMaybe "5")  -- 5
fromMaybe 0 (readMaybe "")   -- 0
```

`maybe` は `fromMaybe` の一般化で、`Just` のときに関数を適用できる。`fromMaybe d = maybe d id` と同じ。

```haskell
maybe 0 (* 2) (readMaybe "5")  -- 10
maybe "" show (Just 5)         -- "5"
```

## fromJust は部分関数

`fromJust Nothing` は実行時エラー（`Maybe.fromJust: Nothing`）になる。ドキュメントにも「この関数は部分関数（partial）で、代わりに case のパターンマッチを使える」という警告がある。型が安全を保証しなくなるので、`fromMaybe` やパターンマッチを先に考える。

## catMaybes と mapMaybe

`mapMaybe f = catMaybes . map f` と同じ結果になる（ドキュメントの説明）。変換が失敗した要素だけを捨てたいときに1回で書ける。

```haskell
import Data.Maybe (mapMaybe)
import Text.Read (readMaybe)

mapMaybe readMaybe ["1", "Foo", "3"] :: [Int]  -- [1,3]
```

不正な入力を無視してよい、という場面で使う。エラーを報告したいなら、`Maybe` ではなく `Either` を使う方が情報が残る。

## isJust の落とし穴

見るのは外側のコンストラクタだけ。`isJust (Just Nothing)` は `True`。

## Maybe の持つ性質

`Maybe` は `Functor` / `Applicative` / `Monad` / `Foldable` / `Traversable` のインスタンスで、モナドとしては「`Nothing` が出たら以降を打ち切る」単純なエラーモナドになる（ドキュメントの説明）。`Foldable` なので `mapM_ print (Just 1)` のように使える（[[haskell-mapm-underscore|mapM_]] も参照）。

#haskell

## 出典

- [Data.Maybe - base](https://hackage.haskell.org/package/base/docs/Data-Maybe.html)
