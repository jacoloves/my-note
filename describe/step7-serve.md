# step7: serve サブコマンド（server.rs・watch.rs）— 配信と保存時の自動再ビルド

設計全体は [step0-design.md](step0-design.md) を参照。前提は [step6-render.md](step6-render.md) まで完了し、master にマージ済みであること（PR #6）。

## この step のゴール

- CLI に `serve` サブコマンドを追加: `cargo run -- serve [<dir>] [<out>] [<port>]`（省略時は `../notes/src` → `../public`、ポート `3000`）
  1. 起動時に1回 build する（step6 の `write_site` をそのまま使う）
  2. std の `TcpListener` で `127.0.0.1:<port>` に bind し、`public/` のファイルを HTTP で返す（`server.rs`）
  3. 別スレッドで `notes/src/`・`engine/templates/`・`engine/static/` を 500ms ごとに見て、変わっていたら build し直す（`watch.rs`）
- 日本語のタグページ（`tags/データ構造.html`）を、ブラウザが送ってくるパーセントエンコードのパスから開ける
- ディレクトリの外（`/../Cargo.toml`）や隠しファイル（`/.my-note-build`）は返さない
- 完了時: `cargo run -- serve` のあと `open http://127.0.0.1:3000/`。ノートを保存して F5 を押すと反映されている

```mermaid
flowchart LR
  subgraph main["メインスレッド"]
    L["TcpListener<br/>127.0.0.1:3000"] --> H["handle_connection<br/>（1接続ずつ順番に）"]
    H --> R["respond<br/>parse_request_line → resolve_target → fs::read"]
  end
  subgraph watcher["監視スレッド"]
    S["snapshot<br/>（500ms ごと）"] -- 前回と違う --> B["build<br/>load_notes → Site::build → write_site"]
  end
  N["notes/src/*.md<br/>templates/・static/"] --> S
  B -- 書く --> P[("public/")]
  R -- 読む --> P
  K{{"build_lock<br/>Mutex&lt;()&gt;"}} -.排他.- B
  K -.排他.- R
```

---

## 予備知識

### HTTP/1.1 の最小限（この step で扱う範囲）

ブラウザが送ってくるもの（リクエスト）。改行は `\r\n`（CRLF）。**空行でヘッダが終わる**。

```text
GET /tags/%E5%B0%8F%E8%AA%AC.html HTTP/1.1     ← リクエスト行: メソッド ターゲット バージョン
Host: 127.0.0.1:3000                           ← ヘッダ（この step では読み飛ばす）
Accept: text/html
                                               ← 空行（\r\n だけの行）
```

サーバが返すもの（レスポンス）。

```text
HTTP/1.1 200 OK                                ← ステータス行: バージョン コード 説明
Content-Type: text/html; charset=utf-8         ← 本文の種類。charset がないと日本語が化けることがある
Content-Length: 1234                           ← 本文のバイト数（文字数ではない）
Cache-Control: no-store                        ← キャッシュさせない（F5 で必ず新しいものを取りに来させる）
Connection: close                              ← 返したら接続を閉じる
                                               ← 空行
<!DOCTYPE html>...                             ← 本文
```

| ヘッダ / 決まりごと | この step での扱い | 理由 |
|---|---|---|
| メソッド | `GET` だけ。他は `405` | 静的ファイルを返すだけなので、ほかは要らない |
| `Content-Length` | 必ず付ける | 本文の終わりをブラウザに伝える。日本語は UTF-8 で1文字3バイトなので、`String::len()`（バイト数）を使う |
| keep-alive（1接続で複数リクエスト） | しない。`Connection: close` | 1リクエストごとに閉じれば「次のリクエストがいつ来るか」を考えなくてよい。ローカルなので接続のやり直しは安い |
| `Cache-Control: no-store` | 付ける | 再ビルドした直後に、ブラウザが古いページや CSS を使い回さないようにする |

### パーセントエンコーディング

URL のパスには ASCII の一部の文字しか書けない。それ以外は **UTF-8 のバイト列を `%XX`（16進数2桁）で1バイトずつ書く**。

| 元の文字 | UTF-8 のバイト | エンコード後 |
|---|---|---|
| `小` | `E5 B0 8F` | `%E5%B0%8F` |
| `説` | `E8 AA AC` | `%E8%AA%AC` |
| `.` | `2E` | `.`（そのまま書いてもよいし `%2E` でもよい） |

step6 の HTML には `href="tags/小説.html"` と日本語のまま書いてある。ブラウザはこれをリクエストするときに `/tags/%E5%B0%8F%E8%AA%AC.html` に直して送ってくる。サーバはこれを**バイト列に戻してから UTF-8 として読み**、ファイル名と突き合わせる。

- 実ノートの日本語タグは6件（`キャッシュ`・`データ構造`・`ヴァンパイア`・`小説`・`海外ドラマ`・`画像配信`）。どれも serve で開けることを手順8で確かめる。
- `%2E%2E`（= `..`）のように、**エンコードで危険な文字を隠せる**。だから「デコードしてから」危険な区切りを調べる（順番が逆だとすり抜けられる）。
- `+` を空白に戻すのはクエリ文字列（`?q=a+b`）の規則で、パスには当てはまらない。

### ディレクトリトラバーサル

`GET /../Cargo.toml` を素直に `public/` と `join` すると `public/../Cargo.toml` = リポジトリのファイルが読めてしまう。ローカル専用でも、**ブラウザで開いた別のサイトの JavaScript が `http://127.0.0.1:3000/...` を叩く**ことはありうるので、配信元の外は返さない。

この step では「`/` で区切った**どれか1つでも `.` で始まっていたら 404**」という単純な規則にする。`..` も `.my-note-build`（印のファイル）もこれで弾ける。curl は普通 `..` を自分で消してから送るので、試すときは `--path-as-is` を付ける（手順8）。

### mtime ポーリングによる変更検知

ファイルには最終更新時刻（mtime）がある（`fs::metadata(path)?.modified()`）。一定の間隔で「パス → mtime」の一覧（**スナップショット**）を取り、前回と比べる。

| 起きたこと | スナップショットの違い |
|---|---|
| ノートを上書き保存 | 同じパスの mtime が変わる |
| ノートを追加 | キーが増える |
| ノートを削除・改名 | キーが減る（改名は「減る＋増える」） |

`BTreeMap<PathBuf, SystemTime>` にしておけば、`!=` で比べるだけでこの3つをまとめて検知できる（`HashMap` でも `==` は使えるが、`BTreeMap` はデバッグ表示がパス順に並んで読みやすい）。

### スレッド・`Arc`・`Mutex`

| 道具 | 役割 | この step での使い方 |
|---|---|---|
| `std::thread::spawn` | 別スレッドを立てる。渡すクロージャは `'static`（借用を持ち込めない）なので `move` で所有権ごと渡す | 監視スレッドを1本立てる |
| `Arc<T>` | 複数スレッドで共有できる参照カウント付きポインタ。`Arc::clone` はカウントを増やすだけ | `build_lock` をメインスレッドと監視スレッドで共有する |
| `Mutex<T>` | 同時に1スレッドだけが中身に触れるようにする。`lock()` が返すガードを drop すると解放される | 守る中身はなく、「ビルド中は読ませない」排他にだけ使うので `Mutex<()>` |
| poison | ロックを持ったまま panic すると `lock()` が `Err` を返すようになる | 中身が `()` で壊れようがないので `unwrap_or_else(PoisonError::into_inner)` で無視する |

### ブラウザの preconnect と読み込みのタイムアウト（このマシンで試した結果）

ブラウザは、次に使いそうな接続を**リクエストを送らないまま**先に開いておくことがある（preconnect）。1スレッドで順番に処理するサーバでは、その接続の `read` で止まっている間、**ほかのリクエストがすべて待たされる**。

Python で「何も送らない接続」を1本開けてから curl したところ:

| `set_read_timeout` | curl が返ってくるまで |
|---|---|
| なし | （試していない）理屈では、何も送らない接続が閉じられるまで `read` で止まり、返ってこない |
| 2秒 | 2.0 秒 |
| **500ms（採用）** | **0.50 秒** |

127.0.0.1 なら本物のリクエストは数ミリ秒で届くので 500ms で十分。タイムアウトした `read` は、macOS・Linux などの Unix では普通 `ErrorKind::WouldBlock`（macOS では `os error 35` = EAGAIN）、Windows では `TimedOut` で返ることがある（`TcpStream::set_read_timeout` のドキュメントより）。両方とも「よくあること」として、警告ではなく1行の情報として出す。

---

## この step で決めたこと

