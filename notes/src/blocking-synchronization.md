---
created: 2026-12-30
updated: 2026-12-30
---

# ブロッキング（ロックベースの同期）

ロックで共有データを守る方式。**ロックを持ったスレッドが止まる（停止・遅延する）と、他のスレッドはその間まったく進めない**。これが「ブロッキング」の意味で、[[lock-freedom|ロックフリー]]などの非ブロッキングな進行保証と対になる。

## 進行保証の2段階（ロックベース）

どちらも、スケジューラが公平であること（待っているスレッドにいずれCPUが回ること）を前提にした保証。

- **デッドロックフリー（deadlock-free）** — ロックを取ろうとしているスレッドのうち、**どれか1つは**いずれ成功する。最小限の保証（minimal progress）。
- **[[starvation-freedom|スターベーションフリー]]（starvation-free）** — ロックを取ろうとしている**すべてのスレッドが**いずれ成功する。最大の保証（maximal progress）。

## 非ブロッキングとの違い

- ブロッキング: ロック保持者が止まると、他のスレッドの操作は完了できない。
- 非ブロッキング（[[obstruction-freedom|オブストラクションフリー]]、[[lock-freedom|ロックフリー]]、[[wait-freedom|ウェイトフリー]]）: 一部のスレッドが止まっても、進行が保証される。

## 調べきれていないこと

- 優先度逆転など、ロックの実害の具体例（今回の検索では未確認）。

## ## [[progress-guarantee-moc]]の中での位置づけ

ロックベースの側。非ブロッキング3段階との境目にある。

## 出典

- [Notes on Theory of Distributed Systems](https://arxiv.org/pdf/2001.04235)
- [Herlihy–Shavit のコース資料（Chap6）](https://www.cmi.ac.in/%7Emadhavan/courses/cprg2016/slides/Chap6.pdf)
- [Non-blocking algorithm - Wikipedia](https://www.Wikipedia.com/wiki/Lock-free)

#並行処理 #ブロッキング #ロック
