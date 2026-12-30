---
created: 2026-12-30
updated: 2026-12-30
---

# ロックフリー（lock-free）

非ブロッキングの進行保証の1つ。**システム全体としては必ず誰かの操作が完了する**。ただし個々のスレッドが前に進む保証はなく、特定のスレッドが飢餓状態になりうる。「誰かは必ず進むが、あなたとは限らない」と説明される。

- 名前に「ロック」とあるが、ロックを使わないこと自体が定義ではなく、**ロックを持つスレッドの停止で全体が止まらない**ことが本質。
- 非ブロッキングの中では、[[wait-freedom|ウェイトフリー]]が最大の保証、ロックフリーが最小限の保証（minimal progress）と整理される（Herlihy–Shavit）。
- [[wait-freedom|ウェイトフリー]]ならロックフリー。逆は成り立たない。
- ロックフリーのキューでも、特定のスレッドが長時間待たされることはある。
- 実装では、CAS（比較してから交換する命令）のような atomic 操作を使い、失敗したらやり直す形が一般的（推測を含む。この点は今回の検索では未確認）。メモリの順序は[[memory-barrier|メモリバリア]]で制御する。

## 実用上の話

「Are Lock-Free Concurrent Algorithms Practically Wait-Free?」という論文が、ロックフリーのアルゴリズムが実用上はウェイトフリーに近い振る舞いをするか、を扱っている（内容は未精査）。

## 調べきれていないこと

- CAS やABA問題など、実装の詳細。

## ## [[progress-guarantee-moc]]の中での位置づけ

非ブロッキングの中間。システム全体の進行を保証する。

## 出典

- [Notes on Theory of Distributed Systems](https://arxiv.org/pdf/2001.04235)
- [Herlihy–Shavit のコース資料（Chap6）](https://www.cmi.ac.in/%7Emadhavan/courses/cprg2016/slides/Chap6.pdf)
- [Non-blocking algorithm - Wikipedia](https://www.Wikipedia.com/wiki/Lock-free)
- [Lock-freeとWait-freeアルゴリズム](https://pedia.3rd-in.co.jp/wiki/Lock-free%E3%81%A8Wait-free%E3%82%A2%E3%83%AB%E3%82%B4%E3%83%AA%E3%82%BA%E3%83%A0)
- [Are Lock-Free Concurrent Algorithms Practically Wait-Free?](https://arxiv.org/pdf/1311.3200)

#並行処理 #非ブロッキング #ロックフリー
