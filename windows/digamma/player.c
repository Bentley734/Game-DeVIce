/* Windows Digamma application. SPDX-License-Identifier: GPL-3.0-or-later */
#include "ui.h"
#include "digamma_controls.h"
#include "save_file.h"
#include "states.h"
#include "skins.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>
#include "../../src/access/windows_paths.h"

/* The Rust worker owns the only active cartridge, its audio queue, save
 * files and state previews. It lends this UI the same Machine as the GBC. */
extern int gd_shared_load(void *machine, const char *key, int resume);
extern void gd_shared_unload(void *machine);
extern int gd_shared_save(void *machine);
extern void gd_shared_sound(void *machine, int on, float volume);
extern int gd_shared_scan(void *machine, char *keys, size_t stride, size_t count);
extern int gd_shared_recent(void *machine, char *key, size_t capacity);
extern int gd_shared_slot(void *machine, int slot, int action);
extern int gd_shared_preview(void *machine, int slot, uint8_t *rgba, char *stamp, size_t capacity);

enum {
    CONFIRM = 1 << 16, BACK = 1 << 17, REFRESH = 1 << 18, HELP = 1 << 19,
    TOGGLE_AUDIO = 1 << 20, EXIT_APP = 1 << 21,
    PAD_L3 = 1 << 22, PAD_R3 = 1 << 23, PAD_LT = 1 << 24,
    PAD_X = 1 << 25, PAD_Y = 1 << 26, PAD_LB = 1 << 27, PAD_RB = 1 << 28,
    PAD_PROFILE = PAD_X | PAD_Y | PAD_LB | PAD_RB | PAD_LT,
    OPEN_TOOLS = 1u << 30, FAST_FORWARD = 1u << 31
};

static struct ui ui;
/* Cartridge keys are UTF-8. Use the full path capacity, not the legacy
 * 255-byte filename limit, to accommodate Unicode cartridge names. */
static char (*games)[DIGAMMA_PATH_CAP];
static size_t game_count, game_capacity;
static void *machine;
static char settings[DIGAMMA_PATH_CAP];
static int focused, armed, dirty, previous_page, has_states;
static unsigned previous, edges;
static double next_frame, next_save, next_video, repeat;
static int pad_chord, genesis_pad;
static enum { R3_IDLE, R3_PENDING, R3_FAST } r3;
static double r3_down;
static unsigned half_frame;
static int fast_latched, original_lb;
static unsigned pad_wait_release;
static double hint_until;
static const uint8_t choices[PREF_COUNT] = {SKIN_COUNT, 2, 2, 2, 2, 2, MENU_STYLES, 2, FAST_COUNT, VOLUME_STEPS+1};
static double next_resume, feedback_until, tools_repeat;
static int state_dirty;
static double next_skin_scan;
/* Keep the legacy byte profile for built-ins. The sorted position of a PNG
 * is transient, so custom profiles store the filename stem in UTF-16. */
struct custom_profile_v1 {
    uint8_t prefs[7], version;
    wchar_t name[MAX_PATH];
};
struct custom_profile_v2 {
    uint8_t prefs[8], version;
    wchar_t name[MAX_PATH];
};
struct custom_profile {
    uint8_t prefs[PREF_COUNT], version;
    wchar_t name[MAX_PATH];
};
static wchar_t preferred_skin[MAX_PATH];

static void refresh_skins(double now, int force)
{
    if (pc_skins_scan(force)) dirty = 1;
    if (preferred_skin[0]) ui.prefs[THEME] = pc_skin_find(preferred_skin);
    next_skin_scan = now + 0.8;
}

static void notice(const char *message)
{
    snprintf(ui.notice, sizeof ui.notice, "%s", message);
    dirty = 1;
}

static int reserve_games(size_t count)
{
    if (count <= game_capacity) return 1;
    if (count > SIZE_MAX / sizeof *games || count > SIZE_MAX / sizeof *ui.games) return 0;
    char (*rows)[DIGAMMA_PATH_CAP] = malloc(count * sizeof *rows);
    const char **shelf = malloc(count * sizeof *shelf);
    if (!rows || !shelf) {
        free(rows);
        free(shelf);
        return 0;
    }
    free(games);
    free(ui.games);
    games = rows;
    ui.games = shelf;
    game_capacity = count;
    return 1;
}

