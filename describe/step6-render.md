# step6: テンプレート描画と HTML ファイルの書き出し（render.rs・build サブコマンド）

設計全体は [step0-design.md](step0-design.md) を参照。前提は [step5-site.md](step5-site.md) まで完了し、master にマージ済みであること。

## この step のゴール

- step5 の `Site` を minijinja のテンプレートで HTML にし、ファイルとして書き出す（パイプラインの pass3）
  - ノート1件: `public/<slug>.html`（日付・本文・🔗 リンクされているノート）
  - ノート一覧: `public/index.html`（更新日の新しい順）
  - タグ一覧: `public/tags.html`（タグ名順・件数付き）
  - タグ1つ分: `public/tags/<tag>.html`（そのタグのノート。slug 順）
  - CSS: `engine/static/style.css` を `public/style.css` にコピー
- テンプレートは `engine/templates/*.html.jinja` に置き、**ビルドのたびに読み込む**（デザインを変えても再コンパイル不要）
- CLI に `build` サブコマンドを追加: `cargo run -- build [<dir>] [<out>]`（省略時は `../notes/src` → `../public`）
- 完了時: `cargo run -- build` のあと `open ../public/index.html` で、ブラウザでノートを行き来できる

```mermaid
flowchart LR
  N["load_notes<br/>(pass1)"] --> S["Site::build<br/>(pass2・step5)"]
  T["engine/templates/<br/>*.html.jinja"] --> R["Renderer::from_dir"]
  S --> W["write_site<br/>(pass3)"]
  R --> W
  C["engine/static/<br/>style.css"] --> W
  W --> P1["public/&lt;slug&gt;.html"]
  W --> P2["public/index.html"]
  W --> P3["public/tags.html"]
  W --> P4["public/tags/&lt;tag&gt;.html"]
  W --> P5["public/style.css"]
```

## 予備知識

### Jinja テンプレートの文法（この step で使うものだけ）

| 書き方 | 意味 |
|---|---|
| `{{ title }}` | 変数を出力する。HTML の特殊文字（`<` `&` など）は自動でエスケープされる |
| `{% if x %}…{% endif %}` | 条件分岐。`none`・空文字・空リストは偽 |
| `{% for link in backlinks %}…{% endfor %}` | 繰り返し。`link.slug` のように `.` で中身を取り出す |
| `{{ notes \| length }}` | フィルタ。`length` は件数 |
| `{% extends "base.html.jinja" %}` | テンプレートの継承。親の骨組みを使い、`{% block 名前 %}` の部分だけを差し替える |
| `{# … #}` | コメント（出力されない） |
| `{%- … -%}` | `-` を付けた側の空白・改行を取り除く |

### minijinja 3.1 で分かったこと（このマシンで試した結果）

step0 の時点では minijinja 2 系を想定していたが、今の最新は **3.1**。実際に小さなプログラムで試して、次のことを確かめた。

| 観察 | 影響 |
|---|---|
| `loader` feature はなくなり、`add_template_owned`（`String` を渡せる）が標準で使える | ファイルを自分で読んで `add_template_owned` に渡す。追加の feature は要らない |
| `serde` は**任意の** feature（既定では無効）。`context!` マクロは `Value::from` で値を変換する | `String`・`Option<String>`・`usize`・`Vec<Value>` はそのまま渡せる。**serde を依存に足さずに済む** |
| 既定の依存はゼロ（`cargo tree` で minijinja の下に何もぶら下がらない） | 依存を1つ足しても、ビルドは重くならない |
| HTML エスケープは `/` も `&#x2f;` にする（`"../"` → `..&#x2f;`） | ブラウザは解釈できるが読みにくく、テストもしにくい。ルートへの相対パスは **safe な値**として渡す |
| `Option` の `None` は、そのまま出力すると文字列 `None` になる | 日付のないノートは、テンプレートで `{% if created %}` で囲む |
| 既定では、未定義の変数は空文字になる（`UndefinedBehavior::Lenient`） | `{{ titel }}` のような綴りの誤りに気づけない → **`Strict` にしてエラーにする** |
| エラーを `{:#}`（代替表示）で出すと、該当行と `^^^` の印が付く | エラーメッセージに `{source:#}` を使う |
| `{% if %}` などのタグだけの行は、空行として出力に残る | `SyntaxConfig` で `trim_blocks`・`lstrip_blocks` を有効にする（3.x では `set_syntax` で設定する） |
| 既定の自動エスケープは、テンプレート名の `.jinja` を取り除いてから拡張子（`.html`）で判定する | 名前を `*.html.jinja` にすれば効くが、**明示的に「全部 HTML」と指定**しておく（名前の付け方に依存しない） |

エラー表示の例（`{{ root }}` が未定義のとき）:

```text
undefined value: `root` is undefined (in t:1)
-------------------------------------- t --------------------------------------
   1 > {{ root }}|{{ t }}|{{ b }}|...
     i    ^^^^ undefined value
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
```

## この step で決めたこと

| 論点 | 決定 | 理由 |
|---|---|---|
| テンプレートの置き場所・読み込み | **`engine/templates/` を実行時に読む**（Shotaro が選択） | step0 で minijinja を選んだ理由（再コンパイルなしでデザイン調整）どおり。step7 の serve でテンプレート変更も反映できる |
| テンプレートの場所の探し方 | **`env!("CARGO_MANIFEST_DIR")`（engine/ の絶対パス）を基準にする** | テンプレートはエンジンの一部なので、どこで実行しても同じ場所を見たい。埋め込むのは「場所」だけで、中身は毎回読む |
| テンプレートの読み込み方 | **`TEMPLATE_NAMES` の5ファイルを起動時にすべて読み、構文も検査する** | 欠けたファイルや構文エラーに、ノートを1件も書かないうちに気づける。遅延読み込み（`set_loader`）だと描画の途中で落ちる |
| タイトルの二重表示 | **テンプレートでは `<h1>` を出さない**（Shotaro が選択）。本文の `<h1>` に任せ、`<title>` にだけ使う | エンジンの変更なし。GitHub 上の見た目と同じ |
| 本文 HTML の扱い | **Rust 側で `Value::from_safe_string` にして渡す**。テンプレートは `{{ body }}` と書くだけ | 「この HTML は信頼できる」という判断を、テストできる Rust 側に置く。テンプレートで `\|safe` を書き忘れても二重エスケープにならない |
| エスケープ | **すべてのテンプレートを HTML としてエスケープ**（`set_auto_escape_callback`） | タイトルに `<` や `&` があっても壊れない |
| 未定義の変数 | **エラーにする**（`UndefinedBehavior::Strict`） | テンプレートの綴りの誤りに気づける |
| 作るページ（範囲） | **ノート・`index.html`・`tags.html`・`tags/<tag>.html`・`style.css`**（Shotaro が選択） | ― |
| ノート一覧の並び | **更新日の新しい順。更新日なしは最後。同じ日は slug 順** | 最近育てたノートが上に来る。`YYYY-MM-DD` は文字列のまま比べても日付順になる |
| タグ一覧の置き場所 | **`public/tags.html`**（`tags/index.html` にしない） | `#index` というタグを書くと `tags/index.html` が上書きされてしまう。タグはノート本文から自由に生まれるので、衝突しない場所に置く |
| ページ名の衝突 | **slug が `index`・`tags` のノートはエラーにする** | `index.md` があると `index.html`（ノート一覧）を上書きする。slug はファイル名なので、自分で避けられる |
| リンクの形 | **相対パス**。ノートは `public/` 直下、タグページは `tags/` の中なのでルートは `../` | step3/4 で本文中のリンクを相対パスにした。`file://` で開いても、serve で開いても動く |
| 出力先の作り直し | **前回のビルドの印（`.my-note-build`）があるか空のときだけ、丸ごと消して作り直す** | 消えたノートのページが残らない。印のチェックで、出力先を間違えたとき（例: `build ../notes/src ..`）にリポジトリを消す事故を防ぐ |
| 静的ファイル | **`engine/static/` 直下のファイルを `public/` 直下にコピー** | 今は `style.css` だけ。step8 で mermaid / KaTeX 用のファイルが増えても同じ仕組みで済む |
| 依存の追加 | **`minijinja = "3.1"` のみ**（既定の feature のまま） | step0 で決めた依存。serde は不要だった |
| CLI | **第1引数が `build` ならサブコマンド。それ以外は step5 までと同じ表示** | 確認用の表示（`<dir> <slug>`）は、変換結果を見るのに今後も便利なので残す |

### 案の比較: テンプレートの置き場所（Shotaro が選択した論点）

| 観点 | 実行時に読む（採用） | バイナリに埋め込む | 埋め込み＋上書き |
|---|---|---|---|
| デザイン変更時の再コンパイル | 不要 | 必要 | 不要 |
| step7 serve で変更を即反映 | できる | できない | できる |
| テンプレートが無いときの失敗 | 実行時エラー（起動時に検出） | 起こらない | 起こらない |
| どのテンプレートが使われたか | 明確 | 明確 | 分かりにくい |
| コード量 | 小 | 最小 | 大 |

### 案の比較: 出力先の作り直し

