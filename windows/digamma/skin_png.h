/* SPDX-License-Identifier: GPL-3.0-or-later */
#pragma once
#include <stdint.h>
#include <stddef.h>

struct layout { int art_height, x, y, w, h; };

/* Owned, opaque BGRA rows at phone width, bottom aligned. Free with free(). */
uint8_t *skin_png_load(const wchar_t *path, struct layout *layout);
