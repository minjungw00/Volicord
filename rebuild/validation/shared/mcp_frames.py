"""Bounded newline framing shared by maintained local MCP clients."""
import json
import os
import selectors
import time


def exchange(incoming, outgoing, message, deadline, buffer, observe=lambda _chunk: None):
    """Read and write unbuffered, non-blocking pipes within the same deadline."""
    pending = memoryview((json.dumps(message, separators=(",", ":")) + "\n").encode())
    with selectors.DefaultSelector() as selector:
        selector.register(incoming, selectors.EVENT_WRITE)
        selector.register(outgoing, selectors.EVENT_READ)
        while True:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise TimeoutError("MCP RPC deadline expired")
            if not pending and b"\n" in buffer:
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
