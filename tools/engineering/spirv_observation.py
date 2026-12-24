"""Conservative SPIR-V candidate inventory, not exact shader attribution."""
import argparse
import hashlib
import json
import struct
from pathlib import Path
from pe_observation import observe

MAGIC = b"\x03\x02\x23\x07"

def scan(data):
    sections = observe(data)["sections"]
    results = []
    for section in sections:
        start = section["raw_offset"]
        end = start + section["raw_size"]
        pos = start
        while True:
            pos = data.find(MAGIC, pos, end)
            if pos < 0:
                break
            candidate = pos
            pos += 4
            if candidate % 4 or candidate + 20 > end:
                continue
            _, version, generator, bound, schema = struct.unpack_from("<5I", data, candidate)
            if version not in range(0x10000, 0x10700, 0x100) or not bound or schema:
                continue
            cursor = candidate + 20
            memory_model = entry_point = function_end = False
            last_end = 0
            while cursor + 4 <= end:
                word, = struct.unpack_from("<I", data, cursor)
                count, opcode = word >> 16, word & 65535
                if not count or cursor + count * 4 > end or word == 0x07230203:
                    break
                memory_model |= opcode == 14 and count == 3
                entry_point |= opcode == 15 and count >= 4
                function_end = opcode == 56 and count == 1
                cursor += count * 4
                if function_end:
                    last_end = cursor
            if memory_model and entry_point and last_end:
                payload = data[candidate:last_end]
                results.append(dict(offset=candidate, candidate_bytes=len(payload),
                    section=section["name_hex"], sha256=hashlib.sha256(payload).hexdigest(),
                    version=version, generator=generator))
                pos = last_end
    unique = {x["sha256"]: x["candidate_bytes"] for x in results}
    return dict(status="HEURISTIC_NOT_VALIDATED_MODULE_BOUNDARIES", candidates=results,
                candidate_bytes=sum(x["candidate_bytes"] for x in results),
                duplicate_candidate_bytes=sum(x["candidate_bytes"] for x in results)-sum(unique.values()))

if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("binary", type=Path)
    p.add_argument("output", type=Path)
    a = p.parse_args()
    result = scan(a.binary.read_bytes())
    a.output.write_text(json.dumps(result, indent=2)+"\n", encoding="utf-8")
    print("SPIR-V candidate bytes:", result["candidate_bytes"], "count:", len(result["candidates"]),
          "duplicate candidate bytes:", result["duplicate_candidate_bytes"])