| 論点 | 決定 | 理由 |
|---|---|---|
| 変更の検知 | **mtime ポーリング（std のみ・500ms 間隔）**（Shotaro が選択） | 依存を増やさない。数十ファイルなら負荷は無視できる。OS のイベントのように、エディタの一時ファイルで何度も通知が来る問題（debounce が要る）もない |
| 並行処理 | **接続は1スレッドで順番に処理＋監視スレッド1本**（Shotaro が選択） | ローカルで自分1人が見るだけなので十分。構造が単純で、ロックの考え方を学ぶのにちょうどよい |
| ブラウザの自動リロード | **入れない（F5）**（Shotaro が選択） | step7 は配信と再ビルドに絞る |
| 監視するもの | **`notes/src/`・`engine/templates/`・`engine/static/` の直下のファイル。`.` で始まるものは除く** | テンプレートと CSS の変更も反映したい（step6 で「実行時に読む」にした理由）。`.DS_Store`・vim の `.foo.md.swp` で無駄に再ビルドしない |
| 比べる相手 | **ビルドを始める前に取ったスナップショット** | ビルド中に保存されたファイルは、次の回に「変わった」と検知され、もう一度ビルドされる（取りこぼさない） |
| ビルド中の配信 | **`Mutex<()>` で排他。ファイルを読む間だけロックを取る** | step6 の `write_site` は出力先を丸ごと消してから書くので、途中で読むと 404 や書きかけのファイルを返してしまう |
| ロックの範囲 | **リクエストを読む間は取らない。`respond`（ファイルを読む）の間だけ** | 何も送ってこない接続を待つ間（最大 500ms）、ビルドまで止めないため |
| ビルドの失敗 | **エラーを表示して配信は続ける**。起動時の失敗でも止めない | frontmatter の書き間違いでサーバが落ちると不便。直して保存すれば、次の回に書き出し直される。読み込み・テンプレートのエラーは `public/` を消す前に起きるので、前回の HTML がそのまま見える |
| bind するアドレス | **`127.0.0.1` だけ** | `0.0.0.0` にすると、同じ Wi-Fi の他の端末からノートが見えてしまう |
| ポート | **既定 3000。第3引数で変えられる**。bind はビルドより先 | ポートが使用中なら、ビルドする前にすぐ分かる |
| パスの解決 | **デコード → `/` で区切る → `.` で始まる区切り・`\`・NUL があれば 404 → `/` で終わるなら `index.html`** | 正規化（`..` を解決する）より「怪しいものは全部断る」方が、抜け道を考えなくてよい |
| エラーのステータス | **解決できないパスもファイルがないのも 404**（400 にしない） | 「なぜ断ったか」を外に教えない。ローカル用なので、区別しなくても困らない |
| リクエストの読み方 | **空行まで読む。上限 8KiB（`Read::take`）** | ヘッダは使わないが、読み切ってから返すのが行儀よい。巨大なヘッダでメモリを使い切らない |
| テストのしやすさ | **`handle_connection` を `Read + Write` のジェネリックにする** | 単体テストでは偽物の接続（`FakeStream`）、統合テストでは本物の `TcpStream` を渡せる |
| モジュール | **`server.rs`（HTTP）と `watch.rs`（変更検知）に分ける** | step0 の構成は `server.rs` だけだったが、2つは互いに知らなくてよい。監視は serve 以外（将来の pre-commit など）でも使える |
| 依存の追加 | **なし** | step0 の「HTTP サーバは std で自作」どおり |

### 案の比較: 変更の検知（Shotaro が選択した論点）

| 観点 | mtime ポーリング（採用） | `notify` crate | リクエスト時に確認 |
|---|---|---|---|
| 依存 | なし | 追加あり（OS ごとの実装を含む） | なし |
| 反映までの遅れ | 最大 500ms＋ビルド時間 | ほぼ即時 | 次にアクセスしたとき |
| 実装量 | 小 | 中（debounce が要る） | 最小 |
| 削除・改名 | キーの増減で自然に分かる | イベントの種類を見分ける | 同左（ポーリングと同じ比較） |
| 落とし穴 | mtime の分解能（APFS はナノ秒なので問題なし） | エディタの保存1回で複数イベント | ビルド中はレスポンスが遅れる |

### 案の比較: 並行処理（Shotaro が選択した論点）

| 観点 | 1スレッド＋監視スレッド（採用） | 接続ごとに `thread::spawn` | スレッドプール |
|---|---|---|---|
| 複雑さ | 低 | 低〜中（`Arc` で root も共有する） | 高 |
| preconnect の影響 | 最大 500ms 待たされる | 受けない | 受けない |
| ロック | `Mutex` で十分 | 読む側を並行にするなら `RwLock` | 同左 |
| 学べること | accept ループ・タイムアウト・排他 | 上に加えて `'static` と共有 | 上に加えてキュー・ワーカー |

### 案の比較: 配信中の再ビルドとの競合

| 観点 | `Mutex` で排他（採用） | 何もしない | 別ディレクトリに書いて差し替え |
|---|---|---|---|
| 書きかけのファイルを返す | 返さない | 返すことがある（たまに 404・崩れた HTML） | 返さない |
| ビルド中のリクエスト | ビルドが終わるまで待つ | すぐ返る | すぐ返る（古い方） |
| 実装量 | 小 | なし | 大（`write_site` の作り直しの仕組みを変える） |

---

## 進め方（TDD）

| 手順 | 内容 | 期待する結果 |
|---|---|---|
| 0 | ブランチを切る | `engine/step7-serve` にいる |
| 1 | `error.rs` に `ServerError` を追加 | ― |
| 2 | `lib.rs` に `server`・`watch` を登録 | ― |
| 3 | **Red**: `server.rs`（中身が空の版）とテスト | ― |
| 4 | **Red**: `watch.rs`（中身が空の版）とテスト | ― |
| 5 | **Red**: 統合テスト `tests/serve_http.rs` を書いて実行 | `--lib` で **21 件失敗**（112 件成功）、`--test serve_http` で **3 件失敗** |
| 6 | **Green**: `server.rs`・`watch.rs` を実装する | lib **133 件**・統合テスト全件成功 |
| 7 | `main.rs` に `serve` サブコマンドを追加 | ― |
| 8 | 実ノートで確認 | 37 件のノート・46 件のタグページ。保存すると書き出し直される |
| 9 | clippy / fmt / コミット / PR | 警告なし |

---

## 手順0: ブランチを切る

```sh
cd ~/ghq/github.com/jacoloves/my-note
git switch master
git pull --ff-only          # PR #6（step6）のマージを取り込む
git switch -c engine/step7-serve
git status -sb              # ## engine/step7-serve と表示されること
cd engine
```

---

## 手順1: error.rs に ServerError を追加する

### `engine/src/error.rs`（ファイルの末尾に追加。既存の `NoteError`・`RenderError` はそのまま）

```rust
/// serve サブコマンド（HTTP サーバ）の起動で起きるエラー。
#[derive(Debug, Error)]
pub enum ServerError {
    /// ポート番号として解釈できない引数が渡された。
    #[error(
        "ポート番号を解釈できません: {value:?}\n  原因: ポート番号は 1〜65535 の整数である必要があります。\n  対処: `cargo run -- serve ../notes/src ../public 3001` のように数字で指定してください。"
    )]
    InvalidPort { value: String },

    /// 指定したアドレス・ポートで待ち受けを始められなかった。
    #[error(
        "{addr} で待ち受けを始められませんでした\n  原因: {source}\n  対処: 別の serve が動いていないか `lsof -i :{port}` で確認するか、`cargo run -- serve ../notes/src ../public 3001` のように別のポートを指定してください。"
    )]
    Bind {
        addr: String,
        port: u16,
        #[source]
        source: std::io::Error,
    },
}
```

#### 解説

| 箇所 | 意味 |
|---|---|
| `InvalidPort { value }` | `serve ../notes/src ../public abc` のように、数字でないポートを渡されたとき。`{value:?}` で `"abc"` と引用符付きで出す（空文字でも見える） |
| `Bind { addr, port, source }` | ポートが使用中（`Address already in use`）など。`port` はメッセージの `lsof -i :{port}` のためだけに持つ |
| `#[source]` | 元の `io::Error` を `std::error::Error::source()` で辿れるようにする（`RenderError` と同じ書き方） |

---

## 手順2: lib.rs にモジュールを登録する

### `engine/src/lib.rs`（`pub mod server;` と `pub mod watch;` を追加。アルファベット順）

```rust
//! my-note のレンダリングエンジン（ライブラリ部分）。
//!
//! main.rs（CLI）はこのライブラリを呼ぶだけの薄い層にし、
//! ロジックはすべてここに置いてテストしやすくする。

pub mod error;
pub mod markdown;
pub mod math;
pub mod note;
pub mod render;
pub mod server;
pub mod site;
pub mod tag;
pub mod watch;
pub mod wikilink;
```

---

## 手順3（Red）: server.rs を、中身が空の版とテストで作る

型（`RequestLine`・`Response`・`Handled`）と関数の形（シグネチャ）だけを先に決め、テストを書く。関数の中身は「必ず失敗する値」を返しておく。`let _ = x;` は「引数を使っていない」警告を消すための書き方。

### `engine/src/server.rs`（新規作成 — Red 版）

