//! Tiny dependency-free JSON reader for parity vectors in tests/support.
#![allow(dead_code)]

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(BTreeMap<String, Json>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(m) => m.get(key),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Json::Num(n) => Some(*n),
            _ => None,
        }
    }
    pub fn as_u64(&self) -> Option<u64> {
        let n = self.as_f64()?;
        if n >= 0.0 && n.fract() == 0.0 && n <= u64::MAX as f64 {
            Some(n as u64)
        } else {
            None
        }
    }
    pub fn as_arr(&self) -> Option<&[Json]> {
        match self {
            Json::Arr(a) => Some(a),
            _ => None,
        }
    }
}

struct Parser<'a> {
    b: &'a [u8],
    p: usize,
}

impl<'a> Parser<'a> {
    fn ws(&mut self) {
        while self.p < self.b.len() && matches!(self.b[self.p], b' ' | b'\n' | b'\r' | b'\t') {
            self.p += 1;
        }
    }
    fn parse_value(&mut self) -> Result<Json, String> {
        self.ws();
        let c = *self.b.get(self.p).ok_or("unexpected end")?;
        match c {
            b'{' => self.parse_obj(),
            b'[' => self.parse_arr(),
            b'"' => Ok(Json::Str(self.parse_str()?)),
            b't' => {
                self.expect(b"true")?;
                Ok(Json::Bool(true))
            }
            b'f' => {
                self.expect(b"false")?;
                Ok(Json::Bool(false))
            }
            b'n' => {
                self.expect(b"null")?;
                Ok(Json::Null)
            }
            b'-' | b'0'..=b'9' => self.parse_num(),
            other => Err(format!("unexpected byte {other} at {}", self.p)),
        }
    }
    fn expect(&mut self, lit: &[u8]) -> Result<(), String> {
        if self.b.get(self.p..self.p + lit.len()) == Some(lit) {
            self.p += lit.len();
            Ok(())
        } else {
            Err(format!("expected {:?} at {}", lit, self.p))
        }
    }
    fn parse_obj(&mut self) -> Result<Json, String> {
        self.p += 1;
        let mut m = BTreeMap::new();
        loop {
            self.ws();
            if self.b.get(self.p) == Some(&b'}') {
                self.p += 1;
                return Ok(Json::Obj(m));
            }
            let key = self.parse_str()?;
            self.ws();
            if self.b.get(self.p) != Some(&b':') {
                return Err(format!("expected ':' at {}", self.p));
            }
            self.p += 1;
            let val = self.parse_value()?;
            m.insert(key, val);
            self.ws();
            match self.b.get(self.p) {
                Some(b',') => self.p += 1,
                Some(b'}') => {
                    self.p += 1;
                    return Ok(Json::Obj(m));
                }
                _ => return Err(format!("expected ',' or '}}' at {}", self.p)),
            }
        }
    }
    fn parse_arr(&mut self) -> Result<Json, String> {
        self.p += 1;
        let mut a = Vec::new();
        loop {
            self.ws();
            if self.b.get(self.p) == Some(&b']') {
                self.p += 1;
                return Ok(Json::Arr(a));
            }
            a.push(self.parse_value()?);
            self.ws();
            match self.b.get(self.p) {
                Some(b',') => self.p += 1,
                Some(b']') => {
                    self.p += 1;
                    return Ok(Json::Arr(a));
                }
                _ => return Err(format!("expected ',' or ']' at {}", self.p)),
            }
        }
    }
    fn parse_str(&mut self) -> Result<String, String> {
        if self.b.get(self.p) != Some(&b'"') {
            return Err(format!("expected string at {}", self.p));
        }
        self.p += 1;
        let mut s = String::new();
        loop {
            let c = *self.b.get(self.p).ok_or("unterminated string")?;
            self.p += 1;
            match c {
                b'"' => return Ok(s),
                b'\\' => {
                    let e = *self.b.get(self.p).ok_or("bad escape")?;
                    self.p += 1;
                    match e {
                        b'"' => s.push('"'),
                        b'\\' => s.push('\\'),
                        b'/' => s.push('/'),
                        b'b' => s.push('\u{8}'),
                        b'f' => s.push('\u{c}'),
                        b'n' => s.push('\n'),
                        b'r' => s.push('\r'),
                        b't' => s.push('\t'),
                        b'u' => {
                            let cp = self.hex4()?;
                            if (0xD800..=0xDBFF).contains(&cp) {
                                self.expect(b"\\u")?;
                                let lo = self.hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&lo) {
                                    return Err("bad surrogate".to_string());
                                }
                                let ch = 0x10000 + ((cp - 0xD800) << 10) + (lo - 0xDC00);
                                s.push(char::from_u32(ch).ok_or("bad codepoint")?);
                            } else {
                                s.push(char::from_u32(cp).ok_or("bad codepoint")?);
                            }
                        }
                        _ => return Err(format!("bad escape \\{}", e as char)),
                    }
                }
                c if c < 0x80 => s.push(c as char),
                _ => {
                    // Multi-byte UTF-8: copy the scalar starting at p-1.
                    let rest = std::str::from_utf8(&self.b[self.p - 1..])
                        .map_err(|_| "bad utf8".to_string())?;
                    let ch = rest.chars().next().ok_or("bad utf8")?;
                    s.push(ch);
                    self.p += ch.len_utf8() - 1;
                }
            }
        }
    }
    fn hex4(&mut self) -> Result<u32, String> {
        let s = self
            .b
            .get(self.p..self.p + 4)
            .ok_or("short unicode escape")?;
        self.p += 4;
        let s = std::str::from_utf8(s).map_err(|_| "bad unicode escape")?;
        u32::from_str_radix(s, 16).map_err(|_| "bad unicode escape".to_string())
    }
    fn parse_num(&mut self) -> Result<Json, String> {
        let start = self.p;
        while self.p < self.b.len()
            && matches!(
                self.b[self.p],
                b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9'
            )
        {
            self.p += 1;
        }
        let s = std::str::from_utf8(&self.b[start..self.p]).map_err(|_| "bad number")?;
        s.parse::<f64>()
            .map(Json::Num)
            .map_err(|_| format!("bad number {s}"))
    }
}

pub fn parse(text: &str) -> Result<Json, String> {
    let mut p = Parser {
        b: text.as_bytes(),
        p: 0,
    };
    let v = p.parse_value()?;
    p.ws();
    if p.p != p.b.len() {
        return Err(format!("trailing data at {}", p.p));
    }
    Ok(v)
}
