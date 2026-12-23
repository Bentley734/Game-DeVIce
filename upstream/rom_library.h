#ifndef DIGAMMA_ROM_LIBRARY_H
#define DIGAMMA_ROM_LIBRARY_H

#include <stddef.h>

#define DIGAMMA_ROM_LIMIT 256
#define DIGAMMA_ROM_NAME_MAX 255
#define DIGAMMA_ROM_KEY_MAX (DIGAMMA_ROM_NAME_MAX + 8)
#define DIGAMMA_PATH_CAP 1024

enum digamma_section {
    DIGAMMA_SECTION_GB,
    DIGAMMA_SECTION_GBC,
    DIGAMMA_SECTION_GBA,
    DIGAMMA_SECTION_NES,
    DIGAMMA_SECTION_SNES,
    DIGAMMA_SECTION_GENESIS,
    DIGAMMA_SECTION_COUNT
};

struct digamma_rom_library {
    char names[DIGAMMA_ROM_LIMIT][DIGAMMA_ROM_KEY_MAX + 1];
    size_t count;
    size_t omitted;
    size_t omitted_by_section[DIGAMMA_SECTION_COUNT];
};

/* The section follows the cartridge extension, including for flat libraries. */
enum digamma_section digamma_rom_section(const char *name);
const char *digamma_section_folder(enum digamma_section section);
void digamma_rom_create_folders(const char *directory);
int digamma_rom_scan(struct digamma_rom_library *library, const char *directory);
int digamma_rom_path(char path[DIGAMMA_PATH_CAP], const char *directory, const char *name, const char *suffix);
const char *digamma_rom_basename(const char *name);

#endif
