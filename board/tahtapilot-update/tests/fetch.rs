//! The program that downloads, as the updater starts it.

use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::process::{Command, Output, Stdio};
use std::thread;

fn fetch(url: &str, offset: u64) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_tahtapilot-update"))
        .arg("--fetch")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start");
    let asked = format!(r#"{{"url":"{url}","offset":{offset},"want":9,"millis":20000}}"#);
    let mut stdin = child.stdin.take().expect("stdin");
    stdin.write_all(asked.as_bytes()).expect("ask");
    drop(stdin);
    child.wait_with_output().expect("answer")
}

#[test]
fn brings_the_rest_of_a_file() {
    let server = TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}/a.deb", server.local_addr().expect("address"));
    let asked = thread::spawn(move || {
        let (mut stream, _) = server.accept().expect("accept");
        let mut request = Vec::new();
        while !request.ends_with(b"\r\n\r\n") {
            let mut byte = [0];
            stream.read_exact(&mut byte).expect("request");
            request.push(byte[0]);
        }
        let answer = "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 4-8/9\r\n\
                      Content-Length: 5\r\nConnection: close\r\n\r\n56789";
        stream.write_all(answer.as_bytes()).expect("send");
        String::from_utf8(request).expect("text")
    });
    let said = fetch(&url, 4);
    let request = asked.join().expect("server").to_lowercase();
    assert!(request.contains("range: bytes=4-\r\n"), "{request}");
    assert!(said.status.success());
    let out = String::from_utf8(said.stdout).expect("text");
    let (head, body) = out.split_once('\n').expect("two parts");
    assert_eq!(head, r#"{"status":206,"content_range":"bytes 4-8/9"}"#);
    assert_eq!(body, "56789");
}

#[test]
fn says_why_nothing_came() {
    // Nobody listens there any more.
    let gone = TcpListener::bind("127.0.0.1:0").expect("bind");
    let at = gone.local_addr().expect("address");
    drop(gone);
    let said = fetch(&format!("http://{at}/a.deb"), 0);
    assert!(!said.status.success());
    assert_eq!(said.stdout, b"");
    let why = String::from_utf8(said.stderr).expect("text");
    assert!(why.contains("tcp connect error"), "{why}");
}
