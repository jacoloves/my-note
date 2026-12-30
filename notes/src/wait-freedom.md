---
created: 2026-12-30
updated: 2026-12-30
---

# ウェイトフリー（wait-free）

非ブロッキングの進行保証のうち最強のもの。**他のスレッドが何をしていても、どのスレッドの操作も有限のステップ数で完了する**。

- すべてのスレッドが進むので、個々のスレッドの飢餓がない（maximal progress）。
- ウェイトフリーなら[[lock-freedom|ロックフリー]]（逆は成り立たない）。
- 他のスレッドの停止や遅延に左右されない。
- 通常は実装の複雑さが大きく増す、という指摘がある。

## 調べきれていないこと

- 具体的なウェイトフリーのデータ構造の例と、そのコスト。

## ## [[progress-guarantee-moc]]の中での位置づけ

非ブロッキングの最上位。

## 出典

- [Notes on Theory of Distributed Systems](https://arxiv.org/pdf/2001.04235)
- [Herlihy–Shavit のコース資料（Chap6）](https://www.cmi.ac.in/%7Emadhavan/courses/cprg2016/slides/Chap6.pdf)
- [Non-blocking algorithm - Wikipedia](https://www.Wikipedia.com/wiki/Lock-free)
- [Lock-freeとWait-freeアルゴリズム](https://pedia.3rd-in.co.jp/wiki/Lock-free%E3%81%A8Wait-free%E3%82%A2%E3%83%AB%E3%82%B4%E3%83%AA%E3%82%BA%E3%83%A0)

#並行処理 #非ブロッキング #ウェイトフリー
