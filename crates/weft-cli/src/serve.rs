//! `weft serve <file.weft> [--port N]`: a tiny, dependency-free dev server for the web backend.
//! It serves the live HTML build and reloads the browser whenever the `.weft` file changes — edit,
//! save, see it. No external crates: just `std::net`.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::SystemTime;

/// Poll script injected into the page: ask the server for the build version and reload when it bumps.
const RELOAD_JS: &str = "<script>(function(){var v=null;setInterval(function(){fetch('/__weft_version').then(function(r){return r.text()}).then(function(t){if(v===null){v=t}else if(t!==v){location.reload()}}).catch(function(){})},500)})();</script>";

pub fn serve(file: &Path, port: u16, build: &dyn Fn(&Path) -> Result<String, String>) -> ExitCode {
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("error: cannot bind 127.0.0.1:{port}: {e}");
            return ExitCode::FAILURE;
        }
    };
    println!("weft serve: http://127.0.0.1:{port}  (serving {}, live reload on save)", file.display());

    let mut version: u64 = 1;
    let mut last_mtime = mtime(file);
    // Build once up front so the first request is instant and errors show immediately.
    let mut html = match build(file) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("{e}");
            error_page(&e)
        }
    };

    for conn in listener.incoming() {
        let Ok(mut stream) = conn else { continue };
        let path = match request_path(&mut stream) {
            Some(p) => p,
            None => continue,
        };

        // Rebuild when the file changed since the last request, bumping the version so open pages reload.
        let now_mtime = mtime(file);
        if now_mtime != last_mtime {
            last_mtime = now_mtime;
            version += 1;
            html = match build(file) {
                Ok(h) => {
                    println!("weft serve: rebuilt (v{version})");
                    h
                }
                Err(e) => {
                    eprintln!("{e}");
                    error_page(&e)
                }
            };
        }

        match path.as_str() {
            "/__weft_version" => respond(&mut stream, "text/plain", version.to_string().as_bytes()),
            "/" | "/index.html" => {
                let page = inject_reload(&html);
                respond(&mut stream, "text/html; charset=utf-8", page.as_bytes());
            }
            _ => respond_status(&mut stream, "404 Not Found", b"not found"),
        }
    }
    ExitCode::SUCCESS
}

fn inject_reload(html: &str) -> String {
    // Place the poller right before </body> when present, else append.
    match html.rfind("</body>") {
        Some(i) => format!("{}{}{}", &html[..i], RELOAD_JS, &html[i..]),
        None => format!("{html}{RELOAD_JS}"),
    }
}

fn error_page(msg: &str) -> String {
    format!(
        "<!DOCTYPE html><html><body style=\"font-family:monospace;padding:24px;color:#b91c1c;white-space:pre-wrap\"><h3>weft build error</h3>{}</body></html>",
        html_escape(msg)
    )
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn mtime(file: &Path) -> Option<SystemTime> {
    std::fs::metadata(file).and_then(|m| m.modified()).ok()
}

fn request_path(stream: &mut TcpStream) -> Option<String> {
    let mut buf = [0u8; 2048];
    let n = stream.read(&mut buf).ok()?;
    let head = String::from_utf8_lossy(&buf[..n]);
    // First line: `GET /path HTTP/1.1`.
    let line = head.lines().next()?;
    let mut parts = line.split_whitespace();
    let _method = parts.next()?;
    Some(parts.next()?.to_string())
}

fn respond(stream: &mut TcpStream, content_type: &str, body: &[u8]) {
    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn respond_status(stream: &mut TcpStream, status: &str, body: &[u8]) {
    let header = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

/// Resolve a default output path is not needed here; the caller passes the `.weft` file directly.
pub fn default_port() -> u16 {
    8080
}

pub fn parse_port(args: &[String]) -> u16 {
    args.iter()
        .position(|a| a == "--port")
        .and_then(|i| args.get(i + 1))
        .and_then(|p| p.parse().ok())
        .unwrap_or(default_port())
}

// A tiny helper so the module compiles standalone in tests.
#[allow(dead_code)]
fn _unused(_: PathBuf) {}
