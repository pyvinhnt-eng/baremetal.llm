//! Just enough of HTTP/1.1 for one page and its requests: one request per
//! connection, a length for every body, and a limit on everything.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// The longest request line and headers.
pub const MAX_HEAD: usize = 4096;
/// The longest body: a prompt, or a piece of a picture.
pub const MAX_BODY: usize = 64 * 1024;
const MAX_HEADERS: usize = 48;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub post: bool,
    /// Without the query.
    pub path: String,
    pub query: String,
    pub host: String,
    /// `X-Code`.
    pub code: Option<String>,
    pub body: Vec<u8>,
}

/// A request that is refused, by its status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refused(pub u16);

/// The request in `bytes`, if all of it has come.
pub fn parse(bytes: &[u8]) -> Result<Option<Request>, Refused> {
    let end = bytes.windows(4).position(|w| w == b"\r\n\r\n");
    let Some(end) = end.filter(|&e| e <= MAX_HEAD) else {
        return match bytes.len() > MAX_HEAD {
            true => Err(Refused(431)),
            false => Ok(None),
        };
    };
    let head = core::str::from_utf8(&bytes[..end]).map_err(|_| Refused(400))?;
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or("").split(' ');
    let (method, target, version, rest) = (first.next(), first.next(), first.next(), first.next());
    if rest.is_some() || !matches!(version, Some("HTTP/1.1" | "HTTP/1.0")) {
        return Err(Refused(400));
    }
    let post = match method {
        Some("GET") => false,
        Some("POST") => true,
        _ => return Err(Refused(405)),
    };
    let target = target.filter(|t| t.starts_with('/')).ok_or(Refused(400))?;
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let (mut host, mut code, mut length) = (None, None, None);
    for (n, line) in lines.enumerate() {
        let (name, value) = line.split_once(':').ok_or(Refused(400))?;
        // No space before the colon and no folded line: both have been used to
        // make two readers see different requests.
        if n >= MAX_HEADERS || name.is_empty() || name.contains([' ', '\t']) {
            return Err(Refused(400));
        }
        let value = value.trim_matches([' ', '\t']);
        let slot = if name.eq_ignore_ascii_case("host") {
            &mut host
        } else if name.eq_ignore_ascii_case("x-code") {
            &mut code
        } else if name.eq_ignore_ascii_case("content-length") {
            &mut length
        } else if name.eq_ignore_ascii_case("transfer-encoding") {
            return Err(Refused(411));
        } else {
            continue;
        };
        if slot.replace(value).is_some() {
            return Err(Refused(400));
        }
    }
    let length = match length {
        None if post => return Err(Refused(411)),
        None => 0,
        Some(v) if v.is_empty() || v.len() > 9 || !v.bytes().all(|b| b.is_ascii_digit()) => {
            return Err(Refused(400))
        }
        Some(v) => v.parse::<usize>().map_err(|_| Refused(400))?,
    };
    if length > MAX_BODY {
        return Err(Refused(413));
    }
    let Some(body) = bytes[end + 4..].get(..length) else {
        return Ok(None);
    };
    Ok(Some(Request {
        post,
        path: path.into(),
        query: query.into(),
        host: host.unwrap_or("").into(),
        code: code.map(Into::into),
        body: body.to_vec(),
    }))
}

/// The number `name` has in a query.
pub fn number(query: &str, name: &str) -> Option<u64> {
    query
        .split('&')
        .filter_map(|p| p.split_once('='))
        .find(|(n, _)| *n == name)
        .and_then(|(_, v)| v.parse().ok())
}

