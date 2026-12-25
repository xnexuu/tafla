use std::net::SocketAddrV4;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use tokio::io::{AsyncRead, AsyncReadExt as _};
use tokio_tungstenite::tungstenite::handshake::derive_accept_key;

const MAX_HEAD: usize = 16 * 1024;
const MAX_HEADERS: usize = 64;
const MAX_METHOD: usize = 16;
const HEAD_END: &[u8] = b"\r\n\r\n";
const SOCKET_KEY: usize = 16;
const COVER: &str = "/cover/";

const INDEX: &str = include_str!("page/index.html");
const SCRIPT: &str = include_str!("page/app.js");
const STYLE: &str = include_str!("page/app.css");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Refusal {
    Malformed,
    Forbidden,
    Missing,
    Method,
    Upgrade,
    TooLarge,
    Version,
}

impl Refusal {
    fn status(self) -> &'static str {
        match self {
            Self::Malformed => "400 Bad Request",
            Self::Forbidden => "403 Forbidden",
            Self::Missing => "404 Not Found",
            Self::Method => "405 Method Not Allowed",
            Self::Upgrade => "426 Upgrade Required",
            Self::TooLarge => "431 Request Header Fields Too Large",
            Self::Version => "505 HTTP Version Not Supported",
        }
    }

    fn extra(self) -> &'static str {
        match self {
            Self::Method => "Allow: GET\r\n",
            Self::Upgrade => {
                "Connection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\n"
            }
            _ => "",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum File {
    Index,
    Script,
    Style,
}

impl File {
    fn body(self) -> (&'static str, &'static str) {
        match self {
            Self::Index => ("text/html; charset=utf-8", INDEX),
            Self::Script => ("text/javascript; charset=utf-8", SCRIPT),
            Self::Style => ("text/css; charset=utf-8", STYLE),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Route {
    File(File),
    Icon,
    Cover(String),
    Socket { accept: String },
}

#[derive(Debug)]
pub(super) struct Request {
    method: String,
    target: String,
    headers: Vec<(String, String)>,
}

impl Request {
    pub(super) async fn read(stream: &mut (impl AsyncRead + Unpin)) -> Result<Self, Refusal> {
        let mut head = Vec::new();
        let mut chunk = [0; 1024];
        loop {
            let read = stream
                .read(&mut chunk)
                .await
                .map_err(|_| Refusal::Malformed)?;
            if read == 0 {
                return Err(Refusal::Malformed);
            }
            let from = head.len().saturating_sub(HEAD_END.len());
            head.extend_from_slice(&chunk[..read]);
            let end = head[from..]
                .windows(HEAD_END.len())
                .position(|window| window == HEAD_END)
                .map(|at| from + at);
            match end {
                Some(end) if end > MAX_HEAD => return Err(Refusal::TooLarge),
                Some(end) if end + HEAD_END.len() == head.len() => {
                    return Self::parse(&head[..end]);
                }
                Some(_) => return Err(Refusal::Malformed),
                None if head.len() > MAX_HEAD => return Err(Refusal::TooLarge),
                None => {}
            }
        }
    }

    fn parse(head: &[u8]) -> Result<Self, Refusal> {
        let head = std::str::from_utf8(head).map_err(|_| Refusal::Malformed)?;
        let mut lines = head.split("\r\n");
        let mut opening = lines.next().unwrap_or_default().split(' ');
        let (Some(method), Some(target), Some(version), None) = (
            opening.next(),
            opening.next(),
            opening.next(),
            opening.next(),
        ) else {
            return Err(Refusal::Malformed);
        };
        let named = !method.is_empty()
            && method.len() <= MAX_METHOD
            && method.bytes().all(|byte| byte.is_ascii_uppercase());
        let aimed = target.starts_with('/') && target.bytes().all(|byte| byte.is_ascii_graphic());
        if !named || !aimed {
            return Err(Refusal::Malformed);
        }
        match version {
            "HTTP/1.1" => {}
            _ if version.starts_with("HTTP/") => return Err(Refusal::Version),
            _ => return Err(Refusal::Malformed),
        }

        let mut headers = Vec::new();
        for line in lines {
            if headers.len() == MAX_HEADERS {
                return Err(Refusal::TooLarge);
            }
            let (name, value) = line.split_once(':').ok_or(Refusal::Malformed)?;
            let named = !name.is_empty() && name.bytes().all(is_token);
            let printed = !value
                .chars()
                .any(|letter| letter.is_control() && letter != '\t');
            if !named || !printed {
                return Err(Refusal::Malformed);
            }
            headers.push((name.to_ascii_lowercase(), value.trim().to_owned()));
        }
        let request = Self {
            method: method.to_owned(),
            target: target.to_owned(),
            headers,
        };
        let empty = matches!(request.header("content-length")?, None | Some("0"));
        if !empty || request.header("transfer-encoding")?.is_some() {
            return Err(Refusal::Malformed);
        }
        Ok(request)
    }

    fn header(&self, name: &str) -> Result<Option<&str>, Refusal> {
        let mut found = self
            .headers
            .iter()
            .filter(|(header, _)| header == name)
            .map(|(_, value)| value.as_str());
        match (found.next(), found.next()) {
            (value, None) => Ok(value),
            _ => Err(Refusal::Malformed),
        }
    }

    fn lists(&self, name: &str, wanted: &str) -> bool {
        self.headers
            .iter()
            .filter(|(header, _)| header == name)
            .flat_map(|(_, value)| value.split(','))
            .any(|value| value.trim().eq_ignore_ascii_case(wanted))
    }

    pub(super) fn route(&self, address: SocketAddrV4) -> Result<Route, Refusal> {
        let host = address.to_string();
        if self.header("host")? != Some(host.as_str()) {
            return Err(Refusal::Forbidden);
        }
        if self.method != "GET" {
            return Err(Refusal::Method);
        }
        match self.target.as_str() {
            "/" => Ok(Route::File(File::Index)),
            "/app.js" => Ok(Route::File(File::Script)),
            "/app.css" => Ok(Route::File(File::Style)),
            "/favicon.ico" => Ok(Route::Icon),
            "/ws" => self.upgrade(&host),
            target => match target.strip_prefix(COVER) {
                Some(key) => Ok(Route::Cover(key.to_owned())),
                None => Err(Refusal::Missing),
            },
        }
    }

    fn upgrade(&self, host: &str) -> Result<Route, Refusal> {
        if self.header("origin")? != Some(format!("http://{host}").as_str()) {
            return Err(Refusal::Forbidden);
        }
        let asked = self.lists("upgrade", "websocket")
            && self.lists("connection", "upgrade")
            && self.header("sec-websocket-version")? == Some("13");
        if !asked {
            return Err(Refusal::Upgrade);
        }
        let key = self
            .header("sec-websocket-key")?
            .filter(|key| {
                STANDARD
                    .decode(key)
                    .is_ok_and(|bytes| bytes.len() == SOCKET_KEY)
            })
            .ok_or(Refusal::Malformed)?;
        Ok(Route::Socket {
            accept: derive_accept_key(key.as_bytes()),
        })
    }
}

pub(super) fn refused(refusal: Refusal) -> Vec<u8> {
    format!(
        "HTTP/1.1 {}\r\n{}Content-Length: 0\r\n{}\r\n",
        refusal.status(),
        match refusal {
            Refusal::Upgrade => "",
            _ => "Connection: close\r\n",
        },
        refusal.extra(),
    )
    .into_bytes()
}

pub(super) fn nothing() -> Vec<u8> {
    b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n".to_vec()
}

pub(super) fn file(file: File, address: SocketAddrV4) -> Vec<u8> {
    let (kind, body) = file.body();
    let policy = format!(
        "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; \
         connect-src 'self' ws://{address}; base-uri 'none'; form-action 'none'; \
         frame-ancestors 'none'"
    );
    let mut answer = head(
        kind,
        body.len(),
        "no-store",
        &format!("Content-Security-Policy: {policy}\r\n"),
    );
    answer.extend_from_slice(body.as_bytes());
    answer
}

pub(super) fn picture(kind: &str, length: usize) -> Vec<u8> {
    head(kind, length, "private, max-age=31536000, immutable", "")
}

pub(super) fn switching(accept: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\nUpgrade: websocket\r\n\
         Sec-WebSocket-Accept: {accept}\r\n\r\n"
    )
    .into_bytes()
}

fn head(kind: &str, length: usize, cache: &str, extra: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: {kind}\r\n\
         Content-Length: {length}\r\nCache-Control: {cache}\r\n\
         X-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n\
         Cross-Origin-Resource-Policy: same-origin\r\n{extra}\r\n"
    )
    .into_bytes()
}

fn is_token(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte)
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;

    use super::*;

    const HERE: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::new(192, 168, 1, 20), 24870);
    const UPGRADE: &str = "Host: 192.168.1.20:24870\r\nOrigin: http://192.168.1.20:24870\r\n\
                           Upgrade: websocket\r\nConnection: keep-alive, Upgrade\r\n\
                           Sec-WebSocket-Version: 13\r\n\
                           Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n";

    async fn ask(text: &str) -> Result<Route, Refusal> {
        let mut bytes = text.as_bytes();
        Request::read(&mut bytes).await?.route(HERE)
    }

    async fn get(target: &str) -> Result<Route, Refusal> {
        ask(&format!(
            "GET {target} HTTP/1.1\r\nHost: 192.168.1.20:24870\r\n\r\n"
        ))
        .await
    }

    #[tokio::test]
    async fn only_the_listed_paths_answer() {
        assert_eq!(get("/").await, Ok(Route::File(File::Index)));
        assert_eq!(get("/app.js").await, Ok(Route::File(File::Script)));
        assert_eq!(get("/app.css").await, Ok(Route::File(File::Style)));
        assert_eq!(get("/favicon.ico").await, Ok(Route::Icon));
        assert_eq!(get("/cover/ab").await, Ok(Route::Cover("ab".into())));
        for target in [
            "/index.html",
            "/?a",
            "/app.js/",
            "//",
            "/../app.js",
            "/cover",
        ] {
            assert_eq!(get(target).await, Err(Refusal::Missing), "{target}");
        }
        assert_eq!(
            ask("POST / HTTP/1.1\r\nHost: 192.168.1.20:24870\r\n\r\n").await,
            Err(Refusal::Method)
        );
    }

    #[tokio::test]
    async fn a_name_or_another_address_in_host_is_refused() {
        for host in [
            "evil.example:24870",
            "localhost:24870",
            "192.168.1.20",
            "192.168.1.20:80",
            "192.168.1.21:24870",
            "",
        ] {
            let text = format!("GET / HTTP/1.1\r\nHost: {host}\r\n\r\n");
            assert_eq!(ask(&text).await, Err(Refusal::Forbidden), "{host}");
        }
        assert_eq!(
            ask("GET / HTTP/1.1\r\nAccept: */*\r\n\r\n").await,
            Err(Refusal::Forbidden)
        );
        let twice = "GET / HTTP/1.1\r\nHost: 192.168.1.20:24870\r\nhost: evil.example\r\n\r\n";
        assert_eq!(ask(twice).await, Err(Refusal::Malformed));
    }

    #[tokio::test]
    async fn a_socket_opens_only_for_the_page_served_here() {
        let opened = ask(&format!("GET /ws HTTP/1.1\r\n{UPGRADE}\r\n")).await;
        assert_eq!(
            opened,
            Ok(Route::Socket {
                accept: "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=".into()
            })
        );

        let cases = [
            (
                "http://192.168.1.20:24870",
                "http://evil.example",
                Refusal::Forbidden,
            ),
            ("http://192.168.1.20:24870", "null", Refusal::Forbidden),
            ("Origin: http", "X-Origin: http", Refusal::Forbidden),
            ("Version: 13", "Version: 8", Refusal::Upgrade),
            ("Upgrade: websocket", "Upgrade: h2c", Refusal::Upgrade),
            ("dGhlIHNhbXBsZSBub25jZQ==", "c2hvcnQ=", Refusal::Malformed),
        ];
        for (from, to, refusal) in cases {
            let headers = UPGRADE.replace(from, to);
            let answer = ask(&format!("GET /ws HTTP/1.1\r\n{headers}\r\n")).await;
            assert_eq!(answer, Err(refusal), "{to}");
        }
    }

    #[tokio::test]
    async fn anything_but_a_plain_bodiless_request_is_malformed() {
        let host = "Host: 192.168.1.20:24870\r\n";
        for text in [
            format!("GET  / HTTP/1.1\r\n{host}\r\n"),
            format!("get / HTTP/1.1\r\n{host}\r\n"),
            format!("GET http://192.168.1.20:24870/ HTTP/1.1\r\n{host}\r\n"),
            format!("GET / HTTP/1.1\n{host}\r\n"),
            format!("GET / HTTP/1.1\r\n{host} folded\r\n\r\n"),
            format!("GET / HTTP/1.1\r\n{host}Bad Name: a\r\n\r\n"),
            format!("GET / HTTP/1.1\r\n{host}A: b\0c\r\n\r\n"),
            format!("GET / HTTP/1.1\r\n{host}Content-Length: 3\r\n\r\n"),
            format!("GET / HTTP/1.1\r\n{host}Transfer-Encoding: chunked\r\n\r\n"),
            format!("GET / HTTP/1.1\r\n{host}\r\nGET /ws HTTP/1.1\r\n"),
            "GET / HTTP/1.1\r\nHost".to_owned(),
            String::new(),
        ] {
            assert_eq!(ask(&text).await, Err(Refusal::Malformed), "{text:?}");
        }
        assert_eq!(
            ask(&format!("GET / HTTP/2.0\r\n{host}\r\n")).await,
            Err(Refusal::Version)
        );
    }

    #[tokio::test]
    async fn a_head_past_the_limits_is_refused_before_it_is_whole() {
        let endless = tokio::io::repeat(b'a');
        assert_eq!(
            Request::read(&mut tokio::io::BufReader::new(endless))
                .await
                .err(),
            Some(Refusal::TooLarge)
        );
        let many = "A: b\r\n".repeat(MAX_HEADERS + 1);
        assert_eq!(
            ask(&format!("GET / HTTP/1.1\r\n{many}\r\n")).await,
            Err(Refusal::TooLarge)
        );
    }
}
