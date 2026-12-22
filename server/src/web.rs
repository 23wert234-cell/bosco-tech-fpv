//! Just enough HTTP: the WebSocket upgrade, files from one directory and an
//! answer for everything else.
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Default, Debug)]
pub struct Request {
    pub method: String,
    pub path: String,
    query: String,
    headers: Vec<(String, String)>,
}

impl Request {
    /// `head` ends before the empty line
    pub fn parse(head: &[u8]) -> Option<Request> {
        let mut lines = std::str::from_utf8(head).ok()?.split("\r\n");
        let mut first = lines.next()?.split(' ');
        let (method, path, version) = (first.next()?, first.next()?, first.next()?);
        if first.next().is_some() || !version.starts_with("HTTP/1.") {
            return None;
        }
        let headers = lines.map(|l| l.split_once(':').map(|(k, v)| (k.to_ascii_lowercase(), v.trim().to_string()))).collect::<Option<_>>()?;
        let (path, query) = path.split_once('?').unwrap_or((path, ""));
        Some(Request { method: method.into(), path: path.into(), query: query.into(), headers })
    }

    pub fn header(&self, name: &str) -> &str {
        self.headers.iter().find(|(k, _)| k == name).map_or("", |(_, v)| v)
    }

    pub fn param<T: std::str::FromStr>(&self, name: &str) -> Option<T> {
        self.query.split('&').filter_map(|p| p.split_once('=')).find(|p| p.0 == name)?.1.parse().ok()
    }

    /// `word` is one of the comma separated values, whatever follows a `;`
    pub fn has(&self, name: &str, word: &str) -> bool {
        self.header(name).split(',').any(|v| {
            let mut p = v.split(';').map(str::trim);
            p.next().is_some_and(|v| v.eq_ignore_ascii_case(word)) && !p.any(|q| matches!(q, "q=0" | "q=0.0" | "q=0.00" | "q=0.000"))
        })
    }

    pub fn keep_alive(&self) -> bool {
        !self.has("connection", "close")
    }
}

fn mime(p: &Path) -> &'static str {
    match p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "wasm" => "application/wasm",
        "json" | "map" => "application/json",
        "webmanifest" => "application/manifest+json",
        "txt" | "md" => "text/plain; charset=utf-8",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "wav" => "audio/wav",
        "ogg" => "audio/ogg",
        "mp3" => "audio/mpeg",
        "ttf" => "font/ttf",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}

fn unescape(s: &str) -> Option<String> {
    let mut out = Vec::new();
    let mut b = s.bytes();
    while let Some(c) = b.next() {
        out.push(if c == b'%' {
            let h = [b.next()?, b.next()?];
            if !h.iter().all(u8::is_ascii_hexdigit) {
                return None;
            }
            u8::from_str_radix(std::str::from_utf8(&h).ok()?, 16).ok()?
        } else {
            c
        });
    }
    String::from_utf8(out).ok()
}

/// The file a URL path means, only ever inside `root`.
fn locate(root: &Path, url: &str) -> Option<PathBuf> {
    let url = unescape(url.strip_prefix('/')?)?;
    let mut p = root.to_path_buf();
    for part in url.split('/').filter(|p| !p.is_empty()) {
        // no "..", no hidden files, nothing the system may read as a separator
        if part.starts_with('.') || part.contains(['\\', '\0', ':']) {
            return None;
        }
        p.push(part);
    }
    if p.is_dir() {
        p.push("index.html");
    }
    inside(root, &p)
}

/// A link must not lead outside either.
fn inside(root: &Path, p: &Path) -> Option<PathBuf> {
    let p = p.canonicalize().ok()?;
    (p.is_file() && p.starts_with(root.canonicalize().ok()?)).then_some(p)
}

pub fn reply(s: &mut impl Write, req: &Request, status: &str, extra: &str, body: impl AsRef<[u8]>) -> io::Result<()> {
    let body = body.as_ref();
    let conn = if req.keep_alive() { "keep-alive" } else { "close" };
    let mut head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: {conn}\r\n{extra}\r\n",
        body.len()
    )
    .into_bytes();
    if req.method != "HEAD" {
        head.extend(body);
    }
    s.write_all(&head)
}

/// false: no such file
pub fn send_file(s: &mut impl Write, root: &Path, req: &Request) -> io::Result<bool> {
    let Some(path) = locate(root, &req.path) else { return Ok(false) };
    let mut file = path.clone();
    let mut coding = "";
    for (name, ext) in [("br", "br"), ("gzip", "gz")] {
        if req.has("accept-encoding", name) {
            let mut packed = path.clone().into_os_string();
            packed.push(format!(".{ext}"));
            if let Some(p) = inside(root, Path::new(&packed)) {
                (file, coding) = (p, name);
                break;
            }
        }
    }
    let Ok(mut f) = File::open(&file) else { return Ok(false) };
    let meta = f.metadata()?;
    let age = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
    let tag = format!("\"{:x}-{age:x}{coding}\"", meta.len());
    let conn = if req.keep_alive() { "keep-alive" } else { "close" };
    // no-cache: ask every time, which costs one 304
    let mut head = format!("ETag: {tag}\r\nCache-Control: no-cache\r\nVary: Accept-Encoding\r\nX-Content-Type-Options: nosniff\r\nConnection: {conn}\r\n");
    if req.has("if-none-match", &tag) || req.has("if-none-match", &format!("W/{tag}")) {
        s.write_all(format!("HTTP/1.1 304 Not Modified\r\n{head}\r\n").as_bytes())?;
        return Ok(true);
    }
    if !coding.is_empty() {
        head += &format!("Content-Encoding: {coding}\r\n");
    }
    s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\n{head}\r\n", mime(&path), meta.len()).as_bytes())?;
    if req.method != "HEAD" {
        // exactly the promised length, also if the file changes meanwhile
        let mut left = meta.len();
        let mut buf = vec![0; 65536];
        while left > 0 {
            let n = f.read(&mut buf[..left.min(65536) as usize])?;
            if n == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            s.write_all(&buf[..n])?;
            left -= n as u64;
        }
    }
    Ok(true)
}
