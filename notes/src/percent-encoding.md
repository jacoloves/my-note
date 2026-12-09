---
created: 2026-12-09
updated: 2026-12-09
---

# パーセントエンコーディング

URL に書けない文字を、**バイト単位で `%XX`（XX は16進数2桁）に置き換える**書き方。URL エンコードとも呼ぶ。

## 規則

- 1バイト（オクテット）を `%` ＋ 16進数2桁の3文字で表す（RFC 3986 2.1）。
- 16進数の大文字・小文字は同じ意味（`%e5` = `%E5`）。作る側は大文字にそろえるのが推奨。
- **非予約文字**（英字・数字・`-` `.` `_` `~`）はエンコードしなくてよい。`%2E` と `.` は同じ意味になる（RFC 3986 2.3）。
- 予約文字（`/` `?` `#` `&` など）は、区切りとしての意味を持たせたくない場所でエンコードする。

### 日本語（非 ASCII）はまず UTF-8 のバイト列にする

文字そのものではなく、**UTF-8 にしたバイト列を1バイトずつ**エンコードする。日本語は1文字3バイトなので `%XX` が3つ並ぶ。

| 文字 | UTF-8 のバイト | エンコード後 |
|---|---|---|
| `小` | `E5 B0 8F` | `%E5%B0%8F` |
| `説` | `E8 AA AC` | `%E8%AA%AC` |
| `.` | `2E` | `.`（非予約文字なのでそのままでよい） |

HTML に `href="tags/小説.html"` と日本語のまま書いても、ブラウザはリクエストを送るときに `/tags/%E5%B0%8F%E8%AA%AC.html` にして送る。WHATWG URL 標準では、`~`（U+007E）より大きい符号位置はすべてエンコードの対象（C0 control percent-encode set）で、パスではさらに空白・`"`・`#`・`<`・`>`・`?`・`^`・`` ` ``・`{`・`}` もエンコードする（path percent-encode set）。

## `+` は空白か？

場所によって違う。

| 場所 | `+` の意味 | 空白の書き方 |
|---|---|---|
| パス（`/a+b.html`） | `+` そのもの | `%20` |
| フォームの送信（`application/x-www-form-urlencoded`。クエリ文字列など） | 空白 | `+`（`+` そのものは `%2B`） |

WHATWG URL 標準のフォーム用エンコードは、空白を `+` にする（spaceAsPlus）。この規則でパスをデコードすると、ファイル名の `+` が空白に化ける。**パスをデコードするときは `+` を戻さない。**

## デコードの実装で気をつけること

### バイト列に戻してから UTF-8 として読む

`%E5` だけでは文字にならない。全部をバイトに戻してから、まとめて UTF-8 として解釈する。戻したバイト列が UTF-8 として不正（`%FF` など）ならエラーにする。

`%` は ASCII なので、UTF-8 の多バイト文字の途中に現れることはない。だから入力を1バイトずつ見ても安全。

```rust
/// `%XX` を1バイトに戻し、UTF-8 として解釈する。壊れたエスケープ・不正な UTF-8 は None。
pub fn percent_decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = bytes.get(i + 1..i + 3)?; // 足りなければ None（`abc%`・`%4`）
            let hex = std::str::from_utf8(hex).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?); // `%zz` なら None
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}
```

（my-note のレンダリングエンジンの serve サブコマンドで書いたもの）

### デコードしてから検査する（パストラバーサル）

`..` は `%2E%2E`、`/` は `%2F` とも書ける。「`..` を含むか」をデコードの**前**に調べると、エンコードで隠した `..` を見落とす。

| リクエスト | デコード前に `..` を探す | デコード後に `..` を探す |
|---|---|---|
| `/../secret` | 見つかる | 見つかる |
| `/%2E%2E/secret` | **見落とす** | 見つかる |
| `/..%2Fsecret` | 見つかる | 見つかる |

デコード後のパスをそのまま [[rust-pathbuf|PathBuf]] に `join` すると配信元の外に出られるので、デコードしてから「`.` で始まる区切りがあれば断る」などの検査をする。

### デコードは1回だけ

`%252E` を2回デコードすると `%2E` → `.` になる。検査のあとでもう一度デコードすると、検査をすり抜けられる。デコードは1回だけにして、その結果を検査する（推測を含む一般的な注意。RFC の該当箇所は原文で未確認）。

## curl で試すときの注意

curl は送る前に `..` を自分で解決してしまう。`..` をそのままサーバに届けたいときは `--path-as-is` を付ける。

```sh
curl -s --path-as-is -o /dev/null -w "%{http_code}\n" "http://127.0.0.1:3000/../Cargo.toml"
```

## 出典

- [RFC 3986: Uniform Resource Identifier (URI): Generic Syntax](https://datatracker.ietf.org/doc/html/rfc3986)（2.1 Percent-Encoding、2.3 Unreserved Characters）
- [URL Standard（WHATWG）](https://url.spec.whatwg.org/)（percent-encode set、application/x-www-form-urlencoded）
- [Percent-encoding（MDN）](https://developer.mozilla.org/docs/Glossary/Percent-encoding)
- [Percent-encoding（Wikipedia）](https://en.wikipedia.org/wiki/Percent-encoding)

#url #http #セキュリティ