```rust
//! `public/` を HTTP で配信する、ローカル専用の小さな静的ファイルサーバ。
//!
//! （Red 版: 型とテストだけを先に書き、関数の中身は空。手順6で本物に書き換える）

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::error::ServerError;

/// リクエスト行（`GET /index.html HTTP/1.1`）を分解したもの。
#[derive(Debug, PartialEq, Eq)]
pub struct RequestLine<'a> {
    /// メソッド（`GET` など）。
    pub method: &'a str,
    /// リクエストターゲット（`/tags/rust.html?x=1` など。パーセントエンコードされたまま）。
    pub target: &'a str,
}

/// 返すレスポンス。`to_bytes` で HTTP の形にする。
#[derive(Debug, PartialEq, Eq)]
pub struct Response {
    /// ステータスコード（200・404 など）。
    pub status: u16,
    /// `Content-Type` ヘッダの値。
    pub content_type: &'static str,
    /// 本文。
    pub body: Vec<u8>,
}

/// 1接続を処理した結果（ログの表示用）。
#[derive(Debug, PartialEq, Eq)]
pub struct Handled {
    /// 受け取ったリクエスト行（空なら、何も送られてこなかった接続）。
    pub request_line: String,
    /// 返したステータスコード。
    pub status: u16,
}

/// Red: まだ何も解析しない。
pub fn parse_request_line(line: &str) -> Option<RequestLine<'_>> {
    let _ = line;
    None
}

/// Red: まだ何もデコードしない。
pub fn percent_decode(s: &str) -> Option<String> {
    let _ = s;
    None
}

/// Red: まだ何も解決しない。
pub fn resolve_target(target: &str) -> Option<PathBuf> {
    let _ = target;
    None
}

/// Red: まだ空文字を返す。
pub fn content_type(path: &Path) -> &'static str {
    let _ = path;
    ""
}

impl Response {
    /// 本文がテキスト（日本語の説明）のエラーレスポンス。
    fn text(status: u16, message: &str) -> Response {
        Response {
            status,
            content_type: "text/plain; charset=utf-8",
            body: message.as_bytes().to_vec(),
        }
    }

    /// Red: まだ空のバイト列を返す。
    pub fn to_bytes(&self) -> Vec<u8> {
        Vec::new()
    }
}

/// Red: いつも 500 を返す。
pub fn respond(request_line: &str, root: &Path) -> Response {
    let _ = (request_line, root);
    Response::text(500, "未実装")
}

/// Red: 何も読まず、何も書かない。
pub fn handle_connection<S: Read + Write>(
    stream: S,
    root: &Path,
    build_lock: &Mutex<()>,
) -> io::Result<Handled> {
    let _ = (stream, root, build_lock);
    Ok(Handled {
        request_line: String::new(),
        status: 500,
    })
}

/// Red: いつもエラーにする。
pub fn parse_port(value: &str) -> Result<u16, ServerError> {
    Err(ServerError::InvalidPort {
        value: value.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    // ---- リクエスト行 ----

    /// 「メソッド ターゲット バージョン」に分ける
    #[test]
    fn parses_request_line() {
        assert_eq!(
            parse_request_line("GET /tags/rust.html HTTP/1.1"),
            Some(RequestLine {
                method: "GET",
                target: "/tags/rust.html",
            })
        );
    }

    /// 区切りの数が違う・バージョンが HTTP/1.x でない・ターゲットが / で始まらないものは None
    #[test]
    fn rejects_malformed_request_lines() {
        for line in [
            "",
            "GET",
            "GET /",
            "GET / HTTP/1.1 extra",
            "GET  / HTTP/1.1",
            "GET / HTTP/2",
            "GET index.html HTTP/1.1",
            " / HTTP/1.1",
        ] {
            assert_eq!(parse_request_line(line), None, "{line:?}");
        }
    }

    // ---- パーセントデコード ----

    /// エンコードされていない文字はそのまま
    #[test]
    fn decodes_plain_ascii_as_is() {
        assert_eq!(
            percent_decode("/rust-ownership.html").as_deref(),
            Some("/rust-ownership.html")
        );
    }

    /// 日本語（UTF-8 の3バイト × 文字数）を戻す。大文字・小文字の16進数どちらも読む
    #[test]
    fn decodes_utf8_japanese() {
        assert_eq!(
            percent_decode("/tags/%E5%B0%8F%e8%aa%ac.html").as_deref(),
            Some("/tags/小説.html")
        );
    }

    /// `+` は空白に戻さない
    #[test]
    fn keeps_plus_sign() {
        assert_eq!(percent_decode("a+b").as_deref(), Some("a+b"));
    }

    /// `%` の後ろが16進数2桁でないものは None
    #[test]
    fn rejects_broken_escapes() {
        for s in ["%", "%4", "%zz", "abc%"] {
            assert_eq!(percent_decode(s), None, "{s:?}");
        }
    }

    /// 戻したバイト列が UTF-8 でなければ None
    #[test]
    fn rejects_invalid_utf8() {
        assert_eq!(percent_decode("%FF"), None);
    }

    // ---- パスの解決 ----

    /// ファイル名ならそのまま
    #[test]
    fn resolves_file_path() {
        assert_eq!(
            resolve_target("/b-tree.html"),
            Some(PathBuf::from("b-tree.html"))
        );
    }

    /// `/` で終わるなら index.html を足す
    #[test]
    fn resolves_directory_to_index() {
        assert_eq!(resolve_target("/"), Some(PathBuf::from("index.html")));
        assert_eq!(
            resolve_target("/tags/"),
            Some(PathBuf::from("tags/index.html"))
        );
    }

    /// クエリとフラグメントは捨てる
    #[test]
    fn drops_query_and_fragment() {
        assert_eq!(
            resolve_target("/style.css?v=2"),
            Some(PathBuf::from("style.css"))
        );
        assert_eq!(resolve_target("/a.html#top"), Some(PathBuf::from("a.html")));
    }

    /// 日本語のタグページをデコードして解決する
    #[test]
    fn resolves_encoded_japanese_tag_page() {
        assert_eq!(
            resolve_target("/tags/%E5%B0%8F%E8%AA%AC.html"),
            Some(PathBuf::from("tags/小説.html"))
        );
    }

    /// 連続した / は1つとみなす
    #[test]
    fn ignores_empty_segments() {
        assert_eq!(
            resolve_target("//tags//rust.html"),
            Some(PathBuf::from("tags/rust.html"))
        );
    }

    /// ディレクトリの外（`..`）は、エンコードされていても None
    #[test]
    fn rejects_parent_directory() {
        for target in [
            "/../secret",
            "/tags/../../secret",
            "/%2E%2E/secret",
            "/..%2Fsecret",
        ] {
            assert_eq!(resolve_target(target), None, "{target:?}");
        }
    }

    /// 隠しファイル（印のファイルなど）は見せない
    #[test]
    fn rejects_hidden_files() {
        assert_eq!(resolve_target("/.my-note-build"), None);
    }

    /// バックスラッシュ・NUL を含むものは None
    #[test]
    fn rejects_backslash_and_nul() {
        assert_eq!(resolve_target("/..%5Csecret"), None);
        assert_eq!(resolve_target("/a%00.html"), None);
    }

    /// デコードできないものは None
    #[test]
    fn rejects_undecodable_target() {
        assert_eq!(resolve_target("/%zz.html"), None);
    }

    // ---- Content-Type ----

    /// 拡張子で決める。知らない拡張子・拡張子なしは octet-stream
    #[test]
    fn content_type_by_extension() {
        assert_eq!(
            content_type(Path::new("a.html")),
            "text/html; charset=utf-8"
        );
        assert_eq!(
            content_type(Path::new("style.css")),
            "text/css; charset=utf-8"
        );
        assert_eq!(content_type(Path::new("x.woff2")), "font/woff2");
        assert_eq!(
            content_type(Path::new("x.unknown")),
            "application/octet-stream"
        );
        assert_eq!(
            content_type(Path::new("README")),
            "application/octet-stream"
        );
    }

    // ---- ポート番号 ----

    /// 1〜65535 の整数はそのまま
    #[test]
    fn parses_port() {
        assert_eq!(parse_port("3000").unwrap(), 3000);
        assert_eq!(parse_port("65535").unwrap(), 65535);
    }

    /// 0・範囲外・数字以外はエラー
    #[test]
    fn rejects_invalid_port() {
        for value in ["0", "65536", "-1", "abc", ""] {
            assert!(
                matches!(parse_port(value), Err(ServerError::InvalidPort { .. })),
                "{value:?}"
            );
        }
    }

    // ---- レスポンスのバイト列 ----

    /// ステータス行・ヘッダ・空行・本文の順に並ぶ
    #[test]
    fn response_to_bytes() {
        let response = Response {
            status: 200,
            content_type: "text/plain; charset=utf-8",
            body: "あ".as_bytes().to_vec(),
        };

        assert_eq!(
            String::from_utf8(response.to_bytes()).unwrap(),
            "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: 3\r\nCache-Control: no-store\r\nConnection: close\r\n\r\nあ"
        );
    }

    // ---- respond（ファイルを読む） ----

    /// テストごとの配信元ディレクトリ。index.html・tags/小説.html・.my-note-build を置く。
    fn site_root(name: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("my-note-server-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("tags")).unwrap();
        fs::write(root.join("index.html"), "<p>一覧</p>").unwrap();
        fs::write(root.join("tags/小説.html"), "<p>小説</p>").unwrap();
        fs::write(root.join(".my-note-build"), "印").unwrap();
        root
    }

    /// ファイルがあれば 200 と中身・Content-Type
    #[test]
    fn respond_serves_file() {
        let root = site_root("serves");

        let response = respond("GET / HTTP/1.1", &root);

        assert_eq!(response.status, 200);
        assert_eq!(response.content_type, "text/html; charset=utf-8");
        assert_eq!(response.body, "<p>一覧</p>".as_bytes());
    }

    /// エンコードされた日本語のパスでも返す
    #[test]
    fn respond_serves_encoded_japanese_path() {
        let root = site_root("japanese");

        let response = respond("GET /tags/%E5%B0%8F%E8%AA%AC.html HTTP/1.1", &root);

        assert_eq!(response.status, 200);
        assert_eq!(response.body, "<p>小説</p>".as_bytes());
    }

    /// ないファイル・ディレクトリ・隠しファイルは 404
    #[test]
    fn respond_not_found() {
        let root = site_root("not-found");

        for line in [
            "GET /missing.html HTTP/1.1",
            "GET /tags HTTP/1.1",
            "GET /.my-note-build HTTP/1.1",
        ] {
            assert_eq!(respond(line, &root).status, 404, "{line:?}");
        }
    }

    /// GET 以外は 405、壊れたリクエスト行は 400
    #[test]
    fn respond_rejects_method_and_malformed_line() {
        let root = site_root("rejects");

        assert_eq!(respond("POST / HTTP/1.1", &root).status, 405);
        assert_eq!(respond("hello", &root).status, 400);
    }

    // ---- handle_connection（偽物の接続） ----

    /// 読み込み用のバイト列と、書き込まれたバイト列を持つ偽物の接続。
    struct FakeStream {
        input: io::Cursor<Vec<u8>>,
        output: Vec<u8>,
    }

    impl Read for FakeStream {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.input.read(buf)
        }
    }

    impl Write for FakeStream {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.output.write(buf)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// ヘッダ付きのリクエストを読み、レスポンスを書き、リクエスト行とステータスを返す
    #[test]
    fn handle_connection_reads_request_and_writes_response() {
        let root = site_root("handle");
        let mut stream = FakeStream {
            input: io::Cursor::new(
                b"GET / HTTP/1.1\r\nHost: localhost\r\nAccept: */*\r\n\r\n".to_vec(),
            ),
            output: Vec::new(),
        };

        let handled = handle_connection(&mut stream, &root, &Mutex::new(())).unwrap();

        assert_eq!(
            handled,
            Handled {
                request_line: "GET / HTTP/1.1".to_string(),
                status: 200,
            }
        );
        let output = String::from_utf8(stream.output).unwrap();
        assert!(output.starts_with("HTTP/1.1 200 OK\r\n"), "{output}");
        assert!(output.ends_with("\r\n\r\n<p>一覧</p>"), "{output}");
    }

    /// 何も送らずに閉じた接続は、リクエスト行が空で 400
    #[test]
    fn handle_connection_with_empty_request() {
        let root = site_root("empty");
        let mut stream = FakeStream {
            input: io::Cursor::new(Vec::new()),
            output: Vec::new(),
        };

        let handled = handle_connection(&mut stream, &root, &Mutex::new(())).unwrap();

        assert_eq!(handled.request_line, "");
        assert_eq!(handled.status, 400);
    }
}
```

#### テストの観点