static void scan(void)
{
    memset(ui.counts, 0, sizeof ui.counts);
    ui.recent[0] = 0;
    /* Use the handheld's UTF-8, slash-separated keys. An ordinary scan
     * needs one pass. If the library has grown, retry with room for all
     * cartridges, even when there are more than the old 256-entry cap. */
    game_count = 0;
    if (!reserve_games(DIGAMMA_ROM_LIMIT)) {
        notice("Not enough memory to open the library.");
        return;
    }
    int total = gd_shared_scan(machine,(char *)games,sizeof *games,game_capacity);
    if (total > 0 && (size_t)total > game_capacity) {
        if (!reserve_games((size_t)total)) {
            notice("Not enough memory to open the library.");
            return;
        }
        total = gd_shared_scan(machine,(char *)games,sizeof *games,game_capacity);
    }
    if (total < 0) {
        notice("Can't read the roms folder.");
        return;
    }
    game_count = min((size_t)total,game_capacity);
    char key[DIGAMMA_PATH_CAP] = {0};
    int recent = !gd_shared_recent(machine,key,sizeof key);
    for (size_t i = 0; i < game_count; ++i) {
        enum digamma_section section = digamma_rom_section(games[i]);
        if ((unsigned)section >= SYSTEMS) continue;
        ++ui.counts[section];
        if (recent && !strcmp(key,games[i])) strcpy(ui.recent,games[i]);
    }
    if ((size_t)total > game_count) notice("The library changed during scanning. Refresh to see all cartridges.");
}

static void open_shelf(int section)
{
    ui.page = LIBRARY;
    ui.section = section;
    ui.cursor = ui.first = 0;
    int n = 0;
    for (size_t i = 0; i < game_count; ++i)
        if ((int)digamma_rom_section(games[i]) == section) ui.games[n++] = games[i];
}

static void load_preferences(void)
{
    /* Read once. Old custom profiles place the version byte immediately
     * after their last option. Never interpret that byte as a new setting. */
    const uint8_t default_level = VOLUME_STEPS / 2;
    ui.prefs[VOLUME] = default_level;
    FILE *file = fopen(settings,"rb");
    if (!file) return;
    union {
        struct custom_profile_v1 v1;
        struct custom_profile_v2 v2;
        struct custom_profile v3;
        uint8_t bytes[sizeof(struct custom_profile)+1];
    } data = {0};
    size_t size = fread(data.bytes,1,sizeof data.bytes,file);
    int failed = ferror(file);
    fclose(file);
    if (failed) return;
    const wchar_t *name = NULL;
    if (size == sizeof data.v1 && data.v1.version == 1) {
        size = sizeof data.v1.prefs;
        name = data.v1.name;
    } else if (size == sizeof data.v2 && data.v2.version == 2) {
        size = sizeof data.v2.prefs;
        name = data.v2.name;
    } else if (size == sizeof data.v3 && data.v3.version == 3) {
        size = sizeof data.v3.prefs;
        name = data.v3.name;
    } else if (size != 6 && size != 7 && size != 8 && size != PREF_COUNT) return;
    if (name && !name[MAX_PATH-1]) wcscpy(preferred_skin,name);
    /* Keep profile lengths and the UTF-16 skin offset unchanged. */
    if (size > SPEED && (data.bytes[SPEED] & ~FAST_TOGGLE_BIT) < FAST_COUNT) {
        ui.fast_toggle = !!(data.bytes[SPEED] & FAST_TOGGLE_BIT);
        data.bytes[SPEED] &= ~FAST_TOGGLE_BIT;
    }
    for (size_t i = 0; i < size; ++i)
        if (data.bytes[i] < choices[i]) ui.prefs[i] = data.bytes[i];
    /* Zero is reserved. Mute has its own flag and remembers the nonzero gain. */
    if (!ui.prefs[VOLUME]) ui.prefs[VOLUME] = default_level;
    if (preferred_skin[0]) refresh_skins(0,0);
}

