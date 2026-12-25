/* SPDX-License-Identifier: GPL-3.0-or-later */
#pragma once
#include "skin_png.h"

struct skin {
    const wchar_t *name;
    const struct layout *layout;
    const uint8_t *art;
};

int pc_skins_init(const wchar_t *root);
void pc_skins_destroy(void);
int pc_skins_scan(int force);
int pc_skin_count(void);
int pc_skin_find(const wchar_t *name);
const struct skin *pc_skin_get(int index);
