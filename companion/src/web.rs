//! Die Web-App: Die Companion liefert die iPad-Oberfläche selbst als Webseite aus.
//! Auf dem iPad reicht dann Safari – http://<PC-IP>:39871/?code=123456 öffnen.
//!
//! Derselbe Port bedient normale Seitenaufrufe (hier) und die WebSocket-Verbindung (main.rs).

use include_dir::{include_dir, Dir};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// Eingebettet beim Bauen (siehe build.rs): app/dist oder eine Hinweisseite.
static WEB: Dir<'_> = include_dir!("$PADDECK_WEB_DIR");

/// Was in der Anfrage steht, die uns interessiert.
pub struct Request {
    pub method: String,
    pub path: String,
    pub websocket: bool,
    /// Host-Kopfzeile (klein geschrieben, ohne Port)
    pub host: String,
    /// Länge des Kopfs in Bytes (bis einschließlich der Leerzeile)
    pub head_len: usize,
}

/// Liest den HTTP-Kopf aus `bytes`, falls er schon vollständig ist.
pub fn parse_head(bytes: &[u8]) -> Option<Request> {
    let end = bytes.windows(4).position(|w| w == b"\r\n\r\n")? + 4;
    let head = String::from_utf8_lossy(&bytes[..end]);
    let mut lines = head.lines();
    let mut first = lines.next()?.split_whitespace();
    let method = first.next()?.to_string();
    let path = first.next()?.to_string();
    let mut websocket = false;
    let mut host = String::new();
    for l in lines {
        let l = l.to_ascii_lowercase();
        if l.starts_with("upgrade:") && l.contains("websocket") {
            websocket = true;
        } else if let Some(h) = l.strip_prefix("host:") {
            let h = h.trim();
            // "[::1]:39871" -> "[::1]", "localhost:39871" -> "localhost"
            host = match h.rfind(':') {
                Some(i) if !h[i..].contains(']') => h[..i].to_string(),
                _ => h.to_string(),
            };
        }
    }
    Some(Request {
        method,
        path,
        websocket,
        host,
        head_len: end,
    })
}

impl Request {
    /// Nur vom PC selbst (localhost) – schützt auch gegen DNS-Rebinding fremder Webseiten.
    pub fn is_local(&self, peer: std::net::IpAddr) -> bool {
        peer.is_loopback() && matches!(self.host.as_str(), "localhost" | "127.0.0.1" | "[::1]")
    }
}

/// Antwort mit selbst erzeugtem Inhalt (z. B. /local/info.json).
pub async fn respond(
    mut stream: TcpStream,
    req: &Request,
    status: &str,
    ctype: &str,
    body: &[u8],
) -> std::io::Result<()> {
    let mut head = vec![0u8; req.head_len];
    stream.read_exact(&mut head).await?;
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\
         X-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes()).await?;
    if req.method != "HEAD" {
        stream.write_all(body).await?;
    }
    stream.shutdown().await
}

fn content_type(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "application/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json; charset=utf-8",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "ttf" => "font/ttf",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "webmanifest" => "application/manifest+json",
        _ => "application/octet-stream",
    }
}

/// Datei für einen Pfad: exakt, sonst index.html (die App kümmert sich selbst um "Seiten").
pub fn lookup(path: &str) -> Option<(&'static [u8], &'static str, bool)> {
    let path = path.split(['?', '#']).next().unwrap_or("/");
    let rel = path.trim_start_matches('/');
    // Kein Ausbrechen aus dem eingebetteten Ordner
    if rel.split('/').any(|seg| seg == "..") {
        return None;
    }
    let rel = if rel.is_empty() { "index.html" } else { rel };
    if let Some(f) = WEB.get_file(rel) {
        // Dateien mit Hash im Namen ändern sich nie -> lange cachen
        let immutable = rel.starts_with("_expo/static/");
        return Some((f.contents(), content_type(rel), immutable));
    }
    let last = rel.rsplit('/').next().unwrap_or("");
    if !last.contains('.') {
        return WEB
            .get_file("index.html")
            .map(|f| (f.contents(), content_type("index.html"), false));
    }
    None
}

/// Beantwortet eine normale Seitenanfrage und schließt die Verbindung.
pub async fn serve(mut stream: TcpStream, req: Request) -> std::io::Result<()> {
    // Den (schon gelesenen) Kopf aus dem Puffer nehmen
    let mut head = vec![0u8; req.head_len];
    stream.read_exact(&mut head).await?;

    let (status, body, ctype, cache): (&str, &[u8], &str, &str) = match req.method.as_str() {
        "GET" | "HEAD" => match lookup(&req.path) {
            Some((body, ctype, true)) => {
                ("200 OK", body, ctype, "public, max-age=31536000, immutable")
            }
            Some((body, ctype, false)) => ("200 OK", body, ctype, "no-cache"),
            None => (
                "404 Not Found",
                b"Nicht gefunden",
                "text/plain; charset=utf-8",
                "no-cache",
            ),
        },
        _ => ("405 Method Not Allowed", b"", "text/plain", "no-cache"),
    };

    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: {cache}\r\n\
         X-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes()).await?;
    if req.method != "HEAD" {
        stream.write_all(body).await?;
    }
    stream.shutdown().await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_only_with_local_host() {
        let req =
            parse_head(b"GET /local/info.json HTTP/1.1\r\nHost: localhost:39871\r\n\r\n").unwrap();
        assert_eq!(req.host, "localhost");
        assert!(req.is_local("127.0.0.1".parse().unwrap()));
        assert!(!req.is_local("192.168.0.5".parse().unwrap()));
        let evil = parse_head(b"GET /local/info.json HTTP/1.1\r\nHost: evil.example:39871\r\n\r\n")
            .unwrap();
        assert!(!evil.is_local("127.0.0.1".parse().unwrap()));
        let v6 = parse_head(b"GET / HTTP/1.1\r\nHost: [::1]:39871\r\n\r\n").unwrap();
        assert_eq!(v6.host, "[::1]");
    }

    #[test]
    fn parses_requests() {
        let r = parse_head(b"GET /?code=123456 HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        assert_eq!(
            (r.method.as_str(), r.path.as_str(), r.websocket),
            ("GET", "/?code=123456", false)
        );
        let ws = parse_head(
            b"GET / HTTP/1.1\r\nHost: x\r\nUpgrade: WebSocket\r\nConnection: Upgrade\r\n\r\n",
        )
        .unwrap();
        assert!(ws.websocket);
        assert!(
            parse_head(b"GET / HTTP/1.1\r\nHost: x\r\n").is_none(),
            "Kopf noch unvollständig"
        );
    }

    #[test]
    fn serves_index_and_blocks_escape() {
        let (body, ctype, _) = lookup("/").unwrap();
        assert!(ctype.starts_with("text/html") && !body.is_empty());
        // Unbekannte "Seiten" ohne Dateiendung -> index.html
        assert!(lookup("/irgendwas?code=1")
            .unwrap()
            .1
            .starts_with("text/html"));
        assert!(lookup("/../Cargo.toml").is_none());
        assert!(lookup("/fehlt.js").is_none());
    }
}
