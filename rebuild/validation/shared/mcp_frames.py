"""Bounded newline framing shared by maintained local MCP clients."""
import json
import os
import selectors
import time


MAX_FRAME_BYTES = 16 << 20


def _unique_object(pairs):
    value = {}
    for key, item in pairs:
        if key in value:
            raise ValueError("duplicate JSON member")
        value[key] = item
    return value


def _invalid_constant(_value):
    raise ValueError("invalid JSON numeric constant")


def successful_response(line, request_id, deadline):
    """Validate the same successful result envelope for both local clients."""
    try:
        response = json.loads(line, object_pairs_hook=_unique_object, parse_constant=_invalid_constant)
    except (ValueError, UnicodeError):
        raise RuntimeError("MCP response is malformed JSON") from None
    if (not isinstance(response, dict) or response.get("jsonrpc") != "2.0"
            or type(response.get("id")) is not int or response["id"] != request_id
            or ("result" in response) == ("error" in response)):
        raise RuntimeError("MCP response identity or result/error framing is invalid")
    if "error" in response:
        error = response["error"]
        if (not isinstance(error, dict) or type(error.get("code")) is not int
                or not isinstance(error.get("message"), str)):
            raise RuntimeError("MCP RPC error framing is invalid")
        raise RuntimeError("MCP returned an explicit RPC error")
    if time.monotonic() >= deadline:
        raise TimeoutError("MCP RPC deadline expired during response validation")
    if not isinstance(response["result"], dict):
        raise RuntimeError("MCP result shape is invalid")
    return response


def exchange(incoming, outgoing, message, deadline, buffer, observe=lambda _chunk: None):
    """Read and write unbuffered, non-blocking pipes within the same deadline."""
    pending = memoryview((json.dumps(message, separators=(",", ":")) + "\n").encode())
    if len(pending) > MAX_FRAME_BYTES:
        raise ValueError("MCP request frame exceeds size limit")
    with selectors.DefaultSelector() as selector:
        selector.register(incoming, selectors.EVENT_WRITE)
        selector.register(outgoing, selectors.EVENT_READ)
        while True:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise TimeoutError("MCP RPC deadline expired")
            newline = buffer.find(b"\n")
            if newline >= MAX_FRAME_BYTES or (newline < 0 and len(buffer) >= MAX_FRAME_BYTES):
                raise RuntimeError("MCP response frame exceeds size limit")
            if not pending and newline >= 0:
                line, _, remainder = buffer.partition(b"\n")
                buffer[:] = remainder
                break
            for key, _events in selector.select(remaining):
                if key.fileobj is incoming:
                    count = os.write(key.fd, pending[:65536])
                    pending = pending[count:]
                    if not pending:
                        selector.unregister(incoming)
                else:
                    chunk = os.read(key.fd, 65536)
                    if not chunk:
                        raise RuntimeError("MCP ended before a complete response frame")
                    observe(chunk)
                    buffer.extend(chunk)
    return line
