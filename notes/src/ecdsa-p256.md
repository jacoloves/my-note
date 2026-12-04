---
created: 2026-12-04
updated: 2026-12-04
---

# ECDSA P-256（楕円曲線P-256を使うデジタル署名）

ECDSAは楕円曲線を使うデジタル署名アルゴリズム。P-256は使う曲線の名前。秘密鍵で署名し、公開鍵で検証する。暗号化ではなく署名の仕組み。

| 名前 | 使われる場所 |
|---|---|
| P-256 | NIST、JOSE |
| secp256r1 | SEC 2、TLS |
| prime256v1 | OpenSSL |

3つとも同じ曲線。安全性は128ビット相当とされる。

## 曲線と鍵

素数 \(p\) を法とする次の曲線上の点を使う。

$$y^2 \equiv x^3 - 3x + b \pmod p, \quad p = 2^{256} - 2^{224} + 2^{192} + 2^{96} - 1$$

曲線で決められた基点 \(G\)（位数 \(n\)）に対して:

- 秘密鍵: 整数 \(d\)（\(1 \le d < n\)）
- 公開鍵: 点 \(Q = dG\)

\(d\) から \(Q\) の計算は速いが、\(Q\) から \(d\) を求めるのは現在の古典計算機では現実的でない（楕円曲線離散対数問題）。同程度の強度のRSA（3072ビット）より鍵と署名が小さい。

## 署名と検証

\(z\) はメッセージのハッシュ値（P-256ならSHA-256が定番）。

署名: 使い捨ての秘密の数 \(k\) を選び、

$$r = (kG)_x \bmod n, \quad s = k^{-1}(z + rd) \bmod n$$

署名は \((r, s)\)。\(r\) か \(s\) が0ならやり直す。

検証:

$$(zs^{-1})G + (rs^{-1})Q$$

この点の \(x\) 座標が \(\bmod n\) で \(r\) に一致すれば正しい。\(s\) の定義から、この式は \(kG\) になる。

## kの扱いが急所

同じ \(k\) で2つのメッセージに署名すると \(r\) が同じになり、式を引き算するだけで解ける。

$$k = \frac{z_1 - z_2}{s_1 - s_2}, \quad d = \frac{s_1 k - z_1}{r} \pmod n$$

わずかな偏りでも攻撃につながりうる。RFC 6979は、秘密鍵とメッセージから \(k\) を決定的に導出して、乱数の品質に依存しない方式を定めている。

## 署名のバイト表現は2種類

| 形式 | 長さ | 使う場所 |
|---|---|---|
| \(r \| s\) を各32バイトで連結 | 64バイト固定 | JWS の `ES256` |
| ASN.1 DER（SEQUENCE of INTEGER） | 可変 | X.509、TLS |

混同すると検証に失敗する。`ES256`はP-256とSHA-256のECDSA。[[salesforce-jwt-bearer-flow|SalesforceのJWT Bearerフロー]]の署名はこれではなくRSA SHA-256。

## 量子計算機との関係

十分に大きな量子計算機があれば、ショアのアルゴリズムで離散対数問題が解ける。P-256に限らず、楕円曲線暗号全般とRSAが対象。NIST IR 8547は、ECDSAなどを2030年より後は非推奨、2035年より後は使用不可とする方針（二次情報で確認。原文は未読）。移行先は耐量子暗号（PQC）。

ブラウザ側の動きは[[chrome-p256-ca-distrust|ChromeのP-256 CA鍵の信頼停止]]。

#cryptography #security #ecdsa

## 出典

- [RFC 6979 - Deterministic Usage of DSA and ECDSA](https://www.rfc-editor.org/rfc/rfc6979)
- [RFC 7518 3.4 - ECDSA署名（JWS）](https://www.rfc-editor.org/rfc/rfc7518#section-3.4)
- [P-256 curve parameters（ecdsa.com）](https://ecdsa.com/curves/p-256)
- [NIST IR 8547 の解説（postquantum.com）](https://postquantum.com/security-pqc/nist-ir-8547-final/)