| グループ | テスト | 確かめること |
|---|---|---|
| リクエスト行 | `parses_request_line` / `rejects_malformed_request_lines` | 3つに分かれる。空白が2つ続く・`HTTP/2`・`/` で始まらないターゲットは None |
| パーセントデコード | `decodes_plain_ascii_as_is` / `decodes_utf8_japanese` | `%e8` のような小文字の16進数も読む |
| | `keeps_plus_sign` | `+` を空白にしない |
| | `rejects_broken_escapes` / `rejects_invalid_utf8` | `%`・`%4`・`%zz`・末尾の `%` / `%FF`（UTF-8 として不正） |
| パスの解決 | `resolves_file_path` / `resolves_directory_to_index` / `drops_query_and_fragment` / `ignores_empty_segments` | 普通のパス・`/`→`index.html`・`?v=2` と `#top` を捨てる・`//` |
| | `resolves_encoded_japanese_tag_page` | `tags/小説.html` になる |
| | `rejects_parent_directory` | `..` を4通り（素・途中・`%2E%2E`・`..%2F`）で試し、すべて None |
| | `rejects_hidden_files` / `rejects_backslash_and_nul` / `rejects_undecodable_target` | 印のファイル・`%5C`（`\`）・`%00`（NUL）・デコード不能 |
| Content-Type | `content_type_by_extension` | 拡張子なし・未知の拡張子は `application/octet-stream` |
| ポート | `parses_port` / `rejects_invalid_port` | `0`・`65536`・`-1`・`abc`・空はエラー |
| レスポンス | `response_to_bytes` | `Content-Length` が**バイト数**（`あ` で 3） |
| respond | `respond_serves_file` / `respond_serves_encoded_japanese_path` / `respond_not_found` / `respond_rejects_method_and_malformed_line` | 一時ディレクトリに本物のファイルを置いて、200・404（ない・ディレクトリ・隠し）・405・400 |
| handle_connection | `handle_connection_reads_request_and_writes_response` / `handle_connection_with_empty_request` | `FakeStream`（`Cursor` から読み、`Vec<u8>` に書く）で、ヘッダ付きのリクエスト・何も送らない接続 |

`FakeStream` のように `Read`・`Write` を自分で実装すると、**ネットワークを使わずに「接続」をテストできる**。これが `handle_connection` を `S: Read + Write` のジェネリックにした理由。

---

## 手順4（Red）: watch.rs を、中身が空の版とテストで作る

`watch`（無限ループ）は `snapshot` を呼ぶだけの薄い関数なので、最初から本物を書く。テストするのは `snapshot` だけ。

### `engine/src/watch.rs`（新規作成 — Red 版）

```rust
//! ファイルの変更を、更新時刻（mtime）のポーリングで検知する。
//!
//! 一定の間隔で、監視するディレクトリ直下のファイルの「パス → 更新時刻」の一覧（スナップショット）を取り、
//! 前回と1か所でも違えば「変わった」とみなす。
//!
//! - ファイルの追加・削除 → 一覧のキーが変わる
//! - ファイルの上書き保存 → 更新時刻が変わる
//!
//! OS のファイル監視 API（macOS の FSEvents など）は使わない。依存を増やさず、std だけで済ませるため。
//! ノートは数十件なので、0.5 秒ごとに一覧を取り直しても負荷は無視できる。

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, SystemTime};

/// ある時点の「ファイルのパス → 更新時刻」の一覧。
///
/// BTreeMap なので、2つのスナップショットを `==` で比べるだけで、追加・削除・更新のどれも検知できる。
pub type Snapshot = BTreeMap<PathBuf, SystemTime>;

/// Red: まだ何も見ない。
pub fn snapshot(dirs: &[PathBuf]) -> Snapshot {
    let _ = dirs;
    Snapshot::new()
}

/// `interval` ごとにスナップショットを取り直し、変わっていたら `on_change` を呼ぶ（戻らない）。
///
/// 比べる相手は「`on_change` を呼ぶ前」に取ったスナップショット。
/// `on_change`（ビルド）の最中に保存されたファイルは、次の回に「変わった」と検知されて、もう一度ビルドされる。
pub fn watch(dirs: &[PathBuf], interval: Duration, mut on_change: impl FnMut()) -> ! {
    let mut last = snapshot(dirs);
    loop {
        thread::sleep(interval);
        let now = snapshot(dirs);
        if now != last {
            on_change();
            last = now;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{self, File};

    /// テストごとの空のディレクトリ。
    fn empty_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("my-note-watch-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// 直下のファイルが、パスと更新時刻で入る
    #[test]
    fn snapshot_lists_files_with_mtime() {
        let dir = empty_dir("lists");
        fs::write(dir.join("a.md"), "a").unwrap();

        let snap = snapshot(std::slice::from_ref(&dir));

        let expected = fs::metadata(dir.join("a.md")).unwrap().modified().unwrap();
        assert_eq!(snap, Snapshot::from([(dir.join("a.md"), expected)]));
    }

    /// 複数のディレクトリをまとめて見る
    #[test]
    fn snapshot_covers_multiple_dirs() {
        let notes = empty_dir("multi-notes");
        let templates = empty_dir("multi-templates");
        fs::write(notes.join("a.md"), "a").unwrap();
        fs::write(templates.join("base.html.jinja"), "b").unwrap();

        let snap = snapshot(&[notes.clone(), templates.clone()]);

        let keys: Vec<&PathBuf> = snap.keys().collect();
        assert_eq!(
            keys,
            [&notes.join("a.md"), &templates.join("base.html.jinja")]
        );
    }

    /// 隠しファイルとサブディレクトリは入らない
    #[test]
    fn snapshot_skips_hidden_files_and_subdirs() {
        let dir = empty_dir("skips");
        fs::write(dir.join(".a.md.swp"), "x").unwrap();
        fs::create_dir(dir.join("sub")).unwrap();
        fs::write(dir.join("sub/b.md"), "b").unwrap();

        assert!(snapshot(&[dir]).is_empty());
    }

    /// 存在しないディレクトリは空として扱う（panic しない）
    #[test]
    fn snapshot_of_missing_dir_is_empty() {
        let dir = std::env::temp_dir().join("my-note-watch-does-not-exist");

        assert!(snapshot(&[dir]).is_empty());
    }

    /// 追加・更新・削除のどれでも、前のスナップショットと違うものになる
    #[test]
    fn snapshot_changes_on_add_modify_remove() {
        let dir = empty_dir("changes");
        let dirs = [dir.clone()];
        fs::write(dir.join("a.md"), "a").unwrap();
        let before = snapshot(&dirs);

        // 追加
        fs::write(dir.join("b.md"), "b").unwrap();
        let added = snapshot(&dirs);
        assert_ne!(added, before);

        // 更新: 内容の書き換えは同じ時刻に収まることがあるので、更新時刻を明示的に1秒進める
        let file = File::options().write(true).open(dir.join("a.md")).unwrap();
        let later = added[&dir.join("a.md")] + Duration::from_secs(1);
        file.set_modified(later).unwrap();
        let modified = snapshot(&dirs);
        assert_ne!(modified, added);

        // 削除
        fs::remove_file(dir.join("b.md")).unwrap();
        let removed = snapshot(&dirs);
        assert_ne!(removed, modified);
    }

    /// 何も変えなければ、同じスナップショットになる
    #[test]
    fn snapshot_is_stable_without_changes() {
        let dir = empty_dir("stable");
        fs::write(dir.join("a.md"), "a").unwrap();
        let dirs = [dir];

        assert_eq!(snapshot(&dirs), snapshot(&dirs));
    }
}
```

#### テストの観点

| テスト | 確かめること |
|---|---|
| `snapshot_lists_files_with_mtime` | パスと、`fs::metadata` で取った mtime がそのまま入る |
| `snapshot_covers_multiple_dirs` | notes と templates のように、複数のディレクトリをまとめて見る |
| `snapshot_skips_hidden_files_and_subdirs` | `.a.md.swp` とサブディレクトリの中は入らない |
| `snapshot_of_missing_dir_is_empty` | 存在しないディレクトリでも panic しない |
| `snapshot_changes_on_add_modify_remove` | 追加・更新・削除のどれでも `!=` になる |
| `snapshot_is_stable_without_changes` | 何もしなければ `==`（でないと、ずっと再ビルドし続ける） |

更新のテストで中身を書き換えるのではなく `File::set_modified`（Rust 1.75 から）で mtime を1秒進めているのは、**書き換えが速すぎて同じ時刻に収まる**ことがありうるから。時刻に頼るテストは、時刻を自分で決めると安定する。

---

## 手順5（Red）: 統合テストを書いて、失敗を確かめる

単体テストの `FakeStream` ではなく、本物の TCP 接続で確かめる。

### `engine/tests/serve_http.rs`（新規作成）

```rust
//! 統合テスト: 本物の TCP 接続で、server::handle_connection が HTTP のやりとりをできるか確かめる。
//!
//! ポート 0 で bind すると、OS が空いているポートを選ぶ。テストが並列に走っても衝突しない。
//! 配信するのは、テストの中で作る小さなディレクトリ（CARGO_TARGET_TMPDIR、target/tmp の下）。

use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Mutex;
use std::thread;

use my_note_engine::server::handle_connection;

/// 配信元のディレクトリ。index.html と日本語名のタグページを置く。
fn site_root(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("tags")).unwrap();
    fs::write(root.join("index.html"), "<p>一覧</p>").unwrap();
    fs::write(root.join("tags/データ構造.html"), "<p>データ構造</p>").unwrap();
    root
}

/// サーバを1接続分だけ動かし、`request` を送って、返ってきたレスポンスを文字列で返す。
fn exchange(root: PathBuf, request: &str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();

    // サーバ側: 1つだけ accept して処理する。
    let server = thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        handle_connection(stream, &root, &Mutex::new(())).unwrap()
    });

    // クライアント側: 送って、サーバが接続を閉じるまで読む。
    let mut client = TcpStream::connect(addr).unwrap();
    client.write_all(request.as_bytes()).unwrap();
    let mut response = String::new();
    client.read_to_string(&mut response).unwrap();

    server.join().unwrap();
    response
}

/// `/` に index.html を返す
#[test]
fn serves_index_over_tcp() {
    let response = exchange(
        site_root("serves_index_over_tcp"),
        "GET / HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n",
    );

    assert!(response.starts_with("HTTP/1.1 200 OK\r\n"), "{response}");
    assert!(
        response.contains("Content-Type: text/html; charset=utf-8\r\n"),
        "{response}"
    );
    assert!(response.contains("Content-Length: 13\r\n"), "{response}");
    assert!(response.ends_with("\r\n\r\n<p>一覧</p>"), "{response}");
}

