---
created: 2026-12-30
updated: 2026-12-30
---

# Protocol Buffers（protobuf）

`.proto`でスキーマを書き、`protoc`でコードを生成して使う、スキーマ駆動のバイナリシリアライズ形式。読む側は**バイト列をデコードして、言語のオブジェクトに変換してから**フィールドへアクセスする。この点が[[flatbuffers|FlatBuffers]]との最大の違い。

## 特徴

- **可変長整数（varint）** — 整数は1〜10バイトの可変長で詰める。小さい値ほど短くなるので、全体のサイズが小さくなりやすい。
- **フィールド番号で識別する** — 各フィールドは「フィールド番号とワイヤタイプ」を1つのvarintにまとめたタグ（`(field_number << 3) | wire_type`）で始まる。名前ではなく番号で識別するため、フィールド名やメッセージ名の変更、別パッケージへの移動はワイヤ互換性を壊さない。
- **未知のフィールドを読み飛ばせる** — ワイヤタイプからペイロードの長さが分かるので、古いパーサーは新しいフィールドを無視できる。前方・後方互換を保ちやすい。
- **フィールドの順序は自由** — `.proto`内の宣言順はシリアライズに影響せず、パーサーはどの順序でも受け付ける。
- **フィールド番号の範囲** — 通常のフィールドは1〜2^29−1。タグ内でワイヤタイプが3ビットを使うため。

## 使いどころ

- 通信（gRPCの標準フォーマット）や永続化など、サイズと互換性を重視する場面。
- 読み出し側のデコードコストは避けられない。そこが問題なら、[[zero-copy|ゼロコピー]]で読める[[flatbuffers|FlatBuffers]]を検討する。

## 比較

[[flatbuffers|FlatBuffers]]との比較表は、そちらのノートにまとめてある。

## [[serialization-moc]]の中での位置づけ

形式の1つ。デコードが要る側。

## 出典

- [Encoding - Protocol Buffers Documentation](https://protobuf.dev/programming-guides/encoding/)
- [Proto Limits - Protocol Buffers Documentation](https://protobuf.dev/programming-guides/proto-limits/)
- gRPCの標準フォーマットである点は、一般的な知識（公式での確認は未実施）

#serialization #protobuf