| 観点 | 印があるときだけ消す（採用） | 無条件に消す | 消さずに上書き |
|---|---|---|---|
| 消えたノートのページが残らない | ✅ | ✅ | ❌（古いページが残り、リンクも生きたまま） |
| 出力先を打ち間違えたときの安全性 | ✅ 印がなければ止まる | ❌ 指定したディレクトリを丸ごと消す | ✅ |
| 初回（ディレクトリがない・空） | そのまま作る | そのまま作る | そのまま作る |
| コード量 | 中 | 小 | 最小 |

### 案の比較: タグ一覧ページの場所

| 観点 | `tags.html`（採用） | `tags/index.html` |
|---|---|---|
| `#index` タグとの衝突 | 起きない | `tags/index.html` を上書きする |
| ノートの slug との衝突 | `tags.md` と衝突 → **予約語としてエラーにする** | 起きない |
| 衝突を避けられるか | slug はファイル名なので自分で避けられる | タグは本文から自由に生まれるので避けにくい |

## 進め方（TDD）

| 手順 | 内容 | 期待する結果 |
|---|---|---|
| 0 | ブランチの確認 | `engine/step6-render` にいる |
| 1 | `Cargo.toml` に minijinja を追加 | `cargo build` が通る |
| 2 | `error.rs` に `RenderError` を追加 | ― |
| 3 | `lib.rs` に `render` モジュールを登録 | ― |
| 4 | テンプレート5つと `style.css` を作る | ― |
| 5 | **Red**: `render.rs`（ページを作る関数は空を返す版）とテスト、統合テスト `build_html.rs` を書く | `--lib` で 10 件失敗、`--test build_html` で 5 件失敗 |
| 6 | **Green**: `render.rs` を実装する | lib 101 件・統合テスト全件成功 |
| 7 | `main.rs` に `build` サブコマンドを追加 | ― |
| 8 | 実ノートで確認 | `public/` に 32 件のノート・40 件のタグページ |
| 9 | clippy / fmt / コミット / PR | 警告なし |

---

## 手順0: ブランチの確認

`engine/step6-render` は作成済み（step5 をマージした master から切ってある）。

```sh
cd ~/ghq/github.com/jacoloves/my-note
git switch engine/step6-render
git status -sb    # ## engine/step6-render と表示されること
```

---

## 手順1: Cargo.toml に minijinja を追加する

### `engine/Cargo.toml`（全体）

```toml
[package]
name = "my-note-engine"
version = "0.1.0"
edition = "2024"

[dependencies]
minijinja = "3.1"
pulldown-cmark = { version = "0.13", default-features = false, features = ["html"] }
thiserror = "2"
```

```sh
cd engine
cargo build      # minijinja 3.1.x が取得され、Cargo.lock が更新される
cargo tree -e normal --depth 1
# my-note-engine v0.1.0
# ├── minijinja v3.1.0
# ├── pulldown-cmark v0.13.6
# └── thiserror v2.0.21
```

- `minijinja = "3.1"`: semver の範囲指定（`>=3.1.0, <4.0.0`）。実際に使うバージョンは `Cargo.lock` で固定する（step0 の方針）。
- 並びはアルファベット順（`minijinja` → `pulldown-cmark` → `thiserror`）。
- feature は既定のまま。`extends`（テンプレートの継承）は既定の `multi_template` に含まれる。

---

## 手順2: error.rs に RenderError を追加する

### `engine/src/error.rs`（ファイルの末尾に追加。既存の `NoteError` はそのまま）