/// ブラウザと同じようにパーセントエンコードした日本語のパスでも返す
#[test]
fn serves_encoded_japanese_path_over_tcp() {
    let response = exchange(
        site_root("serves_encoded_japanese_path_over_tcp"),
        "GET /tags/%E3%83%87%E3%83%BC%E3%82%BF%E6%A7%8B%E9%80%A0.html HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n",
    );

    assert!(response.starts_with("HTTP/1.1 200 OK\r\n"), "{response}");
    assert!(response.ends_with("<p>データ構造</p>"), "{response}");
}

/// ディレクトリの外は 404
#[test]
fn refuses_traversal_over_tcp() {
    let response = exchange(
        site_root("refuses_traversal_over_tcp"),
        "GET /../Cargo.toml HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n",
    );

    assert!(
        response.starts_with("HTTP/1.1 404 Not Found\r\n"),
        "{response}"
    );
}
```

#### 解説

| 箇所 | 意味 |
|---|---|
| `TcpListener::bind("127.0.0.1:0")` | ポート 0 は「OS に空いている番号を選ばせる」。テストが並列に走っても衝突しない。選ばれた番号は `local_addr()` で分かる |
| `thread::spawn` でサーバ側 | `accept` は接続が来るまで止まるので、クライアントと同じスレッドでは書けない |
| `read_to_string` | サーバが接続を閉じる（`Connection: close`）まで読む。サーバが閉じなければ、ここで永遠に待つ |
| `Content-Length: 13` | `<p>一覧</p>` は `<p>`(3) + `一覧`(3×2) + `</p>`(4) = 13 バイト |
| `/../Cargo.toml` | curl と違い、生の TCP なので `..` がそのまま届く |

### 実行（Red の確認）

```sh
cargo test --lib 2>&1 | tail -3
# test result: FAILED. 112 passed; 21 failed; ...
#   （失敗する 21 件: server の 18 件と watch の 3 件。
#     None を期待するテスト（rejects_* など）は Red 版でもたまたま通る）

cargo test --test serve_http 2>&1 | tail -3
# test result: FAILED. 0 passed; 3 failed; ...
```

---

## 手順6（Green）: server.rs・watch.rs を実装する

### `engine/src/server.rs`（`#[cfg(test)]` より上をすべて置き換える。テストはそのまま）

```rust
//! `public/` を HTTP で配信する、ローカル専用の小さな静的ファイルサーバ。
//!
//! std の `TcpListener` だけで HTTP/1.1 のごく一部を実装する。
//!
//! - 扱うのは `GET` だけ。それ以外のメソッドは `405 Method Not Allowed`
//! - 1接続につき1リクエスト。レスポンスに `Connection: close` を付けて、毎回接続を閉じる
//! - リクエストの本文（body）は読まない（GET には本文がないため）
//!
//! I/O のない部分（リクエスト行の解析・パーセントデコード・パスの解決・Content-Type の判定）は
//! 純粋な関数に分けて、単体テストする。

use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use crate::error::ServerError;

/// リクエストの先頭（リクエスト行＋ヘッダ）として読む最大バイト数。
/// これより長いものは、途中までしか読まない（巨大なヘッダでメモリを使い切らないため）。
const MAX_HEAD_BYTES: u64 = 8 * 1024;

/// リクエストを送ってこない接続を待つ上限。
/// ブラウザは「後で使うかもしれない」接続を先に開いておくことがある（preconnect）。
/// 1スレッドで順番に処理するので、その間は他のリクエストがすべて待たされる。
/// 127.0.0.1 なら本物のリクエストは数ミリ秒で届くので、短めにしておく。
const READ_TIMEOUT: Duration = Duration::from_millis(500);

/// リクエスト行（`GET /index.html HTTP/1.1`）を分解したもの。
#[derive(Debug, PartialEq, Eq)]
pub struct RequestLine<'a> {
    /// メソッド（`GET` など）。
    pub method: &'a str,
    /// リクエストターゲット（`/tags/rust.html?x=1` など。パーセントエンコードされたまま）。
    pub target: &'a str,
}

/// 返すレスポンス。`to_bytes` で HTTP の形にする。
#[derive(Debug, PartialEq, Eq)]
pub struct Response {
    /// ステータスコード（200・404 など）。
    pub status: u16,
    /// `Content-Type` ヘッダの値。
    pub content_type: &'static str,
    /// 本文。
    pub body: Vec<u8>,
}

/// 1接続を処理した結果（ログの表示用）。
#[derive(Debug, PartialEq, Eq)]
pub struct Handled {
    /// 受け取ったリクエスト行（空なら、何も送られてこなかった接続）。
    pub request_line: String,
    /// 返したステータスコード。
    pub status: u16,
}

/// リクエスト行を「メソッド・ターゲット・バージョン」の3つに分ける。
///
/// 形が崩れている（区切りの数が違う・HTTP/1.x でない・ターゲットが `/` で始まらない）なら None。
pub fn parse_request_line(line: &str) -> Option<RequestLine<'_>> {
    let mut parts = line.split(' ');
    // 3つ目まで取り出し、4つ目があれば（空白が多すぎれば）失敗にする。
    let (Some(method), Some(target), Some(version), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return None;
    };
    if method.is_empty() || !target.starts_with('/') || !version.starts_with("HTTP/1.") {
        return None;
    }
    Some(RequestLine { method, target })
}

/// `%XX`（XX は16進数2桁）を1バイトに戻し、UTF-8 として解釈する。
///
/// - `%` のあとが16進数2桁でない → None
/// - 戻したバイト列が UTF-8 として正しくない → None
/// - `+` は空白に戻さない（それはクエリ文字列の規則で、パスには当てはまらない）
pub fn percent_decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            // `%` の後ろ2文字を16進数として読む。足りない・16進数でないなら失敗。
            let hex = bytes.get(i + 1..i + 3)?;
            let hex = std::str::from_utf8(hex).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// リクエストターゲットを、配信するディレクトリからの相対パスにする。
///
/// - `?` 以降（クエリ）と `#` 以降（フラグメント）は捨てる
/// - パーセントデコードしてから `/` で区切る
/// - 空の区切り（`//`）は飛ばす
/// - `.` で始まる区切り（`..`・`.my-note-build` など）があれば None（ディレクトリの外や隠しファイルを見せない）
/// - `\` や NUL を含む区切りがあれば None
/// - `/` で終わる（`/` だけを含む）なら、末尾に `index.html` を足す
pub fn resolve_target(target: &str) -> Option<PathBuf> {
    // クエリとフラグメントを取り除く。split は少なくとも1つ返すので unwrap_or は保険。
    let path = target.split(['?', '#']).next().unwrap_or("");
    let decoded = percent_decode(path)?;

    let mut relative = PathBuf::new();
    for segment in decoded.split('/') {
        if segment.is_empty() {
            continue;
        }
        if segment.starts_with('.') || segment.contains(['\\', '\0']) {
            return None;
        }
        relative.push(segment);
    }

    if decoded.ends_with('/') {
        relative.push("index.html");
    }
    Some(relative)
}

/// 拡張子から `Content-Type` を決める。知らない拡張子は `application/octet-stream`。
pub fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("json") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("ico") => "image/x-icon",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    }
}

impl Response {
    /// 本文がテキスト（日本語の説明）のエラーレスポンス。
    fn text(status: u16, message: &str) -> Response {
        Response {
            status,
            content_type: "text/plain; charset=utf-8",
            body: message.as_bytes().to_vec(),
        }
    }

    /// HTTP/1.1 のレスポンスのバイト列（ステータス行・ヘッダ・空行・本文）。
    pub fn to_bytes(&self) -> Vec<u8> {
        let head = format!(
            "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
            self.status,
            reason_phrase(self.status),
            self.content_type,
            self.body.len()
        );
        let mut bytes = head.into_bytes();
        bytes.extend_from_slice(&self.body);
        bytes
    }
}

/// ステータスコードに対応する説明の句（ステータス行の3つ目）。
fn reason_phrase(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Internal Server Error",
    }
}

/// リクエスト行1行から、`root` 配下のファイルを返すレスポンスを作る。
pub fn respond(request_line: &str, root: &Path) -> Response {
    let Some(request) = parse_request_line(request_line) else {
        return Response::text(400, "リクエスト行を解釈できませんでした。");
    };
    if request.method != "GET" {
        return Response::text(405, "GET だけに対応しています。");
    }
    let Some(relative) = resolve_target(request.target) else {
        return Response::text(404, "このパスは配信していません。");
    };

    let path = root.join(&relative);
    match fs::read(&path) {
        Ok(body) => Response {
            status: 200,
            content_type: content_type(&path),
            body,
        },
        // ファイルがない・ディレクトリだった（read が失敗する）は 404 にする。
        Err(err) if err.kind() == io::ErrorKind::NotFound || path.is_dir() => Response::text(
            404,
            &format!(
                "{} は見つかりませんでした。\nノートを追加・改名した直後なら、再ビルドが終わってから再読み込みしてください。",
                relative.display()
            ),
        ),
        Err(err) => Response::text(
            500,
            &format!("{} を読み込めませんでした: {err}", relative.display()),
        ),
    }
}

/// 接続から、リクエストの先頭（リクエスト行＋ヘッダ）を空行まで読み、リクエスト行を返す。
///
/// ヘッダの中身は使わないが、読み切ってから返事をする（行儀のよいサーバとして）。
/// 空行の前に接続が閉じられたら、そこまでで止める。
fn read_request_line(stream: &mut impl Read) -> io::Result<String> {
    let mut reader = BufReader::new(stream.take(MAX_HEAD_BYTES));
    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;

    let mut header = String::new();
    loop {
        header.clear();
        // 0 バイト（接続が閉じた）か、空行（`\r\n`）でヘッダの終わり。
        if reader.read_line(&mut header)? == 0 || header.trim_end().is_empty() {
            break;
        }
    }
    Ok(request_line.trim_end().to_string())
}

/// 1接続を処理する: リクエストを読み、`root` のファイルを返して終える。
///
/// ファイルを読む間だけ `build_lock` を持つ。再ビルド中（監視スレッドがロックを持っている間）は、
/// ビルドが終わるまで待ってから読むので、書きかけのファイルを返さない。
///
/// `TcpStream` に限らず `Read + Write` なら何でも受け取れるので、テストでは偽物の接続を渡せる。
pub fn handle_connection<S: Read + Write>(
    mut stream: S,
    root: &Path,
    build_lock: &Mutex<()>,
) -> io::Result<Handled> {
    let request_line = read_request_line(&mut stream)?;

    let response = {
        // ロックを持っていたスレッドが panic しても、守っているデータ（()）は壊れようがないので、
        // 毒（poison）の印は無視して中身を取り出す。
        let _guard = build_lock.lock().unwrap_or_else(PoisonError::into_inner);
        respond(&request_line, root)
    };

    stream.write_all(&response.to_bytes())?;
    stream.flush()?;
    Ok(Handled {
        request_line,
        status: response.status,
    })
}