int dg_ui_open(const char *dir, void *shared)
{
    wchar_t root[DIGAMMA_PATH_CAP];
    if (machine || !shared || !dir || !*dir || strlen(dir) >= DIGAMMA_PATH_CAP-32 ||
        !gd_widen(dir,root,DIGAMMA_PATH_CAP) || !view_init(root)) return 0;
    snprintf(settings, sizeof settings, "%s\\preferences.bin", dir);
    machine = shared;
    ui = (struct ui){0};
    preferred_skin[0] = 0;
    focused = armed = previous = edges = state_dirty = has_states = 0;
    repeat = next_skin_scan = 0;
    load_preferences();
    scan();
    dirty = 1;
    return 1;
}

/* State storage and its compatibility checks live entirely on the shared
 * worker. Avoid probing state size on every preview redraw. */
int pc_state_available(void) { return has_states; }
static int pc_state_save(int slot) { return gd_shared_slot(machine,slot,1); }
static int pc_state_load(int slot) { return gd_shared_slot(machine,slot,2); }
static int pc_state_exists(int slot) { return gd_shared_slot(machine,slot,0) > 0; }
static const char *pc_state_error(void)
{
    return has_states ? "Could not save or restore this state. Check the cartridge and saves folder."
                      : "Save states are unavailable for this cartridge.";
}

int pc_state_preview(int slot, uint8_t *rgba, char *stamp, size_t capacity)
{
    if (!has_states || !capacity) return -1;
    stamp[0] = 0;
    int result = gd_shared_preview(machine,slot,rgba,stamp,capacity);
    stamp[capacity-1] = 0;
    return result;
}

static int save(void)
{
    if (ui.loaded[0] && gd_shared_save(machine)) {
        notice("Save failed. Check the saves folder before switching games.");
        return 0;
    }
    return 1;
}

static void sound(int on)
{
    if (ui.loaded[0]) gd_shared_sound(machine,on,volume_level(&ui) / 100.f);
}

static void unload(void)
{
    if (!ui.loaded[0]) return;
    sound(0);
    gd_shared_unload(machine);
    ui.loaded[0] = 0;
    has_states = state_dirty = 0;
}

static int load(const char *key)
{
    if (!strcmp(key, ui.loaded)) return 1;
    if (!save()) return 0;
    unload();
    /* Both apps resume a matching cartridge when a valid checkpoint exists. */
    if (gd_shared_load(machine,key,1)) {
        notice("Could not start this cartridge. Check the ROM and its save file.");
        return 0;
    }
    strcpy(ui.loaded,key);
    has_states = digamma_state_size() != 0;
    return 1;
}

static void focus_play(double now)
{
    half_frame = fast_latched = original_lb = 0;
    armed = ui.help = edges = 0;
    ui.tools = ui.confirm = ui.fast = 0;
    ui.feedback[0] = 0;
    ui.pad_shortcuts = pad_chord = 0;
    r3 = R3_IDLE;
    pad_wait_release = 0;
    /* Resume can follow browsing a different system's shelf. */
    genesis_pad = digamma_rom_section(ui.loaded) == DIGAMMA_SECTION_GENESIS;
    ui.pad_hint = ui.pad;
    hint_until = ui.pad ? now + 3.0 : 0;
    next_frame = next_video = now;
    next_save = now + 5;
    next_resume = now + 30;
    dirty = 1;
}

static void checkpoint(void)
{
    if (!state_dirty || !pc_state_available()) return;
    if (pc_state_save(0)) notice(pc_state_error());
    else state_dirty = 0;
}

static void pause_game(void)
{
    sound(0);
    checkpoint();
    save();
}

void dg_ui_close(void)
{
    if (!machine) return;
    /* The worker performs the final battery save and slot 0 checkpoint. */
    unload();
    view_destroy();
    free(games);
    free(ui.games);
    games = NULL;
    game_count = game_capacity = 0;
    machine = NULL;
    focused = 0;
    ui = (struct ui){0};
}

static void store_preferences(void)
{
    struct custom_profile profile = {.version = 3};
    memcpy(profile.prefs,ui.prefs,PREF_COUNT);
    if (ui.fast_toggle) profile.prefs[SPEED] |= FAST_TOGGLE_BIT;
    if (preferred_skin[0]) {
        profile.prefs[THEME] = SKIN_BLACK;
        wcscpy(profile.name,preferred_skin);
    }
    if (digamma_replace_save(settings,(const uint8_t *)&profile,
                             preferred_skin[0] ? sizeof profile : sizeof ui.prefs))
        notice("Could not save preferences.");
}

