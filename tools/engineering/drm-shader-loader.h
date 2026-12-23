#pragma once
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <compressapi.h>
#include <filesystem>
#include <fstream>
#include <map>
#include <mutex>
#include <vector>
#include <string>
#include <stdexcept>
#include <cstdint>
#include <cstring>
#pragma comment(lib, "cabinet.lib")

struct drm_shader_slot { unsigned char * data; size_t size; };
inline auto & drm_shader_slots() {
    static std::map<std::string, drm_shader_slot> slots;
    return slots;
}
struct drm_shader_registration {
    drm_shader_registration(const char * name, unsigned char * data, size_t size) {
        if (!drm_shader_slots().emplace(name, drm_shader_slot{data, size}).second)
            std::terminate();
    }
};
inline uint32_t drm_shader_crc(const unsigned char * p, size_t n) {
    uint32_t c = ~uint32_t(0);
    while (n--) {
        c ^= *p++;
        for (int j=0; j<8; ++j) c = (c >> 1) ^ (0xedb88320u & (0u-(c&1u)));
    }
    return ~c;
}
inline void drm_load_shaders() {
    static std::once_flag once;
    std::call_once(once, [] {
        HMODULE module = nullptr;
        if (!GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS |
                GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                reinterpret_cast<LPCWSTR>(&drm_load_shaders), &module))
            throw std::runtime_error("Shader module location failed");
        std::vector<wchar_t> path(32768);
        DWORD n = GetModuleFileNameW(module, path.data(), DWORD(path.size()));
        if (!n || n >= path.size()) throw std::runtime_error("Shader path failed");
        std::ifstream f(std::filesystem::path(std::wstring(path.data(), n)).parent_path()
                        / L"drm-shaders.pack", std::ios::binary);
        auto read = [&](void * p, size_t bytes) {
            if (!f.read(static_cast<char *>(p), bytes)) throw std::runtime_error("Truncated shader pack");
        };
        auto u32 = [&] { uint32_t v; read(&v, 4); return v; };
        char magic[8]; read(magic, 8);
        if (std::memcmp(magic, "DRMSPK01", 8)) throw std::runtime_error("Invalid shader pack");
        auto pending = drm_shader_slots();
        if (u32() != pending.size()) throw std::runtime_error("Shader count mismatch");
        struct decoder {
            DECOMPRESSOR_HANDLE h = nullptr;
            decoder() {
                if (!CreateDecompressor(COMPRESS_ALGORITHM_XPRESS_HUFF, nullptr, &h))
                    throw std::runtime_error("Shader decoder failed");
            }
            ~decoder() { CloseDecompressor(h); }
        } d;
        while (!pending.empty()) {
            auto namesize=u32(), raw=u32(), packed=u32(), crc=u32();
            if (!namesize || namesize > 512 || !raw || raw > 16*1024*1024 ||
                !packed || packed > 32*1024*1024) throw std::runtime_error("Shader bounds");
            std::string name(namesize, '\0'); read(name.data(), namesize);
            auto it = pending.find(name);
            if (it == pending.end() || it->second.size != raw)
                throw std::runtime_error("Shader identity mismatch");
            std::vector<unsigned char> input(packed); read(input.data(), packed);
            size_t actual=0;
            auto out=it->second.data;
            if (!Decompress(d.h, input.data(), packed, out, raw, &actual) ||
                actual != raw || drm_shader_crc(out, raw) != crc ||
                raw < 4 || std::memcmp(out, "\x03\x02\x23\x07", 4))
                throw std::runtime_error("Shader integrity failure");
            pending.erase(it);
        }
        if (f.peek() != EOF) throw std::runtime_error("Trailing shader data");
    });
}
