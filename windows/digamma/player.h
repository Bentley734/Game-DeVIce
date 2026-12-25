/* Digamma's Windows phone framebuffer. SPDX-License-Identifier: GPL-3.0-or-later */
#pragma once
#include <stdint.h>
#include <windows.h>
#include <xinput.h>

enum { PC_WIDTH = 864, PC_HEIGHT = 1536 };

#ifdef __cplusplus
extern "C" {
#endif

/* All calls run on the shared emulation worker. dir is the UTF-8 library
 * root. machine remains borrowed until close. An open result of 1 succeeds.
 * Pass a zeroed pad for keyboard only and NULL while unfocused.
 * tick takes monotonic seconds and returns -1 to leave, 0 for no update or
 * 1 for a new 864 x 1536 top-down BGRX frame valid until tick or close. */
int dg_ui_open(const char *dir, void *machine);
int dg_ui_tick(double now, const XINPUT_GAMEPAD *pad, const uint8_t **frame);
/* Offscreen integration tests use the same tick without global keyboard polling. */
int dg_ui_tick_simulated(double now, const XINPUT_GAMEPAD *pad, const uint8_t **frame);
int dg_ui_sticks(void);
void dg_ui_close(void);

#ifdef __cplusplus
}
#endif
