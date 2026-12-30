---
created: 2026-12-30
updated: 2026-12-30
---

# スターベーションフリー（starvation-free）

ロックベース（[[blocking-synchronization|ブロッキング]]）の進行保証のうち、**ロックを取ろうとするすべてのスレッドが、いずれ成功する**という最大の保証。「飢餓（starvation）」、つまり特定のスレッドがいつまでも順番が回ってこない状態を排除する。

- 公平なスケジューリングが前提。
- 論文によっては、「クラッシュしないすべての実行で maximal progress を保証する」と定義される。デッドロックフリーとウェイトフリーの間に位置づける枠組みがある。
- スターベーションフリーならデッドロックフリー（逆は成り立たない）。
- 対応する最小限の保証が**デッドロックフリー**（どれか1つのスレッドが成功すればよい）。

## 非ブロッキングとの関係

スターベーションフリーでも、ロックを持つスレッドが止まれば他は進めない。この点が[[wait-freedom|ウェイトフリー]]との違い。

## 調べきれていないこと

- スターベーションフリーの境界を扱う専用の資料は見つからず、論文1本の定義が主な拠り所。具体的なアルゴリズム（公平なロックなど）は未確認。

## ## [[progress-guarantee-moc]]の中での位置づけ

ロックベース側の「最大の保証」。

## 出典

- [Notes on Theory of Distributed Systems](https://arxiv.org/pdf/2001.04235)
- [Herlihy–Shavit のコース資料（Chap6）](https://www.cmi.ac.in/%7Emadhavan/courses/cprg2016/slides/Chap6.pdf)
- [Non-blocking algorithm - Wikipedia](https://www.Wikipedia.com/wiki/Lock-free)
- [Are Lock-Free Concurrent Algorithms Practically Wait-Free?](https://arxiv.org/pdf/1311.3200)

#並行処理 #ブロッキング #スターベーション
