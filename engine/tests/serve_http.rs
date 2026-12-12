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
