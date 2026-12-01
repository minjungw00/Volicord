//! One bounded observation of content size, digest and text classification.
use sha2::{Digest, Sha256};
use std::io::{self, Read};
use std::path::Path;

const CHUNK_BYTES: usize = 32 * 1024;
const BINARY_PREFIX_BYTES: u64 = 8192;

pub(super) struct Content {
    pub size: u64,
    pub sha256: String,
    pub binary: bool,
    pub utf8: bool,
    pub workspace_manifest: bool,
}

pub(super) fn observe(absolute: &Path, relative: &Path) -> io::Result<(Content, Option<bool>)> {
    let file = volicord_local_platform::open_regular_file(absolute)?;
    let before = file.metadata()?;
    let content = inspect(&file, relative.file_name().and_then(|name| name.to_str()))?;
    let after = file.metadata()?;
    #[cfg(unix)]
    let (stable, owner_executable) = {
        use std::os::unix::fs::MetadataExt;
        let stable = (
            before.mode(),
            before.mtime(),
            before.mtime_nsec(),
            before.ctime(),
            before.ctime_nsec(),
        ) == (
            after.mode(),
            after.mtime(),
            after.mtime_nsec(),
            after.ctime(),
            after.ctime_nsec(),
        );
        (stable, Some(after.mode() & 0o100 != 0))
    };
    #[cfg(not(unix))]
    let (stable, owner_executable) = (before.modified()? == after.modified()?, None);
    if !stable || before.len() != content.size || after.len() != content.size {
        return Err(io::Error::other("file changed during inventory"));
    }
    Ok((content, owner_executable))
}

fn inspect(mut input: impl Read, basename: Option<&str>) -> io::Result<Content> {
    let mut workspace = WorkspaceMarker::for_name(basename);
    let mut digest = Sha256::new();
    let mut buffer = [0; CHUNK_BYTES + 3];
    let (mut size, mut pending) = (0_u64, 0);
    let (mut binary, mut utf8) = (false, true);
    loop {
        let count = match input.read(&mut buffer[pending..]) {
            Ok(0) => break,
            Ok(count) => count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        let end = pending + count;
        let new_bytes = &buffer[pending..end];
        let prefix = BINARY_PREFIX_BYTES.saturating_sub(size) as usize;
        binary |= new_bytes[..prefix.min(count)].contains(&0);
        digest.update(new_bytes);
        size += count as u64;
        if binary || !utf8 {
            pending = 0;
            continue;
        }
        match std::str::from_utf8(&buffer[..end]) {
            Ok(text) => {
                workspace.inspect(text);
                pending = 0;
            }
            Err(error) if error.error_len().is_none() => {
                let valid = error.valid_up_to();
                if let Ok(text) = std::str::from_utf8(&buffer[..valid]) {
                    workspace.inspect(text);
                }
                buffer.copy_within(valid..end, 0);
                pending = end - valid;
            }
            Err(_) => {
                utf8 = false;
                pending = 0;
            }
        }
    }
    utf8 &= pending == 0;
    Ok(Content {
        size,
        sha256: super::hex_digest(&digest.finalize()),
        binary,
        utf8,
        workspace_manifest: !binary && workspace.detected(utf8),
    })
}

enum WorkspaceMarker {
    None,
    Always,
    Cargo(CargoMarker),
    Package(Token),
    Xml(Token, Token),
}

impl WorkspaceMarker {
    fn for_name(name: Option<&str>) -> Self {
        match name {
            Some("settings.gradle" | "settings.gradle.kts" | "pnpm-workspace.yaml") => Self::Always,
            Some("Cargo.toml") => Self::Cargo(CargoMarker::default()),
            Some("package.json") => Self::Package(Token::new(b"\"workspaces\"")),
            Some("pom.xml") => Self::Xml(Token::new(b"<modules"), Token::new(b"<module>")),
            _ => Self::None,
        }
    }

    fn inspect(&mut self, text: &str) {
        match self {
            Self::Cargo(marker) => marker.inspect(text),
            Self::Package(token) => token.inspect(text),
            Self::Xml(modules, module) => {
                modules.inspect(text);
                module.inspect(text);
            }
            Self::None | Self::Always => {}
        }
    }

    fn detected(self, utf8: bool) -> bool {
        match self {
            Self::None => false,
            Self::Always => true,
            Self::Cargo(marker) => utf8 && (marker.found || marker.complete()),
            Self::Package(token) => utf8 && token.found(),
            Self::Xml(modules, module) => utf8 && (modules.found() || module.found()),
        }
    }
}

struct Token {
    bytes: &'static [u8],
    matched: usize,
}

impl Token {
    fn new(bytes: &'static [u8]) -> Self {
        Self { bytes, matched: 0 }
    }

    fn found(&self) -> bool {
        self.matched == self.bytes.len()
    }

    fn inspect(&mut self, text: &str) {
        for byte in text.bytes() {
            if self.found() {
                break;
            }
            if byte == self.bytes[self.matched] {
                self.matched += 1;
            } else {
                self.matched = usize::from(byte == self.bytes[0]);
            }
        }
    }
}

#[derive(Default)]
struct CargoMarker {
    matched: usize,
    invalid: bool,
    found: bool,
}

impl CargoMarker {
    const HEADER: &'static [u8] = b"[workspace]";

    fn complete(&self) -> bool {
        !self.invalid && self.matched == Self::HEADER.len()
    }

    fn inspect(&mut self, text: &str) {
        for character in text.chars() {
            if self.found {
                break;
            }
            if character == '\n' {
                self.found = self.complete();
                self.matched = 0;
                self.invalid = false;
            } else if !self.invalid {
                match Self::HEADER.get(self.matched) {
                    Some(&expected) if character == char::from(expected) => self.matched += 1,
                    _ if character.is_whitespace() && (self.matched == 0 || self.complete()) => {}
                    _ => self.invalid = true,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_text_and_binary_classification_at_chunk_boundaries() -> io::Result<()> {
        let mut bytes = vec![b' '; CHUNK_BYTES - 1];
        bytes.extend("\u{3000}[workspace]\r\n".as_bytes());
        let cargo = inspect(&bytes[..], Some("Cargo.toml"))?;
        assert!(cargo.workspace_manifest);
        assert_eq!(cargo.sha256, super::super::sha256_hex(&bytes));
        bytes.push(255);
        let invalid = inspect(&bytes[..], Some("Cargo.toml"))?;
        assert!(!invalid.utf8 && !invalid.workspace_manifest);
        let mut json = vec![b' '; CHUNK_BYTES - 6];
        json.extend(b"\"workspaces\"");
        assert!(inspect(&json[..], Some("package.json"))?.workspace_manifest);
        json[BINARY_PREFIX_BYTES as usize - 1] = 0;
        assert!(inspect(&json[..], Some("package.json"))?.binary);
        assert!(!inspect(&json[..], Some("package.json"))?.workspace_manifest);
        Ok(())
    }
}