```rust
/// HTML の書き出し（pass3）で起きるエラー。
#[derive(Debug, Error)]
pub enum RenderError {
    /// テンプレートファイルを読み込めなかった（存在しない・権限がない・UTF-8 でない等）。
    #[error(
        "テンプレートを読み込めませんでした: {path}\n  原因: {source}\n  対処: engine/templates/ にこのファイルがあるか確認してください（render.rs の TEMPLATE_NAMES に並ぶ全ファイルが必要です）。"
    )]
    TemplateIo {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    /// テンプレートの構文エラー、または描画中のエラー（未定義の変数など）。
    // `{source:#}` は minijinja のエラーを「該当行と ^^^ の印」付きで表示する（代替表示）。
    #[error(
        "テンプレート {name} を処理できませんでした\n  原因: {source:#}\n  対処: 上に示された行の構文と、変数名が render.rs の渡す変数と一致しているかを確認してください。"
    )]
    Template {
        name: String,
        #[source]
        source: minijinja::Error,
    },

    /// 出力先のファイル・ディレクトリを作れなかった。
    #[error(
        "ファイルを書き出せませんでした: {path}\n  原因: {source}\n  対処: 出力先の親ディレクトリが存在し、書き込み権限があるか確認してください。"
    )]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    /// 出力先が空でなく、前回のビルドの印もない（消してよいディレクトリか分からない）。
    #[error(
        "出力先を作り直せません: {path}\n  原因: 空ではなく、前回のビルドで作った印（.my-note-build）もありません。丸ごと消すと、関係のないファイルまで消える恐れがあるので止めました。\n  対処: 出力先のパスが正しいか確認してください。正しければ、中身を確認してから手で削除し、もう一度実行してください。"
    )]
    UnsafeOutDir { path: PathBuf },

    /// エンジンが使うページと同じ名前のノートがある。
    #[error(
        "{slug}.md: このファイル名はノートに使えません\n  原因: {slug}.html はエンジンが作るページ（index.html: ノート一覧 / tags.html: タグ一覧）と同じ名前になり、上書きしてしまいます。\n  対処: ファイル名を変えてください（例: {slug}-note.md）。"
    )]
    ReservedSlug { slug: String },
}
```

#### 解説

- **NoteError と別の型にした理由**: 読み込み（pass1）と書き出し（pass3）では、起きることも対処も違う。`main.rs` はそれぞれを `eprintln!("エラー: {err}")` で表示するだけなので、まとめる必要もない。
- **`TemplateIo` と `Io` を分けた理由**: どちらも `std::io::Error` だが、対処が違う（テンプレートが無い → `engine/templates/` を確認 / 書き出せない → 出力先の権限を確認）。
- **`Template { name, source: minijinja::Error }`**: 構文エラー（読み込み時）と描画エラー（未定義の変数など）の両方をこれにする。`{source:#}` で minijinja の代替表示（該当行と `^^^`）を出す。
- **`UnsafeOutDir`**: 「なぜ止めたのか」を原因に書く。消さなかったことが分かれば、安心して手で確認できる。
- **`ReservedSlug`**: 対処に、具体的な名前の例（`{slug}-note.md`）を書く。

---

## 手順3: lib.rs にモジュールを登録する

### `engine/src/lib.rs`（`pub mod render;` を追加）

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
pub mod site;
pub mod tag;
pub mod wikilink;
```

- 並びはアルファベット順（`note` の次）。

---

## 手順4: テンプレートと CSS を作る

```sh
mkdir -p templates static
```

ファイル名は `*.html.jinja`。中身が HTML であることと、Jinja のテンプレートであることの両方が名前で分かる（エディタの拡張機能も `.jinja` で Jinja として色を付ける）。

### `engine/templates/base.html.jinja`（新規作成 — 全ページ共通の骨組み）

```jinja
{#- 全ページ共通の骨組み。各ページは extends して title と main のブロックを埋める。
    root はルートへの相対パス（"" か "../"）。CSS とナビのリンクに使う。 -#}
<!DOCTYPE html>
<html lang="ja">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{% block title %}{% endblock %} | my-note</title>
<link rel="stylesheet" href="{{ root }}style.css">
</head>
<body>
<header class="site-header">
<a class="site-name" href="{{ root }}index.html">my-note</a>
<nav><a href="{{ root }}tags.html">タグ一覧</a></nav>
</header>
<main>
{% block main %}{% endblock %}
</main>
</body>
</html>
```

- `{#- … -#}`: コメント。`-#}` で直後の改行を取り除くので、出力は `<!DOCTYPE html>` から始まる。
- `{{ root }}`: ルートへの相対パス。ノート・一覧は `""`、タグページは `"../"`。CSS とナビのリンクの先頭に付ける。
- `{% block title %}{% endblock %}`・`{% block main %}{% endblock %}`: 子テンプレートが中身を埋める穴。
- `<html lang="ja">`: 日本語のページだと宣言する（読み上げ・フォントの選択に使われる）。
- `<meta name="viewport" …>`: スマートフォンで縮小表示されないようにする。

### `engine/templates/note.html.jinja`（新規作成 — ノート1件）

```jinja
{#- ノート1件のページ。タイトルの <h1> は body に含まれる（step1 の決定）ので、ここでは出さない。 -#}
{% extends "base.html.jinja" %}
{% block title %}{{ title }}{% endblock %}
{% block main %}
<article class="note">
{% if created or updated %}
<p class="note-dates">
{%- if created %}作成 <time>{{ created }}</time>{% endif %}
{%- if created and updated %} / {% endif %}
{%- if updated %}更新 <time>{{ updated }}</time>{% endif -%}
</p>
{% endif %}
{{ body }}
</article>
{% if backlinks %}
<section class="backlinks">
<h2>🔗 リンクされているノート</h2>
<ul>
{% for link in backlinks %}
<li><a href="{{ link.slug }}.html">{{ link.title }}</a></li>
{% endfor %}
</ul>
</section>
{% endif %}
{% endblock %}
```

- `{% extends "base.html.jinja" %}`: 骨組みは base に任せ、`title` と `main` のブロックだけを書く。
- `<h1>` は書かない。`{{ body }}` の先頭に本文の `<h1>タイトル</h1>` が入っている（step1 の決定。今回 Shotaro が選択）。
- 日付は `{% if created or updated %}` で囲む。frontmatter のないノートでは `<p>` ごと出さない。
- `{%- if … %}`: `-` で直前の改行を消し、`<p>作成 … / 更新 …</p>` を1行にする。両方あるときだけ ` / ` で区切る。
- `{{ body }}`: Rust 側で safe にしてあるので、エスケープされずに HTML のまま入る。
- `{% if backlinks %}`: リンクされていないノートでは、見出しごと出さない（空のリストは偽）。

### `engine/templates/index.html.jinja`（新規作成 — ノート一覧）

```jinja
{#- ノート一覧（index.html）。notes は更新日の新しい順。 -#}
{% extends "base.html.jinja" %}
{% block title %}ノート一覧{% endblock %}
{% block main %}
<h1>ノート一覧</h1>
<p>{{ notes | length }} 件（更新日の新しい順）</p>
<ul class="note-list">
{% for note in notes %}
<li>{% if note.updated %}<time>{{ note.updated }}</time> {% endif %}<a href="{{ note.slug }}.html">{{ note.title }}</a></li>
{% endfor %}
</ul>
{% endblock %}
```

- `notes` は Rust 側で更新日の新しい順に並べてある。テンプレートは並べ替えない（並びはテストできる Rust 側の責務）。
- `{{ notes | length }}`: 件数。

### `engine/templates/tag.html.jinja`（新規作成 — タグ1つ分）

```jinja
{#- タグ1つ分のページ（tags/<tag>.html）。tags/ の中にあるので、ノートへは ../ を付ける。 -#}
{% extends "base.html.jinja" %}
{% block title %}#{{ name }}{% endblock %}
{% block main %}
<h1>#{{ name }}</h1>
<p>{{ notes | length }} 件</p>
<ul class="note-list">
{% for note in notes %}
<li><a href="{{ root }}{{ note.slug }}.html">{{ note.title }}</a></li>
{% endfor %}
</ul>
{% endblock %}
```

- このページは `public/tags/` の中にあるので、ノートへのリンクは `{{ root }}`（`../`）を付けて `../slug.html` にする。

### `engine/templates/tags.html.jinja`（新規作成 — タグ一覧）

```jinja
{#- タグ一覧（tags.html）。tags はタグ名順。 -#}
{% extends "base.html.jinja" %}
{% block title %}タグ一覧{% endblock %}
{% block main %}
<h1>タグ一覧</h1>
<p>{{ tags | length }} 種類</p>
<ul class="tag-list">
{% for tag in tags %}
<li><a class="tag" href="tags/{{ tag.name }}.html">#{{ tag.name }}</a> <span class="count">{{ tag.count }}</span></li>
{% endfor %}
</ul>
{% endblock %}
```

- `public/` 直下にあるので、タグページへは `tags/<tag>.html`。本文中の `#tag` のリンク（step4）と同じ形。
- 日本語のタグ（`#データ構造`）は、ファイル名も `tags/データ構造.html` になる。href は生のまま（step4 と同じ方針。serve でのデコードは step7）。

### `engine/static/style.css`（新規作成）

```css
/* my-note の見た目。engine/static/ から public/ にコピーされる。
   色は変数にまとめ、OS がダークモードなら暗い配色に切り替える。 */

:root {
  --fg: #1f2328;
  --fg-muted: #656d76;
  --bg: #ffffff;
  --bg-code: #f6f8fa;
  --border: #d0d7de;
  --link: #0969da;
  --broken: #cf222e;
}

@media (prefers-color-scheme: dark) {
  :root {
    --fg: #e6edf3;
    --fg-muted: #8d96a0;
    --bg: #0d1117;
    --bg-code: #161b22;
    --border: #30363d;
    --link: #4493f8;
    --broken: #f85149;
  }
}

body {
  margin: 0 auto;
  max-width: 48rem;
  padding: 0 1rem 4rem;
  color: var(--fg);
  background: var(--bg);
  font-family: -apple-system, BlinkMacSystemFont, "Hiragino Sans", "Noto Sans JP", sans-serif;
  line-height: 1.8;
}

a { color: var(--link); text-decoration: none; }
a:hover { text-decoration: underline; }

/* ヘッダー（サイト名とナビ） */
.site-header {
  display: flex;
  justify-content: space-between;
  align-items: baseline;
  padding: 1rem 0;
  border-bottom: 1px solid var(--border);
  margin-bottom: 1.5rem;
}
.site-name { font-weight: bold; color: var(--fg); }

/* 作成日・更新日 */
.note-dates { color: var(--fg-muted); font-size: 0.875rem; margin: 0; }

h1, h2, h3 { line-height: 1.4; }
h2 { border-bottom: 1px solid var(--border); padding-bottom: 0.25rem; }

/* コード */
code, pre { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 0.875em; }
code { background: var(--bg-code); padding: 0.1em 0.3em; border-radius: 4px; }
pre { background: var(--bg-code); padding: 1rem; overflow-x: auto; border-radius: 6px; }
pre code { padding: 0; background: none; }

/* 表 */
table { border-collapse: collapse; display: block; overflow-x: auto; }
th, td { border: 1px solid var(--border); padding: 0.3rem 0.6rem; }

blockquote { margin: 0; padding-left: 1rem; color: var(--fg-muted); border-left: 4px solid var(--border); }

/* 存在しないノートへのリンク（wikilink.rs が付ける class） */
.wikilink-broken { color: var(--broken); text-decoration: underline dotted; cursor: help; }

/* #tag（tag.rs が付ける class） */
.tag {
  display: inline-block;
  padding: 0 0.5rem;
  border: 1px solid var(--border);
  border-radius: 1rem;
  font-size: 0.875rem;
}

/* バックリンク */
.backlinks { margin-top: 3rem; padding-top: 1rem; border-top: 1px solid var(--border); }
.backlinks h2 { border: none; font-size: 1rem; }

/* 一覧 */
.note-list time { color: var(--fg-muted); font-size: 0.875rem; margin-right: 0.5rem; }
.tag-list { list-style: none; padding: 0; display: flex; flex-wrap: wrap; gap: 0.5rem; }
.tag-list .count { color: var(--fg-muted); font-size: 0.875rem; }
```

- 色は CSS 変数（`--fg` など）にまとめ、`prefers-color-scheme: dark` で暗い配色に切り替える。
- `.wikilink-broken`（step3）・`.tag`（step4）は、変換層が付けた class。step3/4 で「見た目は step6 の CSS で」とした宿題。
- `table { display: block; overflow-x: auto; }`: 横に長い表（`rust-derive.md` など）をスクロールさせ、画面からはみ出させない。

---

## 手順5（Red）: 空を返す実装とテストを書く

テンプレートの読み込み（`from_dir`・`from_sources`）は先に書き、ページを作る4つのメソッドと `write_site` だけを空を返す版にする。
こうすると「テンプレートが無ければエラー」「構文エラーを検出」のテストは通り、描画と書き出しのテストだけが落ちる。

### `engine/src/render.rs`（新規作成 — Red 版）

```rust
//! サイトを HTML ファイルとして書き出す（パイプラインの pass3）。
//!
//! - `Renderer`: minijinja のテンプレートを持ち、ページ1枚分の HTML 文字列を作る（I/O なし）
//! - `write_site`: 全ページを描画し、出力先ディレクトリにファイルとして書き出す（I/O あり）
//!
//! 出力先の構成（`public/` の場合）:
//!
//! ```text
//! public/
//! ├── .my-note-build     … このエンジンが作ったディレクトリだという印
//! ├── index.html         … ノート一覧（更新日の新しい順）
//! ├── tags.html          … タグ一覧（タグ名順）
//! ├── <slug>.html        … ノート1件
//! ├── style.css          … engine/static/ からコピー
//! └── tags/<tag>.html    … タグ1つ分のノート一覧
//! ```
//!
//! 本文中のリンクは相対パス（`slug.html`・`tags/<tag>.html`）なので、
//! ノートは `public/` 直下、タグページは `tags/` の中（ルートは `../`）に置く。

use std::fs;
use std::path::Path;

use minijinja::syntax::SyntaxConfig;
use minijinja::{AutoEscape, Environment, UndefinedBehavior};

use crate::error::RenderError;
use crate::site::{Page, Site};

/// `Renderer::from_dir` が読み込むテンプレート。どれか1つでも欠けていればエラーにする。
pub const TEMPLATE_NAMES: [&str; 5] = [
    "base.html.jinja",
    "note.html.jinja",
    "index.html.jinja",
    "tag.html.jinja",
    "tags.html.jinja",
];

/// ページ1枚分の HTML を作る。テンプレートは作るときに全部読み込み、構文を検査しておく。
pub struct Renderer {
    env: Environment<'static>,
}

/// `write_site` が書き出したものの件数（CLI の表示用）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuildSummary {
    /// 書き出したノートのページ数。
    pub notes: usize,
    /// 書き出したタグページの数。
    pub tags: usize,
}

impl Renderer {
    /// ディレクトリから `TEMPLATE_NAMES` のテンプレートを読み込む。
    pub fn from_dir(dir: &Path) -> Result<Renderer, RenderError> {
        let mut sources = Vec::new();
        for name in TEMPLATE_NAMES {
            let path = dir.join(name);
            let source = fs::read_to_string(&path)
                .map_err(|source| RenderError::TemplateIo { path, source })?;
            sources.push((name.to_string(), source));
        }
        Renderer::from_sources(sources)
    }

    /// (テンプレート名, 中身) の組からテンプレートを作る（I/O なし）。
    ///
    /// テストでは、必要なテンプレートだけを小さな文字列で渡す。
    pub fn from_sources(
        sources: impl IntoIterator<Item = (String, String)>,
    ) -> Result<Renderer, RenderError> {
        let mut env = Environment::new();
        // テンプレート名の拡張子（.jinja）によらず、すべて HTML としてエスケープする。
        env.set_auto_escape_callback(|_| AutoEscape::Html);
        // 未定義の変数を使ったらエラーにする（既定では空文字になり、綴りの誤りに気づけない）。
        env.set_undefined_behavior(UndefinedBehavior::Strict);
        // `{% ... %}` だけの行が空行として残らないようにする（出力される HTML を読みやすくするため）。
        // trim_blocks: タグ直後の改行を消す / lstrip_blocks: タグの前の行頭の空白を消す。
        // テンプレートを追加する前に設定する（追加済みのテンプレートには効かない）。
        let syntax = SyntaxConfig::builder()
            .trim_blocks(true)
            .lstrip_blocks(true)
            .build()
            .map_err(|source| RenderError::Template {
                name: "（構文の設定）".to_string(),
                source,
            })?;
        env.set_syntax(syntax);

        for (name, source) in sources {
            // 構文エラーはここで見つかる（描画するまで待たない）。
            env.add_template_owned(name.clone(), source)
                .map_err(|source| RenderError::Template { name, source })?;
        }
        Ok(Renderer { env })
    }

    /// ノート1件のページ（`<slug>.html`）。Red: まだ空文字を返す。
    pub fn note(&self, _site: &Site, _page: &Page) -> Result<String, RenderError> {
        Ok(String::new())
    }

    /// ノート一覧のページ（`index.html`）。Red: まだ空文字を返す。
    pub fn index(&self, _site: &Site) -> Result<String, RenderError> {
        Ok(String::new())
    }

    /// タグ1つ分のページ（`tags/<tag>.html`）。Red: まだ空文字を返す。
    pub fn tag(&self, _site: &Site, _name: &str) -> Result<String, RenderError> {
        Ok(String::new())
    }

    /// タグ一覧のページ（`tags.html`）。Red: まだ空文字を返す。
    pub fn tags(&self, _site: &Site) -> Result<String, RenderError> {
        Ok(String::new())
    }
}

/// サイト全体を `out` に書き出す。Red: まだ何も書かずに 0 件を返す。
pub fn write_site(
    _site: &Site,
    _renderer: &Renderer,
    _static_dir: &Path,
    _out: &Path,
) -> Result<BuildSummary, RenderError> {
    Ok(BuildSummary { notes: 0, tags: 0 })
}

/// slug がエンジンのページ名（`RESERVED_SLUGS`）と同じノートがあればエラーにする。Red: まだ常に Ok。
fn check_reserved_slugs(_site: &Site) -> Result<(), RenderError> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::note::parse_note;

    /// テスト用のノート。frontmatter の updated と本文（タイトル行 `# <title>` ＋ `body`）を指定する。
    fn note(slug: &str, title: &str, updated: Option<&str>, body: &str) -> crate::note::Note {
        let frontmatter = match updated {
            Some(date) => format!("---\ncreated: 2026-01-01\nupdated: {date}\n---\n"),
            None => String::new(),
        };
        parse_note(slug, &format!("{frontmatter}# {title}\n\n{body}\n")).unwrap()
    }

    /// テンプレート1つだけの Renderer を作る。
    fn renderer(name: &str, source: &str) -> Renderer {
        Renderer::from_sources([(name.to_string(), source.to_string())]).unwrap()
    }

    // ---- ノートのページ ----

    /// タイトル・日付・本文・ルートをテンプレートに渡す。本文はエスケープしない
    #[test]
    fn note_passes_title_dates_and_raw_body() {
        let site = Site::build(vec![note("a", "エー", Some("2026-02-03"), "本文")]);
        let r = renderer(
            "note.html.jinja",
            "[{{ root }}]{{ title }}|{{ created }}|{{ updated }}|{{ body }}",
        );

        let html = r.note(&site, site.page("a").unwrap()).unwrap();

        assert_eq!(
            html,
            "[]エー|2026-01-01|2026-02-03|<h1>エー</h1>\n<p>本文</p>\n"
        );
    }

    /// タイトルは HTML としてエスケープされる
    #[test]
    fn note_escapes_title() {
        let site = Site::build(vec![note("a", "a<b", None, "")]);
        let r = renderer("note.html.jinja", "{{ title }}");

        let html = r.note(&site, site.page("a").unwrap()).unwrap();

        assert_eq!(html, "a&lt;b");
    }

    /// 日付のないノートは none を渡す（テンプレートの `{% if %}` で消せる）
    #[test]
    fn note_without_dates_passes_none() {
        let site = Site::build(vec![note("a", "エー", None, "")]);
        let r = renderer(
            "note.html.jinja",
            "{% if created %}c{% endif %}{% if updated %}u{% endif %}-",
        );

        let html = r.note(&site, site.page("a").unwrap()).unwrap();

        assert_eq!(html, "-");
    }

    /// バックリンクを slug とタイトル付きで、slug 順に渡す
    #[test]
    fn note_passes_backlinks_with_titles() {
        let site = Site::build(vec![
            note("t", "ティー", None, ""),
            note("z", "ゼット", None, "[[t]]"),
            note("m", "エム", None, "[[t]]"),
        ]);
        let r = renderer(
            "note.html.jinja",
            "{% for link in backlinks %}{{ link.slug }}:{{ link.title }},{% endfor %}",
        );

        let html = r.note(&site, site.page("t").unwrap()).unwrap();

        assert_eq!(html, "m:エム,z:ゼット,");
    }

    // ---- ノート一覧 ----

    /// 更新日の新しい順。更新日のないノートは最後。同じ日は slug 順
    #[test]
    fn index_lists_notes_by_updated_desc() {
        let site = Site::build(vec![
            note("old", "古い", Some("2026-01-01"), ""),
            note("none", "日付なし", None, ""),
            note("new-b", "新しいB", Some("2026-03-01"), ""),
            note("new-a", "新しいA", Some("2026-03-01"), ""),
        ]);
        let r = renderer(
            "index.html.jinja",
            "{% for n in notes %}{{ n.slug }},{% endfor %}",
        );

        let html = r.index(&site).unwrap();

        assert_eq!(html, "new-a,new-b,old,none,");
    }

    // ---- タグ ----

    /// タグページには、そのタグのノートを slug 順に渡す。ルートは `../`
    #[test]
    fn tag_passes_notes_of_the_tag() {
        let site = Site::build(vec![
            note("b", "ビー", None, "#rust"),
            note("a", "エー", None, "#rust #cli"),
        ]);
        let r = renderer(
            "tag.html.jinja",
            "[{{ root }}]{{ name }}:{% for n in notes %}{{ n.slug }},{% endfor %}",
        );

        assert_eq!(r.tag(&site, "rust").unwrap(), "[../]rust:a,b,");
        assert_eq!(r.tag(&site, "cli").unwrap(), "[../]cli:a,");
    }

    /// 存在しないタグでも panic せず、ノートは空
    #[test]
    fn tag_of_unknown_name_is_empty() {
        let site = Site::build(vec![note("a", "エー", None, "")]);
        let r = renderer("tag.html.jinja", "{{ notes | length }}");

        assert_eq!(r.tag(&site, "ghost").unwrap(), "0");
    }

    /// タグ一覧には、タグ名順に名前と件数を渡す
    #[test]
    fn tags_passes_names_and_counts() {
        let site = Site::build(vec![
            note("a", "エー", None, "#web #ai"),
            note("b", "ビー", None, "#ai"),
        ]);
        let r = renderer(
            "tags.html.jinja",
            "{% for t in tags %}{{ t.name }}={{ t.count }},{% endfor %}",
        );

        assert_eq!(r.tags(&site).unwrap(), "ai=2,web=1,");
    }

    // ---- エラー ----

    /// テンプレートの構文エラーは、作るときにテンプレート名付きで返す
    #[test]
    fn syntax_error_is_reported_with_template_name() {
        let err = Renderer::from_sources([("bad.html.jinja".to_string(), "{% if %}".to_string())])
            .err()
            .unwrap();

        assert!(
            matches!(&err, RenderError::Template { name, .. } if name == "bad.html.jinja"),
            "{err}"
        );
    }

    /// 未定義の変数（綴りの誤り）はエラーにする
    #[test]
    fn undefined_variable_is_error() {
        let site = Site::build(vec![note("a", "エー", None, "")]);
        let r = renderer("note.html.jinja", "{{ titel }}");

        let err = r.note(&site, site.page("a").unwrap()).unwrap_err();

        assert!(matches!(err, RenderError::Template { .. }), "{err}");
    }

    /// index / tags という slug のノートはエラーにする
    #[test]
    fn rejects_reserved_slugs() {
        let site = Site::build(vec![
            note("a", "エー", None, ""),
            note("tags", "タグ", None, ""),
        ]);

        let err = check_reserved_slugs(&site).unwrap_err();

        assert!(
            matches!(&err, RenderError::ReservedSlug { slug } if slug == "tags"),
            "{err}"
        );
    }
}
```

#### 構造の解説

- **`Renderer`**: minijinja の `Environment`（テンプレートの集まりと設定）を包む。外からは「ページ1枚の HTML を作るメソッド」だけを見せ、minijinja の型を `main.rs` に漏らさない。
- **`Environment<'static>`**: ライフタイム引数は「テンプレートの文字列をどこから借りているか」。`add_template_owned` に `String` を渡して所有させるので、何も借りていない `'static` になる。
- **`from_dir` と `from_sources` に分けた理由**: `note.rs` の `load_note`（I/O）と `parse_note`（純粋関数）と同じ分け方。単体テストはファイルを用意せず、小さなテンプレート文字列を `from_sources` に渡す。
- **`from_sources` の引数 `impl IntoIterator<Item = (String, String)>`**: `Vec` でも配列でも渡せる。テストでは `[(名前, 中身)]` の配列を渡す。
- **`SyntaxConfig::builder()…build()`**: 区切り文字を変えないので失敗しないが、`Result` を返すので `?` で `RenderError` にする（`unwrap` で panic させない方針）。
- **設定の順序**: `set_syntax` は**その後に追加したテンプレート**にだけ効くので、`add_template_owned` より前に呼ぶ。
- **`BuildSummary`**: `write_site` の戻り値。CLI の「何件書いたか」の表示に使う。`Copy` を付けたのは、`usize` 2つの小さな値なのでコピーで十分だから。

#### テストの観点

単体テスト（`render.rs`）は「**テンプレートに何を渡しているか**」を確かめる。本物のテンプレートは使わず、変数を並べて出すだけの小さなテンプレートを使う。
デザインを変えても単体テストは壊れず、渡す値（契約）が変わったときだけ壊れる。

| テスト | 確かめること |
|---|---|
| `note_passes_title_dates_and_raw_body` | `root`・`title`・`created`・`updated`・`body` を渡す。本文はエスケープされない |
| `note_escapes_title` | タイトルの `<` は `&lt;` になる |
| `note_without_dates_passes_none` | 日付のないノートでは `{% if %}` が偽になる |
| `note_passes_backlinks_with_titles` | バックリンクを slug・タイトル付きで slug 順に渡す |
| `index_lists_notes_by_updated_desc` | 更新日の新しい順・日付なしは最後・同じ日は slug 順 |
| `tag_passes_notes_of_the_tag` | そのタグのノートだけを渡す。`root` は `../` |
| `tag_of_unknown_name_is_empty` | 存在しないタグで panic しない |
| `tags_passes_names_and_counts` | タグ名順・件数付き |
| `syntax_error_is_reported_with_template_name` | 構文エラーはテンプレート名付き（Red でも通る） |
| `undefined_variable_is_error` | 綴りの誤り（`titel`）はエラー |
| `rejects_reserved_slugs` | `tags.md` があるとエラー |

統合テスト（`build_html.rs`）は「**本物のテンプレートで、本物のファイルができるか**」を確かめる。

### `engine/tests/build_html.rs`（新規作成）

```rust
//! 統合テスト: 本物のテンプレート（engine/templates/）でサイトを書き出す（pass1 → pass2 → pass3）。
//!
//! ノートは build_site.rs と同じ tests/fixtures/site/ を使う:
//! - hub.md    … leaf-a（2回）と leaf-b にリンク。#moc
//! - leaf-a.md … hub と、存在しない missing にリンク。#rust #moc
//! - leaf-b.md … コードの中にだけ [[hub]] を書く。#rust
//!
//! 出力先は cargo が統合テスト用に用意する一時ディレクトリ（CARGO_TARGET_TMPDIR、target/tmp）。
//! テストは並列に走るので、テストごとに別の名前のディレクトリを使う。

use std::fs;
use std::path::{Path, PathBuf};

use my_note_engine::error::RenderError;
use my_note_engine::note::load_notes;
use my_note_engine::render::{BuildSummary, Renderer, write_site};
use my_note_engine::site::Site;

/// engine/ の絶対パス。
fn engine_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// テストごとの出力先。前回の実行の残りがあれば消しておく。
fn out_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    dir
}

