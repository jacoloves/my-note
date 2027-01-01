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

use std::path::{Path, PathBuf};
use std::{fs, io};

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
        // バックリンクは slug 順。site に存在するノートから集めたものなので必ず引ける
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
                // 数式・図があるページだけ、KaTeX・mermaid.js を読み込むのに使う（step8）。
                has_math => page.rendered.has_math,
                has_mermaid => page.rendered.has_mermaid,
                // X の投稿の埋め込みがあるページだけ、widgets.js を読み込むのに使う（step10）。
                has_x_post => page.rendered.has_x_post,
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

    /// 数式・mermaid の有無を渡す（テンプレートで KaTeX・mermaid.js を読み込むかを決める）
    #[test]
    fn note_passes_math_and_mermaid_flags() {
        let site = Site::build(vec![
            note("m", "数式", None, "\\(x\\)"),
            note("d", "図", None, "```mermaid\ngraph TD\n```"),
            note("p", "本文だけ", None, "本文"),
        ]);
        let r = renderer(
            "note.html.jinja",
            "{% if has_math %}math{% endif %}|{% if has_mermaid %}mermaid{% endif %}",
        );
        let flags = |slug: &str| r.note(&site, site.page(slug).unwrap()).unwrap();

        assert_eq!(flags("m"), "math|");
        assert_eq!(flags("d"), "|mermaid");
        assert_eq!(flags("p"), "|");
    }

    /// X の投稿の埋め込みがあるかを、テンプレートに has_x_post で渡す
    #[test]
    fn note_passees_x_post_flag() {
        let site = Site::build(vec![
            note("x", "投稿", None, "https://x.com/jack/status/20"),
            note("p", "本文だけ", None, "本文"),
        ]);
        let r = renderer("note.html.jinja", "{% if has_x_post %}x{% endif %}");
        let flag = |slug: &str| r.note(&site, site.page(slug).unwrap()).unwrap();

        assert_eq!(flag("x"), "x");
        assert_eq!(flag("p"), "");
    }
}