static void adjust_volume(int step)
{
    int level = max(0,min(VOLUME_STEPS,(ui.prefs[MUTE] ? 0 : ui.prefs[VOLUME])+step));
    if (level) ui.prefs[VOLUME] = (uint8_t)level;
    ui.prefs[MUTE] = !level;
    store_preferences();
}

static void change(int option, int step)
{
    if (option == FAST_MODE) {
        ui.fast_toggle = !ui.fast_toggle;
        store_preferences();
        return;
    }
    if (option == SPEED) {
        static const uint8_t order[FAST_COUNT] = {3,0,4,1,2};
        for (int i = 0; i < FAST_COUNT; ++i) if (order[i] == ui.prefs[SPEED]) {
            ui.prefs[SPEED] = order[(i+FAST_COUNT+step)%FAST_COUNT];
            break;
        }
        half_frame = 0;
        store_preferences();
        return;
    }
    int count = option == THEME ? pc_skin_count() : choices[option];
    ui.prefs[option] = (ui.prefs[option] + count + step) % count;
    if (option == THEME) {
        int index = ui.prefs[THEME];
        wcscpy(preferred_skin,index < SKIN_COUNT ? L"" : pc_skin_get(index)->name);
    }
    store_preferences();
}

static int menu(unsigned pressed, double now)
{
    if (!pressed) return 0;
    dirty = 1;
    notice("");
    if (pressed & BACK) {
        if (ui.page == HOME) return -1;
        ui.cursor = first_system_row(&ui) + (ui.page == SETTINGS ? SYSTEMS : ui.section);
        ui.page = HOME;
        return 0;
    }
    if (pressed & REFRESH) {
        refresh_skins(now,ui.page == SETTINGS);
        if (ui.page == HOME) {
            /* Keep the same system or Settings selected if the resume row changes. */
            int item = ui.cursor - first_system_row(&ui);
            scan();
            ui.cursor = max(0, item + first_system_row(&ui));
        } else if (ui.page == LIBRARY) {
            scan();
            open_shelf(ui.section);
        }
        return 0;
    }
    int count = ui.page == HOME ? SYSTEMS + 1 + first_system_row(&ui) :
                ui.page == SETTINGS ? OPTIONS : ui.counts[ui.section];
    if (!count) return 0;
    int dy = !!(pressed & DIGAMMA_DOWN) - !!(pressed & DIGAMMA_UP);
    int dx = !!(pressed & DIGAMMA_RIGHT) - !!(pressed & DIGAMMA_LEFT);
    if (ui.page == SETTINGS) {
        for (int row = 0; row < count; ++row) {
            if ((int)option_at_row(row) != ui.cursor) continue;
            ui.cursor = option_at_row((row + count + dy) % count);
            break;
        }
        if (dx && ui.cursor == MUTE) adjust_volume(dx);
        else if (dx || (pressed & CONFIRM)) change(ui.cursor, dx ? dx : 1);
        return 0;
    }
    ui.cursor = (ui.cursor + count + dy) % count;
    if (ui.page == LIBRARY) {
        ui.cursor += dx * ROWS;
        if (ui.cursor < 0) ui.cursor = 0;
        if (ui.cursor >= count) ui.cursor = count - 1;
        ui.first = ui.cursor / ROWS * ROWS;
    }
    if (pressed & CONFIRM) {
        int item = ui.cursor - first_system_row(&ui);
        if (ui.page == HOME && item >= 0 && item < SYSTEMS) open_shelf(item);
        else if (ui.page == HOME && item == SYSTEMS) {
            refresh_skins(now,0);
            ui.page = SETTINGS;
            ui.cursor = option_at_row(0);
        } else if (ui.page == HOME ? (ui.loaded[0] || (ui.recent[0] && load(ui.recent))) :
                                    load(ui.games[ui.cursor])) {
            previous_page = ui.page;
            ui.page = PLAY;
            focus_play(now);
        }
    }
    return 0;
}

/* Resolve physical buttons only after handling the shortcut chord. Keyboard
 * bindings and Start / Select arrive as cartridge bits in either profile. */