/// fixtures/site のノートを、本物のテンプレートと CSS で `out` に書き出す。
fn build(out: &Path) -> Result<BuildSummary, RenderError> {
    let site = Site::build(load_notes(&engine_dir().join("tests/fixtures/site")).unwrap());
    let renderer = Renderer::from_dir(&engine_dir().join("templates"))?;
    write_site(&site, &renderer, &engine_dir().join("static"), out)
}

/// ファイルを文字列で読む。
fn read(path: PathBuf) -> String {
    fs::read_to_string(&path).unwrap_or_else(|err| panic!("{}: {err}", path.display()))
}

/// 期待するファイルがすべて書き出され、件数が返る
#[test]
fn writes_all_pages() {
    let out = out_dir("writes_all_pages");

    let summary = build(&out).unwrap();

    assert_eq!(summary, BuildSummary { notes: 3, tags: 2 });
    for file in [
        ".my-note-build",
        "hub.html",
        "leaf-a.html",
        "leaf-b.html",
        "index.html",
        "tags.html",
        "tags/moc.html",
        "tags/rust.html",
        "style.css",
    ] {
        assert!(out.join(file).is_file(), "{file} がありません");
    }
}

/// ノートのページに本文・日付・バックリンクが入る
#[test]
fn note_page_has_body_dates_and_backlinks() {
    let out = out_dir("note_page");
    build(&out).unwrap();

    let html = read(out.join("hub.html"));

    assert!(html.contains("<title>ハブ | my-note</title>"), "{html}");
    assert!(html.contains("<h1>ハブ</h1>"), "{html}");
    assert!(html.contains("<time>2026-12-06</time>"), "{html}");
    // leaf-a から hub へのリンクが、バックリンクとして出る。
    assert!(
        html.contains("<li><a href=\"leaf-a.html\">葉A</a></li>"),
        "{html}"
    );
    assert!(html.contains("href=\"style.css\""), "{html}");
}

