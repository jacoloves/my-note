---
created: 2026-12-21
updated: 2026-12-21
---

# Haskell の IntSet の内部構造

`Data.IntSet`（`containers` パッケージ）は `Int` 専用の集合。内部は big-endian patricia tree（キーのビット列で分岐する木）で、葉にはビットマップを持つ。import の書き方は [[haskell-import-qualified|qualified import]]。

## データ定義

```haskell
data IntSet = Bin {-# UNPACK #-} !Prefix
                  !IntSet
                  !IntSet
            | Tip {-# UNPACK #-} !Int
                  {-# UNPACK #-} !BitMap
            | Nil

type BitMap = Word
```

| コンストラクタ | 役割 |
|---|---|
| `Bin` | 分岐。`Prefix` は共通の上位ビットと、分岐に使う1ビット（mask bit） |
| `Tip` | 葉。連続するW個の値を、1ワードのビットマップで持つ |
| `Nil` | 空集合。`Bin` の子には現れない |

W は `Int` のビット数（32 か 64）。

## Tip: 下位ビットはビットマップ

W = 64 なら、値の上位58ビットを `Tip` の第1引数に持ち、下位6ビット（0〜63）はビットマップの何番目が立っているかで表す。0〜63 の値が全部入っていても `Tip` 1個で済む。

`{1, 2, 3, 100}` の場合。

```mermaid
graph TD
    B["Bin（64 のビットで分岐）"]
    L["Tip 0<br/>ビット 1, 2, 3"]
    R["Tip 64<br/>ビット 36（64 + 36 = 100）"]
    B -->|ビットが 0| L
    B -->|ビットが 1| R
```

## member の動き

```haskell
member :: Key -> IntSet -> Bool
member !x = go
  where
    go (Bin p l r)
      | nomatch x p = False
      | left x p    = go l
      | otherwise   = go r
    go (Tip y bm) = prefixOf x == y && bitmapOf x .&. bm /= 0
    go Nil = False
```

- `Bin`: 上位ビットが合わなければ、その場で「ない」と分かる。合えば mask bit の 0/1 で左右に進む。
- `Tip`: 上位ビットを比べ、下位ビットに対応するビットを調べる。

分岐のたびに下のビットへ進むので、深さは W を超えない。キーの大小比較で平衡を取る木ではないので、回転などの再平衡がない。

## 負の数

符号ビットで分かれる `Bin` だけは、左が非負、右が負。昇順が必要な関数は、この場合に左右を入れ替えて扱う。

## 計算量

| 操作 | 計算量 |
|---|---|
| `member` `insert` `delete` | O(min(n, W)) |
| `union` `intersection` | O(min(n, m log(2^W / m)))（m ≤ n は2つの集合の大きさ） |
| `size` | O(n)（`Data.Set` の `size` は O(1)） |

`union` や `intersection` のような集合同士の演算が得意。値が密集していると、1つの `Tip` にまとまる。

[[cpp-unordered-set|C++ の unordered_set]] はハッシュテーブルで順序がないが、`IntSet` はビット列で分かれた木なので `toAscList` で昇順に取り出せる。

#haskell #データ構造

## 出典

- [Data.IntSet - containers](https://hackage.haskell.org/package/containers/docs/Data-IntSet.html)
- [Data/IntSet/Internal.hs](https://github.com/haskell/containers/blob/master/containers/src/Data/IntSet/Internal.hs)
- [Okasaki, Gill: Fast Mergeable Integer Maps (1998)](https://web.archive.org/web/20150417234429/https://ittc.ku.edu/~andygill/papers/IntMap98.pdf)
