---
created: 2026-12-26
updated: 2026-12-26
---

# Haskell の Data.ByteString.Char8

`Data.ByteString.Char8` は、`ByteString`（バイト列を詰めて持つ、省メモリで速い型）を `Char` の操作で扱うためのモジュール。`bytestring` パッケージにある。`Data.ByteString`（`Word8` で扱う）と同じ型を、文字として見るためのインターフェース。

```haskell
import Data.ByteString.Char8 qualified as BS

main :: IO ()
main = BS.putStrLn (BS.pack "hello")
```

`String` が `Char` の連結リスト（1文字ごとにポインタを持つ）なのに対し、`ByteString` は連続したバイト列。巨大な入力の読み込みで差が出る。

## qualified で import する

ドキュメントも「`Prelude` の関数と名前が衝突するので、qualified で import する」と書いている。`lines` `words` `length` `putStrLn` などが同名で存在する。書き方は [[haskell-import-qualified]] を参照。型だけは別に import するのが定番。

```haskell
import Data.ByteString.Char8 (ByteString)
import Data.ByteString.Char8 qualified as BS
```

## 注意: Char は8ビットに切り詰められる

ドキュメントの冒頭に書かれている制約。

> All Chars will be truncated to 8 bits.

扱えるのは Unicode のコードポイント 0〜255（Basic Latin、Latin-1 Supplement、C0+C1 制御文字）だけ。**日本語などのマルチバイト文字を `pack` すると壊れる。** 文字列リテラルを `OverloadedStrings` で `ByteString` にした場合も、`IsString` の `fromString` が同様に切り詰める、と注意書きがある（ドキュメントの例では俳句が文字化けしている）。

数字や ASCII の入力を速く読む用途なら問題ない。日本語のテキストを扱うなら `Data.Text` などを使う。

## 入力を読む

| 関数 | 型 | 内容 |
|---|---|---|
| `getLine` | `IO ByteString` | 1行読む |
| `getContents` | `IO ByteString` | 標準入力を最後まで**正格に**読む |
| `interact` | `(ByteString -> ByteString) -> IO ()` | 入力全体を渡して、結果を出力する |
| `readFile` | `FilePath -> IO ByteString` | ファイルを全部読む |
| `putStr` / `putStrLn` | `ByteString -> IO ()` | 出力 |

## 整数のパース: readInt

```haskell
readInt :: ByteString -> Maybe (Int, ByteString)
```

先頭から整数を読み、`Just (値, 残りの文字列)` を返す。読めなければ `Nothing`。ドキュメントの例。

```haskell
readInt "-1729 sum of cubes"   -- Just (-1729, " sum of cubes")
readInt "+1: ..."              -- Just (1, ": ...")（先頭の + も受け付ける）
readInt "not a decimal number" -- Nothing
```

- **先頭の空白を読み飛ばさない。** 数値が文字列の先頭になければならない。
- `Int` に収まらない値は `Nothing` になる。大きな値には `readInteger` を使う。
- `Int64` `Word` などを返す `readInt64` `readWord` などの兄弟関数もある。

`Maybe` を返すので、取り出すには [[haskell-data-maybe]] の `fromJust` や `mapMaybe` を使う。

## 空白区切りの整数を読む定番の形

```haskell
import Data.ByteString.Char8 qualified as BS
import Data.Maybe (mapMaybe)

readInts :: IO [Int]
readInts = map fst . mapMaybe BS.readInt . BS.words <$> BS.getLine
```

- `BS.words` が空白で区切る（空白は区切り文字なので、`readInt` が空白を読み飛ばさなくても困らない）。
- `BS.readInt` が各語を整数にして、`mapMaybe` が失敗を捨てる。
- `map fst` が、残りの文字列を捨てる。

上の例は書いただけで、実際には動かしていない（型とドキュメントの仕様からの組み立て）。

## lines と words

| 関数 | 内容 |
|---|---|
| `lines` | `\n` で区切る。**`\r` は改行として扱わない** |
| `words` | 空白文字で区切る |
| `unlines` | 各行の後ろに改行を付けて連結する |
| `unwords` | 空白で連結する |

Windows 形式の入力（`\r\n`）では、`lines` の結果の行末に `\r` が残る。

## 遅延版との関係

`Data.ByteString.Char8` は strict（全体をメモリに持つ）な `ByteString`。遅延版は `Data.ByteString.Lazy.Char8`。`toStrict` / `fromStrict` で変換できるが、`toStrict` は全体をコピーするので高コストとドキュメントにある。

#haskell

## 出典

- [Data.ByteString.Char8 - bytestring](https://hackage.haskell.org/package/bytestring/docs/Data-ByteString-Char8.html)
