//! Line framing and JSON-RPC transport errors.
use super::{rpc_error, HostAdapter, HostError};
use serde_json::Value;
use std::io::{BufRead, Read, Write};

const MAX_FRAME_BYTES: usize = 16 << 20;

pub fn run_stdio(
    adapter: &mut HostAdapter,
    mut reader: impl BufRead,
    mut writer: impl Write,
) -> Result<(), HostError> {
    let mut line = Vec::new();
    loop {
        line.clear();
        let read = reader
            .by_ref()
            .take(MAX_FRAME_BYTES as u64 + 1)
            .read_until(b'\n', &mut line)
            .map_err(|error| HostError::new(format!("cannot read MCP input: {error}")))?;
        if read == 0 {
            break;
        }
        let response = if read > MAX_FRAME_BYTES {
            if !line.ends_with(b"\n") {
                reader.skip_until(b'\n').map_err(|error| {
                    HostError::new(format!("cannot discard MCP input: {error}"))
                })?;
            }
            Some(rpc_error(
                Value::Null,
                -32700,
                "MCP frame exceeds size limit",
            ))
        } else if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        } else {
            match serde_json::from_slice::<Value>(&line) {
                Ok(message) => adapter.handle(message),
                Err(_) => Some(rpc_error(Value::Null, -32700, "Parse error")),
            }
        };
        if let Some(response) = response {
            serde_json::to_writer(&mut writer, &response)
                .map_err(|error| HostError::new(format!("cannot encode MCP response: {error}")))?;
            writer
                .write_all(b"\n")
                .and_then(|_| writer.flush())
                .map_err(|error| HostError::new(format!("cannot write MCP response: {error}")))?;
        }
    }
    Ok(())
}
