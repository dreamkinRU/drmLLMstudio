"""Opt-in source transformation. Apply only to an isolated native source copy."""
import argparse
from pathlib import Path
import struct
import ctypes
import zlib

def patch_generator(s):
    decl = r'hdr << "extern const unsigned char " << name << "_data[];\n\n";'
    begin = r'src << "const unsigned char " << name << "_data[" << data.size() << "] = {\n" << std::hex;'
    end = r'src << std::dec << "\n};\n\n";'
    include = r'src << "#include \"" << basename(target_hpp) << "\"\n\n";'
    for anchor in (decl, begin, end, include):
        if s.count(anchor) != 1:
            raise ValueError("Unexpected generator source: " + anchor)
    s = s.replace(decl, decl.replace("extern const", "extern"))
    a = s.index(begin)
    b = s.index(end, a) + len(end)
    s = s[:a] + r'''
            const char * dir = std::getenv("DRM_SHADER_RAW_DIR");
            if (!dir || !*dir) throw std::runtime_error("Missing shader output directory");
            std::filesystem::create_directories(dir);
            write_binary_file((std::filesystem::path(dir) / (name + ".spv")).string(), data);
            src << "alignas(4) unsigned char " << name << "_data[" << data.size() << "] = {};\n";
            src << "static drm_shader_registration drm_reg_" << name << "(\"" << name
                << "\", " << name << "_data, " << data.size() << ");\n";
''' + s[b:]
    return s.replace(include, include + '\n    src << "#include \\"drm-shader-loader.h\\"\\n";')

def patch_backend(s):
    anchor = "void ggml_vk_instance_init() {"
    if s.count(anchor) != 1:
        raise ValueError("Unexpected backend source")
    return '#include "drm-shader-loader.h"\n' + s.replace(anchor, anchor + "\n    drm_load_shaders();")

def patch(root):
    gen, = root.rglob("vulkan-shaders-gen.cpp")
    backend, = root.rglob("ggml-vulkan.cpp")
    g = patch_generator(gen.read_text(encoding="utf-8"))
    b = patch_backend(backend.read_text(encoding="utf-8"))
    (backend.parent / "drm-shader-loader.h").write_bytes(Path(__file__).with_name("drm-shader-loader.h").read_bytes())
    gen.write_text(g, encoding="utf-8")
    backend.write_text(b, encoding="utf-8")

def pack(raw, output):
    # Windows Compression API, XPRESS_HUFF. No additional runtime DLL.
    api = ctypes.WinDLL("cabinet", use_last_error=True)
    size = ctypes.c_size_t
    ptr = ctypes.c_void_p
    api.CreateCompressor.argtypes = [ctypes.c_ulong, ptr, ctypes.POINTER(ptr)]
    api.Compress.argtypes = [ptr, ptr, size, ptr, size, ctypes.POINTER(size)]
    api.CloseCompressor.argtypes = [ptr]
    handle = ptr()
    if not api.CreateCompressor(4, None, ctypes.byref(handle)):
        raise ctypes.WinError(ctypes.get_last_error())
    files = sorted(raw.glob("*.spv"))
    if not files:
        raise ValueError("Empty shader set")
    try:
        with output.open("xb") as f:
            f.write(b"DRMSPK01" + struct.pack("<I", len(files)))
            for path in files:
                data = path.read_bytes()
                name = path.stem.encode("ascii")
                if not data or len(data) % 4 or data[:4] != b"\x03\x02\x23\x07":
                    raise ValueError("Invalid SPIR-V: " + path.name)
                src = ctypes.create_string_buffer(data)
                dst = ctypes.create_string_buffer(len(data)*2+65536)
                n = size()
                if not api.Compress(handle, src, len(data), dst, len(dst), ctypes.byref(n)):
                    raise ctypes.WinError(ctypes.get_last_error())
                f.write(struct.pack("<IIII", len(name), len(data), n.value, zlib.crc32(data)))
                f.write(name)
                f.write(dst.raw[:n.value])
    finally:
        api.CloseCompressor(handle)

if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("mode", choices=["patch", "pack"])
    p.add_argument("source", type=Path)
    p.add_argument("output", type=Path, nargs="?")
    a = p.parse_args()
    if a.mode == "patch":
        patch(a.source)
    else:
        pack(a.source, a.output)
