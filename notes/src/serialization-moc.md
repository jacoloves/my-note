---
created: 2026-12-30
updated: 2026-12-30
---

# シリアライズ MOC

データをバイト列にして保存・送信する「シリアライズ」まわりを束ねるハブノート。[[moc|MOC]] の方針に従い、深掘りは配下のノートに任せる。

軸は「**読むときにデコードが要るか**」。要る側が protobuf、要らない側が FlatBuffers で、後者を支える考え方がゼロコピー。

## 形式

- [[protocol-buffers]] — `.proto` でスキーマを書くバイナリ形式。可変長整数で小さく、フィールド番号で進化させやすい。読む前にデコードが必要。
- [[flatbuffers]] — `.fbs` でスキーマを書く形式。パースなしにバッファをそのまま読める。代わりにサイズは大きめで、スキーマ進化の制約が強い。

## 考え方

- [[zero-copy]] — 不要なコピーを省く考え方の総称。I/O（`sendfile` など）と、デシリアライズ（FlatBuffers など）の2つの文脈がある。

## 関係

```mermaid
flowchart LR
    Z[zero-copy] -->|デシリアライズの文脈| F[flatbuffers]
    P[protocol-buffers] -.->|デコードが要る。対照的| F
    F -->|比較| P
```

## 読む順番

1. [[protocol-buffers]] で、標準的なスキーマ駆動のバイナリ形式を知る。
2. [[flatbuffers]] で、デコードなしで読める形式との違いを知る。
3. [[zero-copy]] で、その「デコードなし」の背景と代償（アラインメント、エンディアン、サイズ）を知る。

## まだノートになっていないこと

- varint（protobuf の可変長整数）
- FlexBuffers（FlatBuffers のスキーマなし版）
- gRPC（protobuf の主な用途）
- mmap（ゼロコピーの I/O 側とデータ形式側の両方に出てくる）
- 同じデータを両形式でエンコードしてサイズを比べる実験

#moc #serialization
