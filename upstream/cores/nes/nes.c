#include "../../emulation.h"

#include <libretro.h>
#include <string.h>

enum { NES_WIDTH = 256, NES_HEIGHT = 240, NES_HEADER_SIZE = 16 };

static uint8_t pixels[NES_WIDTH * NES_HEIGHT * 4];
static struct digamma_video video;
static struct retro_game_info_ext game;
static uint16_t input;
static double rate;
static unsigned audio_rate;
static digamma_audio_sink audio_sink;
static bool loaded;

static struct retro_vfs_file_handle *deny_open(const char *path, unsigned mode, unsigned hints)
{
    (void)path;
    (void)mode;
    (void)hints;
    return NULL;
}

static int deny_stat(const char *path, int32_t *size)
{
    (void)path;
    (void)size;
    return 0;
}

/* Digamma owns ROM and save IO. Leave optional BIOS, palette and patches disabled. */
static struct retro_vfs_interface vfs = { .open = deny_open, .stat = deny_stat };

static bool environment(unsigned command, void *data)
{
    switch (command) {
    case RETRO_ENVIRONMENT_SET_PIXEL_FORMAT:
        return *(const enum retro_pixel_format *)data == RETRO_PIXEL_FORMAT_XRGB8888;
    case RETRO_ENVIRONMENT_GET_GAME_INFO_EXT:
        *(struct retro_game_info_ext **)data = &game;
        return true;
    case RETRO_ENVIRONMENT_GET_VFS_INTERFACE: {
        struct retro_vfs_interface_info *info = data;
        if (info->required_interface_version > 3)
            return false;
        info->required_interface_version = 3;
        info->iface = &vfs;
        return true;
    }
    default:
        return false;
    }
}

static void video_refresh(const void *data, unsigned width, unsigned height, size_t pitch)
{
    if (!data || !width || !height || width > NES_WIDTH || height > NES_HEIGHT || pitch < width * 4)
        return;

    for (unsigned y = 0; y < height; ++y) {
        const uint8_t *source = (const uint8_t *)data + y * pitch;
        uint8_t *dest = pixels + y * width * 4;
        for (unsigned x = 0; x < width; ++x) {
            dest[0] = source[2];
            dest[1] = source[1];
            dest[2] = source[0];
            dest[3] = 255;
            source += 4;
            dest += 4;
        }
    }
    video = (struct digamma_video){ pixels, width, height, width * 4 };
}

static void input_poll(void) {}

static int16_t input_state(unsigned port, unsigned device, unsigned index, unsigned id)
{
    static const uint16_t buttons[] = {
        [RETRO_DEVICE_ID_JOYPAD_A] = DIGAMMA_A,
        [RETRO_DEVICE_ID_JOYPAD_B] = DIGAMMA_B,
        [RETRO_DEVICE_ID_JOYPAD_SELECT] = DIGAMMA_SELECT,
        [RETRO_DEVICE_ID_JOYPAD_START] = DIGAMMA_START,
        [RETRO_DEVICE_ID_JOYPAD_UP] = DIGAMMA_UP,
        [RETRO_DEVICE_ID_JOYPAD_DOWN] = DIGAMMA_DOWN,
        [RETRO_DEVICE_ID_JOYPAD_LEFT] = DIGAMMA_LEFT,
        [RETRO_DEVICE_ID_JOYPAD_RIGHT] = DIGAMMA_RIGHT,
    };
    return port == 0 && device == RETRO_DEVICE_JOYPAD && index == 0 &&
           id < sizeof(buttons) / sizeof(buttons[0]) && (input & buttons[id]);
}

static size_t audio_batch(const int16_t *samples, size_t frames)
{
    if (audio_sink && audio_rate && samples && frames)
        audio_sink(samples, frames, audio_rate, 2);
    return frames;
}

static void set_audio(digamma_audio_sink sink) { audio_sink = sink; }

