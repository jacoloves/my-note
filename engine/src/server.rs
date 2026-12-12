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
pub fn reason_phrase(status: u16) -> &'static str {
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
