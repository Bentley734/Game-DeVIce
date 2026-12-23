#include "gb_core.h"
#include "save_file.h"
#include "vendor/binjgb/emulator.h"

#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static Emulator *core;
static uint8_t *rom_data;
static char battery_path[1024];
static Ticks deadline;
static int battery_dirty;
static digamma_audio_sink audio_sink;
static int32_t audio_dc[2];

enum {
    AUDIO_RATE = 32768,
    AUDIO_BUFFER_FRAMES = 1024,
    AUDIO_BATCH_FRAMES = AUDIO_BUFFER_FRAMES,
    ROM_UNIT = 32 * 1024,
    ROM_LIMIT = 8 * 1024 * 1024,
    COPIER_HEADER_SIZE = 512,
    LOGO_BEGIN = 0x104,
    LOGO_END = 0x134,
    CART_TYPE = 0x147,
    ROM_SIZE = 0x148,
    RAM_SIZE = 0x149,
    HEADER_CHECKSUM = 0x14d,
};

void gb_core_close(void)
{
    emulator_delete(core);
    free(rom_data);
    core = NULL;
    rom_data = NULL;
    battery_path[0] = '\0';
    battery_dirty = 0;
    deadline = 0;
    memset(audio_dc, 0, sizeof audio_dc);
}

static int archive_signature(const uint8_t *bytes, size_t size)
{
    return (size >= 4 && (!memcmp(bytes, "PK\x03\x04", 4) ||
                           !memcmp(bytes, "PK\x05\x06", 4) ||
                           !memcmp(bytes, "PK\x07\x08", 4))) ||
           (size >= 3 && !memcmp(bytes, "\x1f\x8b\x08", 3)) ||
           (size >= 6 && !memcmp(bytes, "7z\xbc\xaf\x27\x1c", 6)) ||
           (size >= 7 && !memcmp(bytes, "Rar!\x1a\x07", 6));
}

static int header_checksum_ok(const uint8_t *rom)
{
    uint8_t checksum = 0;
    for (size_t i = LOGO_END; i < HEADER_CHECKSUM; ++i)
        checksum = (uint8_t)(checksum - rom[i] - 1);
    return checksum == rom[HEADER_CHECKSUM];
}

static int recognized_logo(const uint8_t *rom)
{
    uint32_t checksum = 0;
    int blank = 1;
    for (size_t i = LOGO_BEGIN; i < LOGO_END; ++i) {
        checksum = (checksum << 1) ^ rom[i];
        if (rom[i]) blank = 0;
    }
    return checksum == UINT32_C(0xe06c8834) || (blank && header_checksum_ok(rom));
}

static int read_rom(const char *path, FileData *rom)
{
    FILE *file = fopen(path, "rb");
    if (!file)
        return GB_CORE_LOAD_ROM_OPEN;
    int result = GB_CORE_LOAD_ROM_READ;
    uint8_t prefix[8];
    size_t prefix_size = fread(prefix, 1, sizeof prefix, file);
    if (ferror(file))
        goto close;
    if (fseek(file, 0, SEEK_END) != 0)
        goto close;
    long length = ftell(file);
    if (length < 0) goto close;
    long header = length % ROM_UNIT == COPIER_HEADER_SIZE ? COPIER_HEADER_SIZE : 0;
    long payload = length - header;
    if (payload < ROM_UNIT || payload > ROM_LIMIT || payload % ROM_UNIT != 0) {
        result = archive_signature(prefix, prefix_size) ? GB_CORE_LOAD_ARCHIVE : GB_CORE_LOAD_ROM_SIZE;
        goto close;
    }
    if (fseek(file, header, SEEK_SET) != 0)
        goto close;
    rom->data = malloc((size_t)payload);
    if (!rom->data) {
        result = GB_CORE_LOAD_MEMORY;
        goto close;
    }
    if (fread(rom->data, 1, (size_t)payload, file) != (size_t)payload ||
        fgetc(file) != EOF || ferror(file)) {
        file_data_delete(rom);
    } else if (header && (!recognized_logo(rom->data) || !header_checksum_ok(rom->data))) {
        result = archive_signature(prefix, prefix_size) ? GB_CORE_LOAD_ARCHIVE : GB_CORE_LOAD_ROM_SIZE;
        file_data_delete(rom);
    } else {
        rom->size = (size_t)payload;
        result = GB_CORE_LOAD_OK;
    }
close:
    fclose(file);
    return result;
}

