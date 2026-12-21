---
created: 2026-12-21
updated: 2026-12-21
---

# Haskell の qualified import

`qualified` を付けて import したモジュールの名前は、`モジュール名.名前` の形（修飾名）でしか使えなくなる。

```haskell
import Data.IntSet qualified as IntSet
```

| 部分 | 意味 |
|---|---|
| `Data.IntSet` | 読み込むモジュール |
| `qualified` | 修飾名だけをスコープに入れる |
| `as IntSet` | 修飾に使う名前を `IntSet` にする |

`IntSet.member` や `IntSet.insert` と書く。`member` だけでは使えない。

## なぜ付けるのか

コンテナ系のモジュールは、`filter`・`map`・`null` のように `Prelude` と同じ名前の関数を持つ。そのまま `import Data.IntSet` すると、`filter` と書いた箇所でどちらか決められず、曖昧だというエラー（ambiguous occurrence）になる。`qualified` なら衝突せず、読む側もどのモジュールの関数か分かる。`Data.IntSet` のドキュメントも qualified import を勧めている。

```haskell
import Data.IntSet qualified as IntSet

evens :: [Int]
evens = filter even [1 .. 10] -- Prelude の filter

evenSet :: IntSet.IntSet
evenSet = IntSet.filter even (IntSet.fromList [1 .. 10]) -- IntSet の filter
```

## 書き方ごとのスコープ

モジュール `A` が `x` と `y` をエクスポートしている場合。

| import | 使える名前 |
|---|---|
| `import A` | `x` `y` `A.x` `A.y` |
| `import qualified A` | `A.x` `A.y` |
| `import qualified A as B` | `B.x` `B.y` |
| `import A as B (x)` | `x` `B.x` |
| `import A hiding (x)` | `y` `A.y` |

`as` だけでは、修飾なしの名前も入る。衝突を避けるのは `qualified` の方。

## qualified の位置

```haskell
import qualified Data.IntSet as IntSet  -- Haskell 2010 の書き方（前置）
import Data.IntSet qualified as IntSet  -- ImportQualifiedPost（後置）
```

意味は同じ。後置は GHC の拡張 `ImportQualifiedPost`（GHC 8.10.1 から）で、`GHC2021` と `GHC2024` に含まれる。`Haskell2010` でコンパイルする場合は `{-# LANGUAGE ImportQualifiedPost #-}` が要る。後置にすると、モジュール名の開始位置がそろう。

## 型名も一緒に import する

`qualified` だけだと、型も `IntSet.IntSet` と書くことになる。型名だけを別の行で修飾なしにする書き方がよく使われる。

```haskell
import Data.IntSet (IntSet)
import Data.IntSet qualified as IntSet

seen :: IntSet
seen = IntSet.empty
```

## IntSet

`Int` 専用の集合（`containers` パッケージ）。内部は基数木（big-endian patricia tree）で、ハッシュテーブルの [[cpp-unordered-set|unordered_set]] とは構造が違う。`member`・`insert`・`delete` は O(min(n, W))（W は `Int` のビット数）。`size` は O(n)。

#haskell

## 出典

- [GHC User's Guide: ImportQualifiedPost](https://downloads.haskell.org/ghc/latest/docs/users_guide/exts/import_qualified_post.html)
- [Haskell 2010 Report: 5.3 Import Declarations](https://www.haskell.org/onlinereport/haskell2010/haskellch5.html)
- [Data.IntSet - containers](https://hackage.haskell.org/package/containers/docs/Data-IntSet.html)
