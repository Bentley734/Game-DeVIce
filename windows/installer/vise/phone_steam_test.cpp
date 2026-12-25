#define NOMINMAX
#define WIN32_LEAN_AND_MEAN
#include "VISE-0.9.9/core/src/phone_steam.hpp"
#include <cstdio>

#define CHECK(expr) do { if (!(expr)) { std::fprintf(stderr, "line %d failed: %s\n", __LINE__, #expr); return 1; } } while (0)

struct VirtualDesc {
    uint32_t version;
    uint16_t type, pad0, vendor, product, axes, buttons, balls, hats, touchpads, sensors, padding[2];
    uint32_t button_mask, axis_mask;
    const char* name;
    void* optional[11];
};
static_assert(sizeof(VirtualDesc) == 136u);

int wmain(int argc, wchar_t** argv)
{
    using namespace vise::core::phone_steam;
    CHECK(argc == 2);
    uint16_t b = 0;
    int16_t x = 0, y = 0;
    CHECK(!sample(b, x, y));
    auto dll = LoadLibraryExW(argv[1], nullptr, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32);
    CHECK(dll);
    const auto init = resolve<bool (*)(uint32_t)>(dll, "SDL_Init");
    const auto hint = resolve<bool (*)(const char*, const char*)>(dll, "SDL_SetHint");
    const auto attach = resolve<uint32_t (*)(const VirtualDesc*)>(dll, "SDL_AttachVirtualJoystick");
    const auto detach = resolve<bool (*)(uint32_t)>(dll, "SDL_DetachVirtualJoystick");
    const auto open_pad = resolve<void* (*)(uint32_t)>(dll, "SDL_OpenGamepad");
    const auto close_pad = resolve<void (*)(void*)>(dll, "SDL_CloseGamepad");
    const auto joystick = resolve<void* (*)(void*)>(dll, "SDL_GetGamepadJoystick");
    const auto button = resolve<bool (*)(void*, int, bool)>(dll, "SDL_SetJoystickVirtualButton");
    const auto axis = resolve<bool (*)(void*, int, int16_t)>(dll, "SDL_SetJoystickVirtualAxis");
    const auto update = resolve<void (*)()>(dll, "SDL_UpdateGamepads");
    const auto quit = resolve<void (*)()>(dll, "SDL_Quit");
    CHECK(init && hint && attach && detach && open_pad && close_pad && joystick && button && axis && update && quit);
    CHECK(!sample(b, x, y));
    hint("SDL_JOYSTICK_HIDAPI", "0");
    hint("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1");
    CHECK(init(0x2000u));
    VirtualDesc d{};
    d.version = sizeof(d); d.type = 1; d.axes = 6; d.buttons = 15;
    d.button_mask = 0x7fff; d.axis_mask = 0x3f; d.name = "Ordinary gamepad";
    auto other_id = attach(&d);
    CHECK(other_id);
    auto other = open_pad(other_id);
    CHECK(other && !sample(b, x, y));
    d.name = "Steam Controller"; d.vendor = 0x28de; d.product = 0x1304;
    auto id = attach(&d);
    CHECK(id && !sample(b, x, y)); // present, still unopened
    auto pad = open_pad(id);
    CHECK(pad);
    auto joy = joystick(pad);
    CHECK(joy);
    auto read = [&](int index, bool pressed, uint16_t expected) {
        if (!button(joy, index, pressed)) return false;
        update();
        return sample(b, x, y) && b == expected;
    };
    CHECK(read(9, true, 0x100) && read(9, false, 0));
    CHECK(read(10, true, 0x200));
    for (int i = 0; i < 4; ++i) {
        CHECK(read(11 + i, true, static_cast<uint16_t>(0x200 | (1 << i))));
        CHECK(read(11 + i, false, 0x200));
    }
    CHECK(read(0, true, 0x1200) && read(0, false, 0x200));
    CHECK(read(10, false, 0));
    CHECK(axis(joy, 1, -32768) && axis(joy, 0, 24000));
    update();
    CHECK(sample(b, x, y) && x == 24000 && y == 32767);
    CHECK(axis(joy, 1, 24576));
    update();
    CHECK(sample(b, x, y) && y == -24576);
    close_pad(pad);
    CHECK(detach(id) && !sample(b, x, y));
    close_pad(other);
    CHECK(detach(other_id));
    quit();
    CHECK(!sample(b, x, y));
    FreeLibrary(dll);
    std::puts("PASS: LMB SDL3 Steam Controller, LB/RB press and release, all RB + D-pad combinations, face buttons, stick, disconnect and fallback.");
    return 0;
}