static int explain_failed_rom(const FileData *rom)
{
    if (archive_signature(rom->data, rom->size))
        return GB_CORE_LOAD_ARCHIVE;
    if (!recognized_logo(rom->data))
        return GB_CORE_LOAD_BAD_HEADER;

    const uint8_t *header = rom->data;
    if (header[ROM_SIZE] > 8 || header[RAM_SIZE] > 5)
        return GB_CORE_LOAD_UNSUPPORTED;
    if (rom->size < ((size_t)ROM_UNIT << header[ROM_SIZE]))
        return GB_CORE_LOAD_ROM_SIZE;
    switch (header[CART_TYPE]) {
    case 0x00:
    case 0x01: case 0x02: case 0x03:
    case 0x05: case 0x06:
    case 0x08: case 0x09:
    case 0x0b: case 0x0c: case 0x0d:
    case 0x0f: case 0x10: case 0x11: case 0x12: case 0x13:
    case 0x19: case 0x1a: case 0x1b: case 0x1c: case 0x1d: case 0x1e:
    case 0xff:
        return GB_CORE_LOAD_INIT;
    default:
        return GB_CORE_LOAD_UNSUPPORTED;
    }
}

static int read_battery(Emulator *next, const char *path)
{
    if (!path || !emulator_has_battery_ram(next))
        return GB_CORE_LOAD_OK;
    FILE *file = fopen(path, "rb");
    if (!file)
        return errno == ENOENT ? GB_CORE_LOAD_OK : GB_CORE_LOAD_SAVE_READ;
    FileData data = {0};
    emulator_init_ext_ram_file_data(next, &data);
    int result = GB_CORE_LOAD_MEMORY;
    if (data.data) {
        size_t read = fread(data.data, 1, data.size, file);
        int extra = fgetc(file);
        if (ferror(file))
            result = GB_CORE_LOAD_SAVE_READ;
        else if (read != data.size || extra != EOF || emulator_read_ext_ram(next, &data) != OK)
            result = GB_CORE_LOAD_SAVE_FORMAT;
        else
            result = GB_CORE_LOAD_OK;
    }
    fclose(file);
    file_data_delete(&data);
    return result;
}

int gb_core_load(const char *rom_path, const char *save_path)
{
    if (!rom_path || !rom_path[0] ||
        (save_path && (!save_path[0] || strlen(save_path) >= sizeof battery_path ||
                       strcmp(rom_path, save_path) == 0)))
        return GB_CORE_LOAD_ARGS;

    EmulatorInit init = {
        .audio_frequency = AUDIO_RATE,
        .audio_frames = AUDIO_BUFFER_FRAMES,
        .random_seed = 1,
    };
    int result = read_rom(rom_path, &init.rom);
    if (result != GB_CORE_LOAD_OK)
        return result;
    Emulator *next = emulator_new(&init);
    if (!next)
        result = explain_failed_rom(&init.rom);
    else if (gb_core_save() != 0)
        result = GB_CORE_LOAD_SAVE_WRITE;
    else
        result = read_battery(next, save_path);
    if (result != GB_CORE_LOAD_OK) {
        emulator_delete(next);
        file_data_delete(&init.rom);
        return result;
    }

    gb_core_close();
    core = next;
    rom_data = init.rom.data;
    if (save_path)
        strcpy(battery_path, save_path);
    return GB_CORE_LOAD_OK;
}

const char *gb_core_load_message(int status)
{
    switch (status) {
    case GB_CORE_LOAD_OK: return "Cartridge loaded";
    case GB_CORE_LOAD_ARGS: return "Invalid cartridge or save path";
    case GB_CORE_LOAD_ROM_OPEN: return "Cartridge file is missing or unreadable";
    case GB_CORE_LOAD_ROM_READ: return "Could not read the cartridge file completely";
    case GB_CORE_LOAD_ARCHIVE: return "Extract the .gb or .gbc from the archive first";
    case GB_CORE_LOAD_ROM_SIZE: return "Unexpected cartridge size. Check the upload";
    case GB_CORE_LOAD_BAD_HEADER: return "Invalid Game Boy cartridge header";
    case GB_CORE_LOAD_UNSUPPORTED: return "This cartridge type or memory layout is unsupported";
    case GB_CORE_LOAD_MEMORY: return "Not enough memory to open this cartridge";
    case GB_CORE_LOAD_SAVE_READ: return "Could not read the existing battery save";
    case GB_CORE_LOAD_SAVE_FORMAT: return "Battery save size or format does not match this cartridge";
    case GB_CORE_LOAD_SAVE_WRITE: return "Could not store the previous cartridge's save";
    case GB_CORE_LOAD_INIT: return "The Game Boy core could not start this cartridge";
    default: return "Could not open this cartridge";
    }
}

void gb_core_set_audio(digamma_audio_sink sink)
{
    audio_sink = sink;
}

static void drain_audio(void)
{
    AudioBuffer *buffer = emulator_get_audio_buffer(core);
    size_t available = audio_buffer_get_frames(buffer);
    const uint8_t *input = buffer->data;
    buffer->position = buffer->data;

    while (available) {
        int16_t samples[AUDIO_BATCH_FRAMES * 2];
        size_t frames = available < AUDIO_BATCH_FRAMES ? available : AUDIO_BATCH_FRAMES;
        for (size_t i = 0; i < frames * 2; i += 2) {
            /* Binjgb emits unsigned amplitudes in SO1 (right), SO2 (left) order. */
            int32_t left = input[i + 1] * 128 - audio_dc[0] / 256;
            int32_t right = input[i] * 128 - audio_dc[1] / 256;
            /* Track the DC offset separately so digital silence stays silent. */
            audio_dc[0] += left * 2;
            audio_dc[1] += right * 2;
            samples[i] = (int16_t)left;
            samples[i + 1] = (int16_t)right;
        }
        if (audio_sink)
            audio_sink(samples, frames, AUDIO_RATE, 2);
        input += frames * 2;
        available -= frames;
    }
}

