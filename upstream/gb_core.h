#ifndef DIGAMMA_GB_CORE_H
#define DIGAMMA_GB_CORE_H

#include <stdint.h>

#include "audio_input.h"

#define GB_CORE_WIDTH 160
#define GB_CORE_HEIGHT 144

enum {
    GB_CORE_RIGHT = 1u << 0,
    GB_CORE_LEFT = 1u << 1,
    GB_CORE_UP = 1u << 2,
    GB_CORE_DOWN = 1u << 3,
    GB_CORE_A = 1u << 4,
    GB_CORE_B = 1u << 5,
    GB_CORE_SELECT = 1u << 6,
    GB_CORE_START = 1u << 7
};

enum gb_core_load_status {
    GB_CORE_LOAD_OK,
    GB_CORE_LOAD_ARGS,
    GB_CORE_LOAD_ROM_OPEN,
    GB_CORE_LOAD_ROM_READ,
    GB_CORE_LOAD_ARCHIVE,
    GB_CORE_LOAD_ROM_SIZE,
    GB_CORE_LOAD_BAD_HEADER,
    GB_CORE_LOAD_UNSUPPORTED,
    GB_CORE_LOAD_MEMORY,
    GB_CORE_LOAD_SAVE_READ,
    GB_CORE_LOAD_SAVE_FORMAT,
    GB_CORE_LOAD_SAVE_WRITE,
    GB_CORE_LOAD_INIT,
};

/* Load a local cartridge. Pass NULL to run without reading or writing a save. */
int gb_core_load(const char *rom_path, const char *save_path);
const char *gb_core_load_message(int status);
/* Advance one 70,224-cycle frame with the given buttons held. */
void gb_core_frame(uint8_t keys);
void gb_core_set_audio(digamma_audio_sink sink);
/* Borrow the row-major RGBA frame until the next load or close. */
const uint8_t *gb_core_pixels(void);
size_t gb_core_state_size(void);
int gb_core_state_write(void *data, size_t size);
int gb_core_state_read(const void *data, size_t size);
/* Atomically write dirty battery RAM. Returns 0 on success. */
int gb_core_save(void);
/* Release the cartridge. Call gb_core_save first to retain battery RAM. */
void gb_core_close(void);

#endif
