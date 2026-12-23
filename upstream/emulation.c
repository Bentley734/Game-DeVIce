#include "emulation.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "rom_library.h"
#include "save_file.h"
#include "digamma_controls.h"

extern const struct digamma_core digamma_gba_core, digamma_nes_core;
extern const struct digamma_core digamma_snes_core, digamma_genesis_core;

static const struct {
    const struct digamma_core *core;
    const char *extensions[5];
} systems[] = {
    [DIGAMMA_GB] = {NULL, {"gb", "gbc"}},
#ifdef DIGAMMA_HAVE_GBA
    [DIGAMMA_GBA] = {&digamma_gba_core, {"gba"}},
#endif
#ifdef DIGAMMA_HAVE_NES
    [DIGAMMA_NES] = {&digamma_nes_core, {"nes"}},
#endif
#ifdef DIGAMMA_HAVE_SNES
    [DIGAMMA_SNES] = {&digamma_snes_core, {"sfc", "smc"}},
#endif
#ifdef DIGAMMA_HAVE_GENESIS
    [DIGAMMA_GENESIS] = {&digamma_genesis_core, {"md", "gen", "bin"}},
#endif
};

static enum digamma_system active;
static const struct digamma_core *core;
static digamma_audio_sink audio_sink;
static uint8_t *rom, *last_save;
static size_t save_size;
static char battery_path[DIGAMMA_PATH_CAP];

enum { ROM_LIMIT = 32 * 1024 * 1024, SAVE_LIMIT = 2 * 1024 * 1024 };

static int same_extension(const char *actual, const char *expected)
{
    while (*actual && *expected) {
        unsigned char c = (unsigned char)*actual++;
        if (c >= 'A' && c <= 'Z') c += 'a' - 'A';
        if (c != (unsigned char)*expected++) return 0;
    }
    return !*actual && !*expected;
}

enum digamma_system digamma_rom_system(const char *name)
{
    if (!name) return DIGAMMA_UNKNOWN;
    const char *ext = strrchr(name, '.');
    if (!ext || ext == name) return DIGAMMA_UNKNOWN;
    for (unsigned i = DIGAMMA_GB; i < sizeof systems / sizeof systems[0]; i++) {
        for (unsigned j = 0; systems[i].extensions[j]; j++) {
            if (same_extension(ext + 1, systems[i].extensions[j])) return i;
        }
    }
    return DIGAMMA_UNKNOWN;
}

static int archive_header(const uint8_t *data, size_t size)
{
    return (size >= 4 && (!memcmp(data, "PK\x03\x04", 4) || !memcmp(data, "PK\x05\x06", 4) ||
                          !memcmp(data, "PK\x07\x08", 4))) ||
           (size >= 3 && !memcmp(data, "\x1f\x8b\x08", 3)) ||
           (size >= 6 && (!memcmp(data, "7z\xbc\xaf\x27\x1c", 6) || !memcmp(data, "Rar!\x1a\x07", 6)));
}

static int read_cartridge(const char *path, uint8_t **image, size_t *size)
{
    FILE *file = fopen(path, "rb");
    if (!file) return GB_CORE_LOAD_ROM_OPEN;
    int result = GB_CORE_LOAD_ROM_READ;
    uint8_t prefix[8];
    size_t got = fread(prefix, 1, sizeof prefix, file);
    if (ferror(file)) goto done;
    if (archive_header(prefix, got)) {
        result = GB_CORE_LOAD_ARCHIVE;
        goto done;
    }
    if (fseek(file, 0, SEEK_END) != 0) goto done;
    long length = ftell(file);
    if (length < 0) goto done;
    if (!length || length > ROM_LIMIT) {
        result = GB_CORE_LOAD_ROM_SIZE;
        goto done;
    }
    if (fseek(file, 0, SEEK_SET) != 0) goto done;
    *image = malloc((size_t)length);
    if (!*image) {
        result = GB_CORE_LOAD_MEMORY;
        goto done;
    }
    if (fread(*image, 1, (size_t)length, file) == (size_t)length && fgetc(file) == EOF && !ferror(file)) {
        *size = (size_t)length;
        result = GB_CORE_LOAD_OK;
    } else {
        free(*image);
        *image = NULL;
    }
done:
    fclose(file);
    return result;
}

void digamma_close(void)
{
    if (active == DIGAMMA_GB) gb_core_close();
    if (core) core->close();
    free(rom);
    free(last_save);
    active = DIGAMMA_UNKNOWN;
    core = NULL;
    rom = last_save = NULL;
    save_size = 0;
    battery_path[0] = '\0';
}

void digamma_set_audio_sink(digamma_audio_sink sink)
{
    audio_sink = sink;
    gb_core_set_audio(sink);
    if (core && core->set_audio) core->set_audio(sink);
}

size_t digamma_state_size(void)
{
    if (active == DIGAMMA_GB) return gb_core_state_size();
    if (!core || !core->state_size || !core->state_write || !core->state_read) return 0;
    return core->state_size();
}

int digamma_state_write(void *data, size_t size)
{
    if (!data || !size || size != digamma_state_size()) return -1;
    /* Native formats may leave reserved bytes untouched. */
    memset(data, 0, size);
    if (active == DIGAMMA_GB) return gb_core_state_write(data, size);
    return core->state_write(data, size);
}

