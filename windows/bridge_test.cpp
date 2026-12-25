// SPDX-License-Identifier: GPL-3.0-only
// Build from the project root with MSVC /std:c++17 /MD /Iwindows\sdk.
#define GD_BRIDGE_TEST
#include "bridge.cpp"
#include <cassert>
#include <set>
#include <string>

namespace {
vise_tick_fn script;
vise_hud_fn render;
vise_pause_entry_desc_v1 pause_row;
int requested_tiles = 3, running, initialized, shutdown_count, closed;
int icons, uploads, allocated, deallocated, native_draws, canvas_draws, canvas_updates;
int removed, released, back_returns, pause_blocked, world_ticks, resets;
uint32_t selected, overlay, display = 42;
uint32_t destination = 1, pending_bind;
int hud_sprites;
bool dead, prop = true, home = true, pause_active, load_fails, no_picture_slots;
bool ped_item, near_item, attached_to_player, phone_ready;
bool in_right, direct_match, model_call_failed;
int direct_checks;
constexpr uint64_t full_phone = 0xf16c7bad368c5adeULL;
bool via_parent, other_player, request_hud, hold_frame;
int player_opens;
uint64_t phone_model = 19, item_model = 19;
int nearby_checks;
bool defer_bind, reject_target, fail_sprite, silent_bind;
uint64_t frame_number = 1;
std::set<std::string> keys;
bool gameplay_sticks;
bool exit_held;
int idle_releases;
std::set<std::pair<uint64_t,uint64_t>> blocked;

void step(uint64_t ms = 16) {
    if (pending_bind) { display = pending_bind; pending_bind = 0; }
    test_time += ms;
    script(nullptr, ms / 1000.);
    assert(destination == 1);
    if (running == 3 || running == 5 || (running == 1 && !recovery_hud))
        assert(!hud.visible && !hud.fallback);
    if (recovery_hud) assert(request_hud && running == 1 && overlay == 100 && display != 44);
}
vise_status_t native(void*, uint64_t hash, vise_native_ctx_v1* c) {
    assert(c->size == sizeof(*c));
    switch (hash) {
    case 0x6471F11FF69D8A77ULL: c->returns[0] = 12; c->returns[1] = 13; break;
    case 0x18AFB44582A4E077ULL:
        assert(c->arg_count == 4 && c->args[0] == 12 && c->args[1] == 13);
        c->returns[0] = dead;
        break;
    case 0xC9C4698B309482AEULL: c->returns[0] = phone_model; break;
    case 0x562E4C2A72A20A2FULL:
        if (prop && in_right) { c->returns[0] = 21; c->returns[1] = 22; }
        break;
    case 0xECDA45FE2912BC38ULL:
        if (prop && !in_right) { c->returns[0] = 21; c->returns[1] = 22; }
        break;
    case 0x4B9A8E71926063E3ULL:
        assert(c->arg_count == 2 && c->args[0] == 12 && c->args[1] == 13);
        if (ped_item) { c->returns[0] = 21; c->returns[1] = 22; }
        break;
    case 0x6C660BB25792A0F9ULL:
        assert(c->arg_count == 3 && c->args[0] == 12 && c->args[1] == 13);
        c->returns[0] = 99; c->returns[1] = 77; break;
    case 0xB6C9BC961EBC05DDULL:
        assert(c->arg_count == 6 && c->args[0] == 99 && c->args[1] == 77);
        assert(c->args[2] == float_bits(2.5f) && !c->args[4] && !c->args[5]);
        assert(c->args[3] == 19 || c->args[3] == full_phone);
        ++nearby_checks;
        if (near_item) { c->returns[0] = 21; c->returns[1] = 22; }
        break;
    case 0x6B68FAC1EAB5C3ADULL:
        assert(c->arg_count == 4 && c->args[0] == 21 && c->args[1] == 22);
        assert(c->args[2] == 12 && c->args[3] == 13);
        c->returns[0] = attached_to_player; break;
    case 0x75A99B7EA928EC77ULL:
        assert(c->arg_count == 2);
        if (via_parent || other_player) {
            if (c->args[0] == 21) { c->returns[0] = 71; c->returns[1] = 72; }
            else { assert(c->args[0] == 71 && c->args[1] == 72);
                   c->returns[0] = other_player ? 94 : 12; c->returns[1] = 13; }
        }
        break;
    case 0x5C8A0210F5D85AB9ULL:
        assert(c->arg_count == 2 && c->args[0] == 71 && c->args[1] == 72);
        c->returns[0] = 1; break;
    case 0x6DEF2C9A2589560CULL:
        if (model_call_failed) return VISE_ERR_UNAVAILABLE;
        c->returns[0] = item_model; break;
    case 0xD1F0E9882BD42914ULL: c->returns[0] = 1; break;
    case 0x1C97BB4B57671734ULL:
        assert(c->args[0] == 512 && c->args[1] == 1024 && c->args[2] == 28);
        ++allocated; c->returns[0] = 44; break;
    case 0xB349B42239365CDFULL:
        assert(c->args[0] == 44 && display != 44);
        ++deallocated; break;
    case 0x05DB53CE80F94EE6ULL:
        assert(c->args[0] == 21 && c->args[1] == 22);
        c->returns[0] = display; break;
    case 0x8322B5196D98C143ULL:
        assert(c->args[0] == 21 && c->args[1] == 22 && c->args[2] == 0);
        if (defer_bind && c->args[3] == 44) {
            pending_bind = 44;
            c->returns[0] = silent_bind ? 0 : 1;
            break;
        }
        display = static_cast<uint32_t>(c->args[3]); break;
    case 0x92C93F43E72CA7D7ULL: c->returns[0] = 1; break;
    case 0xD72A98A81AAF321EULL:
        assert(c->args[0] == 1 || c->args[0] == 44);
        if (reject_target && c->args[0] == 44) return VISE_ERR_UNAVAILABLE;
        destination = static_cast<uint32_t>(c->args[0]);
        break;
    case 0x9F47B86CD5A28148ULL:
        assert(c->arg_count == 15 && c->args[0] == c->args[1] + 1000);
        if (destination == 1) { assert(running == 2 || (running == 1 && request_hud)); ++hud_sprites; }
        else assert((running == 1 || running == 3 || running == 5) &&
                    (prop || ped_item || attached_to_player || via_parent));
        if (fail_sprite) return VISE_ERR_UNAVAILABLE;
        ++native_draws; break;
    case 0xF863094301664992ULL:
        assert(c->arg_count == 3 && c->args[2] == 1);
        blocked.emplace(c->args[0], c->args[1]);
        if (c->args[1] == 0xD82E0BD2 || c->args[1] == 0x4A903C11) ++pause_blocked;
        break;
    default: assert(false);
    }
    return VISE_OK;
}
vise_host_api_v1 fake_host() {
    vise_host_api_v1 h{};
    h.size = sizeof(h);
    h.abi_major = VISE_ABI_MAJOR;
    h.abi_minor = VISE_ABI_MINOR;
    h.invoke_native = native;
    h.register_tick = [](void*, vise_tick_fn fn, void*, vise_handle_t* handle) {
        script = fn; handle->id = 1; return VISE_OK;
    };
    h.register_hud = [](void*, vise_hud_fn fn, void*, vise_handle_t* handle) {
        render = fn; handle->id = 2; return VISE_OK;
    };
    h.register_pause_entry = [](void*, const vise_pause_entry_desc_v1* d, vise_handle_t* handle) {
        assert(d->flags == 0 && d->size == sizeof *d);
        pause_row = *d; handle->id = 3; return VISE_OK;
    };
    h.set_pause_page_active = [](void*, vise_handle_t entry, int32_t enabled) {
        assert(entry.id == 3); pause_active = enabled != 0; return VISE_OK;
    };
    h.return_to_pause_entry = [](void*, vise_handle_t) {
        assert(!pause_active); ++back_returns; return VISE_OK;
    };
    h.unregister_tick = h.unregister_hud = h.unregister_pause_entry =
        [](void*, vise_handle_t) { return VISE_OK; };
    return h;
}
void fake_ui() {
    ui.ctx = &ui;
    ui.phone_is_open = [](void*, int32_t* opened) { *opened = home; return VISE_OK; };
    ui.phone_screen_state = [](void*, vise_gameui_phone_state_v1* state) {
        assert(state->size == sizeof(*state));
        state->native_overlay_busy = overlay != 0;
        state->overlay_token = overlay; return VISE_OK;
    };
    ui.phone_overlay_set = [](void*, uint32_t token, int32_t enabled, const char*) {
        if (enabled) {
            assert(home && (!overlay || overlay == token));
            overlay = token;
        } else if (token == overlay) overlay = 0;
        else if (!overlay && token == 100) ++idle_releases;
        return VISE_OK;
    };
    ui.picture_rgba = [](void*, const char* name, uint32_t w, uint32_t h,
                         const uint8_t* rgba, size_t n, uint64_t* key) {
        assert(n == size_t(w) * h * 4);
        if (w == 128) {
            assert(h == 128 && rgba[0] == (!std::strcmp(name, "gd_bills_pc") ? 6 : !std::strcmp(name, "gd_digamma") ? 5 : 7));
            ++icons;
        } else {
            assert(w == 512 && h == 1024 && rgba[0] == 255 && rgba[2] == 32);
            assert(!std::strncmp(name, "gd_display_", 11));
            if (no_picture_slots) return VISE_ERR_OUT_OF_MEMORY;
            keys.insert(name);
            ++uploads;
        }
        *key = uint64_t(sprite_hash(name)) + 1000;
        return VISE_OK;
    };
    ui.picture_release = [](void*, uint64_t) { ++released; return VISE_OK; };
    ui.phone_app_add = [](void*, const char*, const char* label, uint64_t key, uint32_t* id) {
        assert(key);
        if (!std::strcmp(label, "Game Boy Color")) *id = 100;
        else if (!std::strcmp(label, "Digamma")) *id = 102;
        else { assert(!std::strcmp(label, "Bill's PC")); *id = 101; }
        return VISE_ERR_UNAVAILABLE; // Pending home fill with id assigned.
    };
    ui.phone_app_remove = [](void*, uint32_t) { ++removed; return VISE_OK; };
    ui.phone_app_poll = [](void*, uint32_t id, uint32_t* out) {
        if (selected == id) { *out = id; selected = 0; }
        return VISE_OK;
    };
}
vise_draw_api_v1 fake_draw() {
    vise_draw_api_v1 d{};
    d.size = sizeof d;
    d.viewport_width = 1920; d.viewport_height = 1080;
    d.create_canvas = [](void*, uint32_t w, uint32_t h) {
        assert(w == 512 && h == 1024); return 5u;
    };
    d.update_canvas = [](void*, uint32_t id, const uint8_t* rgba, size_t n, uint32_t stride) {
        assert(id == 5 && n == sizeof pixels && stride == 2048);
        assert(rgba[0] == 255 && rgba[2] == 32);
        ++canvas_updates; return 1;
    };
    d.draw_canvas = [](void*, uint32_t id, float x, float y, float w, float h,
                       float, float, float, float) {
        assert(id == 5 && w == 540 && h == 1080 && x == 690 && y == 0);
        ++canvas_draws; return 1;
    };
    d.destroy_canvas = [](void*, uint32_t id) { assert(id == 5); };
    return d;
}
} // namespace

