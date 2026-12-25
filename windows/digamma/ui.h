/* SPDX-License-Identifier: GPL-3.0-or-later */
#pragma once
#include "emulation.h"
#include "rom_library.h"
#include "player.h"

enum screen { HOME, LIBRARY, SETTINGS, PLAY };
/* The first PREF_COUNT IDs are byte offsets in preferences.bin. */
enum option {
    THEME, SCALING, VIDEO, SWAP, MUTE, LEGACY_BACKEND, MENU_STYLE, GTA_STICKS,
    SPEED,
    /* The volume row uses the existing mute flag and remembers the last gain. */
    VOLUME, PREF_COUNT,
    FAST_MODE = PREF_COUNT, OPTION_IDS
};
/* Keep the old backend byte for existing profiles. Mute and volume share a row. */
enum { OPTIONS = OPTION_IDS - 2 };
enum { VOLUME_STEPS = 20 };
enum tool { SLOT_AUTO, SLOT_ONE, SLOT_TWO, SLOT_THREE, TOOL_VOLUME, TOOL_SPEED, TOOL_COUNT };
/* Stored IDs and artwork resource order are stable, including Plain at 2. */
enum game_skin {
    SKIN_BLACK, SKIN_PINK, SKIN_PLAIN, SKIN_PIKACHU, SKIN_BULBASAUR,
    SKIN_CHARMANDER, SKIN_SQUIRTLE, SKIN_RAYQUAZA_SP, SKIN_COUNT
};
/* Append new styles to preserve stored menu selections. */
enum menu_style {
    IPHONE, IPHONE_DARK, LIQUID_GLASS, LIQUID_GLASS_DARK, GOLDEN_HOUR, VICE_PINK,
    GOLDEN_HOUR_DARK, VICE_PINK_DARK, MENU_STYLES
};
enum { ROWS = 7, SYSTEMS = DIGAMMA_SECTION_COUNT };

/* Keep related settings together without changing saved IDs. */
static inline enum option option_at_row(int row)
{
    static const enum option order[] = {
        MENU_STYLE, THEME, SCALING, VIDEO, SWAP, GTA_STICKS, SPEED, FAST_MODE, MUTE
    };
    _Static_assert(sizeof order / sizeof *order == OPTIONS, "List each setting");
    return order[row];
}

struct ui {
    enum screen page;
    int cursor, first, section, counts[SYSTEMS], pad;
    const char **games; /* Entries for the active shelf, borrowed until refresh. */
    uint8_t prefs[PREF_COUNT];
    char loaded[DIGAMMA_PATH_CAP], notice[200];
    int help, pad_shortcuts, pad_hint;
    char recent[DIGAMMA_PATH_CAP];
    int tools, tool, confirm, fast, fast_toggle;
    char feedback[128];
};

/* Quick Resume, when available, precedes all systems. Settings is always last. */
static inline int first_system_row(const struct ui *u)
{
    return u->loaded[0] || u->recent[0];
}

/* IDs 0, 1 and 2 must continue to mean 2x, 4x and 8x on disk. */
enum { FAST_COUNT = 5, FAST_TOGGLE_BIT = 0x80 };
static const struct { unsigned halves; const char *label; } speeds[FAST_COUNT] = {
    {4,"2x"}, {8,"4x"}, {16,"8x"}, {3,"1.5x"}, {6,"3x"}
};
static inline const char *speed_label(const struct ui *u) { return speeds[u->prefs[SPEED]].label; }
static inline unsigned fast_frames(const struct ui *u, unsigned *carry)
{
    if (!u->fast) { *carry = 0; return 1; }
    unsigned halves = speeds[u->prefs[SPEED]].halves + *carry;
    *carry = halves & 1;
    return halves / 2;
}
static inline int gta_buttons(const struct ui *u)
{
    return u->page == PLAY && !u->pad_shortcuts && u->prefs[GTA_STICKS];
}
static inline unsigned volume_level(const struct ui *u)
{
    return u->prefs[MUTE] ? 0 : u->prefs[VOLUME]*5u;
}

int view_init(const wchar_t *root);
void view_destroy(void);
const uint8_t *view_draw(const struct ui *ui, struct digamma_video video);