/// タグページは tags/ の中にあるので、ノートと CSS へのリンクに ../ が付く
#[test]
fn tag_page_links_to_parent_dir() {
    let out = out_dir("tag_page");
    build(&out).unwrap();

    let html = read(out.join("tags/rust.html"));

    assert!(
        html.contains("<a href=\"../leaf-a.html\">葉A</a>"),
        "{html}"
    );
    assert!(
        html.contains("<a href=\"../leaf-b.html\">葉B</a>"),
        "{html}"
    );
    assert!(html.contains("href=\"../style.css\""), "{html}");
}

/// 作り直すときに、前回のビルドの残り（今はないノートのページ）を消す
#[test]
fn rebuild_removes_stale_files() {
    let out = out_dir("rebuild");
    build(&out).unwrap();
    fs::write(out.join("deleted-note.html"), "前回の残り").unwrap();

    build(&out).unwrap();

    assert!(!out.join("deleted-note.html").exists());
    assert!(out.join("hub.html").is_file());
}

/// 印のない、空でないディレクトリは消さずにエラーにする
#[test]
fn refuses_to_clear_unknown_dir() {
    let out = out_dir("unknown_dir");
    fs::create_dir_all(&out).unwrap();
    fs::write(out.join("keep.txt"), "大事なファイル").unwrap();

    let err = build(&out).unwrap_err();

    assert!(matches!(err, RenderError::UnsafeOutDir { .. }), "{err}");
    assert!(
        out.join("keep.txt").is_file(),
        "消してはいけないファイルが消えた"
    );
}

