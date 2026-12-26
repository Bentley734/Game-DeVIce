// SPDX-License-Identifier: GPL-3.0-only
// VODKA / Continued / LMB on x64. See larp-gpu/src/{pieces,streamed}.rs and
// apps/larp/src/hooks.rs (vertex_copy_filled, pager_windows and pager_init).
// A streamed buffer's +0x38 is a token, never a pointer to dereference.
// After a verified edit, ask the existing renderer to refresh the overlapping
// pieces from the CPU copy, exactly as it does after a vertex editor fill.
#pragma once
#include <windows.h>
#include <bcrypt.h>
#include <cstdint>
#include <cstring>

namespace gd_streamed {
namespace detail {
static_assert(sizeof(uintptr_t) == 8);
struct Build {
    const char *name;
    DWORD file_size, routine, bytes, globals;
    const char *image_hash, *routine_hash;
};
// These entries are private, build-specific functions, not a stable Rust
// ABI. Derive nothing from the filename. An unknown build gets no calls.
inline constexpr Build builds[] = {
    // Stock Continued 1.1.1, title 1.0.2.1. All three vertex editors use
    // the same filled(Windows, memory, len) as the geometry-v1 build.
    // Validate the entire image and loaded routine before using this row.
    {"Vodka Continued 1.1.1 stock", 40763392, 0x9DD020, 0x81F, 0x2649DA0,
     "6f61e79bbba9353613f206ed05c78e200d4d56f3ad1a351ea3d859d420bea131",
     "7b86657a05e32278b13c4efa4d645f834d95a9f94d2831cac2a073c3a5316ef1"},
    // Continued 1.0.2 uses the same three vertex editor callbacks as
    // VODKA 0.9.2. Builds exporting the v1 interface take that path first.
    {"Vodka Continued 1.0.2", 40568320, 0x9C8790, 0x53B, 0x261AA20,
     "275ab512ab7f507ea26ed8a25ec9fa61727b102b6615cd6d3289751a6b6f2453",
     "4a12c297537b12b69e8bd3fc0b001ddd4351c2d49586e1f3dd846f5a6e6685ba"},
    {"Vodka Continued 1.0.2 Vicki", 40822784, 0x9F4520, 0x53B, 0x2657AA0,
     "ae9659cdbe81e1fc9ade6b0f68e4f0c05a107668821e123745ab6d2d008ada6c",
     "d114a6918595e1429d1c27b177162088a5fefe36501f7b25b2b8e3fc035022b2"},
    {"VODKA 0.9.2 Vicki", 44506112, 0x11BCFE0, 0x39F, 0x29D2820,
     "7b7b7da00c0c6b980193596774c20a81ea43d83befab45a1243f9141e3692d36",
     "6f9118a77bca7b05ccd5997af7659326211a12e18b2c2f7417975a4dec023322"},
    {"VODKA 0.9.2", 44504576, 0x11BCFE0, 0x39F, 0x29D2820,
     "286fd48de30c2ee1638cfd88cf37002e3e44a0b69317090cfb2f46845283426d",
     "6f9118a77bca7b05ccd5997af7659326211a12e18b2c2f7417975a4dec023322"},
    {"LMB 0.8.1", 37985792, 0xB41FC0, 0x360, 0x23640B8,
     "b5c223483973cadf346830588501bda7d236e008aa8fbc70b55db7ea39efda3d",
     "cc34cd035cd061ef16c5474858ce513febc73916506e7f447ce319e48ca174ef"},
    {"LMB 0.8.1 znver5", 38136320, 0xB32880, 0x348, 0x2388078,
     "cde07a26fa27976267251d26699509898adb6dcdcd6ea228aff314637f8909b7",
     "fc8fff3315f46dd9366ba959c6d56700f04b229e7fe44cdda7a9232fcbfd2ace"}
};

inline bool matches(const void *data, DWORD bytes, const char *expected) {
    unsigned char digest[32];
    if (BCryptHash(BCRYPT_SHA256_ALG_HANDLE, nullptr, 0,
            static_cast<PUCHAR>(const_cast<void *>(data)), bytes, digest, sizeof digest) < 0) return false;
    constexpr char hex[] = "0123456789abcdef";
    for (auto b : digest)
        if (*expected++ != hex[b >> 4] || *expected++ != hex[b & 15]) return false;
    return *expected == 0;
}

inline const Build *identify(const wchar_t *path) {
    HANDLE file = CreateFileW(path, GENERIC_READ, FILE_SHARE_READ, nullptr, OPEN_EXISTING, 0, nullptr);
    if (file == INVALID_HANDLE_VALUE) return nullptr;
    LARGE_INTEGER size{};
    const Build *verified = nullptr;
    if (GetFileSizeEx(file, &size)) for (const auto &build : builds) {
        if (size.QuadPart != build.file_size) continue;
        auto mapping = CreateFileMappingW(file, nullptr, PAGE_READONLY, 0, 0, nullptr);
        if (!mapping) break;
        auto data = MapViewOfFile(mapping, FILE_MAP_READ, 0, 0, 0);
        if (data) {
            __try {
                if (matches(data, build.file_size, build.image_hash)) verified = &build;
            } __except (EXCEPTION_EXECUTE_HANDLER) { verified = nullptr; }
            UnmapViewOfFile(data);
        }
        CloseHandle(mapping);
        if (verified) break;
    }
    CloseHandle(file);
    return verified;
}

inline const Build *executable() {
    wchar_t path[1024];
    auto n = GetModuleFileNameW(nullptr, path, _countof(path));
    return n && n < _countof(path) ? identify(path) : nullptr;
}

inline const Build *host_build() {
    static const Build *const build = executable();
    return build;
}

// Each of the three editor callbacks passes &{cpu,size,gpu} in RCX, the
// source pointer in RDX and its byte length in R8. The host queues copies
// before returning. There is no return value or GPU completion signal.
struct Windows { uintptr_t cpu, size, gpu; };
using Filled = void (WINAPI *)(const Windows *, uintptr_t, size_t);
inline constexpr uintptr_t pager = 0x09E1DAC0; // title 1.0.2.1
inline constexpr size_t limit = 256 * 1024;    // same bound as phoneswap::buffer
inline thread_local const char *last = "no streamed geometry requested";
inline bool fail(const char *message) { last = message; return false; }

inline bool runtime(uintptr_t module, const Build &build) {
    const auto at = module + build.routine;
    MEMORY_BASIC_INFORMATION page{};
    DWORD64 base = 0;
    auto function = RtlLookupFunctionEntry(at, &base, nullptr);
    if (!function || base != module || function->BeginAddress != build.routine ||
        function->EndAddress != build.routine + build.bytes) return false;
    auto p = reinterpret_cast<const void *>(at);
    if (!VirtualQuery(p, &page, sizeof page) || page.Type != MEM_IMAGE || page.State != MEM_COMMIT ||
        reinterpret_cast<uintptr_t>(page.AllocationBase) != module ||
        page.Protect != PAGE_EXECUTE_READ ||
        at + build.bytes > reinterpret_cast<uintptr_t>(page.BaseAddress) + page.RegionSize) return false;
    return matches(p, build.bytes, build.routine_hash);
}

inline bool windows_at(uintptr_t title, const uintptr_t *globals, Windows &w) {
    if (!globals || title < 65536 || title > UINTPTR_MAX - pager - sizeof(Windows)) return false;
    const uintptr_t first = title + pager;
    // Check the launcher's own WINDOW_GLOBALS against the verified title.
    // Do not follow arbitrary addresses from the host or infer the GPU token.
    for (size_t i = 0; i < 3; ++i) if (globals[i] != first + i * sizeof(uintptr_t)) return false;
    std::memcpy(&w, reinterpret_cast<const void *>(first), sizeof w);
    return true;
}

inline bool accessible(Windows w, uintptr_t cpu, size_t len) {
    // In these builds pager_init reserves a single CPU arena for both
    // windows and an entirely separate, inaccessible range for GPU tokens.
    // pager::in_arena works in complete 64 KiB pages.
    const auto usable = w.size & ~uintptr_t(65535);
    if (w.cpu < 65536 || w.cpu != w.gpu || w.size > UINTPTR_MAX - w.cpu ||
        w.size / 65536 > UINT32_MAX ||
        !len || len > limit || len > usable || cpu < w.cpu || cpu - w.cpu > usable - len)
        return fail("outside the streamed vertex arena");
    const uintptr_t end = cpu + len;
    for (auto p = cpu; p < end;) {
        MEMORY_BASIC_INFORMATION page{};
        if (!VirtualQuery(reinterpret_cast<void *>(p), &page, sizeof page) ||
            page.State != MEM_COMMIT || page.Type != MEM_PRIVATE ||
            (page.Protect & PAGE_GUARD) || (page.Protect & 255) != PAGE_READWRITE)
            return fail("unavailable streamed vertex memory");
        const uintptr_t next = reinterpret_cast<uintptr_t>(page.BaseAddress) + page.RegionSize;
        if (next <= p) return fail("invalid streamed vertex range");
        p = next;
    }
    return true;
}

inline bool submit(Windows w, uintptr_t cpu, size_t len, bool upload, Filled filled) {
    if (!filled || !accessible(w, cpu, len)) return false;
    if (upload) filled(&w, cpu, len);
    return true;
}

// The Continued port exports a versioned Win64 interface from the renderer.
// The host verifies its installed title and arena for both stages. Neither
// side relies on a private Rust calling convention or a renderer code RVA.
using GeometryV1 = int (WINAPI *)(uintptr_t, uintptr_t, size_t, uint32_t);
inline GeometryV1 geometry_api() {
    const auto exe = GetModuleHandleW(nullptr);
    if (!exe) return nullptr;
    const auto address = GetProcAddress(exe, "vodka_streamed_geometry_v1");
    GeometryV1 api = nullptr;
    static_assert(sizeof(api) == sizeof(address));
    std::memcpy(&api, &address, sizeof(api));
    return api;
}
inline GeometryV1 host_api() {
    static const GeometryV1 api = geometry_api();
    return api;
}

inline bool continued(GeometryV1 api, uintptr_t title, uintptr_t cpu, size_t len, bool upload) {
    if (!api || title < 65536 || title > UINTPTR_MAX - pager - sizeof(Windows))
        return fail("invalid Continued title");
    Windows w{};
    std::memcpy(&w, reinterpret_cast<const void *>(title + pager), sizeof w);
    if (!accessible(w, cpu, len)) return false;
    if (api(title, cpu, len, upload ? 1u : 0u) != 1)
        return fail("Continued rejected streamed geometry");
    last = "Vodka Continued geometry v1";
    return true;
}
} // namespace detail

inline const char *status() { return detail::last; }

// Call on a VISE script tick, after the world.cpp title check and the phone
// layout checks. Validation never queues an upload. Only pass geometry,
// not a material scalar. Re-submit the original bytes when putting it away.
inline bool sync(uintptr_t title_base, uintptr_t cpu_address, size_t length, bool upload) {
    using namespace detail;
    const auto api = host_api();
    const Build *const build = api ? nullptr : host_build();
    if (!api && !build) return fail("unrecognized renderer build");
    const auto module = reinterpret_cast<uintptr_t>(GetModuleHandleW(nullptr));
    __try {
        if (api) return continued(api, title_base, cpu_address, length, upload);
        if (!module || !runtime(module, *build)) return fail("renderer routine did not match");
        Windows w{};
        if (!windows_at(title_base, reinterpret_cast<const uintptr_t *>(module + build->globals), w))
            return fail("renderer pager does not match the game image");
        if (!submit(w, cpu_address, length, upload, reinterpret_cast<Filled>(module + build->routine)))
            return false;
        last = build->name;
        return true;
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ||
                GetExceptionCode() == EXCEPTION_IN_PAGE_ERROR ? EXCEPTION_EXECUTE_HANDLER : EXCEPTION_CONTINUE_SEARCH) {
        return fail("streamed geometry unavailable");
    }
}
} // namespace gd_streamed