/// A whole answer; the connection ends after it.
pub fn answer(status: u16, kind: &str, body: &[u8]) -> Vec<u8> {
    let reason = match status {
        200 => "OK",
        204 => "No Content",
        401 => "Unauthorized",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        411 => "Length Required",
        413 => "Content Too Large",
        421 => "Misdirected Request",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        503 => "Service Unavailable",
        _ => "Bad Request",
    };
    // The page is one file: nothing else may run in it, or show it in a frame.
    let mut out = format!(
        "HTTP/1.1 {status} {reason}\r\n\
         Content-Type: {kind}; charset=utf-8\r\n\
         Content-Length: {}\r\n\
         Cache-Control: no-store\r\n\
         X-Content-Type-Options: nosniff\r\n\
         Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; media-src blob:; \
         script-src 'unsafe-inline'; connect-src 'self'; img-src blob: data:; \
         base-uri 'none'; form-action 'none'; frame-ancestors 'none'\r\n\
         Connection: close\r\n\r\n",
        body.len()
    )
    .into_bytes();
    out.extend_from_slice(body);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &[u8] = b"POST /api/send?a=1&n=42 HTTP/1.1\r\nHost: 192.168.77.1\r\n\
        x-code:  123456 \r\nContent-Length: 5\r\n\r\nhello, and more";

    #[test]
    fn a_request_is_read_once_it_is_whole() {
        let whole = GOOD.len() - ", and more".len();
        for n in 0..whole {
            assert_eq!(parse(&GOOD[..n]), Ok(None), "{n} bytes");
        }
        let r = parse(GOOD).unwrap().unwrap();
        assert_eq!((r.post, r.path.as_str()), (true, "/api/send"));
        assert_eq!(
            (r.host.as_str(), r.code.as_deref()),
            ("192.168.77.1", Some("123456"))
        );
        assert_eq!(r.body, b"hello");
        assert_eq!(
            (number(&r.query, "n"), number(&r.query, "x")),
            (Some(42), None)
        );
        let r = parse(b"GET / HTTP/1.1\r\n\r\n").unwrap().unwrap();
        assert_eq!((r.post, r.path.as_str(), r.body.len()), (false, "/", 0));
    }

    #[test]
    fn bad_requests_are_refused_by_status() {
        let with = |head: &str| parse(format!("{head}\r\n\r\n").as_bytes()).unwrap_err().0;
        for (head, status) in [
            ("PUT / HTTP/1.1", 405),
            ("OPTIONS /api/send HTTP/1.1", 405),
            ("GET / HTTP/2", 400),
            ("GET  / HTTP/1.1", 400),
            ("GET / HTTP/1.1 x", 400),
            ("GET http://other/ HTTP/1.1", 400),
            ("", 400),
            ("POST / HTTP/1.1", 411),
            ("POST / HTTP/1.1\r\nTransfer-Encoding: chunked", 411),
            ("POST / HTTP/1.1\r\nContent-Length: 65537", 413),
            (
                "POST / HTTP/1.1\r\nContent-Length: 99999999999999999999",
                400,
            ),
            ("POST / HTTP/1.1\r\nContent-Length: +5", 400),
            ("POST / HTTP/1.1\r\nContent-Length: -1", 400),
            (
                "POST / HTTP/1.1\r\nContent-Length: 1\r\nContent-Length: 2",
                400,
            ),
            ("GET / HTTP/1.1\r\nHost : a", 400),
            ("GET / HTTP/1.1\r\n folded: a", 400),
            ("GET / HTTP/1.1\r\nnothing", 400),
        ] {
            assert_eq!(with(head), status, "{head:?}");
        }
        assert_eq!(parse(b"GET /\xff HTTP/1.1\r\n\r\n"), Err(Refused(400)));
        assert_eq!(parse(&[b'a'; MAX_HEAD + 1]), Err(Refused(431)));
        let many = format!("GET / HTTP/1.1{}", "\r\na: b".repeat(MAX_HEADERS + 1));
        assert_eq!(with(&many), 400);
    }

    #[test]
    fn no_bytes_make_it_panic() {
        let mut x = 0x2545_f491_4f6c_dd1du64;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        for _ in 0..200_000 {
            let mut b = GOOD.to_vec();
            for _ in 0..=next() % 6 {
                let at = next() as usize % b.len();
                match next() % 3 {
                    0 => b[at] = next() as u8,
                    1 => b.truncate(at.max(1)),
                    _ => b.insert(at, b"\r\n: 0\0"[next() as usize % 6]),
                }
            }
            let _ = parse(&b);
        }
    }
}