static unsigned cartridge_input(unsigned keys, int shortcuts, int genesis)
{
    unsigned input = keys & 0xffff;
    if (genesis && !shortcuts) {
        /* Keep the four matching letters and put C and Z on the bumpers. */
        if (keys & PAD_X)  input |= FB_DIGAMMA_L2;
        if (keys & PAD_Y)  input |= FB_DIGAMMA_R2;
        if (keys & PAD_RB) input |= FB_DIGAMMA_TRIANGLE;
        if (keys & PAD_LB) input |= FB_DIGAMMA_L3;
    } else {
        if (keys & PAD_X)  input |= FB_DIGAMMA_TRIANGLE;
        if (keys & PAD_Y)  input |= FB_DIGAMMA_L3;
        if (keys & PAD_LB) input |= FB_DIGAMMA_L2;
        if (keys & PAD_RB) input |= shortcuts ? DIGAMMA_START : FB_DIGAMMA_R2;
        if (shortcuts && (keys & PAD_LT)) input |= FB_DIGAMMA_R2;
    }
    return input;
}

/* Emit the requested cartridge A/B even if the primary face buttons are
 * swapped. Translate before edge buffering so very short taps survive. */
static unsigned shoulder_aliases(unsigned keys)
{
    if (!gta_buttons(&ui) || ui.tools) return keys;
    if ((keys & PAD_LB) && !original_lb)
        keys = (keys & ~PAD_LB) | (ui.prefs[SWAP] ? DIGAMMA_B : DIGAMMA_A);
    if (keys & PAD_LT)
        keys = (keys & ~PAD_LT) | (ui.prefs[SWAP] ? DIGAMMA_A : DIGAMMA_B);
    return keys;
}

/* The game panel runs under controller lock. Its inputs never reach the
 * cartridge. Wait for every mapped key to come up after closing it. */
static void leave_tools(double now)
{
    ui.tools = ui.confirm = ui.fast = ui.pad_hint = 0;
    ui.feedback[0] = 0;
    armed = previous = edges = 0;
    dirty = 1;
    next_frame = next_video = now;
}

static void game_tools(double now, unsigned keys, unsigned pressed)
{
    unsigned arrows = keys & (DIGAMMA_UP | DIGAMMA_DOWN | DIGAMMA_LEFT | DIGAMMA_RIGHT);
    if (pressed & arrows) tools_repeat = now + .36;
    else if (arrows && now >= tools_repeat) {
        pressed |= arrows;
        tools_repeat = now + .10;
    }
    if (!pressed) return;
    ui.notice[0] = ui.feedback[0] = 0;
    dirty = 1;
    if ((pressed & (OPEN_TOOLS | BACK | DIGAMMA_B)) ||
        (!ui.pad_shortcuts && (pressed & PAD_LT))) {
        if (ui.confirm) ui.confirm = 0;
        else leave_tools(now);
        return;
    }
    int dy = !!(pressed & DIGAMMA_DOWN) - !!(pressed & DIGAMMA_UP);
    int dx = !!(pressed & DIGAMMA_RIGHT) - !!(pressed & DIGAMMA_LEFT);
    if (dy || dx) ui.confirm = 0;
    if (dy) {
        ui.tool = (ui.tool + TOOL_COUNT + dy) % TOOL_COUNT;
        return;
    }
    int select = !!(pressed & (DIGAMMA_A | CONFIRM));
    if (ui.tool == TOOL_VOLUME) {
        if (dx) adjust_volume(dx);
        else if (select || (pressed & TOGGLE_AUDIO)) change(MUTE,1);
        return;
    }
    if (ui.tool == TOOL_SPEED) {
        if (dx || select) change(SPEED,dx ? dx : 1);
        return;
    }
    int write = !!(pressed & (PAD_X | FB_DIGAMMA_L3));
    if (!select && !write) return;
    if (!pc_state_available()) {
        notice(pc_state_error());
        return;
    }
    if (write && ui.tool == SLOT_AUTO) {
        notice("Quick Resume saves automatically. Choose slot 1, 2 or 3 to save by hand.");
        return;
    }
    int exists = pc_state_exists(ui.tool);
    if (!write && !exists) {
        notice("This slot is empty.");
        return;
    }
    int action = write ? 1 : 2;
    if (exists && ui.confirm != action) {
        ui.confirm = action;
        return;
    }
    ui.confirm = 0;
    if (write) {
        if (pc_state_save(ui.tool)) notice(pc_state_error());
        else snprintf(ui.feedback,sizeof ui.feedback,"Saved to slot %d",ui.tool);
    } else {
        if (pc_state_load(ui.tool)) {
            notice(pc_state_error());
            return;
        }
        state_dirty = 0;
        leave_tools(now);
        strcpy(ui.feedback,"State restored");
        feedback_until = now + 1.6;
        next_resume = now + 30;
    }
}

