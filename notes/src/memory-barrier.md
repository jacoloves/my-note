---
created: 2026-12-30
updated: 2026-12-30
---

# メモリバリア（memory barrier / memory fence）

その前後のメモリ操作の**順序を制限する**CPU命令の一種。メモリフェンスとも呼ぶ。コンパイラとCPUの両方に「ここを越えて並べ替えるな」と指示する仕組みとして説明される（Linuxカーネルのドキュメント）。

## なぜ要るか

CPUは性能のためにアウト・オブ・オーダー実行をして、ロードとストアの順序を入れ替えることがある。Linuxカーネルのドキュメントは、CPUは「プログラムの因果関係が保たれているように見える限り」、メモリ操作をどの順序で実行してもよい、という緩いモデルで説明している。

- 同じスレッドの中だけなら、CPUは自分から見た結果の一貫性を守るので、並べ替えは問題にならない。
- **別のスレッド、DMA、割り込みハンドラ**から共有メモリを見たときに、順序の乱れが問題になる。マルチスレッドのプログラムやデバイスドライバで、慎重に制御しないと予測できない動作の原因になる。

```mermaid
sequenceDiagram
    participant A as CPU A（書く側）
    participant M as 共有メモリ
    participant B as CPU B（読む側）
    A->>M: data = 42
    A->>M: ready = 1
    Note over A,M: 並べ替えで ready が先に見えることがある
    B->>M: ready を読む（1）
    B->>M: data を読む（古い値かもしれない）
```

バリアを、書く側の2つのストアの間と、読む側の2つのロードの間に入れると、この逆転を防げる。

## 種類

バリアには複数の種類があり、止める範囲が違う。

- **フルバリア** — 前後のロードとストアのすべてが対象。
- **ストアだけ、ロードだけ、片方向だけ**を止める種類もある。
- Linuxカーネルのドキュメントは、基本の種類として書き込み（ストア）バリアなどを挙げ、書き込みバリアは**読み出し側のバリアなどと対にして**使うのが基本だと説明している（SMPバリアのペアリング）。片側だけに置いても意味が薄い。
- ARMでは`DMB`、`DSB`、`ISB`などの命令が使い分けられる。
- C/C++では`std::atomic_thread_fence`と、`memory_order`（acquire / release など）で表現する。

### C++のフェンスの注意点（cppreferenceの記述）

- あるスレッドのreleaseフェンスと、別のスレッドのacquireフェンスは、共有のatomicオブジェクトを書く・読むことで同期できる。
- フェンスは、同じ`memory_order`を指定したatomicなストア・ロード単体より**強い**同期の制約を課す。
- フェンスだけでは効果がなく、同期の対象になるatomicなロード・ストアが必要。
- x86では、ほとんどのフェンスはCPU命令を出さず、コンパイラの並べ替えを抑えるだけ。例外は`memory_order_seq_cst`のフェンス。

## x86ならバリアは不要か

不要とは言えない。x86でも、書き込みの後の読み込みが先に見える逆転（StoreLoad）は起きる。

## 使われる場面

- 同期プリミティブ（ロックなど）
- マルチプロセッサでの[[lock-freedom|ロックフリー]]なデータ構造
- ハードウェアを制御するデバイスドライバ

## 関連

- 進行保証の整理は[[progress-guarantee-moc]]。

## 調べきれていないこと

- `smp_mb()`、`smp_rmb()`、`smp_wmb()`の個別の厳密な意味は、今回の検索では確認できていない。カーネルの`memory-barriers.txt`を直接読む必要がある。
- ARMの`DMB`/`DSB`/`ISB`それぞれの違い。

## 出典

- [メモリバリア - Weblio辞書](https://www.weblio.jp/content/MemoryBarrier)
- [Memory ordering - Wikipedia](https://www.wikipedia.org/wiki/LFENCE)
- [Linux Kernel Memory Barriers（memory-barriers.txt）](https://www.kernel.org/doc/Documentation/memory-barriers.txt)
- [std::atomic_thread_fence - cppreference（ミラー）](https://www.fi.muni.cz/~xvaclav/cppreference/en/cpp/atomic/atomic_thread_fence.html)
- [std::memory_order - cppreference（ミラー）](https://fi.muni.cz/~xvaclav/cppreference/en/cpp/atomic/memory_order.html)
- [Is Parallel Programming Hard, And, If So, What Can You Do About It?](https://arxiv.org/pdf/1701.00854)

#memory-barrier #並行処理 #cpu #メモリモデル