/// コマンドライン引数をポート番号にする。0（OS に任せる番号）と範囲外・数字以外はエラー。
pub fn parse_port(value: &str) -> Result<u16, ServerError> {
    match value.parse::<u16>() {
        Ok(port) if port != 0 => Ok(port),
        _ => Err(ServerError::InvalidPort {
            value: value.to_string(),
        }),
    }
}

/// `127.0.0.1:<port>` で待ち受けを始める。
///
/// 127.0.0.1（ループバック）にだけ bind するので、同じマシンからしか繋がらない。
/// `0.0.0.0` にすると、同じ Wi-Fi の他の端末からもノートが見えてしまう。
pub fn bind(port: u16) -> Result<TcpListener, ServerError> {
    let addr = (Ipv4Addr::LOCALHOST, port);
    TcpListener::bind(addr).map_err(|source| ServerError::Bind {
        addr: format!("{}:{}", addr.0, addr.1),
        port,
        source,
    })
}

/// `listener` に来た接続を、1つずつ順番に処理し続ける（戻らない）。
///
/// 1接続の失敗（タイムアウト・途中で切られた等）はログに出すだけで、サーバは止めない。
pub fn serve(listener: &TcpListener, root: &Path, build_lock: &Mutex<()>) -> ! {
    loop {
        let stream = match listener.accept() {
            Ok((stream, _addr)) => stream,
            Err(err) => {
                eprintln!("警告: 接続を受け付けられませんでした: {err}");
                continue;
            }
        };
        // 何も送ってこない接続で、ずっと待たないようにする。
        if let Err(err) = stream.set_read_timeout(Some(READ_TIMEOUT)) {
            eprintln!("警告: 読み込みのタイムアウトを設定できませんでした: {err}");
        }
        match handle_connection(stream, root, build_lock) {
            Ok(handled) if handled.request_line.is_empty() => {}
            Ok(handled) => println!("{} → {}", handled.request_line, handled.status),
            // 読み込みのタイムアウト。Unix（macOS・Linux）では普通 WouldBlock、Windows では TimedOut として返る。
            // ブラウザの preconnect でよく起きるので、警告にはしない。
            Err(err)
                if matches!(
                    err.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                println!(
                    "（リクエストが届かないまま {}ms たったので、接続を閉じました）",
                    READ_TIMEOUT.as_millis()
                );
            }
            Err(err) => eprintln!("警告: 接続の処理を中断しました: {err}"),
        }
    }
}
```

#### 解説（上から順に）

| 箇所 | 意味 |
|---|---|
| `MAX_HEAD_BYTES = 8 * 1024` | リクエスト行＋ヘッダとして読む上限。ブラウザのヘッダは普通 1KiB 前後 |
| `READ_TIMEOUT = 500ms` | 予備知識の「preconnect」を参照。1スレッドなので短くする |
| `RequestLine<'a>` | 元の文字列を借用する（`&'a str`）ので、コピーしない。戻り値の型 `RequestLine<'_>` の `'_` は「引数 `line` と同じ寿命」 |
| `Handled` | ログ（`GET / HTTP/1.1 → 200`）を `serve` で出すために、処理の結果を返す |
| **parse_request_line** | |
| `line.split(' ')` | 空白1つで区切る。`split_whitespace` にしないのは、`GET  /`（空白2つ）を「区切りが4つ」として弾くため（HTTP の文法では空白は1つ） |
| `let (Some(..), Some(..), Some(..), None) = (...) else` | 4回 `next()` して「ちょうど3つ」を1つのパターンで確かめる（let-else） |
| `version.starts_with("HTTP/1.")` | HTTP/1.0 と 1.1 を受ける |
| **percent_decode** | |
| `s.as_bytes()` で1バイトずつ | `%` は ASCII なので、UTF-8 の多バイト文字の途中に現れることはない。バイト単位で見て安全 |
| `bytes.get(i + 1..i + 3)?` | 範囲外なら None（`abc%`・`%4` のとき）。インデックス `[..]` だと panic する |
| `u8::from_str_radix(hex, 16).ok()?` | 16進数2桁 → 1バイト。`zz` なら None |
| `String::from_utf8(out).ok()` | 全部戻してから UTF-8 として読む（`%E5%B0%8F` の3バイトで初めて `小` になる） |
| **resolve_target** | |
| `target.split(['?', '#']).next()` | `split` に文字の配列を渡すと「どれかの文字」で区切る。最初の部分がパス |
| デコード → 区切る、の順 | `%2F`（`/`）や `%2E%2E`（`..`）をデコードしてから調べるので、エンコードで隠してもすり抜けられない |
| `segment.starts_with('.')` | `..`・`.`・`.my-note-build`・`.git` をまとめて弾く |
| `segment.contains(['\\', '\0'])` | Windows の区切り文字と、C の文字列終端（OS に渡すと途中で切れる） |
| `relative.push(segment)` | Unix ではデコード後の区切りに `/` は入らない（`/` で split 済み）ので、絶対パスが紛れ込むことはない |
| `decoded.ends_with('/')` | `/` や `/tags/` を `index.html` にする。`/tags`（`/` なし）はディレクトリなので 404 |
| **content_type** | `woff2` は step8 の KaTeX のフォント用に先に入れておく |
| **Response::to_bytes** | ヘッダを `format!` で作り、本文のバイト列を後ろにつなぐ。本文は画像などバイナリもありうるので `Vec<u8>` のまま扱う |
| `reason_phrase` | ステータス行の説明の句。知らないコードは 500 の句にしておく（使うのは 200/400/404/405/500 だけ） |
| **respond** | 400（壊れた行）→ 405（GET 以外）→ 404（解決できない）→ ファイルを読む、の順に「早く断る」 |
| `Err(err) if ... \|\| path.is_dir()` | `fs::read` はディレクトリに対してもエラーになる（種類は OS による）ので、`is_dir` でも 404 にする |
| 404 の本文 | ノートを追加した直後に開いて 404 になったとき向けの一言を入れる |
| **read_request_line** | |
| `stream.take(MAX_HEAD_BYTES)` | 8KiB 読んだら EOF に見せかける `Read` のラッパー |
| `BufReader` + `read_line` | 1バイトずつ `read` すると遅いので、まとめて読んで行に分ける |
| `== 0 \|\| header.trim_end().is_empty()` | 0 バイト = 相手が閉じた。`trim_end` で `\r\n` を落として空なら、ヘッダの終わり |
| **handle_connection** | |
| `S: Read + Write` | `TcpStream`・`&mut FakeStream`（`&mut T` も `Read + Write` を実装している）どちらも渡せる |
| `let response = { let _guard = ...; respond(...) };` | ブロックの終わりで `_guard` が drop され、**ロックが解放される**。書き込み（相手が遅いと時間がかかる）はロックの外で行う |
| `unwrap_or_else(PoisonError::into_inner)` | 予備知識の「poison」を参照 |
| **parse_port** | `"0".parse::<u16>()` は成功するので、ガード `if port != 0` で別に弾く（0 は「OS に任せる」の意味になり、どのポートで動いたか分からなくなる） |
| **bind** | `(Ipv4Addr::LOCALHOST, port)` は `127.0.0.1:port`。`ToSocketAddrs` を実装したタプルなので、そのまま `bind` に渡せる |
| **serve** | |
| `-> !` | 戻らない関数（never 型）。`loop` を抜ける道がないので、コンパイラが「戻らない」と分かる。`run_serve` の戻り値 `ExitCode` の位置にもそのまま書ける |
| `set_read_timeout` | `accept` した接続ごとに設定する（`listener` 側ではない） |
| `Ok(handled) if handled.request_line.is_empty()` | 何も送らずに閉じた接続はログに出さない |
| `WouldBlock \| TimedOut` | 読み込みのタイムアウト（予備知識を参照）。それ以外の失敗は警告として出す |

### `engine/src/watch.rs`（`#[cfg(test)]` より上をすべて置き換える。テストはそのまま）

```rust
//! ファイルの変更を、更新時刻（mtime）のポーリングで検知する。
//!
//! 一定の間隔で、監視するディレクトリ直下のファイルの「パス → 更新時刻」の一覧（スナップショット）を取り、
//! 前回と1か所でも違えば「変わった」とみなす。
//!
//! - ファイルの追加・削除 → 一覧のキーが変わる
//! - ファイルの上書き保存 → 更新時刻が変わる
//!
//! OS のファイル監視 API（macOS の FSEvents など）は使わない。依存を増やさず、std だけで済ませるため。
//! ノートは数十件なので、0.5 秒ごとに一覧を取り直しても負荷は無視できる。

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime};

/// ある時点の「ファイルのパス → 更新時刻」の一覧。
///
/// BTreeMap なので、2つのスナップショットを `==` で比べるだけで、追加・削除・更新のどれも検知できる。
pub type Snapshot = BTreeMap<PathBuf, SystemTime>;

/// `dirs` の各ディレクトリ直下のファイルについて、スナップショットを取る。
///
/// - サブディレクトリの中は見ない（notes/src・templates・static はどれも平ら）
/// - `.` で始まるファイルは見ない（`.DS_Store` や、エディタの一時ファイル `.foo.md.swp` など）
/// - 読めないディレクトリ・ファイルは飛ばす（存在しないノートのディレクトリは、ビルドの側でエラーになる）
pub fn snapshot(dirs: &[PathBuf]) -> Snapshot {
    let mut files = Snapshot::new();
    for dir in dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if is_hidden(&path) {
                continue;
            }
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            if let (true, Ok(modified)) = (metadata.is_file(), metadata.modified()) {
                files.insert(path, modified);
            }
        }
    }
    files
}

/// ファイル名が `.` で始まるか。
fn is_hidden(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with('.'))
}

/// `interval` ごとにスナップショットを取り直し、変わっていたら `on_change` を呼ぶ（戻らない）。
///
/// 比べる相手は「`on_change` を呼ぶ前」に取ったスナップショット。
/// `on_change`（ビルド）の最中に保存されたファイルは、次の回に「変わった」と検知されて、もう一度ビルドされる。
pub fn watch(dirs: &[PathBuf], interval: Duration, mut on_change: impl FnMut()) -> ! {
    let mut last = snapshot(dirs);
    loop {
        thread::sleep(interval);
        let now = snapshot(dirs);
        if now != last {
            on_change();
            last = now;
        }
    }
}
```

