---
created: 2026-12-30
updated: 2026-12-30
---

# オブストラクションフリー（obstruction-free）

非ブロッキングの進行保証のうち最も弱いもの。**他のスレッドがすべて止まって単独で動けるなら、そのスレッドは有限ステップで完了できる**。他のスレッドとの干渉（obstruction）がなければ進める、という意味。

- Herlihy、Luchangco、Moir の定式化が起源とされる。
- ロックを使わないので、ロック保持者が止まって全体が進めなくなることはない。ブロッキングにならない。
- 競合し続けると、お互いの邪魔をして**誰も進めない**（ライブロック）可能性がある。[[lock-freedom|ロックフリー]]との違いはここ。
- 競合を避けるために、バックオフ（待ち時間を置いて再試行）などと組み合わせて使う、というのが一般的な説明（推測を含む。専用の資料は未確認）。
- ソフトウェアトランザクショナルメモリ（STM）の論文・特許にこの用語が出てくる。

## 調べきれていないこと

- 日本語の詳しい解説は見つからなかった。
- バックオフなど、競合管理の具体的な方法。

## ## [[progress-guarantee-moc]]の中での位置づけ

非ブロッキング3段階のうち最も弱い。

## 出典

- [Notes on Theory of Distributed Systems](https://arxiv.org/pdf/2001.04235)
- [Herlihy–Shavit のコース資料（Chap6）](https://www.cmi.ac.in/%7Emadhavan/courses/cprg2016/slides/Chap6.pdf)
- [Non-blocking algorithm - Wikipedia](https://www.Wikipedia.com/wiki/Lock-free)
- [Obstruction-freedom - Yale Pinewiki](https://cs.yale.edu/homes/aspnes/pinewiki/ObstructionFreedom.html)

#並行処理 #非ブロッキング