static void play(double now, unsigned keys, unsigned pressed)
{
    /* Keep physical stick clicks distinct from keyboard shortcuts. Both
     * clicks must be released before either can act on its own again. */
    unsigned sticks = keys & (PAD_L3 | PAD_R3);
    pad_wait_release &= keys;
    if (sticks == (PAD_L3 | PAD_R3) && !pad_chord) {
        /* A held R must not turn into Start when the profile changes. */
        unsigned changed = genesis_pad ? PAD_PROFILE : PAD_RB | PAD_LT;
        if (ui.prefs[GTA_STICKS]) changed |= PAD_LB;
        pad_wait_release = keys & changed;
        edges = half_frame = fast_latched = original_lb = 0;
        pad_chord = 1;
        r3 = R3_IDLE;
        ui.pad_shortcuts = !ui.pad_shortcuts;
        hint_until = 0;
        if (ui.tools) {
            leave_tools(now);
            return;
        }
    }
    /* Also teach the shortcut when a keyboard player picks up a pad. */
    if (!hint_until && (ui.pad || pad_chord)) {
        dirty = ui.pad_hint = 1;
        hint_until = now + 3.0;
    }
    int toggle_fast = !!(pressed & FAST_FORWARD);
    if (pad_chord) {
        if (!sticks) pad_chord = 0;
    } else if (!ui.tools) {
        /* Give L3 + R3 priority. Only a short, released click can mean Back. */
        if (pressed & PAD_R3) {
            r3 = R3_PENDING;
            r3_down = now;
        }
        if (r3 == R3_PENDING && now - r3_down >= .28) r3 = R3_FAST;
        if (!(sticks & PAD_R3)) {
            if (r3 == R3_PENDING && ui.pad_shortcuts) pressed |= BACK;
            else if (r3 != R3_IDLE) toggle_fast = 1;
            r3 = R3_IDLE;
        }
        if (ui.pad_shortcuts && (sticks & PAD_L3)) {
            keys |= HELP;
            if (pressed & PAD_LT) {
                pressed |= TOGGLE_AUDIO;
                pad_wait_release |= PAD_LT;
                edges &= ~PAD_LT;
            }
        }
    }
    if (ui.pad_hint && now >= hint_until) {
        ui.pad_hint = 0;
        dirty = 1;
    }
    if (ui.tools) {
        game_tools(now, keys, pressed);
        return;
    }
    if (ui.feedback[0] && now >= feedback_until) {
        ui.feedback[0] = 0;
        dirty = 1;
    }
    if (pressed & PAD_LB) original_lb = !pad_chord && !!(sticks & PAD_L3);
    if ((pressed & OPEN_TOOLS) || (!ui.pad_shortcuts && !pad_chord && (pressed & PAD_LT)
                                  && (!gta_buttons(&ui) || (sticks & PAD_L3)))) {
        sound(0);
        half_frame = fast_latched = original_lb = 0;
        r3 = R3_IDLE;
        ui.tools = dirty = 1;
        ui.confirm = ui.help = ui.pad_hint = ui.fast = edges = 0;
        if (ui.tool < SLOT_ONE || ui.tool > SLOT_THREE) ui.tool = SLOT_ONE;
        ui.feedback[0] = ui.notice[0] = 0;
        tools_repeat = now + .36;
        return;
    }
    if (pressed & BACK) {
        notice("");
        pause_game();
        ui.page = previous_page;
        /* A held emulator B must never become a second Back in the library. */
        armed = previous = edges = 0;
        ui.help = ui.pad_hint = ui.pad_shortcuts = 0;
        return;
    }
    int help = !!(keys & HELP);
    if (help) {
        fast_latched = 0;
        r3 = R3_IDLE;
    } else if (ui.fast_toggle && toggle_fast && !pad_chord) fast_latched = !fast_latched;
    int fast = !help && (ui.fast_toggle ? fast_latched : ((keys & FAST_FORWARD) || r3 == R3_FAST));
    if (pressed & TOGGLE_AUDIO) change(MUTE, 1);
    if (ui.help != help || ui.fast != fast || (pressed & TOGGLE_AUDIO)) {
        if (ui.fast != fast) half_frame = 0;
        ui.help = help;
        ui.fast = fast;
        sound(!help && !fast && !ui.prefs[MUTE]);
        edges = 0;
        dirty = 1;
        next_frame = next_video = now;
    }
    if (ui.help) return;
    edges |= shoulder_aliases(pressed & (0xffff | PAD_PROFILE) & ~pad_wait_release);
    if (now - next_frame > 0.15) next_frame = now;
    if (now >= next_frame) {
        unsigned input = cartridge_input(shoulder_aliases(keys & ~pad_wait_release) | edges, ui.pad_shortcuts, genesis_pad);
        if (ui.prefs[SWAP]) {
            unsigned a = input & DIGAMMA_A, b = input & DIGAMMA_B;
            input = (input & ~(DIGAMMA_A | DIGAMMA_B)) | (a ? DIGAMMA_B : 0) | (b ? DIGAMMA_A : 0);
        }
        edges = 0;
        /* Advance a bounded batch per normal frame. Avoid queuing sped-up
         * audio, and let native cores skip rendering intermediate frames. */
        unsigned frames = fast_frames(&ui,&half_frame);
        for (unsigned i = 0; i < frames; ++i)
            digamma_frame_with_video((uint16_t)input,i+1 == frames);
        state_dirty = 1;
        next_frame += digamma_frame_seconds();
        if (!ui.prefs[VIDEO] || now >= next_video) {
            dirty = 1;
            next_video = now + 0.032;
        }
    }
    if (now >= next_save) {
        save();
        next_save = now + 5;
    }
    if (now >= next_resume) {
        checkpoint();
        next_resume = now + 30;
    }
}

