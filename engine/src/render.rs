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
use std::path::{Path, PathBuf};

use minijinja::syntax::SyntaxConfig;
use minijinja::{AutoEscape, Environment, UndefinedBehavior, Value, context};

use crate::error::RenderError;
use crate::site::{Page, Site};

/// `Renderer::from_dir` が読み込むテンプレート。どれか1つでも欠けていればエラーにする。
pub const TEMPLATE_NAMES: [&str; 5] = [
    "base.html.jinja",
    "note.html,jinja",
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
            "tag.html.jinja",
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
