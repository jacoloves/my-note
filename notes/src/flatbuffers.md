---
created: 2026-12-30
updated: 2026-12-30
---

# FlatBuffers

`.fbs`でスキーマを書き、`flatc`でコードを生成して使う、Google発のシリアライズライブラリ。**パースやアンパックの手順なしに、シリアライズ済みのバッファをそのまま読める**（in-place / [[zero-copy|ゼロコピー]]）のが最大の特徴。[[protocol-buffers|Protocol Buffers]]は読む前にデコードが必要なので、ここが分かれ目になる。

## 特徴

- **デコード不要** — 公式が真っ先に挙げる利点。生成コードがバッファ上のオフセットをたどって、必要なフィールドだけを読む。
- **スキーマが読み出しの鍵** — スキーマがあるから、パースせずに読める。任意のデータを解釈するにもスキーマが要る。
- **reflection** — `flatc`はパース済みのスキーマを、メタスキーマ（`reflection/reflection.fbs`）に従ったバイナリとして書き出せる。実行時にこれを読み込めば、フォーマットを事前に知らなくてもデータを走査できる。
- **FlexBuffers** — スキーマなし版。こちらもパースやコピーを避けられるが、強い型付けは失う。
- **サイズは大きくなりやすい** — 整数をネイティブサイズで格納するのが読み出しを速くする代わりに、エンコード結果は長くなる。テーブルごとのvtableのオーバーヘッドも、小さなペイロードでは目立つ。
- **スキーマ進化のルールは厳しめ** — [[protocol-buffers|protobuf]]や Thrift より制約が強い。ゼロコピーで読めることの代償とされる。

## Protocol Buffersとの比較

| 観点 | Protocol Buffers | FlatBuffers |
|---|---|---|
| 読み出し | デコードが必要 | デコード不要（in-place） |
| サイズ | 小さい（varint） | 大きめ（ネイティブ幅、vtable） |
| スキーマ進化 | 柔軟 | 制約が強い |
| 向く場面 | 通信、永続化、RPC | 読み出し中心、低レイテンシ |

## 使い分け

- 書いたデータを何度も読む、または一部のフィールドだけ読むなら、FlatBuffers。パースコストとコピーを避けられる。
- サイズ、互換性、エコシステムの広さを重視するなら、protobuf。

## 速度についての注意

「読み出しはFlatBuffersが速い」は、複数の資料の方向性が一致している。一方、具体的な倍率（ブログに2.6倍という数字があった）は1つの出典の値で、独立した査読付きのベンチマークは見つかっていない。メッセージの形や言語によって変わるはずなので、実際のワークロードで測って決める。

## [[serialization-moc]]の中での位置づけ

形式の1つ。デコードが要らない側。

## 出典

- [FlatBuffers Docs](https://flatbuffers.dev/)
- [White Paper - FlatBuffers Docs](https://flatbuffers.dev/white_paper/)
- [C++ - FlatBuffers Docs](https://flatbuffers.dev/languages/cpp/)
- [FlexBuffers (Schema-less version) - FlatBuffers Docs](https://flatbuffers.dev/flexbuffers/)
- [google/flatbuffers - GitHub](https://github.com/google/flatbuffers)
- [FlatBuffers vs Protobuf: which serialization format wins? - netguru](https://www.netguru.com/blog/flatbuffers-vs-protobufs)
- [Cap'n Proto, FlatBuffers, and SBE](https://capnproto.org/news/2014-06-17-capnproto-flatbuffers-sbe.html)

#serialization #flatbuffers
