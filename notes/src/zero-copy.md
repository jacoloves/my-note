---
created: 2026-12-30
updated: 2026-12-30
---

# ゼロコピー（zero-copy）

データを移動・利用するときに、CPUによるメモリ領域間の**不要なコピーを省く**考え方の総称。名前に反して物理的なデータ転送がなくなるわけではなく、減らせるのは「CPUが介在する無駄なコピー」。

文脈によって、少なくとも次の2つの意味で使われる。

## 1. I/Oのゼロコピー（OS・ネットワーク）

ファイルをネットワークへ送る従来の経路では、データが次のように動く。

```mermaid
flowchart LR
    D[ディスク] --> P[カーネルのページキャッシュ]
    P -->|コピー| U[ユーザー空間のバッファ]
    U -->|コピー| S[ソケットのカーネルバッファ]
    S --> N[NIC]
```

カーネルとユーザー空間の間のコピーとコンテキストスイッチが無駄になる。

- **`sendfile()`** — 2つのファイルディスクリプタ間のコピーをすべてカーネル内で行い、ユーザー空間のバッファを経由しない。コンテキストスイッチも1回の呼び出しあたり2回に減る。
- **`mmap()`** — ファイルをアプリケーションの仮想アドレス空間へ直接マップする。
- **`splice`** — Linuxの、コピーを避けるインタフェースの1つ。
- **`MSG_ZEROCOPY`** — 送信系のソケット呼び出しにコピー回避を広げるフラグ。おおむね10KB程度以上の書き込みでないと効果が薄い。

## 2. デシリアライズのゼロコピー（データ形式）

シリアライズ済みのバイト列を、別の表現へ変換せず**そのバイト列を直接参照して**使う。読み出しに要する時間とメモリが減る。

- [[flatbuffers|FlatBuffers]]は、パース・アンパックなしで読める（in-place）ことを最大の利点にしている。
- 対照的に、[[protocol-buffers|Protocol Buffers]]は読む前にデコードして、別のオブジェクトへ変換する。

### この方式のコスト

- **アラインメント** — バッファが適切に整列している保証がないと、`u64`などをそのまま借用できない。rkyv（Rust）は必要な位置までパディングして対処する。Cap'n Proto は全データを64ビット境界に揃え、帯域をCPUアクセスの速さと引き換えにしている（ブログの記述）。
- **ポインタの表現** — FlatBuffers と Cap'n Proto は絶対オフセットを使い、rkyv は相対ポインタを選んだ（比較サーベイの記述）。
- **エンディアン** — 整数配列をそのまま参照するやり方は、エンディアンが違う環境では中身が壊れる。
- **サイズ** — 読み出しやすいレイアウトにする分、エンコード結果は大きくなりやすい（[[flatbuffers|FlatBuffers]]のサイズ参照）。
- **常に最適とは限らない** — Apache Iggy のチームは、rkyv では複雑な型の再実装が必要になることなどから、メモリレイアウトを自分で制御できる軽量な方式を選び、ゼロコピーが常に最適とは限らないと述べている。

### 調べきれていないこと

`mmap`と組み合わせたときのトレードオフ（ページフォルト、ファイルの書き換え、信頼できないファイルの検証）は、今回の検索では裏が取れていない。推測では書かない。

## 関連

- 確保を減らす方向の話として、[[object-pool|オブジェクトプール]]がある。

## [[serialization-moc]]の中での位置づけ

考え方の1つ。デシリアライズの文脈で[[flatbuffers|FlatBuffers]]を支える。

## 出典

- [Zero copy - Wikipedia](https://www.wikipedia.com/wiki/Zero-copy)
- [msg zerocopy - The Linux Kernel documentation](https://docs.kernel.org/next/networking/msg_zerocopy.html)
- [Linux Zero Copy Using sendfile - Medium](https://medium.com/swlh/linux-zero-copy-using-sendfile-75d2eb56b39b)
- [Understanding Zero Copy - DZone](https://dzone.com/articles/understanding-zero-copy)
- [Zero-copy deserialization - rkyv](https://rkyv.org/zero-copy-deserialization.html)
- [Zero-copy (de)serialization - Apache Iggy](https://iggy.apache.org/blogs/2025/05/08/zero-copy-deserialization/)
- [Zero-copy #2: Zero-copy all the things! - In Pursuit of Laziness](https://manishearth.github.io/blog/2022/08/03/zero-copy-2-zero-copy-all-the-things)
- [Real Zero-Copy: A Technical Autopsy of Cap'n Proto - DEV Community](https://dev.to/rafacalderon/real-zero-copy-a-technical-autopsy-of-capn-proto-and-the-serialization-fallacy-3n64)

#zero-copy #serialization #os
