//! Bounded HTTP message parsing and serialization for the local Viewer listener.
use std::{
    collections::BTreeMap,
    fmt,
    io::{self, Read, Write},
};

const MAX_HEADER_BYTES: usize = 16 * 1024;
const MAX_BODY_BYTES: usize = 64 * 1024;
const MAX_TARGET_BYTES: usize = 2 * 1024;

pub(super) struct HttpRequest {
    pub(super) method: String,
    pub(super) path: String,
    pub(super) query: FormData,
    content_type: Option<String>,
    pub(super) host: Option<String>,
    pub(super) origin: Option<String>,
    pub(super) fetch_site: Option<String>,
    pub(super) fetch_mode: Option<String>,
    pub(super) fetch_destination: Option<String>,
    fetch_user: Option<String>,
    body: Vec<u8>,
}

impl HttpRequest {
    pub(super) fn user_document_navigation(&self) -> bool {
        // An explicit link from a local launcher or another site is a document
        // visit, not a cross-origin API read. Host and Origin remain checked.
        self.path == "/"
            && matches!(self.fetch_site.as_deref(), Some("cross-site" | "same-site"))
            && self.fetch_mode.as_deref() == Some("navigate")
            && self.fetch_destination.as_deref() == Some("document")
            && self.fetch_user.as_deref() == Some("?1")
    }

    pub(super) fn read(reader: &mut impl Read) -> Result<Self, HttpFailure> {
        let mut header = Vec::new();
        let mut byte = [0_u8; 1];
        while !header.ends_with(b"\r\n\r\n") {
            if header.len() >= MAX_HEADER_BYTES {
                return Err(HttpFailure::new(
                    431,
                    "Request Header Fields Too Large",
                    "request headers exceed 16384 bytes",
                ));
            }
            match reader.read(&mut byte) {
                Ok(0) => {
                    return Err(HttpFailure::bad_request(
                        "request ended before headers were complete",
                    ))
                }
                Ok(_) => header.push(byte[0]),
                Err(error) => {
                    return Err(HttpFailure::bad_request(format!(
                        "cannot read request headers: {error}"
                    )))
                }
            }
        }
        let header_text = std::str::from_utf8(&header)
            .map_err(|_| HttpFailure::bad_request("request headers must be UTF-8"))?;
        let mut lines = header_text[..header_text.len() - 4].split("\r\n");
        let request_line = lines
            .next()
            .ok_or_else(|| HttpFailure::bad_request("request line is missing"))?;
        let fields = request_line.split_whitespace().collect::<Vec<_>>();
        if fields.len() != 3 || !matches!(fields[2], "HTTP/1.0" | "HTTP/1.1") {
            return Err(HttpFailure::bad_request(
                "request line must use HTTP/1.0 or HTTP/1.1",
            ));
        }
        if fields[1].len() > MAX_TARGET_BYTES || !fields[1].starts_with('/') {
            return Err(HttpFailure::bad_request(
                "request target is invalid or too long",
            ));
        }
        let mut content_length = None;
        let mut content_type = None;
        let mut host = None;
        let mut origin = None;
        let mut fetch_site = None;
        let mut fetch_mode = None;
        let mut fetch_destination = None;
        let mut fetch_user = None;
        for line in lines {
            let (name, value) = line
                .split_once(':')
                .ok_or_else(|| HttpFailure::bad_request("malformed request header"))?;
            let name = name.trim().to_ascii_lowercase();
            let value = value.trim();
            match name.as_str() {
                "content-length" => {
                    if content_length.is_some() {
                        return Err(HttpFailure::bad_request("duplicate Content-Length"));
                    }
                    content_length = Some(
                        value
                            .parse::<usize>()
                            .map_err(|_| HttpFailure::bad_request("invalid Content-Length"))?,
                    );
                }
                "content-type" => {
                    if content_type.is_some() {
                        return Err(HttpFailure::bad_request("duplicate Content-Type"));
                    }
                    content_type = Some(value.to_ascii_lowercase());
                }
                "host" => set_unique_header(&mut host, value, "Host")?,
                "origin" => set_unique_header(&mut origin, value, "Origin")?,
                "sec-fetch-site" => set_unique_header(&mut fetch_site, value, "Sec-Fetch-Site")?,
                "sec-fetch-mode" => set_unique_header(&mut fetch_mode, value, "Sec-Fetch-Mode")?,
                "sec-fetch-dest" => {
                    set_unique_header(&mut fetch_destination, value, "Sec-Fetch-Dest")?
                }
                "sec-fetch-user" => set_unique_header(&mut fetch_user, value, "Sec-Fetch-User")?,
                "transfer-encoding" => {
                    return Err(HttpFailure::bad_request(
                        "Transfer-Encoding is not supported",
                    ))
                }
                _ => {}
            }
        }
        let body_len = content_length.unwrap_or(0);
        if body_len > MAX_BODY_BYTES {
            return Err(HttpFailure::new(
                413,
                "Payload Too Large",
                "request body exceeds 65536 bytes",
            ));
        }
        let mut body = vec![0_u8; body_len];
        reader.read_exact(&mut body).map_err(|error| {
            HttpFailure::bad_request(format!("request body is incomplete: {error}"))
        })?;
        let (path, raw_query) = fields[1].split_once('?').unwrap_or((fields[1], ""));
        Ok(Self {
            method: fields[0].to_owned(),
            path: percent_decode(path)?,
            query: FormData::parse(raw_query.as_bytes())?,
            content_type,
            host,
            origin,
            fetch_site,
            fetch_mode,
            fetch_destination,
            fetch_user,
            body,
        })
    }