extern "C" int gd_init(const wchar_t* path) {
    assert(std::wcsstr(path, L"\\mods\\GameDevice"));
    ++initialized;
    return requested_tiles;
}
extern "C" void gd_shutdown() { ++shutdown_count; }
extern "C" int gd_open(int mode) {
    if (load_fails) return 0;
    assert(!running); ++player_opens; request_hud = phone_ready = false; running = mode; return 1;
}
extern "C" void gd_close() { running = 0; ++closed; }
extern "C" int gd_active() { return running != 0; }
extern "C" int gd_exit_held() { return exit_held; }
extern "C" int gd_sony_active() { return running == 1; }
extern "C" int gd_gta_sticks() { return gameplay_sticks; }
extern "C" void gd_phone_ready(int visible) {
    assert(running == 1);
    phone_ready = visible != 0;
}
extern "C" void gd_phone_hud(int enabled) {
    assert(running == 1 && request_hud != (enabled != 0));
    request_hud = enabled != 0;
    phone_ready = false;
    ++frame_number;
}
extern "C" uint64_t gd_frame(unsigned char* rgba, size_t n, uint64_t last) {
    assert(n == 512 * 1024 * 4);
    if (hold_frame || last == frame_number) return 0;
    rgba[0] = 255; rgba[2] = 32; return frame_number;
}
extern "C" int gd_icon(unsigned char* rgba, size_t n) {
    assert(n == 128 * 128 * 4); rgba[0] = 7; return 1;
}
extern "C" int gd_digamma_icon(unsigned char* rgba, size_t n) {
    assert(n == 128 * 128 * 4); rgba[0] = 5; return 1;
}
extern "C" int gd_pc_icon(unsigned char* rgba, size_t n) {
    assert(n == 128 * 128 * 4); rgba[0] = 6; return 1;
}
extern "C" int gd_handset_matches(const vise_host_api_v1* host, uint64_t lo, uint64_t hi, uint64_t model) {
    assert(host == api && running == 1 && (prop || ped_item));
    assert(lo == 21 && hi == 22 && model == full_phone && !item_model && !model_call_failed);
    ++direct_checks;
    return direct_match;
}
extern "C" void gd_world(const vise_host_api_v1* host, uint64_t lo, uint64_t hi) {
    assert(host == api);
    if (lo || hi) {
        assert(lo == 21 && hi == 22 && running == 1 && (prop || ped_item || attached_to_player || via_parent));
        ++world_ticks;
    } else ++resets;
}

