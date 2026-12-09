"""Generate a small deterministic placeholder ICO, not a final brand asset."""
import struct
from pathlib import Path
size = 32
pixels = bytearray()
for y in range(size):
    for x in range(size):
        r, g, b = (75, 125, 160) if 5 <= x <= 26 and 5 <= y <= 26 else (26, 34, 43)
        pixels.extend((b, g, r, 255))
mask = bytes(size * 4)
dib = struct.pack("<IiiHHIIiiII", 40, size, size * 2, 1, 32, 0, len(pixels), 0, 0, 0, 0) + pixels + mask
ico = struct.pack("<HHHBBBBHHII", 0, 1, 1, size, size, 0, 0, 1, 32, len(dib), 22) + dib
path = Path(__file__).resolve().parents[1] / "src-tauri" / "icons" / "icon.ico"
path.parent.mkdir(parents=True, exist_ok=True)
path.write_bytes(ico)
