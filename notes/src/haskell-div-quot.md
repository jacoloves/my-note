---
created: 2026-12-20
updated: 2026-12-20
---

# Haskell の div と quot（負の数の割り算の丸め方）

整数の割り算には2系統ある。違うのは丸める向き。

| 商 | 余り | 商の丸め方 | 余りの符号 |
|---|---|---|---|
| `quot` | `rem` | 0 の方向に切り捨て | 割られる数と同じ |
| `div` | `mod` | 負の無限大の方向に切り捨て | 割る数と同じ |

余りの符号は、下の恒等式と丸め方から導いたもの。

```haskell
-- y が 0 でないとき、どちらの組も成り立つ
(x `quot` y) * y + (x `rem` y) == x
(x `div`  y) * y + (x `mod` y) == x
```

割り切れない場合に、2つの数の符号が違うと結果が分かれる。

| x, y | `quot` / `rem` | `div` / `mod` |
|---|---|---|
| 7, 2 | 3 / 1 | 3 / 1 |
| -7, 2 | -3 / -1 | -4 / 1 |
| 7, -2 | -3 / 1 | -4 / -1 |
| -7, -2 | 3 / -1 | 3 / -1 |

この表は定義から手で計算した値。

## C++ の / と % は quot と rem の側

C++ の整数の `/` は 0 の方向に切り捨てる。`(a / b) * b + a % b == a` が成り立つので、`%` の符号は割られる数と同じになる。C++ から Haskell に移すとき、負の数があり得る式で `div` を使うと結果が変わる。

## 使いどころの例：締切の計算

「高さ `h` から毎秒 `s` 上がる的を、高さ `x` 以下で撃てる最後の秒」は `(x - h) / s`（`s > 0`）。`x < h` のときは撃てない。

- `div`: 結果が必ず負になる（`-1 `div` 6 = -1`）。「締切が 0 以上」の判定だけで、撃てない場合も弾ける。
- C++ の `/`（`quot` と同じ）: `-1 / 6 = 0` になり、0秒目に撃てることになる。`x < h` の判定が別に必要。

## 出典

- [Haskell 2010 Report 6.4.2 Arithmetic and Number-Theoretic Operations](https://www.haskell.org/onlinereport/haskell2010/haskellch6.html)
- [cppreference: Arithmetic operators](https://en.cppreference.com/w/cpp/language/operator_arithmetic)

#haskell #cpp
