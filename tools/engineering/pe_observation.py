"""Read-only PE observations; never grants cache reuse or ABI equivalence."""
import argparse
import hashlib
import json
import struct
from pathlib import Path


def observe(data):
    def read(fmt, offset):
        if offset < 0 or offset + struct.calcsize(fmt) > len(data):
            raise ValueError("truncated PE")
        return struct.unpack_from(fmt, data, offset)

    if data[:2] != b"MZ":
        raise ValueError("missing DOS signature")
    pe, = read("<I", 60)
    if pe < 64 or data[pe:pe + 4] != b"PE\0\0":
        raise ValueError("missing PE signature")
    machine, count, timestamp, _, _, size, flags = read("<HHIIIHH", pe + 4)
    opt = pe + 24
    magic, major, minor = read("<HBB", opt)
    if magic not in (0x10b, 0x20b) or size < (112 if magic == 0x20b else 96):
        raise ValueError("invalid optional header")
    table = opt + size
    if not 1 <= count <= 96 or table + count * 40 > len(data):
        raise ValueError("invalid section table")
    sections = []
    for i in range(count):
        off = table + i * 40
        name, virtual_size, rva, raw_size, raw_offset = read("<8sIIII", off)
        if raw_size and (raw_offset < table + count * 40 or raw_offset + raw_size > len(data)):
            raise ValueError("invalid section extent")
        sections.append(dict(name_hex=name.hex(), rva=rva, virtual_size=virtual_size,
                             raw_size=raw_size, raw_offset=raw_offset,
                             sha256=hashlib.sha256(data[raw_offset:raw_offset + raw_size]).hexdigest()))
    return dict(schema=1, status="OBSERVATION_ONLY_ABI_NOT_PROVEN",
                sha256=hashlib.sha256(data).hexdigest(), size=len(data),
                machine=machine, timestamp=timestamp, flags=flags,
                optional_magic=magic, linker_version=[major, minor],
                sections=sections)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    result = observe(args.binary.read_bytes())
    args.output.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