/// テンプレートのディレクトリがなければ、パス付きのエラーにする
#[test]
fn missing_template_dir_is_error() {
    let err = Renderer::from_dir(Path::new("/no/such/templates"))
        .err()
        .unwrap();

    assert!(
        matches!(&err, RenderError::TemplateIo { path, .. } if path.ends_with("base.html.jinja")),
        "{err}"
    );
}
```

#### 解説

- **`env!("CARGO_TARGET_TMPDIR")`**: cargo が統合テストのコンパイル時に渡す一時ディレクトリ（`engine/target/tmp`）。`target/` の中なので `.gitignore` 済みで、`cargo clean` で消える。tempfile クレートを足さずに済む。
- **テストごとに別の出力先**: `cargo test` はテストを並列に動かすので、同じディレクトリを使うと互いに消し合う。
- **`let _ = fs::remove_dir_all(&dir);`**: 前回のテスト実行の残りを消す。初回は存在しないのでエラーになるが、それは無視してよいので `let _ =` で捨てる。
- **`refuses_to_clear_unknown_dir`**: エラーになることに加えて、**消してはいけないファイルが残っていること**まで確かめる。安全装置のテストはここが本体。
- 本物のテンプレートに依存するのは、`contains` で確かめる数か所（`<title>`・バックリンクの `<li>`・`../` 付きのリンク）だけにしてある。

### 実行（Red の確認）

```sh
cargo test --lib
# test result: FAILED. 91 passed; 10 failed; ...
cargo test --test build_html
# test result: FAILED. 1 passed; 5 failed; ...
```

Red 版では次の warning が出るが、Green で消える:

```text
warning: field `env` is never read
warning: function `check_reserved_slugs` is never used
```

#### Red で失敗する 10 件（lib）

```text
render::tests::note_passes_title_dates_and_raw_body
render::tests::note_escapes_title
render::tests::note_without_dates_passes_none
render::tests::note_passes_backlinks_with_titles
render::tests::index_lists_notes_by_updated_desc
render::tests::tag_passes_notes_of_the_tag
render::tests::tag_of_unknown_name_is_empty
render::tests::tags_passes_names_and_counts
render::tests::undefined_variable_is_error
render::tests::rejects_reserved_slugs
```

#### Red で失敗する 5 件（build_html）

```text
writes_all_pages
note_page_has_body_dates_and_backlinks
tag_page_links_to_parent_dir
rebuild_removes_stale_files
refuses_to_clear_unknown_dir
```

（`missing_template_dir_is_error` は `from_dir` を先に書いたので通る）

---

## 手順6（Green）: ページの描画と書き出しを実装する

### `engine/src/render.rs`（Green 版。テスト部分 `#[cfg(test)] mod tests` 以下は Red 版のまま）

```rust
//! サイトを HTML ファイルとして書き出す（パイプラインの pass3）。
//!
//! - `Renderer`: minijinja のテンプレートを持ち、ページ1枚分の HTML 文字列を作る（I/O なし）
//! - `write_site`: 全ページを描画し、出力先ディレクトリにファイルとして書き出す（I/O あり）
//!
//! 出力先の構成（`public/` の場合）:
//!
//! ```text
//! public/
//! ├── .my-note-build     … このエンジンが作ったディレクトリだという印
//! ├── index.html         … ノート一覧（更新日の新しい順）
//! ├── tags.html          … タグ一覧（タグ名順）
//! ├── <slug>.html        … ノート1件
//! ├── style.css          … engine/static/ からコピー
//! └── tags/<tag>.html    … タグ1つ分のノート一覧
//! ```
//!
//! 本文中のリンクは相対パス（`slug.html`・`tags/<tag>.html`）なので、
//! ノートは `public/` 直下、タグページは `tags/` の中（ルートは `../`）に置く。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use minijinja::syntax::SyntaxConfig;
use minijinja::{AutoEscape, Environment, UndefinedBehavior, Value, context};

use crate::error::RenderError;
use crate::site::{Page, Site};

/// `Renderer::from_dir` が読み込むテンプレート。どれか1つでも欠けていればエラーにする。
pub const TEMPLATE_NAMES: [&str; 5] = [
    "base.html.jinja",
    "note.html.jinja",
    "index.html.jinja",
    "tag.html.jinja",
    "tags.html.jinja",
];

/// エンジンが作るページと衝突するため、ノートの slug に使えない名前。
const RESERVED_SLUGS: [&str; 2] = ["index", "tags"];

/// 出力先がこのエンジンの作ったディレクトリだと示す印のファイル名。
/// これがあるディレクトリだけを、ビルドの前に丸ごと消してよいものとみなす。
const MARKER: &str = ".my-note-build";

/// ページ1枚分の HTML を作る。テンプレートは作るときに全部読み込み、構文を検査しておく。
pub struct Renderer {
    env: Environment<'static>,
}

/// `write_site` が書き出したものの件数（CLI の表示用）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuildSummary {
    /// 書き出したノートのページ数。
    pub notes: usize,
    /// 書き出したタグページの数。
    pub tags: usize,
}

impl Renderer {
    /// ディレクトリから `TEMPLATE_NAMES` のテンプレートを読み込む。
    pub fn from_dir(dir: &Path) -> Result<Renderer, RenderError> {
        let mut sources = Vec::new();
        for name in TEMPLATE_NAMES {
            let path = dir.join(name);
            let source = fs::read_to_string(&path)
                .map_err(|source| RenderError::TemplateIo { path, source })?;
            sources.push((name.to_string(), source));
        }
        Renderer::from_sources(sources)
    }

    /// (テンプレート名, 中身) の組からテンプレートを作る（I/O なし）。
    ///
    /// テストでは、必要なテンプレートだけを小さな文字列で渡す。
    pub fn from_sources(
        sources: impl IntoIterator<Item = (String, String)>,
    ) -> Result<Renderer, RenderError> {
        let mut env = Environment::new();
        // テンプレート名の拡張子（.jinja）によらず、すべて HTML としてエスケープする。
        env.set_auto_escape_callback(|_| AutoEscape::Html);
        // 未定義の変数を使ったらエラーにする（既定では空文字になり、綴りの誤りに気づけない）。
        env.set_undefined_behavior(UndefinedBehavior::Strict);
        // `{% ... %}` だけの行が空行として残らないようにする（出力される HTML を読みやすくするため）。
        // trim_blocks: タグ直後の改行を消す / lstrip_blocks: タグの前の行頭の空白を消す。
        // テンプレートを追加する前に設定する（追加済みのテンプレートには効かない）。
        let syntax = SyntaxConfig::builder()
            .trim_blocks(true)
            .lstrip_blocks(true)
            .build()
            .map_err(|source| RenderError::Template {
                name: "（構文の設定）".to_string(),
                source,
            })?;
        env.set_syntax(syntax);

        for (name, source) in sources {
            // 構文エラーはここで見つかる（描画するまで待たない）。
            env.add_template_owned(name.clone(), source)
                .map_err(|source| RenderError::Template { name, source })?;
        }
        Ok(Renderer { env })
    }

    /// ノート1件のページ（`<slug>.html`）。
    pub fn note(&self, site: &Site, page: &Page) -> Result<String, RenderError> {
        // バックリンクは slug 順。site に存在するノートから集めたものなので必ず引ける。
        let backlinks: Vec<Value> = site
            .backlinks_of(&page.note.slug)
            .iter()
            .filter_map(|slug| site.page(slug))
            .map(note_link)
            .collect();

        self.render(
            "note.html.jinja",
            context! {
                root => root(""),
                title => page.note.title.clone(),
                created => page.note.created.clone(),
                updated => page.note.updated.clone(),
                // 本文は自前の変換層が作った HTML なので、エスケープしない（safe にする）。
                body => Value::from_safe_string(page.rendered.html.clone()),
                backlinks => backlinks,
            },
        )
    }

    /// ノート一覧のページ（`index.html`）。更新日の新しい順。
    pub fn index(&self, site: &Site) -> Result<String, RenderError> {
        let notes: Vec<Value> = recent_pages(site).into_iter().map(note_link).collect();

        self.render(
            "index.html.jinja",
            context! {
                root => root(""),
                notes => notes,
            },
        )
    }

    /// タグ1つ分のページ（`tags/<tag>.html`）。ノートは slug 順。
    pub fn tag(&self, site: &Site, name: &str) -> Result<String, RenderError> {
        let notes: Vec<Value> = site
            .tags
            .get(name)
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .filter_map(|slug| site.page(slug))
            .map(note_link)
            .collect();

        self.render(
            "tag.html.jinja",
            context! {
                // tags/ の中に置くので、ルートへは1つ上がる。
                root => root("../"),
                name => name,
                notes => notes,
            },
        )
    }

    /// タグ一覧のページ（`tags.html`）。タグ名順。
    pub fn tags(&self, site: &Site) -> Result<String, RenderError> {
        let tags: Vec<Value> = site
            .tags
            .iter()
            .map(|(name, slugs)| {
                context! {
                    name => name.clone(),
                    count => slugs.len(),
                }
            })
            .collect();

        self.render(
            "tags.html.jinja",
            context! {
                root => root(""),
                tags => tags,
            },
        )
    }

    /// 名前でテンプレートを引いて描画する。どちらの失敗も `RenderError::Template` にする。
    fn render(&self, name: &str, ctx: Value) -> Result<String, RenderError> {
        self.env
            .get_template(name)
            .and_then(|template| template.render(ctx))
            .map_err(|source| RenderError::Template {
                name: name.to_string(),
                source,
            })
    }
}

/// サイト全体を `out` に書き出す。
///
/// 1. slug がエンジンのページと衝突しないか確かめる（何も消さないうちに）
/// 2. 出力先を作り直す（前回のビルドの残りを消す）
/// 3. ノート・一覧・タグページを書き、`static_dir` のファイルをコピーする
pub fn write_site(
    site: &Site,
    renderer: &Renderer,
    static_dir: &Path,
    out: &Path,
) -> Result<BuildSummary, RenderError> {
    check_reserved_slugs(site)?;
    prepare_out_dir(out)?;

    for page in &site.pages {
        let html = renderer.note(site, page)?;
        write_file(&out.join(format!("{}.html", page.note.slug)), &html)?;
    }
    write_file(&out.join("index.html"), &renderer.index(site)?)?;
    write_file(&out.join("tags.html"), &renderer.tags(site)?)?;

    let tags_dir = out.join("tags");
    fs::create_dir_all(&tags_dir).map_err(io_error(&tags_dir))?;
    for name in site.tags.keys() {
        write_file(
            &tags_dir.join(format!("{name}.html")),
            &renderer.tag(site, name)?,
        )?;
    }

    copy_static(static_dir, out)?;

    Ok(BuildSummary {
        notes: site.pages.len(),
        tags: site.tags.len(),
    })
}