    pub(super) fn form(&self) -> Result<FormData, HttpFailure> {
        if !self.content_type.as_deref().is_some_and(|value| {
            value == "application/x-www-form-urlencoded"
                || value.starts_with("application/x-www-form-urlencoded;")
        }) {
            return Err(HttpFailure::new(
                415,
                "Unsupported Media Type",
                "POST requires application/x-www-form-urlencoded",
            ));
        }
        FormData::parse(&self.body)
    }
}

#[derive(Default)]
pub(super) struct FormData {
    pub(super) values: BTreeMap<String, String>,
}

impl FormData {
    fn parse(bytes: &[u8]) -> Result<Self, HttpFailure> {
        let text = std::str::from_utf8(bytes)
            .map_err(|_| HttpFailure::bad_request("form data must be UTF-8"))?;
        let mut values = BTreeMap::new();
        if text.is_empty() {
            return Ok(Self { values });
        }
        for pair in text.split('&') {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            let key = percent_decode_form(key)?;
            let value = percent_decode_form(value)?;
            if key.is_empty() || values.insert(key, value).is_some() {
                return Err(HttpFailure::bad_request(
                    "form keys must be non-empty and unique",
                ));
            }
        }
        Ok(Self { values })
    }

    pub(super) fn required(&self, key: &str) -> Result<&str, HttpFailure> {
        self.values
            .get(key)
            .map(String::as_str)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| HttpFailure::bad_request(format!("{key} is required")))
    }

    pub(super) fn optional(&self, key: &str) -> Option<&str> {
        self.values
            .get(key)
            .map(String::as_str)
            .filter(|value| !value.is_empty())
    }

    pub(super) fn u64(&self, key: &str) -> Result<u64, HttpFailure> {
        self.required(key)?
            .parse()
            .map_err(|_| HttpFailure::bad_request(format!("{key} must be an unsigned integer")))
    }

    pub(super) fn require_only(&self, allowed: &[&str]) -> Result<(), HttpFailure> {
        if let Some(key) = self
            .values
            .keys()
            .find(|key| !allowed.contains(&key.as_str()))
        {
            return Err(HttpFailure::bad_request(format!("unknown field: {key}")));
        }
        Ok(())
    }
}

pub(super) struct HttpResponse {
    pub(super) status: u16,
    pub(super) reason: &'static str,
    pub(super) content_type: &'static str,
    pub(super) body: Vec<u8>,
    pub(super) location: Option<String>,
}