#### 解説

| 箇所 | 意味 |
|---|---|
| `let Ok(entries) = fs::read_dir(dir) else { continue }` | 読めないディレクトリは飛ばす。ノートのディレクトリがない場合は、ビルドの側が詳しいエラーを出す |
| `entries.flatten()` | `ReadDir` は `Result<DirEntry>` を返すので、`flatten` で `Ok` だけを取り出す（読めなかったエントリは飛ばす） |
| `entry.metadata()` | シンボリックリンクを辿らない。`fs::metadata(path)` は辿る。ノートのディレクトリにリンクは置かないので、どちらでもよい |
| `if let (true, Ok(modified)) = (...)` | 「ファイルであり、かつ mtime が取れた」を1つのパターンで書く（step6 の `copy_static` と同じ書き方） |
| `is_hidden` | `file_name()` は `OsStr`。`to_str()` で `&str` にしてから `starts_with` で比べる。UTF-8 でない名前は隠しファイル扱いにしない |
| `watch` の `last = now` | ビルドの**前**に取った `now` を次の比較相手にする（「決めたこと」の「比べる相手」を参照） |

### 実行（Green の確認）

```sh
cargo test 2>&1 | grep "test result"
# test result: ok. 133 passed; ...   ← lib（step6 の 101 件 ＋ server 26 件 ＋ watch 6 件）
# test result: ok. 0 passed; ...     ← main.rs
# test result: ok. 6 passed; ...     ← build_html
# test result: ok. 3 passed; ...     ← build_site
# test result: ok. 4 passed; ...     ← load_notes
# test result: ok. 2 passed; ...     ← render_markdown
# test result: ok. 3 passed; ...     ← serve_http
```

---

## 手順7: main.rs に serve サブコマンドを追加する

step6 の `run_build` の中身を `build` 関数に切り出し、`build` と `serve` の両方から呼ぶ。

### `engine/src/main.rs`（全体を書き換え）

```rust
//! my-note エンジンの CLI。
//!
//! step7 時点の使い方（engine/ で実行する）:
//! - `cargo run -- serve [<dir>] [<out>] [<port>]` … 全ノートを `<out>` に書き出して http://127.0.0.1:<port>/ で配信し、
//!   ノート・テンプレート・CSS が変わるたびに書き出し直す（省略時は `../notes/src` → `../public`、ポート 3000）
//! - `cargo run -- build [<dir>] [<out>]`        … 全ノートを HTML にして `<out>` に書き出す
//!   （省略時は `../notes/src` → `../public`。テンプレートと CSS は engine/templates/・engine/static/）
//! - `cargo run` / `cargo run -- <dir>`         … ノート一覧と、タグの種類数を表示
//! - `cargo run -- <dir> <slug>`                … そのノートの本文を HTML にして表示し、
//!   続けてバックリンク（🔗 リンクされているノート）とタグを表示
//!
//! どの場合も、存在しないノートへの `[[...]]` があれば全ノート分を標準エラー出力に警告する。

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use my_note_engine::note::load_notes;
use my_note_engine::render::{BuildSummary, Renderer, write_site};
use my_note_engine::server::{bind, parse_port, serve};
use my_note_engine::site::{Page, Site};
use my_note_engine::watch::watch;

/// ノートのディレクトリの既定値（engine/ から見たパス）。
const DEFAULT_NOTES_DIR: &str = "../notes/src";
/// 出力先の既定値（engine/ から見たパス。.gitignore 済み）。
const DEFAULT_OUT_DIR: &str = "../public";
/// serve の待ち受けポートの既定値。
const DEFAULT_PORT: u16 = 3000;
/// serve が変更を確かめる間隔。
const POLL_INTERVAL: Duration = Duration::from_millis(500);

fn main() -> ExitCode {
    // 先頭（プログラム名）を飛ばして、引数を集める。
    let args: Vec<String> = std::env::args().skip(1).collect();

    // 第1引数が build ならサブコマンド。それ以外は step5 までと同じ「確認用の表示」。
    match args.first().map(String::as_str) {
        Some("build") => run_build(&args[1..]),
        Some("serve") => run_serve(&args[1..]),
        _ => run_show(&args),
    }
}

/// `build [<dir>] [<out>]`: 全ノートを HTML ファイルとして書き出す。
fn run_build(args: &[String]) -> ExitCode {
    let dir = PathBuf::from(args.first().map_or(DEFAULT_NOTES_DIR, String::as_str));
    let out = PathBuf::from(args.get(1).map_or(DEFAULT_OUT_DIR, String::as_str));

    match build(&dir, &out) {
        Some(summary) => {
            println!(
                "{} に {} 件のノート・{} 件のタグページを書き出しました\n  確認: open {}",
                out.display(),
                summary.notes,
                summary.tags,
                out.join("index.html").display()
            );
            ExitCode::SUCCESS
        }
        None => ExitCode::FAILURE,
    }
}

/// `serve [<dir>] [<out>] [<port>]`: 書き出して配信し、変更があれば書き出し直す（Ctrl+C まで戻らない）。
fn run_serve(args: &[String]) -> ExitCode {
    let dir = PathBuf::from(args.first().map_or(DEFAULT_NOTES_DIR, String::as_str));
    let out = PathBuf::from(args.get(1).map_or(DEFAULT_OUT_DIR, String::as_str));

    // ポートが使えないなら、ビルドする前に止める。
    let listener = match args
        .get(2)
        .map_or(Ok(DEFAULT_PORT), |v| parse_port(v))
        .and_then(bind)
    {
        Ok(listener) => listener,
        Err(err) => {
            eprintln!("エラー: {err}");
            return ExitCode::FAILURE;
        }
    };

    // ビルド中は配信を待たせるためのロック。監視スレッドと配信（このスレッド）で共有する。
    // 守るデータはなく、「今ビルドしているか」の排他だけに使うので中身は ()。
    let build_lock = Arc::new(Mutex::new(()));

    // 起動時に1回書き出す。失敗しても止めない（ノートを直して保存すれば、監視スレッドが書き出し直す）。
    rebuild(&dir, &out);

    let engine_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let watched = vec![
        dir.clone(),
        engine_dir.join("templates"),
        engine_dir.join("static"),
    ];
    let lock = Arc::clone(&build_lock);
    let (watch_dir, watch_out) = (dir.clone(), out.clone());
    thread::spawn(move || {
        watch(&watched, POLL_INTERVAL, || {
            println!("変更を検知しました。書き出し直します");
            let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
            rebuild(&watch_dir, &watch_out);
        })
    });

    // listener.local_addr() は bind したアドレス。失敗しうるのは OS 側の異常だけなので、表示は既定値で代える。
    let addr = listener
        .local_addr()
        .map_or_else(|_| format!("127.0.0.1:{DEFAULT_PORT}"), |a| a.to_string());
    println!(
        "http://{addr}/ で配信しています（{} の変更を {}ms ごとに確認します。Ctrl+C で終了）",
        dir.display(),
        POLL_INTERVAL.as_millis()
    );
    serve(&listener, &out, &build_lock)
}

/// serve 用: 書き出して、結果を1行で表示する（失敗したらエラーを表示するだけ）。
fn rebuild(dir: &Path, out: &Path) {
    if let Some(summary) = build(dir, out) {
        println!(
            "{} 件のノート・{} 件のタグページを書き出しました",
            summary.notes, summary.tags
        );
    }
}

/// ノートを読み込み、テンプレートで HTML にして `out` に書き出す（build と serve で共通）。
///
/// 失敗したらエラーを表示して None を返す。
fn build(dir: &Path, out: &Path) -> Option<BuildSummary> {
    // テンプレートと CSS はエンジンの一部なので、実行した場所によらず engine/ を基準にする。
    // CARGO_MANIFEST_DIR はコンパイル時に埋め込まれる engine/ の絶対パス。
    // 埋め込むのは「場所」だけで、中身は実行のたびに読むので、デザインの変更に再コンパイルは要らない。
    let engine_dir = Path::new(env!("CARGO_MANIFEST_DIR"));

    let site = load_site(dir)?;

    let result = Renderer::from_dir(&engine_dir.join("templates"))
        .and_then(|renderer| write_site(&site, &renderer, &engine_dir.join("static"), out));

    match result {
        Ok(summary) => Some(summary),
        Err(err) => {
            eprintln!("エラー: {err}");
            None
        }
    }
}

/// `[<dir>] [<slug>]`: ノート一覧、または1件の HTML を標準出力に表示する（step5 までの動作）。
fn run_show(args: &[String]) -> ExitCode {
    // 第1引数でノートのディレクトリを指定できる。
    let dir = PathBuf::from(args.first().map_or(DEFAULT_NOTES_DIR, String::as_str));
    // 第2引数: HTML を表示したいノートの slug（省略可）。
    let slug = args.get(1);

    let Some(site) = load_site(&dir) else {
        return ExitCode::FAILURE;
    };

    match slug {
        None => {
            print_index(&site);
            ExitCode::SUCCESS
        }
        Some(slug) => match site.page(slug) {
            Some(page) => {
                print_page(&site, page);
                ExitCode::SUCCESS
            }
            None => {
                eprintln!(
                    "エラー: slug `{slug}` のノートが見つかりませんでした\n  原因: {} に {slug}.md がありません\n  対処: slug を省略して実行し、一覧から正しい slug を確認してください。",
                    dir.display()
                );
                ExitCode::FAILURE
            }
        },
    }
}

/// ノートを読み込んで Site を作り、存在しないリンクを警告する。
///
/// 読み込みに失敗したらエラーを表示して None を返す（呼び出し側は終了コード 1 で終える）。
fn load_site(dir: &Path) -> Option<Site> {
    let notes = match load_notes(dir) {
        Ok(notes) => notes,
        Err(err) => {
            // panic させず、詳細なメッセージを表示する。
            eprintln!("エラー: {err}");
            return None;
        }
    };

    // pass2: 全ノートを HTML にし、バックリンク・タグ・存在しないリンクを集計する。
    let site = Site::build(notes);

    // 存在しないノートへのリンクは警告にとどめる（build も止めない）。
    warn_broken_links(&site, dir);
    Some(site)
}

/// 存在しないノートへのリンクを、1件ずつ標準エラー出力に警告する。
fn warn_broken_links(site: &Site, dir: &Path) {
    for broken in &site.broken_links {
        eprintln!(
            "警告: {}.md の [[{}]] のリンク先が見つかりません\n  原因: {} に {}.md がありません\n  対処: slug の綴りを確認するか、{}.md を作成してください。",
            broken.from,
            broken.target,
            dir.display(),
            broken.target,
            broken.target
        );
    }
}

/// slug なし: ノート一覧（step1 と同じ形式）と、件数・タグの種類数を表示する。
fn print_index(site: &Site) {
    for page in &site.pages {
        let note = &page.note;
        println!(
            "{}\t{}\t(created: {}, updated: {})",
            note.slug,
            note.title,
            note.created.as_deref().unwrap_or("-"),
            note.updated.as_deref().unwrap_or("-"),
        );
    }
    println!(
        "{} 件のノート・{} 種類のタグを読み込みました",
        site.pages.len(),
        site.tags.len()
    );
}

/// slug あり: 本文の HTML と、バックリンク・タグを表示する。
fn print_page(site: &Site, page: &Page) {
    print!("{}", page.rendered.html);

    // HTML の後ろに、確認用のテキストとして続ける（step6 でテンプレートに置き換える）。
    println!("\n--- 🔗 リンクされているノート ---");
    for from in site.backlinks_of(&page.note.slug) {
        // バックリンクの slug は Site に存在するノートから集めたものなので、必ず引ける。
        let title = site.page(from).map_or("", |p| p.note.title.as_str());
        println!("{from}\t{title}");
    }

    println!("--- タグ ---");
    for tag in page.tags() {
        // そのタグを持つノートの件数も表示する（タグページに並ぶ件数）。
        let count = site.tags.get(tag).map_or(0, Vec::len);
        println!("#{tag}\t({count} 件)");
    }
}
```