/// テンプレートに渡す「ルートへの相対パス」（`""` か `"../"`）。
///
/// minijinja の HTML エスケープは `/` も `&#x2f;` にするので、safe にして渡す。
/// 中身はこのファイルの中の定数だけなので、エスケープしなくても安全。
fn root(path: &'static str) -> Value {
    Value::from_safe_string(path.to_string())
}

/// ノートへのリンクに使う情報（一覧・バックリンク・タグページで共通）。
fn note_link(page: &Page) -> Value {
    context! {
        slug => page.note.slug.clone(),
        title => page.note.title.clone(),
        updated => page.note.updated.clone(),
    }
}

/// 更新日の新しい順に並べたページ。更新日のないノートは最後。同じ日なら slug 順。
fn recent_pages(site: &Site) -> Vec<&Page> {
    let mut pages: Vec<&Page> = site.pages.iter().collect();
    // Option の順序は None < Some なので、b と a を逆に比べると「新しい順・None は最後」になる。
    // sort_by は安定ソートなので、同じ日のノートは元の slug 順のまま残る。
    pages.sort_by(|a, b| b.note.updated.cmp(&a.note.updated));
    pages
}

/// slug がエンジンのページ名（`RESERVED_SLUGS`）と同じノートがあればエラーにする。
fn check_reserved_slugs(site: &Site) -> Result<(), RenderError> {
    match site
        .pages
        .iter()
        .find(|page| RESERVED_SLUGS.contains(&page.note.slug.as_str()))
    {
        Some(page) => Err(RenderError::ReservedSlug {
            slug: page.note.slug.clone(),
        }),
        None => Ok(()),
    }
}

/// 出力先を空の状態にし、印のファイルを置く。
///
/// - 存在しない → 作る
/// - 空、または印（`.my-note-build`）がある → 丸ごと消して作り直す
/// - それ以外 → 消してよいか分からないので `UnsafeOutDir`
fn prepare_out_dir(out: &Path) -> Result<(), RenderError> {
    match fs::read_dir(out) {
        Ok(mut entries) => {
            let is_empty = entries.next().is_none();
            if !is_empty && !out.join(MARKER).is_file() {
                return Err(RenderError::UnsafeOutDir {
                    path: out.to_path_buf(),
                });
            }
            fs::remove_dir_all(out).map_err(io_error(out))?;
        }
        // 存在しないのは初回のビルド。作るだけでよい。
        Err(err) if err.kind() == io::ErrorKind::NotFound => {}
        Err(err) => return Err(io_error(out)(err)),
    }

    fs::create_dir_all(out).map_err(io_error(out))?;
    write_file(
        &out.join(MARKER),
        "my-note-engine の出力先です。ビルドのたびに丸ごと作り直されます。\n",
    )
}

/// `static_dir` 直下のファイルを `out` 直下にコピーする（サブディレクトリは対象外）。
fn copy_static(static_dir: &Path, out: &Path) -> Result<(), RenderError> {
    for entry in fs::read_dir(static_dir).map_err(io_error(static_dir))? {
        let path = entry.map_err(io_error(static_dir))?.path();
        if let (true, Some(name)) = (path.is_file(), path.file_name()) {
            let dest = out.join(name);
            fs::copy(&path, &dest).map_err(io_error(&dest))?;
        }
    }
    Ok(())
}

/// ファイルを書く。失敗したらどのパスか付きのエラーにする。
fn write_file(path: &Path, contents: &str) -> Result<(), RenderError> {
    fs::write(path, contents).map_err(io_error(path))
}

/// io::Error を、パス付きの `RenderError::Io` に変える関数を返す（`map_err` に渡す用）。
fn io_error(path: &Path) -> impl FnOnce(io::Error) -> RenderError {
    let path: PathBuf = path.to_path_buf();
    move |source| RenderError::Io { path, source }
}
```

#### 解説（Red 版からの変更点）

**use 文**

- `std::io`: `io::Error`・`io::ErrorKind::NotFound` を使う。
- `PathBuf`: `io_error` がパスを所有して持ち運ぶため。
- `Value`・`context`: テンプレートに渡す値を作る。`context! { key => 値, ... }` は、キーと値の組から minijinja の `Value`（マップ）を作るマクロ。値は `Value::from` で変換される（`String`・`Option<String>`・`usize`・`Vec<Value>` はそのまま渡せる）。

**定数**

- `RESERVED_SLUGS`: `index.html`・`tags.html` と衝突する slug。
- `MARKER`: 出力先の印のファイル名。`.` で始めて、`ls` で目立たないようにする。

**`Renderer::note`**

- `site.backlinks_of(slug)` は slug の一覧なので、`site.page(slug)` でページを引き、`note_link` でテンプレート用の値にする。
- `filter_map`: `page` は `Option` を返す。バックリンクは存在するノートから集めたので必ず `Some` だが、`unwrap` せずに「無ければ飛ばす」にしておく（panic しない）。
- `body => Value::from_safe_string(...)`: 本文は自前の変換層（step2〜4）が作った HTML。safe にした値はテンプレートでエスケープされない。
- `title`・`created` などは `clone()` する。`context!` は値を所有する `Value` を作るため。ノート1件あたり数個の文字列なので、コストは問題にならない。

**`Renderer::index`**

- `recent_pages(site)` で並べ替えた順に `note_link` にする。

**`Renderer::tag`**

- `site.tags.get(name)` は `Option<&Vec<String>>`。`map_or(&[][..], Vec::as_slice)` で「無ければ空のスライス」にする（step5 の `backlinks_of` と同じ書き方）。`&[][..]` は「空の配列のスライス」。
- `root => root("../")`: タグページは `tags/` の中なので、ルートへは1つ上がる。

**`Renderer::tags`**

- `site.tags` は `BTreeMap` なので、`iter()` はタグ名順（step5 で `BTreeMap` にした理由）。
- `count => slugs.len()`: そのタグを持つノートの数。

**`Renderer::render`（private）**

- `get_template(name)` も `render(ctx)` も `Result<_, minijinja::Error>` を返すので、`and_then` でつないで1回の `map_err` で `RenderError::Template` にする。

**`write_site`**

1. `check_reserved_slugs` を**最初に**呼ぶ。出力先を消す前に止めたいので、順番に意味がある。
2. `prepare_out_dir`: 出力先を空にして印を置く。
3. ノートごとに `<slug>.html`、続けて `index.html`・`tags.html`。
4. `tags/` を作り、タグごとに `tags/<tag>.html`。
5. `copy_static`: CSS をコピー。
- どこかで失敗したら `?` でそこで止まる（書きかけの `public/` が残るが、次のビルドで印があるので作り直せる）。

**`root`**

- minijinja は `/` もエスケープするので、`"../"` が `..&#x2f;` になる。中身はこのファイルに書いた定数（`""` か `"../"`）だけなので、safe にしても安全。
- 引数を `&'static str` にしたのは、「定数しか渡せない」ことを型で示すため（ノートの中身のような実行時の文字列を誤って渡せない）。

**`note_link`**

- 一覧・バックリンク・タグページで共通の「ノートへのリンク」の情報（`slug`・`title`・`updated`）。テンプレートでは `n.slug`・`n.title` のように取り出す。

**`recent_pages`**

- `b.note.updated.cmp(&a.note.updated)`: `a` と `b` を**逆に**比べると降順（新しい順）になる。
- `Option` の大小は `None < Some(_)` なので、降順にすると `None`（日付なし）が最後に来る。
- `"2026-03-01" > "2026-01-01"` のように、`YYYY-MM-DD`（ゼロ埋め）の文字列は辞書順 = 日付順。step1 で日付の形式を検査しているので、文字列のまま比べてよい。
- `sort_by` は**安定ソート**（同じ値の要素の順序を変えない）。`site.pages` は slug 順なので、同じ日のノートは slug 順のまま残る。

**`check_reserved_slugs`**

- `RESERVED_SLUGS.contains(&slug)`: 配列に含まれるか。`contains` は `&T` を取るので、`&page.note.slug.as_str()` と `&` を付ける。

**`prepare_out_dir`**

- `fs::read_dir(out)` の結果で3通りに分ける:
  - `Ok`（ディレクトリがある）: `entries.next().is_none()` なら空。空でなく印もなければ `UnsafeOutDir` で止める。それ以外は `remove_dir_all` で丸ごと消す。
  - `Err` で `NotFound`: 初回。何もしない。
  - それ以外の `Err`（権限がない、ファイルだった等）: `Io` エラー。
- `match` のガード `Err(err) if err.kind() == io::ErrorKind::NotFound`: パターンに条件を付けられる。
- 最後に `create_dir_all` で作り直し、印のファイルを書く。印の中身は人間向けの説明。

**`copy_static`**

- `if let (true, Some(name)) = (path.is_file(), path.file_name())`: 「ファイルであり、かつファイル名が取れる」をタプルのパターン1つで書く。サブディレクトリは対象外（今は不要）。