impl HttpResponse {
    pub(super) fn html(body: String) -> Self {
        Self {
            status: 200,
            reason: "OK",
            content_type: "text/html; charset=utf-8",
            body: body.into_bytes(),
            location: None,
        }
    }

    pub(super) fn redirect(location: String) -> Self {
        Self {
            status: 303,
            reason: "See Other",
            content_type: "text/plain; charset=utf-8",
            body: b"See Other\n".to_vec(),
            location: Some(location),
        }
    }

    pub(super) fn error(error: HttpFailure) -> Self {
        Self {
            status: error.status,
            reason: error.reason,
            content_type: "text/plain; charset=utf-8",
            body: format!("{}\n", error.message).into_bytes(),
            location: None,
        }
    }

    pub(super) fn write_headers(
        &self,
        writer: &mut impl Write,
        length: Option<usize>,
    ) -> io::Result<()> {
        write!(
            writer,
            "HTTP/1.1 {} {}\r\nContent-Type: {}\r\n",
            self.status, self.reason, self.content_type
        )?;
        if let Some(length) = length {
            write!(writer, "Content-Length: {length}\r\n")?;
        } else {
            writer.write_all(b"Transfer-Encoding: chunked\r\n")?;
        }
        write!(writer, "Connection: close\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'none'; connect-src 'self'; font-src 'self'; style-src 'unsafe-inline'; script-src {}; form-action 'self'; frame-ancestors 'none'\r\n", crate::interaction::csp_source())?;
        if let Some(location) = &self.location {
            write!(writer, "Location: {location}\r\n")?;
        }
        writer.write_all(b"\r\n")
    }

    pub(super) fn write(self, writer: &mut impl Write) -> io::Result<()> {
        self.write_headers(writer, Some(self.body.len()))?;
        writer.write_all(&self.body)
    }
}

pub(super) struct HttpFailure {
    status: u16,
    reason: &'static str,
    message: String,
}

impl HttpFailure {
    pub(super) fn new(status: u16, reason: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            reason,
            message: message.into(),
        }
    }
    pub(super) fn bad_request(message: impl Into<String>) -> Self {
        Self::new(400, "Bad Request", message)
    }
    pub(super) fn not_found() -> Self {
        Self::new(404, "Not Found", "unknown viewer path")
    }
    pub(super) fn method_not_allowed(allowed: &'static str) -> Self {
        Self::new(
            405,
            "Method Not Allowed",
            format!("allowed methods: {allowed}"),
        )
    }
    pub(super) fn forbidden() -> Self {
        Self::new(
            403,
            "Forbidden",
            "local viewer request authenticity check failed",
        )
    }
}

impl fmt::Display for HttpFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

fn percent_decode_form(value: &str) -> Result<String, HttpFailure> {
    percent_decode(&value.replace('+', " "))
}

fn percent_decode(value: &str) -> Result<String, HttpFailure> {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            if index + 2 >= bytes.len() {
                return Err(HttpFailure::bad_request("invalid percent encoding"));
            }
            let pair = std::str::from_utf8(&bytes[index + 1..index + 3])
                .map_err(|_| HttpFailure::bad_request("invalid percent encoding"))?;
            decoded.push(
                u8::from_str_radix(pair, 16)
                    .map_err(|_| HttpFailure::bad_request("invalid percent encoding"))?,
            );
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(decoded).map_err(|_| HttpFailure::bad_request("decoded value is not UTF-8"))
}

fn set_unique_header(
    destination: &mut Option<String>,
    value: &str,
    name: &str,
) -> Result<(), HttpFailure> {
    if destination.is_some() || value.is_empty() {
        return Err(HttpFailure::bad_request(format!(
            "{name} must be present at most once and non-empty"
        )));
    }
    *destination = Some(value.to_owned());
    Ok(())
}

pub(super) fn write_chunk(writer: &mut impl Write, bytes: &[u8]) -> io::Result<()> {
    write!(writer, "{:x}\r\n", bytes.len())?;
    writer.write_all(bytes)?;
    writer.write_all(b"\r\n")
}