void gb_core_frame(uint8_t keys)
{
    if (!core)
        return;
    JoypadButtons buttons = {
        .right = (keys & GB_CORE_RIGHT) != 0,
        .left = (keys & GB_CORE_LEFT) != 0,
        .up = (keys & GB_CORE_UP) != 0,
        .down = (keys & GB_CORE_DOWN) != 0,
        .A = (keys & GB_CORE_A) != 0,
        .B = (keys & GB_CORE_B) != 0,
        .select = (keys & GB_CORE_SELECT) != 0,
        .start = (keys & GB_CORE_START) != 0,
    };
    emulator_set_joypad_buttons(core, &buttons);
    /* Keep the scheduler bounded for a bad ROM. */
    Ticks now = emulator_get_ticks(core);
    if (deadline + PPU_FRAME_TICKS <= now)
        deadline = now;
    deadline += PPU_FRAME_TICKS;
    for (unsigned i = 0; i < 8 && emulator_get_ticks(core) < deadline; ++i) {
        EmulatorEvent event = emulator_run_until(core, deadline);
        if (event & EMULATOR_EVENT_AUDIO_BUFFER_FULL)
            drain_audio();
        if (event & (EMULATOR_EVENT_INVALID_OPCODE | EMULATOR_EVENT_BREAKPOINT)) {
            deadline = emulator_get_ticks(core);
            break;
        }
    }
    drain_audio();
    if (emulator_was_ext_ram_updated(core))
        battery_dirty = 1;
}

const uint8_t *gb_core_pixels(void)
{
    return core ? (const uint8_t *)emulator_get_frame_buffer(core) : NULL;
}

/* Binjgb's state excludes the host scheduler, audio resampler and DC filter. */
struct gb_timing {
    Ticks deadline;
    uint32_t freq_counter, divisor;
    int32_t dc[2];
};

size_t gb_core_state_size(void)
{
    return core ? s_emulator_state_size + sizeof(struct gb_timing) : 0;
}

int gb_core_state_write(void *data, size_t size)
{
    if (!core || !data || size != gb_core_state_size()) return -1;
    FileData state = {data, s_emulator_state_size};
    if (emulator_write_state(core, &state) != OK) return -1;
    struct gb_timing *timing = (struct gb_timing *)(state.data + state.size);
    const AudioBuffer *audio = emulator_get_audio_buffer(core);
    timing->deadline = deadline;
    timing->freq_counter = audio->freq_counter;
    timing->divisor = audio->divisor;
    memcpy(timing->dc, audio_dc, sizeof audio_dc);
    return 0;
}

int gb_core_state_read(const void *data, size_t size)
{
    if (!core || !data || size != gb_core_state_size()) return -1;
    FileData state = {(uint8_t *)data, s_emulator_state_size};
    FileData battery = {0};
    int result = -1;
    if (emulator_has_battery_ram(core)) {
        emulator_init_ext_ram_file_data(core, &battery);
        if (!battery.data || emulator_write_ext_ram(core, &battery) != OK) goto done;
    }
    if (emulator_read_state(core, &state) != OK) goto done;
    if (battery.data && emulator_read_ext_ram(core, &battery) != OK) goto done;

    const struct gb_timing *timing = (const struct gb_timing *)(state.data + state.size);
    deadline = timing->deadline;
    memcpy(audio_dc, timing->dc, sizeof audio_dc);
    AudioBuffer *audio = emulator_get_audio_buffer(core);
    audio->freq_counter = timing->freq_counter;
    audio->divisor = timing->divisor;
    audio->position = audio->data;
    /* Refresh the cached DMG colors without resetting the game's SGB palettes. */
    static const PaletteRGBA grayscale = {{0xffffffff, 0xffaaaaaa, 0xff555555, 0xff000000}};
    for (int i = 0; i < PALETTE_TYPE_COUNT; ++i)
        emulator_set_bw_palette(core, i, &grayscale);
    result = 0;
done:
    file_data_delete(&battery);
    return result;
}

int gb_core_save(void)
{
    if (!core || !battery_path[0] || !battery_dirty || !emulator_has_battery_ram(core))
        return 0;
    FileData data = {0};
    emulator_init_ext_ram_file_data(core, &data);
    int result = data.data && emulator_write_ext_ram(core, &data) == OK ?
        digamma_replace_save(battery_path, data.data, data.size) : -1;
    file_data_delete(&data);
    if (result == 0)
        battery_dirty = 0;
    return result;
}