**`io_error`**

- 戻り値の `impl FnOnce(io::Error) -> RenderError` は「io::Error を受け取って RenderError を返す関数」。`map_err(io_error(path))` と書けるので、`map_err(|source| RenderError::Io { path: path.to_path_buf(), source })` を何度も書かずに済む。
- `move`: クロージャが `path`（`PathBuf`）を所有して持ち出す。`FnOnce` なのは、`path` を `RenderError` の中に移すので1回しか呼べないから。

### 実行（Green の確認）

```sh
cargo test
# lib:          test result: ok. 101 passed; 0 failed; ...
# build_html:   test result: ok. 6 passed; 0 failed; ...
# build_site / load_notes / render_markdown も全件成功
```

---

## 手順7: main.rs に build サブコマンドを追加する

### `engine/src/main.rs`（全体を書き換え）

```rust
//! my-note エンジンの CLI。
//!
//! step6 時点の使い方（engine/ で実行する）:
//! - `cargo run -- build [<dir>] [<out>]`        … 全ノートを HTML にして `<out>` に書き出す
//!   （省略時は `../notes/src` → `../public`。テンプレートと CSS は engine/templates/・engine/static/）
//! - `cargo run` / `cargo run -- <dir>`         … ノート一覧と、タグの種類数を表示
//! - `cargo run -- <dir> <slug>`                … そのノートの本文を HTML にして表示し、
//!   続けてバックリンク（🔗 リンクされているノート）とタグを表示
//!
//! どの場合も、存在しないノートへの `[[...]]` があれば全ノート分を標準エラー出力に警告する。
//! serve サブコマンドは step7 で追加する。

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use my_note_engine::note::load_notes;
use my_note_engine::render::{Renderer, write_site};
use my_note_engine::site::{Page, Site};

/// ノートのディレクトリの既定値（engine/ から見たパス）。
const DEFAULT_NOTES_DIR: &str = "../notes/src";
/// 出力先の既定値（engine/ から見たパス。.gitignore 済み）。
const DEFAULT_OUT_DIR: &str = "../public";

fn main() -> ExitCode {
    // 先頭（プログラム名）を飛ばして、引数を集める。
    let args: Vec<String> = std::env::args().skip(1).collect();

    // 第1引数が build ならサブコマンド。それ以外は step5 までと同じ「確認用の表示」。
    match args.first().map(String::as_str) {
        Some("build") => run_build(&args[1..]),
        _ => run_show(&args),
    }
}

/// `build [<dir>] [<out>]`: 全ノートを HTML ファイルとして書き出す。
fn run_build(args: &[String]) -> ExitCode {
    let dir = PathBuf::from(args.first().map_or(DEFAULT_NOTES_DIR, String::as_str));
    let out = PathBuf::from(args.get(1).map_or(DEFAULT_OUT_DIR, String::as_str));

    // テンプレートと CSS はエンジンの一部なので、実行した場所によらず engine/ を基準にする。
    // CARGO_MANIFEST_DIR はコンパイル時に埋め込まれる engine/ の絶対パス。
    // 埋め込むのは「場所」だけで、中身は実行のたびに読むので、デザインの変更に再コンパイルは要らない。
    let engine_dir = Path::new(env!("CARGO_MANIFEST_DIR"));

    let Some(site) = load_site(&dir) else {
        return ExitCode::FAILURE;
    };

    let result = Renderer::from_dir(&engine_dir.join("templates"))
        .and_then(|renderer| write_site(&site, &renderer, &engine_dir.join("static"), &out));

    match result {
        Ok(summary) => {
            println!(
                "{} に {} 件のノート・{} 件のタグページを書き出しました\n  確認: open {}",
                out.display(),
                summary.notes,
                summary.tags,
                out.join("index.html").display()
            );
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("エラー: {err}");
            ExitCode::FAILURE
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

#### 解説（step5 からの変更点）

- **引数を `Vec<String>` に集める**: 第1引数が `build` かどうかで分岐し、残り（`&args[1..]`）をサブコマンドに渡すため。step5 までは `args.next()` で1つずつ取り出していた。
- **`match args.first().map(String::as_str)`**: `Option<&String>` を `Option<&str>` にして、`Some("build")` と文字列リテラルで比べられるようにする。
- **`run_show`**: step5 までの `main` の中身そのもの（表示する内容は変えていない）。
- **`load_site`**: 「読み込む → `Site::build` → 存在しないリンクの警告」は `build` と表示の両方で同じなので、関数にまとめた。失敗したらエラーを表示して `None` を返し、呼び出し側は `let Some(site) = … else { return ExitCode::FAILURE; };`（let-else）で抜ける。
- **`DEFAULT_NOTES_DIR`・`DEFAULT_OUT_DIR`**: 既定のパスを定数にした。どちらも engine/ から見た相対パス（step5 までと同じく `cargo run` は engine/ で実行する前提）。`../public` はリポジトリ直下の `public/`（`.gitignore` 済み）。
- **`env!("CARGO_MANIFEST_DIR")`**: コンパイル時に埋め込まれる engine/ の絶対パス。テンプレートと CSS は**エンジンの一部**なので、ノートや出力先と違い、実行した場所によらずここを見る。
- **`Renderer::from_dir(...).and_then(|renderer| write_site(...))`**: どちらも `Result<_, RenderError>` を返すので、`and_then` でつなぎ、エラーの表示を1か所にまとめる。
- **存在しないリンクがあっても build は止めない**: 警告だけ出してページは書く（step3 からの方針）。リンクは `<span class="wikilink-broken">` になり、CSS で赤い点線で表示される。
- `build` という名前のディレクトリを第1引数に渡すとサブコマンドと解釈されるが、ノートのディレクトリは `notes/src` なので実害はない。

---

## 手順8: 実ノートで確認する

```sh
cargo run -- build
# ../public に 32 件のノート・40 件のタグページを書き出しました
#   確認: open ../public/index.html
#   （存在しないリンクがなければ、警告は出ない）

open ../public/index.html
```

確かめること:

| 見る場所 | 期待すること |
|---|---|
| `index.html` | 32 件。更新日の新しい順 |
| 任意のノート | 日付がタイトルの上に出る。`<h1>` が1つだけ（二重表示にならない） |
| `rust-btreemap.html` | 本文中の [[b-tree]] のリンクで B木 に飛べる。末尾の「🔗 リンクされているノート」に B木 |
| 本文末尾の `#rust` | `tags/rust.html` に飛び、11 件並ぶ。各リンクでノートに戻れる |
| `tags.html` | 40 種類。日本語のタグ（`#データ構造`）も開ける |
| ダークモード | macOS の外観を「ダーク」にすると暗い配色になる |

出力の中身（抜粋）:

```sh
ls ../public | head -3
# anthropic-terraform-provider.html
# b-tree.html
# blacksmith.html
ls -a ../public | grep my-note
# .my-note-build
```

もう一度 `cargo run -- build` しても、印があるのでエラーにならずに作り直される。

（任意）安全装置を試す: 空でない別のディレクトリを出力先にすると止まる。

```sh
mkdir -p /tmp/my-note-guard && touch /tmp/my-note-guard/keep.txt
cargo run -- build ../notes/src /tmp/my-note-guard
# エラー: 出力先を作り直せません: /tmp/my-note-guard
#   原因: 空ではなく、前回のビルドで作った印（.my-note-build）もありません。...
ls /tmp/my-note-guard    # keep.txt が残っている
rm -r /tmp/my-note-guard
```

---

## 手順9: clippy / fmt / コミット / PR

```sh
cargo fmt --check
cargo clippy --all-targets    # warning が 0 件であること
cargo test

cd ..
git add engine/Cargo.toml engine/Cargo.lock engine/src engine/templates engine/static engine/tests describe/step6-render.md
git status -sb    # public/ が含まれていないこと（.gitignore 済み）
git commit -m "engine: step6 minijinja テンプレートで HTML を書き出す build サブコマンドを追加"
git push -u origin engine/step6-render
gh pr create --base master
```

---

## この step で決めなかったこと（後の step へ）

| 論点 | 今の扱い | どこで扱うか |
|---|---|---|
| 日本語タグの URL | ファイル名・href とも生のまま。`file://` ではブラウザが扱える | step7（serve でパーセントデコードする） |
| テンプレート・CSS の変更の即時反映 | `cargo run -- build` をやり直す | step7（serve の自動再ビルド） |
| mermaid・KaTeX の描画 | 本文に `<pre><code class="language-mermaid">`・数式の文字列がそのまま出る | step8（`static/` に JS を置くか CDN を読むかもそこで決める） |
| URL 自動リンク | 本文中の生の URL はリンクにならない | step8 |
| X のステータス URL の埋め込み | 未対応 | 未定 |
| 部分的な再ビルド（変わったノートだけ書く） | 毎回すべて作り直す（32 件なら一瞬） | ノートが増えて遅くなったら |
| ノートの `<meta name="description">`・OGP | 出さない | 公開を考えるときに |
| `static/` のサブディレクトリ | コピーしない | step8 で必要になったら |

## 次の step

step7: `serve`（`server.rs`）。std の `TcpListener` で `public/` を配信し、`notes/src/`・`templates/`・`static/` の変更を検知して再ビルドする。