#### 解説（step6 から変わったところ）

| 箇所 | 意味 |
|---|---|
| `DEFAULT_PORT`・`POLL_INTERVAL` | 既定のポートと監視の間隔。マジックナンバーを散らさない |
| `Some("serve") => run_serve(...)` | 第1引数が `serve` ならサブコマンド |
| `build(dir, out) -> Option<BuildSummary>` | step6 の `run_build` の前半（読み込み → テンプレート → 書き出し）を切り出したもの。失敗の表示はこの中で済ませ、呼び出し側は「成功したか」だけを見る |
| `run_build` | `build` を呼び、成功したら step6 と同じメッセージを出すだけになった |
| `args.get(2).map_or(Ok(DEFAULT_PORT), \|v\| parse_port(v)).and_then(bind)` | 第3引数があれば解釈し、なければ 3000。続けて bind。どちらの失敗も `ServerError` なので、1つの `match` で表示できる |
| bind をビルドより先に | ポートが使用中なら、ビルドの時間を待たずにすぐエラーになる |
| `Arc::new(Mutex::new(()))` | メインスレッド（配信）と監視スレッド（ビルド）で共有するロック |
| 起動時の `rebuild` | 失敗しても `return` しない（「決めたこと」の「ビルドの失敗」を参照） |
| `let lock = Arc::clone(&build_lock);` | 監視スレッドに渡す分。`move` クロージャに入れると、元の `build_lock` は使えなくなるので、先に複製しておく |
| `let (watch_dir, watch_out) = (dir.clone(), out.clone());` | 同じ理由で、監視スレッド用に `PathBuf` を複製する。`dir`（`dir.display()` で使う）と `out`（`serve` で使う）はメインスレッドに残る |
| `thread::spawn(move \|\| watch(...))` | `watch` は戻らないので、スレッドは serve が終わる（Ctrl+C）まで動き続ける。`JoinHandle` は使わないので捨てる |
| `println!` → `lock()` → `rebuild` | 「検知した」はロックを取る前に出す（配信中で待たされても、検知したことは先に分かる） |
| `listener.local_addr()` | 実際に bind したアドレス。表示にだけ使う |
| `serve(&listener, &out, &build_lock)` | 戻らない（`!`）ので、そのまま `run_serve` の戻り値の位置に書ける |
| `rebuild` | serve 用。成功したら件数を1行だけ出す（`open ...` の案内は serve では要らない） |

---

## 手順8: 実ノートで確認する

### 起動と配信

```sh
cargo run -- serve
# 37 件のノート・46 件のタグページを書き出しました
# http://127.0.0.1:3000/ で配信しています（../notes/src の変更を 500ms ごとに確認します。Ctrl+C で終了）
```

別のターミナルから:

```sh
curl -s -o /dev/null -w "%{http_code} %{content_type}\n" http://127.0.0.1:3000/
# 200 text/html; charset=utf-8

curl -s -o /dev/null -w "%{http_code} %{content_type}\n" http://127.0.0.1:3000/style.css
# 200 text/css; charset=utf-8

# 日本語のタグページ（ブラウザと同じくエンコードして送る）
curl -s "http://127.0.0.1:3000/tags/%E3%83%87%E3%83%BC%E3%82%BF%E6%A7%8B%E9%80%A0.html" | grep "<title>"
# <title>#データ構造 | my-note</title>

# ディレクトリの外（--path-as-is で .. をそのまま送る）・印のファイル・GET 以外
curl -s --path-as-is -o /dev/null -w "%{http_code}\n" "http://127.0.0.1:3000/../Cargo.toml"   # 404
curl -s -o /dev/null -w "%{http_code}\n" "http://127.0.0.1:3000/.my-note-build"               # 404
curl -s -X POST -o /dev/null -w "%{http_code}\n" http://127.0.0.1:3000/                       # 405
```

serve 側のターミナルには、1リクエスト1行のログが出る:

```text
GET / HTTP/1.1 → 200
GET /style.css HTTP/1.1 → 200
GET /tags/%E3%83%87%E3%83%BC%E3%82%BF%E6%A7%8B%E9%80%A0.html HTTP/1.1 → 200
GET /../Cargo.toml HTTP/1.1 → 404
...
```

### ブラウザで

```sh
open http://127.0.0.1:3000/
```

| 試すこと | 期待すること |
|---|---|
| `tags.html` から日本語のタグ（`#データ構造`・`#ヴァンパイア` など6件）を開く | どれも開ける |
| 任意のノートを編集して保存 → F5 | 0.5 秒ほどで「変更を検知しました」が出て、F5 で反映されている |
| ノートを新規作成して保存 → `index.html` を F5 | 一覧に増えている |
| `engine/static/style.css` の色を変えて保存 → F5 | 再コンパイルなしで反映される（`Cache-Control: no-store` のおかげで古い CSS が残らない） |
| ブラウザで何度か行き来する | ログに「（リクエストが届かないまま 500ms たったので、接続を閉じました）」が時々出ることがある。preconnect による正常な動き |

### 失敗したときの動き

frontmatter を壊したノートを置いてみる:

```sh
printf -- '---\ncreated: 2026-12-09\n' > ../notes/src/zz-bad.md
# serve 側:
# 変更を検知しました。書き出し直します
# エラー: zz-bad.md: frontmatter が閉じられていません
#   ...
curl -s -o /dev/null -w "%{http_code}\n" http://127.0.0.1:3000/   # 200（前回の HTML がそのまま見える）
rm ../notes/src/zz-bad.md
# 変更を検知しました。書き出し直します
# 37 件のノート・46 件のタグページを書き出しました
```

ポートの使用中・不正なポート:

```sh
cargo run -- serve      # もう1つ起動する（1つ目は動かしたまま）
# エラー: 127.0.0.1:3000 で待ち受けを始められませんでした
#   原因: Address already in use (os error 48)
#   対処: 別の serve が動いていないか `lsof -i :3000` で確認するか、...

cargo run -- serve ../notes/src ../public abc
# エラー: ポート番号を解釈できません: "abc"
#   ...
```

（任意）preconnect を真似る: 何も送らない接続を1本開けてから curl すると、0.5 秒待たされる。

```sh
python3 -c '
import socket, subprocess, time
s = socket.create_connection(("127.0.0.1", 3000))   # 何も送らない
t = time.time()
subprocess.run(["curl", "-s", "-o", "/dev/null", "http://127.0.0.1:3000/"])
print("%.2fs" % (time.time() - t))
'
# 0.50s
```

Ctrl+C で serve を止める。

---

## 手順9: clippy / fmt / コミット / PR

```sh
cargo fmt --check
cargo clippy --all-targets    # warning が 0 件であること
cargo test

cd ..
git add engine/src engine/tests describe/step7-serve.md
git status -sb    # public/ が含まれていないこと（.gitignore 済み）
git commit -m "engine: step7 serve サブコマンドで public/ を配信し、変更を検知して再ビルドする"
git push -u origin engine/step7-serve
gh pr create --base master
```

---

## この step で決めなかったこと（後の step へ）

| 論点 | 今の扱い | どこで扱うか |
|---|---|---|
| ブラウザの自動リロード | F5 で読み直す | 後の step（`/__version` をポーリングする JS を serve のときだけ差し込む案が有力） |
| ビルドエラーをブラウザに出す | ターミナルにだけ出す。ブラウザには前回の HTML が見える | 自動リロードと一緒に検討 |
| `HEAD` メソッド・`If-Modified-Since`・Range | 405 / 無視 | 必要になったら |
| keep-alive | しない（`Connection: close`） | 遅さを感じたら |
| 接続ごとのスレッド | 1スレッド。preconnect で最大 500ms 待たされる | 待たされるのが気になったら `thread::spawn` に変える（`handle_connection` はそのまま使える） |
| 部分的な再ビルド | 変更があれば全部作り直す（37 件なら一瞬） | ノートが増えて遅くなったら |
| `static/` のサブディレクトリの監視 | 直下だけ | step8 で KaTeX のフォントなどを置くなら |
| Ctrl+C での後始末 | 何もしない（OS がソケットを閉じる） | 不要の見込み |

## 次の step

step8: mermaid・数式（KaTeX）・URL 自動リンク。本文の `language-mermaid` のコードブロックを `<div class="mermaid">` にし、数式と合わせて閲覧時に JS で描画する。生の URL を自動でリンクにする。いずれもコードの中では変換しない。