int main() {
    assert(parse_shortcut("0x75\r\n") == VK_F6);
    assert(parse_shortcut("117") == VK_F6);
    assert(parse_shortcut("\xef\xbb\xbf 0") == 0);
    assert(parse_shortcut("0x100") == -1 && parse_shortcut("oops") == -1);
    pixels[(512 * 512) * 4 + 3] = pixels[(512 * 512 + 511) * 4 + 3] = 255;
    assert(lcd_only(pixels));
    pixels[3] = 1; assert(!lcd_only(pixels));
    std::memset(pixels, 0, sizeof pixels);
    auto host = fake_host();
    auto d = fake_draw();
    vise_plugin_info_v1 info{};
    host.abi_minor--;
    assert(vise_plugin_init(&host, &info) == VISE_ERR_ABI_MISMATCH && !initialized);
    host.abi_minor++;
    assert(vise_plugin_init(&host, &info) == VISE_OK && initialized == 1);
    fake_ui(); step(); step(1100);
    assert(icons == 3 && !running && !pause_blocked);
    test_bentley = true; selected = 100; step(); assert(!running && !overlay);
    test_bentley = false; overlay = 77; selected = 101; step(); assert(!running && overlay == 77);
    overlay = 0; load_fails = true; selected = 100; step(); assert(!running && !overlay);
    load_fails = false; selected = 100; step(); step(); assert(!phone_ready);
    step(); assert(phone_ready);
    assert(running == 1 && overlay == 100 && display == 44 && world_ticks == 3);
    assert(uploads == 1 && native_draws == 3 && pause_blocked == 12);
    const auto normal = blocked;
    for (uint32_t group : {0u,2u}) {
        assert(normal.count({group,0xE31C6A41u}));
        assert(normal.count({group,0xC8722109u}));
    }
    auto walking = normal;
    for (uint32_t action : {0x4D8FB4C1u,0xFDA83190u,0xA987235Fu,0xD2047988u})
        assert(walking.erase({0,action}) == 1);
    for (int i = 0; i < 11; ++i) {
        ++frame_number;
        blocked.clear();
        gameplay_sticks = i < 10;
        step();
        assert(blocked == (gameplay_sticks ? walking : normal));
        // Leave cellphone zoom and the RT input aliases available. Do not
        // release attack, vehicle acceleration or R1 cover at the same time.
        for (uint32_t action : {0x8F87BFD6u,0x53296B75u,0x8CC9CD42u,0x26E9CD17u,0x6FED71BCu})
            assert(!blocked.count({0,action}) && !blocked.count({2,action}));
        assert(blocked.count({0,0xDE794E3Eu}));
        assert(blocked.count({0,0x07CE1E61u}) && blocked.count({0,0x5B9FD4E2u}));
        assert(world_ticks == 4 + i && overlay == 100 && display == 44);
    }
    assert(keys.size() == 4 && uploads == 12);
    test_shortcut = true; step();
    assert(!running && !overlay && display == 42 && !deallocated);
    blocked.clear();
    step(); assert(!running); // Held key does not relaunch.
    assert(blocked.count({0,0xE31C6A41u}));
    blocked.clear();
    test_shortcut = false; step(501); assert(deallocated == 1 && released == 4);
    assert(blocked.empty()); // View opens GTA's map again after the exit tail.
    const auto previous = world_ticks;
    gameplay_sticks = true;
    blocked.clear();
    // Digamma displays its own phone UI and never drives the 3D model.
    selected = 102; step(); step(); step();
    assert(blocked == walking);
    assert(running == 5 && overlay == 102 && display == 44 && world_ticks == previous);
    home = false; step(); assert(!running && display == 42);
    home = true; blocked.clear();
    selected = 101; step(); step(); step();
    assert(blocked == normal);
    assert(running == 3 && overlay == 101 && display == 44 && world_ticks == previous);
    home = false; step(); assert(!running && display == 42);
    blocked.clear();
    test_shortcut = true; step(); render(nullptr, &d); render(nullptr, &d);
    assert(blocked == walking);
    gameplay_sticks = false;
    assert(running == 2 && !overlay && canvas_draws == 2 && canvas_updates == 1);
    test_shortcut = false; focused = false; step(); render(nullptr, &d);
    assert(!running && canvas_draws == 2);
    focused = true; home = true; selected = 100; prop = false; step(); step(350);
    render(nullptr, &d); step(600); render(nullptr, &d);
    assert(canvas_draws == 2 && !hud_sprites && running == 1 && !phone_ready);
    dead = true; step(); assert(!running && !overlay);
    blocked.clear();
    assert(pause_row.on_select(nullptr, pause_id)); step();
    assert(blocked.count({0,0xE31C6A41u}) && blocked.count({2,0xE31C6A41u}));
    assert(pause_active && running == pause_hud && pause_row.on_command(nullptr, pause_id, nullptr));
    render(nullptr, &d); assert(canvas_draws == 3);
    running = 0; step(); assert(!pause_active && back_returns == 1);
    const auto before_wait = world_ticks;
    dead = false; prop = true; selected = 100; no_picture_slots = true; step(); step(310);
    render(nullptr, &d); step(600); render(nullptr, &d);
    assert(canvas_draws == 3 && running == 1 && world_ticks == before_wait + 3 && !phone_ready);
    no_picture_slots = false; reject_target = true;
    const auto before_reject = native_draws;
    step(600); reject_target = false; fail_sprite = true; step(600); fail_sprite = false;
    assert(native_draws == before_reject && world_ticks == before_wait + 5);
    // The title may acknowledge a bind and leave its previous id visible
    // until the following script tick. Neither type of HUD draw is allowed.
    defer_bind = true;
    step(); step(); step();
    render(nullptr, &d);
    assert(pending_bind == 44 && display == 42 && reported_phone);
    assert(world_ticks == before_wait + 8 && canvas_draws == 3 && !hud_sprites);
    step(); assert(display == 44 && !pending_bind);
    // A working render target can be reset to stock by the frontend on
    // each tick, with no immediate result from the update native.
    silent_bind = true;
    for (int i = 0; i < 8; ++i) {
        pending_bind = 0; display = 42; step(1000);
        assert(running == 1 && pending_bind == 44 && !hud_sprites);
    }
    silent_bind = false;
    // A transient upload failure must keep both the last picture and pose.
    const auto before_miss = native_draws;
    ++frame_number; no_picture_slots = true; step(600); render(nullptr, &d);
    assert(native_draws == before_miss + 1 && world_ticks == before_wait + 18);
    assert(!hud_sprites && canvas_draws == 3 && display == 44);
    no_picture_slots = defer_bind = false;
    display = 90; overlay = 500; step(); assert(!running && display == 90 && overlay == 500);
    overlay = 0; step(501); assert(allocated == deallocated);
    test_shortcut = true; step();
    const auto before_native = native_draws;
    test_shortcut = false; step(510);
    assert(native_draws == before_native + 1 && !hud.visible && running == 2 && hud_sprites == 1);
    test_shortcut = true; step(); test_shortcut = false; step();
    assert(!running);
    // Neither a handset nor a confirmed draw within the timeout.
    prop = false; selected = 100; step(); step(6010); render(nullptr, &d);
    assert(!running && !overlay && canvas_draws == 3 && hud_sprites == 1);
    prop = true;
    vise_plugin_shutdown(&host);
    assert(removed == 3 && shutdown_count == 1 && resets > 0 && closed == 9);
    requested_tiles = 2;
    assert(vise_plugin_init(&host, &info) == VISE_OK);
    fake_ui(); step(); assert(icons == 5 && tiles[1].id == 102 && tiles[2].id == 0);
    // Close before a queued bind lands. The following tick must restore it.
    defer_bind = true; selected = 100; step(); step(); step();
    assert(display == 90 && pending_bind == 44);
    finish(test_time); step(); assert(display == 90 && !pending_bind);
    // The engine can assign a new stock screen on quick reopen.
    defer_bind = false; display = 92;
    selected = 100; step(); step(); step(); assert(display == 44);
    // Put away with Cross held. A queued launch during ownership and repeats
    // after closing must all be consumed without re-binding the model.
    idle_releases = 0;
    blocked.clear();
    selected = 100; running = 0; exit_held = true; step();
    assert(!active_mode && !running && !overlay && display == 92 && idle_releases == 1);
    for (uint32_t group : {0u,2u}) {
        assert(blocked.count({group,0xDC264018u}));
        assert(blocked.count({group,0xC7B5340Au}));
    }
    for (auto elapsed : {16, 300, 400}) {
        selected = 100; blocked.clear(); step(elapsed);
        assert(!selected && !running && !overlay && display == 92);
        assert(blocked.count({0,0xC7B5340Au}));
    }
    assert(idle_releases == 4);
    exit_held = false;
    selected = 100; step(32);
    assert(!selected && !running && !overlay && display == 92);
    step(230);
    selected = 100; step(); step(); step();
    assert(running == 1 && overlay == 100 && display == 44);
    // Closing with the trigger chord has no held Accept. Allow a deliberate
    // new launch after the exit tail even if the old texture is retiring.
    running = 0; step();
    selected = 100; step();
    assert(!running && !selected && !overlay && display == 92);
    step(220);
    selected = 100; step(); step(); step();
    assert(running == 1 && overlay == 100 && display == 44);
    // Lost hand slots while the same phone stays attached, followed by a
    // missing prop. Never light a different player's nearby phone.
    prop = false;
    attached_to_player = true;
    step(); assert(phone_ready && display == 44);
    attached_to_player = false;
    near_item = true;
    step(); assert(!phone_ready && display == 92);
    const auto scans = nearby_checks;
    step(50); assert(!phone_ready && nearby_checks == scans);
    ped_item = true; item_model = 98;
    step(300); assert(!phone_ready && display == 92);
    item_model = 19;
    step(); step(); step(); assert(phone_ready && display == 44);
    // A zero model query can reuse the verified model for this player only.
    phone_model = 0; step(); assert(phone_ready);
    phone_model = 19;
    ped_item = false; step(); assert(!phone_ready && display == 92);
    // Simulate a new iFruit instance with no left/right handle or cached object.
    handset = {};
    attached_to_player = true;
    step(); step(); step(); assert(phone_ready && display == 44 && nearby_checks > scans);
    attached_to_player = false;
    via_parent = true; step(); assert(phone_ready && display == 44);
    other_player = true; step(); assert(!phone_ready && display == 92);
    via_parent = other_player = near_item = false;
    finish(test_time); step(510);

    // Continued: the right hand has a GUID, but GET_ENTITY_MODEL returns
    // zero. Never touch the display without both a full key and confirmation.
    handset = {};
    prop = in_right = true;
    item_model = 0;
    selected = 100; step();
    assert(!direct_checks && !phone_ready && display == 92); // truncated key
    phone_model = full_phone;
    model_call_failed = true; step();
    model_call_failed = false; item_model = full_phone ^ (1ull << 40); step();
    assert(!direct_checks && !phone_ready && display == 92);
    item_model = 0;
    step(); step(50);
    assert(direct_checks == 1 && !phone_ready && display == 92);
    direct_match = true;
    step(250); step(); step();
    assert(phone_ready && display == 44 && !recovery_hud && direct_checks == 4);
    // Verify every tick. Loss of the GUID must detach the restored phone.
    direct_match = false; step();
    assert(!phone_ready && display == 92);
    const auto checked = direct_checks;
    prop = false; near_item = true; attached_to_player = true; step(1300);
    assert(direct_checks == checked && !phone_ready && recovery_hud);
    near_item = attached_to_player = false;
    direct_match = ped_item = true;
    step(); step(); step();
    assert(phone_ready && display == 44 && !recovery_hud);
    finish(test_time); step(510);
    in_right = direct_match = ped_item = false;
    item_model = phone_model = 19;

    // Reproduce four consecutive tile launches without a phone in either
    // hand. Do not start playback on a stale frame or a staged canvas.
    for (int attempt = 0; attempt < 4; ++attempt) {
        const auto opens = player_opens;
        selected = 100; step(); step(1100);
        assert(!phone_ready && !request_hud);
        hold_frame = true; step(110);
        assert(request_hud && !phone_ready && !hud.visible && !generation);
        hold_frame = false; step(); assert(hud.visible && !phone_ready);
        render(nullptr, &d); step();
        assert(phone_ready && recovery_hud && running == 1 && overlay == 100);
        for (int i = 0; i < 16; ++i) { step(400); render(nullptr, &d); }
        assert(phone_ready && running == 1 && player_opens == opens + 1);
        // A real phone may arrive mid-session. Wait for the worker's new
        // projection, then do the normal three-frame display warm-up.
        hold_frame = true; prop = true; step();
        assert(!request_hud && !hud.visible && !phone_ready && display == 92);
        hold_frame = false; step(); step(); step();
        assert(phone_ready && display == 44 && player_opens == opens + 1);
        prop = false; step(); step(1250);
        assert(!phone_ready && display == 92 && hud.visible);
        render(nullptr, &d); step(); assert(phone_ready);
        running = 0; step(); render(nullptr, &d);
        assert(!hud.visible && !active_mode && !overlay && display == 92);
        step(510);
    }
    // No VISE draw callback. Only a successful native sprite can unpause.
    selected = 100; step(); step(1250);
    fail_sprite = true; step(510);
    assert(!phone_ready && hud.fallback && running == 1);
    fail_sprite = false; step();
    assert(phone_ready && !hud.visible && recovery_hud);
    home = false; step(); assert(!running && !overlay && !recovery_hud);
    home = true; step(510);
    // Digamma still only binds the actual handset.
    selected = 102; step(); step(1400); assert(running == 5 && !recovery_hud);
    prop = true; step(); step(); step(); assert(display == 44);
    vise_plugin_shutdown(&host);
    assert(!running && display == 92 && !overlay && allocated == deallocated);
    assert(removed == 5 && shutdown_count == 2);
    std::puts("PASS: VISE ABI, phone recovery, delayed binds, model ticks, failed uploads, HUD, pause, put away, re-open, restore and shutdown.");
}
