import ctypes as C
import hashlib
import struct
import sys
import zlib
from pathlib import Path

def verify(data):
    api = C.WinDLL("cabinet", use_last_error=True)
    ptr, size = C.c_void_p, C.c_size_t
    api.CreateDecompressor.argtypes = [C.c_ulong, ptr, C.POINTER(ptr)]
    api.Decompress.argtypes = [ptr, ptr, size, ptr, size, C.POINTER(size)]
    api.CloseDecompressor.argtypes = [ptr]
    import io
    f = io.BytesIO(data)
    def read(n):
        b = f.read(n)
        if len(b) != n:
            raise ValueError("truncated")
        return b
    if read(8) != b"DRMSPK01":
        raise ValueError("magic")
    count, = struct.unpack("<I", read(4))
    if not 0 < count <= 10000:
        raise ValueError("count")
    handle = ptr()
    if not api.CreateDecompressor(4, None, C.byref(handle)):
        raise OSError("decoder unavailable")
    hashes = {}
    try:
        for _ in range(count):
            n, raw, packed, crc = struct.unpack("<IIII", read(16))
            if not (0 < n <= 512 and 4 <= raw <= 16777216 and 0 < packed <= 33554432):
                raise ValueError("bounds")
            name = read(n).decode("ascii")
            if name in hashes:
                raise ValueError("duplicate")
            src = C.create_string_buffer(read(packed))
            dst = C.create_string_buffer(raw)
            actual = size()
            if not api.Decompress(handle, src, packed, dst, raw, C.byref(actual)) or actual.value != raw:
                raise ValueError("decompress")
            b = dst.raw
            if b[:4] != b"\x03\x02\x23\x07" or raw % 4 or zlib.crc32(b) != crc:
                raise ValueError("integrity")
            hashes[name] = hashlib.sha256(b).hexdigest()
        if f.read(1):
            raise ValueError("trailing data")
    finally:
        api.CloseDecompressor(handle)
    return hashes

if __name__ == "__main__":
    data = Path(sys.argv[1]).read_bytes()
    hashes = verify(data)
    for bad in (b"BADMAGIC"+data[8:], data[:-1], data+b"x", data[:24]+bytes([data[24]^1])+data[25:]):
        try:
            verify(bad)
        except ValueError:
            continue
        raise AssertionError("corruption accepted")
    import json
    Path("shader-hashes.json").write_text(json.dumps(hashes, sort_keys=True))
    print("PASS independent decoder and four corruption cases:", len(hashes))
