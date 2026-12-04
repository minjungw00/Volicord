//! The bounded request and reply frames shared by the layout worker and reader.
use std::io::{self, Read, Write};

pub(super) const HELLO: &[u8] = b"volicord-layout/1\n";
const INPUT_LIMIT: usize = 65_536;
pub(super) const OUTPUT_LIMIT: usize = 262_144;
const REJECTION_LIMIT: usize = 512;

pub(super) fn request_header(length: usize) -> Result<[u8; 4], &'static str> {
    if length > INPUT_LIMIT {
        return Err("local layout input budget exceeded");
    }
    Ok((length as u32).to_be_bytes())
}

pub(super) fn read_request(input: &mut impl Read) -> io::Result<Option<String>> {
    let mut header = [0; 4];
    // The existing worker treats a closed request stream, even during the
    // header, as an ordinary exit. A rejected or truncated body is a failure.
    if input.read_exact(&mut header).is_err() {
        return Ok(None);
    }
    let length = u32::from_be_bytes(header) as usize;
    if length > INPUT_LIMIT {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = vec![0; length];
    input.read_exact(&mut bytes)?;
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|_| io::ErrorKind::InvalidData.into())
}

pub(super) enum ReplyKind {
    Success,
    Rejected,
}

pub(super) fn write_reply(
    output: &mut impl Write,
    kind: ReplyKind,
    bytes: &[u8],
) -> io::Result<()> {
    let status = match kind {
        ReplyKind::Success => 0,
        ReplyKind::Rejected => 1,
    };
    output.write_all(&[status])?;
    output.write_all(&(bytes.len() as u32).to_be_bytes())?;
    output.write_all(bytes)?;
    output.flush()
}

pub(super) fn read_reply(
    mut read_exact: impl FnMut(&mut [u8]) -> Result<(), String>,
) -> Result<(ReplyKind, String), String> {
    let mut header = [0; 5];
    read_exact(&mut header)?;
    let length = u32::from_be_bytes([header[1], header[2], header[3], header[4]]) as usize;
    let (kind, limit) = match header[0] {
        0 => (ReplyKind::Success, OUTPUT_LIMIT),
        1 => (ReplyKind::Rejected, REJECTION_LIMIT),
        _ => return Err("local layout worker response budget/protocol rejected".into()),
    };
    if length > limit {
        return Err("local layout worker response budget/protocol rejected".into());
    }
    let mut bytes = vec![0; length];
    read_exact(&mut bytes)?;
    let text =
        String::from_utf8(bytes).map_err(|_| "local layout worker returned invalid UTF-8")?;
    Ok((kind, text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_frames_preserve_byte_lengths_and_stream_outcomes() {
        assert_eq!(HELLO, b"volicord-layout/1\n");
        let payload = "도식".as_bytes();
        let length = request_header(payload.len()).unwrap();
        assert_eq!(length, [0, 0, 0, 6]);
        let bytes = [length.as_slice(), payload].concat();
        assert_eq!(
            read_request(&mut bytes.as_slice()).unwrap().as_deref(),
            Some("도식")
        );
        assert_eq!(request_header(INPUT_LIMIT).unwrap(), [0, 1, 0, 0]);
        assert!(request_header(INPUT_LIMIT + 1).is_err());
        assert!(read_request(&mut [0, 1, 0, 1].as_slice()).is_err());
        assert_eq!(read_request(&mut [0, 0, 0].as_slice()).unwrap(), None);
        assert!(read_request(&mut [0, 0, 0, 2, b'x'].as_slice()).is_err());
        assert!(read_request(&mut [0, 0, 0, 1, 255].as_slice()).is_err());
    }

    fn read_frame(mut frame: &[u8]) -> Result<(ReplyKind, String), String> {
        read_reply(|buffer| {
            frame
                .read_exact(buffer)
                .map_err(|_| "incomplete frame".into())
        })
    }

    #[test]
    fn replies_preserve_wire_codes_and_apply_bounds_before_reading_payloads() {
        let mut bytes = Vec::new();
        write_reply(&mut bytes, ReplyKind::Success, b"").unwrap();
        assert_eq!(bytes, [0, 0, 0, 0, 0]);
        assert!(
            matches!(read_frame(&bytes).unwrap(), (ReplyKind::Success, text) if text.is_empty())
        );
        bytes.clear();
        write_reply(&mut bytes, ReplyKind::Rejected, b"error").unwrap();
        assert_eq!(bytes, b"\x01\x00\x00\x00\x05error");
        assert!(
            matches!(read_frame(&bytes).unwrap(), (ReplyKind::Rejected, text) if text == "error")
        );

        for (status, length) in [(2, 0), (0, OUTPUT_LIMIT + 1), (1, REJECTION_LIMIT + 1)] {
            let header = [&[status][..], &(length as u32).to_be_bytes()].concat();
            assert!(
                matches!(read_frame(&header), Err(error) if error == "local layout worker response budget/protocol rejected")
            );
        }
        assert!(
            matches!(read_frame(&[0, 0, 0, 0, 1, 255]), Err(error) if error == "local layout worker returned invalid UTF-8")
        );
        assert!(
            matches!(read_frame(&[0, 0, 0, 0, 2, b'x']), Err(error) if error == "incomplete frame")
        );
    }
}