int digamma_state_read(const void *data, size_t size)
{
    if (!data || !size || size != digamma_state_size()) return -1;
    if (active == DIGAMMA_GB) return gb_core_state_read(data, size);

    /* Some serializers embed battery RAM. Keep current cartridge progress
       even when loading a snapshot taken before a later in-game save. */
    struct digamma_battery battery = core->battery();
    if (!battery.size) return core->state_read(data, size);
    if (!battery.data || battery.size > SAVE_LIMIT) return -1;
    uint8_t *current = malloc(battery.size);
    if (!current) return -1;
    memcpy(current, battery.data, battery.size);
    int result = core->state_read(data, size);
    struct digamma_battery restored = core->battery();
    if (restored.data && restored.size == battery.size)
        memcpy(restored.data, current, battery.size);
    else
        result = -1;
    free(current);
    return result;
}

int digamma_save(void)
{
    if (active == DIGAMMA_GB) return gb_core_save();
    if (!core || !last_save) return 0;
    struct digamma_battery battery = core->battery();
    if (!battery.data || battery.size != save_size) return -1;
    if (!memcmp(battery.data, last_save, save_size)) return 0;
    if (digamma_replace_save(battery_path, battery.data, save_size)) return -1;
    memcpy(last_save, battery.data, save_size);
    return 0;
}

int digamma_load(enum digamma_system system, const char *rom_path, const char *save_path)
{
    if (system <= DIGAMMA_UNKNOWN || (unsigned)system >= sizeof systems / sizeof systems[0] ||
        !rom_path || !rom_path[0] ||
        (save_path && (!save_path[0] || strlen(save_path) >= sizeof battery_path || !strcmp(rom_path, save_path))))
        return GB_CORE_LOAD_ARGS;
    if (system != DIGAMMA_GB && !systems[system].core) return GB_CORE_LOAD_UNSUPPORTED;
    if (digamma_save()) return GB_CORE_LOAD_SAVE_WRITE;
    if (system == DIGAMMA_GB) {
        if (active != DIGAMMA_GB) digamma_close();
        int result = gb_core_load(rom_path, save_path);
        if (result == GB_CORE_LOAD_OK) {
            active = DIGAMMA_GB;
            gb_core_set_audio(audio_sink);
        }
        return result;
    }

    uint8_t *image = NULL;
    size_t size = 0;
    int result = read_cartridge(rom_path, &image, &size);
    if (result != GB_CORE_LOAD_OK) return result;
    digamma_close();
    core = systems[system].core;
    rom = image;
    result = core->load(rom, size);
    if (result == GB_CORE_LOAD_OK && save_path) {
        struct digamma_battery battery = core->battery();
        if (battery.size) {
            if (!battery.data || battery.size > SAVE_LIMIT || !(last_save = malloc(battery.size))) {
                result = GB_CORE_LOAD_MEMORY;
            } else {
                result = digamma_read_save(save_path, battery.data, battery.size);
                if (result == GB_CORE_LOAD_OK) {
                    save_size = battery.size;
                    memcpy(last_save, battery.data, save_size);
                    strcpy(battery_path, save_path);
                }
            }
        }
    }
    if (result == GB_CORE_LOAD_OK) {
        active = system;
        if (core->set_audio) core->set_audio(audio_sink);
    }
    else digamma_close();
    return result;
}

const char *digamma_load_message(enum digamma_system system, int status)
{
    if (system != DIGAMMA_GB) {
        if (status == GB_CORE_LOAD_ARCHIVE) return "Extract the cartridge from its archive first";
        if (status == GB_CORE_LOAD_BAD_HEADER) return "Invalid cartridge header for this system";
        if (status == GB_CORE_LOAD_INIT) return "The emulator could not start this cartridge";
    }
    return gb_core_load_message(status);
}

void digamma_frame_with_video(uint16_t keys, int draw_video)
{
    if (active == DIGAMMA_GB) {
        gb_core_frame((uint8_t)keys);
    } else if (core) {
        uint16_t buttons = keys & UINT8_MAX;
        if (active == DIGAMMA_GBA || active == DIGAMMA_SNES) {
            if (keys & FB_DIGAMMA_L2) buttons |= DIGAMMA_L;
            if (keys & FB_DIGAMMA_R2) buttons |= DIGAMMA_R;
        }
        if (active == DIGAMMA_SNES) {
            if (keys & FB_DIGAMMA_TRIANGLE) buttons |= DIGAMMA_X;
            if (keys & FB_DIGAMMA_L3) buttons |= DIGAMMA_Y;
        } else if (active == DIGAMMA_GENESIS) {
            if (keys & FB_DIGAMMA_TRIANGLE) buttons |= DIGAMMA_C;
            if (keys & FB_DIGAMMA_L2) buttons |= DIGAMMA_X;
            if (keys & FB_DIGAMMA_R2) buttons |= DIGAMMA_Y;
            if (keys & FB_DIGAMMA_L3) buttons |= DIGAMMA_Z;
            if (buttons & DIGAMMA_SELECT) buttons = (buttons & ~DIGAMMA_SELECT) | DIGAMMA_MODE;
        }
        if (core->frame_with_video) core->frame_with_video(buttons, draw_video);
        else core->frame(buttons);
    }
}

void digamma_frame(uint16_t keys)
{
    digamma_frame_with_video(keys, 1);
}

double digamma_frame_seconds(void)
{
    double rate = core ? core->rate() : 4194304.0 / 70224.0;
    return rate >= 40.0 && rate <= 70.0 ? 1.0 / rate : 1.0 / 60.0;
}

struct digamma_video digamma_pixels(void)
{
    if (active == DIGAMMA_GB)
        return (struct digamma_video){gb_core_pixels(), GB_CORE_WIDTH, GB_CORE_HEIGHT, GB_CORE_WIDTH * 4};
    return core ? core->video() : (struct digamma_video){0};
}