static int down(int vk) { return GetAsyncKeyState(vk) < 0; }

static unsigned gamepad_input(const XINPUT_GAMEPAD *p, enum screen page)
{
    const WORD b = p->wButtons;
    unsigned pad = 0;
    /* Stick motion must not navigate, steer, or block the release gate. */
    if (b & XINPUT_GAMEPAD_DPAD_UP)    pad |= DIGAMMA_UP;
    if (b & XINPUT_GAMEPAD_DPAD_DOWN)  pad |= DIGAMMA_DOWN;
    if (b & XINPUT_GAMEPAD_DPAD_LEFT)  pad |= DIGAMMA_LEFT;
    if (b & XINPUT_GAMEPAD_DPAD_RIGHT) pad |= DIGAMMA_RIGHT;
    if (b & XINPUT_GAMEPAD_A) pad |= page == PLAY ? DIGAMMA_A : DIGAMMA_A | CONFIRM;
    if (b & XINPUT_GAMEPAD_B) pad |= page == PLAY ? DIGAMMA_B : BACK;
    if (b & XINPUT_GAMEPAD_X) pad |= page == PLAY ? PAD_X : FB_DIGAMMA_TRIANGLE;
    if (b & XINPUT_GAMEPAD_Y) pad |= page == PLAY ? PAD_Y : REFRESH;
    if (b & XINPUT_GAMEPAD_LEFT_SHOULDER) pad |= page == PLAY ? PAD_LB : FB_DIGAMMA_L2;
    if (b & XINPUT_GAMEPAD_RIGHT_SHOULDER) pad |= page == PLAY ? PAD_RB : DIGAMMA_START;
    if (b & XINPUT_GAMEPAD_START) pad |= DIGAMMA_START;
    if (b & XINPUT_GAMEPAD_BACK) pad |= DIGAMMA_SELECT;
    if (b & XINPUT_GAMEPAD_RIGHT_THUMB) pad |= page == PLAY ? PAD_R3 : BACK;
    if (b & XINPUT_GAMEPAD_LEFT_THUMB) pad |= page == PLAY ? PAD_L3 : HELP;
    if (p->bLeftTrigger >= 150) pad |= page == PLAY ? PAD_LT : TOGGLE_AUDIO;
    return pad;
}

