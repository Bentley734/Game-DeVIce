/* Digamma's shared game tools. SPDX-License-Identifier: GPL-3.0-or-later */
#pragma once
#include <stddef.h>
#include <stdint.h>

enum { PC_STATE_WIDTH = 120, PC_STATE_HEIGHT = 80 };

int pc_state_available(void);
/* Slot 0 is Quick Resume. Slots 1-3 are manual. Success yields a tightly
 * packed RGBA preview, a NUL-terminated timestamp and a return value of 0. */
int pc_state_preview(int slot, uint8_t *rgba, char *time_text, size_t capacity);
