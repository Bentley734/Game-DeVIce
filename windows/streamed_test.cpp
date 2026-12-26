// SPDX-License-Identifier: GPL-3.0-only
// No game execution. Optional arguments are installed EXE paths for
// read-only disk checks. Only the local recording function is ever called.
#include "streamed.hpp"
#include <cstdio>
#include <vector>

#define CHECK(test) do { if (!(test)) { \
    std::fprintf(stderr, "streamed test failed at line %d: %s\n", __LINE__, #test); return 1; \
} } while (0)

namespace {
using namespace gd_streamed::detail;
int calls;
Windows got{};
uintptr_t submitted;
size_t length;
uintptr_t checked_title;
int preflights, uploads;
bool accept;
int WINAPI continued_test(uintptr_t title, uintptr_t p, size_t len, uint32_t upload) {
    checked_title = title;
    submitted = p;
    length = len;
    if (upload == 0) ++preflights;
    else if (upload == 1) ++uploads;
    else return 0;
    return accept ? 1 : 0;
}
void WINAPI record(const Windows *windows, uintptr_t p, size_t len) {
    ++calls;
    got = *windows;
    submitted = p;
    length = len;
}

int check_loaded_code() {
    // Exercise the same runtime checks on a function in our own test image.
    const auto at = reinterpret_cast<uintptr_t>(&runtime);
    DWORD64 image = 0;
    const auto f = RtlLookupFunctionEntry(at, &image, nullptr);
    CHECK(f && image + f->BeginAddress == at);
    const DWORD len = f->EndAddress - f->BeginAddress;
    unsigned char digest[32];
    CHECK(BCryptHash(BCRYPT_SHA256_ALG_HANDLE, nullptr, 0, reinterpret_cast<PUCHAR>(at),
                     len, digest, sizeof digest) >= 0);
    constexpr char hex[] = "0123456789abcdef";
    char expected[65]{};
    for (size_t i = 0; i < sizeof digest; ++i) {
        expected[i*2] = hex[digest[i] >> 4];
        expected[i*2 + 1] = hex[digest[i] & 15];
    }
    Build b{"test", 0, f->BeginAddress, len, 0, nullptr, expected};
    CHECK(runtime(image, b));
    --b.bytes;
    CHECK(!runtime(image, b));
    ++b.bytes;
    expected[0] = '?';
    CHECK(!runtime(image, b));
    return 0;
}

int fixture() {
    // This test's executable is not an allowed host, even for preflight.
    CHECK(!gd_streamed::sync(0, 0, 0, false));
    CHECK(!gd_streamed::sync(0, 0, 0, true));
    constexpr size_t size = 8 * 65536;
    auto arena = VirtualAlloc(nullptr, size, MEM_RESERVE, PAGE_READWRITE);
    CHECK(arena && VirtualAlloc(arena, size - 65536, MEM_COMMIT, PAGE_READWRITE) == arena);
    const uintptr_t base = reinterpret_cast<uintptr_t>(arena);
    Windows original{base, size, base}, copy{};
    const uintptr_t first = reinterpret_cast<uintptr_t>(&original);
    uintptr_t globals[] = {first, first + 8, first + 16};
    CHECK(windows_at(first - pager, globals, copy));
    CHECK(!windows_at(first - pager + 8, globals, copy));
    CHECK(!windows_at(UINTPTR_MAX - pager, globals, copy));
    CHECK(copy.cpu == base && copy.size == size && copy.gpu == base);
    CHECK(submit(copy, base + 128, limit, false, record));
    CHECK(!submit(copy, base - 1, 8, true, record));
    CHECK(!submit(copy, base, 0, true, record));
    CHECK(!submit(copy, base, limit + 1, true, record));
    CHECK(!submit(copy, base + size - 8, 16, true, record));
    CHECK(!submit(copy, base + size - 65536 - 8, 16, true, record)); // uncommitted tail
    CHECK(!submit(copy, UINTPTR_MAX - 8, 32, true, record));
    CHECK(!submit({base, UINTPTR_MAX, base}, base, 8, true, record));
    CHECK(!submit({base, 1ull << 48, base}, base, 8, true, record));
    CHECK(!submit({base, size, base + size}, base, 8, true, record));
    CHECK(!submit(copy, base, 8, true, nullptr));
    CHECK(!calls);
    CHECK(submit(copy, base + 128, limit, true, record));
    CHECK(calls == 1 && submitted == base + 128 && length == limit);
    CHECK(got.cpu == base && got.size == size && got.gpu == base);
    // Continued's explicit API replaces the private callback only for
    // participating hosts. Unsupported ranges never reach either stage.
    const auto title = first - pager;
    CHECK(!continued(nullptr, title, base, 16, false));
    CHECK(!continued(continued_test, UINTPTR_MAX, base, 16, false));
    CHECK(!continued(continued_test, title, base + size - 8, 8, true));
    CHECK(!continued(continued_test, title, base, 0, true));
    CHECK(!continued(continued_test, title, base, limit + 1, false));
    CHECK(!preflights && !uploads);
    CHECK(!continued(continued_test, title, base, 8, false));
    CHECK(preflights == 1 && !uploads);
    accept = true;
    CHECK(continued(continued_test, title, base + 128, limit, false));
    CHECK(preflights == 2 && !uploads);
    CHECK(continued(continued_test, title, base + 128, limit, true));
    CHECK(checked_title == title && submitted == base + 128 && length == limit);
    CHECK(preflights == 2 && uploads == 1 && calls == 1);
    accept = false;
    CHECK(!continued(continued_test, title, base + 128, limit, true));
    CHECK(VirtualFree(arena, 0, MEM_RELEASE));
    std::puts("Geometry preflight, bounds, unknown host and simulated upload passed.");
    return 0;
}

int disk(const wchar_t *path) {
    const auto *b = identify(path);
    CHECK(b);
    // Read the shipping x64 PE's exception directory instead of assuming
    // the table's length matches what RtlLookupFunctionEntry will see.
    HANDLE image = CreateFileW(path, GENERIC_READ, FILE_SHARE_READ, nullptr, OPEN_EXISTING, 0, nullptr);
    CHECK(image != INVALID_HANDLE_VALUE);
    auto mapping = CreateFileMappingW(image, nullptr, PAGE_READONLY | SEC_IMAGE_NO_EXECUTE, 0, 0, nullptr);
    CHECK(mapping != nullptr);
    auto view = static_cast<const BYTE *>(MapViewOfFile(mapping, FILE_MAP_READ, 0, 0, 0));
    CHECK(view != nullptr);
    auto dos = reinterpret_cast<const IMAGE_DOS_HEADER *>(view);
    CHECK(dos->e_magic == IMAGE_DOS_SIGNATURE);
    auto nt = reinterpret_cast<const IMAGE_NT_HEADERS64 *>(view + dos->e_lfanew);
    CHECK(nt->Signature == IMAGE_NT_SIGNATURE && nt->FileHeader.Machine == IMAGE_FILE_MACHINE_AMD64);
    const auto &dir = nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_EXCEPTION];
    auto funcs = reinterpret_cast<const RUNTIME_FUNCTION *>(view + dir.VirtualAddress);
    unsigned found = 0;
    for (size_t i = 0; i < dir.Size / sizeof(*funcs); ++i) {
        if (funcs[i].BeginAddress != b->routine) continue;
        CHECK(funcs[i].EndAddress == b->routine + b->bytes);
        ++found;
    }
    CHECK(found == 1);
    CHECK(matches(view + b->routine, b->bytes, b->routine_hash));
    auto section = IMAGE_FIRST_SECTION(nt);
    bool globals_ok = false;
    for (unsigned i = 0; i < nt->FileHeader.NumberOfSections; ++i) {
        const auto &s = section[i];
        if (b->globals >= s.VirtualAddress && b->globals + sizeof(Windows) <=
                s.VirtualAddress + s.Misc.VirtualSize && (s.Characteristics & IMAGE_SCN_MEM_WRITE)
                && !(s.Characteristics & IMAGE_SCN_MEM_EXECUTE)) globals_ok = true;
    }
    CHECK(globals_ok);
    CHECK(UnmapViewOfFile(view) && CloseHandle(mapping) && CloseHandle(image));
    // Read as data. The verified PE layouts all put .text at RVA
    // 0x1000, file offset 0x400. The routine contains no base relocations.
    const DWORD raw = b->routine - 0x1000 + 0x400;
    CHECK(raw + b->bytes <= b->file_size);
    std::vector<BYTE> code(b->bytes);
    HANDLE file = CreateFileW(path, GENERIC_READ, FILE_SHARE_READ, nullptr, OPEN_EXISTING, 0, nullptr);
    CHECK(file != INVALID_HANDLE_VALUE);
    CHECK(SetFilePointer(file, static_cast<LONG>(raw), nullptr, FILE_BEGIN) == raw);
    DWORD n = 0;
    CHECK(ReadFile(file, code.data(), b->bytes, &n, nullptr) && n == b->bytes);
    CloseHandle(file);
    CHECK(matches(code.data(), n, b->routine_hash));
    code.back() ^= 1;
    CHECK(!matches(code.data(), n, b->routine_hash));
    std::printf("%s: executable and renderer routine digests passed.\n", b->name);
    return 0;
}
} // namespace

int wmain(int argc, wchar_t **argv) {
    if (fixture() || check_loaded_code()) return 1;
    for (int i = 1; i < argc; ++i) if (disk(argv[i])) return 1;
    return 0;
}