static unsigned controls(const XINPUT_GAMEPAD *input, int keyboard)
{
    static const struct { int vk; unsigned action; } bindings[] = {
        {VK_UP, DIGAMMA_UP}, {VK_DOWN, DIGAMMA_DOWN}, {VK_LEFT, DIGAMMA_LEFT},
        {VK_RIGHT, DIGAMMA_RIGHT}, {'Z', DIGAMMA_A}, {'X', DIGAMMA_B},
        {'A', FB_DIGAMMA_TRIANGLE}, {'S', FB_DIGAMMA_L3}, {'Q', FB_DIGAMMA_L2},
        {'W', FB_DIGAMMA_R2}, {VK_RETURN, DIGAMMA_START | CONFIRM},
        {VK_SHIFT, DIGAMMA_SELECT}, {VK_BACK, BACK}, {'R', REFRESH},
        {VK_F1, HELP}, {'M', TOGGLE_AUDIO}, {VK_ESCAPE, EXIT_APP},
        {VK_F2, OPEN_TOOLS}, {VK_TAB, FAST_FORWARD}
    };
    unsigned keys = 0, pad = gamepad_input(input, ui.page);
    if (keyboard) {
        for (size_t i = 0; i < ARRAYSIZE(bindings); ++i)
            if (down(bindings[i].vk)) keys |= bindings[i].action;
    }
    if ((pad || keys) && ui.pad != !!pad) {
        ui.pad = !!pad;
        dirty = 1;
    }
    return keys | pad;
}

int dg_ui_sticks(void)
{
    return focused && gta_buttons(&ui) && !ui.tools && !ui.help;
}

static int tick(double now, const XINPUT_GAMEPAD *pad, const uint8_t **frame, int keyboard)
{
    if (!frame || !machine) return -1;
    *frame = NULL;
    if (!pad) {
        /* Don't sample the keyboard, advance the cartridge or send stale
         * controls while another window has focus. Keep menu position. */
        if (focused && ui.page == PLAY) {
            sound(0);
            ui.fast = ui.help = pad_chord = fast_latched = original_lb = 0;
            r3 = R3_IDLE;
            half_frame = pad_wait_release = 0;
        }
        focused = armed = previous = edges = 0;
        return 0;
    }

    if (!focused) {
        focused = dirty = 1;
        if (ui.page == SETTINGS) next_skin_scan = 0;
    }
    if (ui.page == SETTINGS && now >= next_skin_scan) refresh_skins(now,0);
    unsigned held = controls(pad,keyboard);
    /* A held launcher button or menu selection must not reach the game.
     * Allow other keys to work immediately, even before that one releases. */
    static unsigned opening;
    if (!armed) {
        opening = held;
        armed = 1;
        if (ui.page == PLAY && !ui.tools) {
            next_frame = next_video = now;
            sound(!ui.prefs[MUTE]);
        }
    }
    opening &= held;
    held &= ~opening;
    unsigned pressed = held & ~previous;
    previous = held;
    if (pressed & EXIT_APP) return -1;
    if (ui.page == PLAY) play(now,held,pressed);
    else {
        unsigned arrows = held & (DIGAMMA_UP | DIGAMMA_DOWN | DIGAMMA_LEFT | DIGAMMA_RIGHT);
        if (pressed & arrows) repeat = now + .36;
        else if (arrows && now >= repeat) {
            pressed |= arrows;
            repeat = now + .11;
        }
        if (menu(pressed,now) < 0) return -1;
    }
    if (!dirty) return 0;
    dirty = 0;
    struct digamma_video video = {0};
    if (ui.page == PLAY && !ui.tools) video = digamma_pixels();
    *frame = view_draw(&ui,video);
    return 1;
}

int dg_ui_tick(double now, const XINPUT_GAMEPAD *pad, const uint8_t **frame)
{
    return tick(now,pad,frame,1);
}

int dg_ui_tick_simulated(double now, const XINPUT_GAMEPAD *pad, const uint8_t **frame)
{
    return tick(now,pad,frame,0);
}
