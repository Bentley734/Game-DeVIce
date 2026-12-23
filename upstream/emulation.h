#ifndef DIGAMMA_EMULATION_H
#define DIGAMMA_EMULATION_H

#include <stddef.h>
#include <stdint.h>

#include "audio_input.h"
#include "gb_core.h"

enum digamma_button {
    DIGAMMA_RIGHT = GB_CORE_RIGHT, DIGAMMA_LEFT = GB_CORE_LEFT,
    DIGAMMA_UP = GB_CORE_UP, DIGAMMA_DOWN = GB_CORE_DOWN,
    DIGAMMA_A = GB_CORE_A, DIGAMMA_B = GB_CORE_B,
    DIGAMMA_SELECT = GB_CORE_SELECT, DIGAMMA_START = GB_CORE_START,
    DIGAMMA_X = 1u << 8, DIGAMMA_Y = 1u << 9,
    DIGAMMA_L = 1u << 10, DIGAMMA_R = 1u << 11,
    DIGAMMA_C = 1u << 12, DIGAMMA_Z = 1u << 13,
    DIGAMMA_MODE = 1u << 14,
};

struct digamma_video {
    const uint8_t *rgba;
    unsigned width, height;
    size_t pitch;
};

struct digamma_battery {
    uint8_t *data;
    size_t size;
};

struct digamma_core {
    /* ROM storage belongs to the caller and stays alive until close. */
    int (*load)(const uint8_t *rom, size_t size);
    void (*frame)(uint16_t keys);
    /* Borrow row-major RGBA and opaque battery bytes from the running core. */
    struct digamma_video (*video)(void);
    double (*rate)(void);
    struct digamma_battery (*battery)(void);
    void (*close)(void);
    void (*set_audio)(digamma_audio_sink sink);
    void (*frame_with_video)(uint16_t keys, int draw_video);
    size_t (*state_size)(void);
    int (*state_write)(void *data, size_t size);
    int (*state_read)(const void *data, size_t size);
};

enum digamma_system {
    DIGAMMA_UNKNOWN, DIGAMMA_GB, DIGAMMA_GBA, DIGAMMA_NES,
    DIGAMMA_SNES, DIGAMMA_GENESIS,
};

enum digamma_system digamma_rom_system(const char *name);
int digamma_load(enum digamma_system system, const char *rom_path, const char *save_path);
const char *digamma_load_message(enum digamma_system system, int status);
void digamma_frame(uint16_t keys);
void digamma_frame_with_video(uint16_t keys, int draw_video);
void digamma_set_audio_sink(digamma_audio_sink sink);
double digamma_frame_seconds(void);
struct digamma_video digamma_pixels(void);
/* Native snapshots are taken between frames. Use a malloc-aligned buffer
   of exactly digamma_state_size() bytes (zero means unsupported). Only restore
   verified snapshots for this ROM and build. Battery RAM stays current. */
size_t digamma_state_size(void);
int digamma_state_write(void *data, size_t size);
int digamma_state_read(const void *data, size_t size);
int digamma_save(void);
void digamma_close(void);

#endif