static uint64_t rom_section_size(unsigned lower, unsigned upper, unsigned unit)
{
    if (upper != 15)
        return ((upper << 8) | lower) * unit;

    /* A NES 2.0 exponent is allowed up to 63. Only sizes under the file limit
       can be valid here, so reject larger exponents without shifting. */
    unsigned exponent = lower >> 2;
    if (exponent >= 32)
        return UINT64_MAX;
    return (UINT64_C(1) << exponent) * ((lower & 3) * 2 + 1);
}

static void close_game(void)
{
    if (loaded) {
        retro_unload_game();
        retro_deinit();
    }
    loaded = false;
    input = 0;
    rate = 0;
    audio_rate = 0;
    video = (struct digamma_video){ 0 };
    game = (struct retro_game_info_ext){ 0 };
}

static int load(const uint8_t *rom, size_t size)
{
    close_game();
    if (!rom || size < NES_HEADER_SIZE || memcmp(rom, "NES\x1a", 4))
        return GB_CORE_LOAD_BAD_HEADER;

    const size_t offset = NES_HEADER_SIZE + ((rom[6] & 4) ? 512 : 0);
    const bool nes2 = (rom[7] & 12) == 8;
    const unsigned sizes = nes2 ? rom[9] : 0;
    const uint64_t prg = rom_section_size(rom[4], sizes & 15, 16384);
    const uint64_t chr = rom_section_size(rom[5], sizes >> 4, 8192);
    if (size > 32u * 1024u * 1024u || offset > size || !prg || prg > size - offset ||
        chr > size - offset - prg)
        return GB_CORE_LOAD_ROM_SIZE;

    /* FCEUmm uses the filename for the pre-NES 2.0 region hint. */
    static const uint8_t iNES_reserved[5] = {0};
    const bool pal_hint = (rom[7] & 12) == 0 && (rom[9] & 1) != 0 &&
                          !memcmp(rom + 11, iNES_reserved, sizeof(iNES_reserved));
    game = (struct retro_game_info_ext){
        .full_path = pal_hint ? "cartridge (PAL).nes" : "cartridge.nes",
        .name = "cartridge", .ext = "nes",
        .data = rom, .size = size, .persistent_data = true,
    };
    const struct retro_game_info info = { .path = game.full_path, .data = rom, .size = size };
    retro_set_environment(environment);
    retro_set_video_refresh(video_refresh);
    retro_set_audio_sample_batch(audio_batch);
    retro_set_input_poll(input_poll);
    retro_set_input_state(input_state);
    retro_init();
    if (!retro_load_game(&info)) {
        retro_deinit();
        close_game();
        return GB_CORE_LOAD_UNSUPPORTED;
    }

    loaded = true;
    struct retro_system_av_info av = { 0 };
    retro_get_system_av_info(&av);
    rate = av.timing.fps;
    if (av.timing.sample_rate >= 8000 && av.timing.sample_rate <= 192000)
        audio_rate = (unsigned)(av.timing.sample_rate + 0.5);
    return GB_CORE_LOAD_OK;
}

static void frame(uint16_t keys)
{
    if (loaded) {
        input = keys;
        retro_run();
    }
}

static struct digamma_video current_video(void) { return video; }
static double frame_rate(void) { return rate; }

static struct digamma_battery battery(void)
{
    if (!loaded)
        return (struct digamma_battery){ 0 };

    return (struct digamma_battery){
        retro_get_memory_data(RETRO_MEMORY_SAVE_RAM), retro_get_memory_size(RETRO_MEMORY_SAVE_RAM)
    };
}

static int state_write(void *data, size_t size)
{
    return retro_serialize(data, size) ? 0 : -1;
}

static int state_read(const void *data, size_t size)
{
    return retro_unserialize(data, size) ? 0 : -1;
}

const struct digamma_core digamma_nes_core = {
    .load = load, .frame = frame, .video = current_video, .rate = frame_rate,
    .battery = battery, .close = close_game, .set_audio = set_audio,
    .state_size = retro_serialize_size, .state_write = state_write, .state_read = state_read,
};
