#include "../../emulation.h"
#include "vendor/source/clownmdemu.h"

#include <stdlib.h>
#include <string.h>

enum {
    MD_WIDTH = 320, MD_HEIGHT = 480, MD_HEADER_END = 0x200,
    MD_MAX_FM_FRAMES = CLOWNMDEMU_FM_SAMPLE_RATE_PAL / 50 + 4,
    MD_MAX_PSG_FRAMES = CLOWNMDEMU_PSG_SAMPLE_RATE_PAL / 50 + 4,
};

static ClownMDEmu *emu;
static cc_u16l *cartridge;
static uint32_t palette[256];
static uint32_t pixels[MD_HEIGHT][MD_WIDTH];
static struct digamma_video video;
static uint16_t input;
static digamma_audio_sink audio_sink;
static cc_s16l fm_audio[MD_MAX_FM_FRAMES * CLOWNMDEMU_FM_CHANNEL_COUNT];
static cc_s16l psg_audio[MD_MAX_PSG_FRAMES];
static size_t fm_frames, psg_frames;

static void colour_updated(void *user, cc_u16f index, cc_u16f color)
{
    (void)user;
    if (index < sizeof(palette) / sizeof(palette[0])) {
        const unsigned red = color & 15;
        const unsigned green = (color >> 4) & 15;
        const unsigned blue = (color >> 8) & 15;
        palette[index] = UINT32_C(0xff000000) | ((blue * 17) << 16) |
                         ((green * 17) << 8) | (red * 17);
    }
}

static void scanline_rendered(void *user, cc_u16f y, const cc_u8l *line,
                              cc_u16f left, cc_u16f right, cc_u16f width, cc_u16f height)
{
    (void)user;
    if (width > MD_WIDTH || height > MD_HEIGHT || y >= height || right > width)
        return;

    for (unsigned x = left; x < right; ++x)
        pixels[y][x] = palette[line[x]];
    if (width > video.width) video.width = width;
    if (height > video.height) video.height = height;
}

static cc_bool input_requested(void *user, cc_u8f player, ClownMDEmu_Button id)
{
    (void)user;
    static const uint16_t buttons[CLOWNMDEMU_BUTTON_MAX] = {
        [CLOWNMDEMU_BUTTON_UP] = DIGAMMA_UP,
        [CLOWNMDEMU_BUTTON_DOWN] = DIGAMMA_DOWN,
        [CLOWNMDEMU_BUTTON_LEFT] = DIGAMMA_LEFT,
        [CLOWNMDEMU_BUTTON_RIGHT] = DIGAMMA_RIGHT,
        [CLOWNMDEMU_BUTTON_A] = DIGAMMA_A,
        [CLOWNMDEMU_BUTTON_B] = DIGAMMA_B,
        [CLOWNMDEMU_BUTTON_C] = DIGAMMA_C,
        [CLOWNMDEMU_BUTTON_X] = DIGAMMA_X,
        [CLOWNMDEMU_BUTTON_Y] = DIGAMMA_Y,
        [CLOWNMDEMU_BUTTON_Z] = DIGAMMA_Z,
        [CLOWNMDEMU_BUTTON_START] = DIGAMMA_START,
        [CLOWNMDEMU_BUTTON_MODE] = DIGAMMA_MODE,
    };
    return player == 0 && (unsigned)id < CLOWNMDEMU_BUTTON_MAX && (input & buttons[id]);
}

static void collect_audio(ClownMDEmu *core, size_t frames,
                          void (*generate)(ClownMDEmu *, cc_s16l *, size_t),
                          cc_s16l *buffer, size_t capacity, unsigned channels, size_t *used)
{
    if (audio_sink) {
        size_t available = capacity - *used;
        size_t count = frames < available ? frames : available;
        if (count) {
            cc_s16l *destination = buffer + *used * channels;
            memset(destination, 0, count * channels * sizeof(*destination));
            generate(core, destination, count);
            *used += count;
            frames -= count;
        }
    }

    /* Keep chip timers running even when Digamma is not collecting audio. */
    enum { BATCH = 256 };
    cc_s16l scratch[BATCH * CLOWNMDEMU_FM_CHANNEL_COUNT];
    while (frames) {
        size_t count = frames < BATCH ? frames : BATCH;
        memset(scratch, 0, count * channels * sizeof(*scratch));
        generate(core, scratch, count);
        frames -= count;
    }
}

static void capture_fm(void *user, ClownMDEmu *core, size_t frames,
                       void (*generate)(ClownMDEmu *, cc_s16l *, size_t))
{
    (void)user;
    collect_audio(core, frames, generate, fm_audio, MD_MAX_FM_FRAMES,
                  CLOWNMDEMU_FM_CHANNEL_COUNT, &fm_frames);
}

static void capture_psg(void *user, ClownMDEmu *core, size_t frames,
                        void (*generate)(ClownMDEmu *, cc_s16l *, size_t))
{
    (void)user;
    collect_audio(core, frames, generate, psg_audio, MD_MAX_PSG_FRAMES,
                  CLOWNMDEMU_PSG_CHANNEL_COUNT, &psg_frames);
}

static void disabled_audio(void *user, ClownMDEmu *core, size_t frames,
                           void (*generate)(ClownMDEmu *, cc_s16l *, size_t))
{
    (void)user;
    (void)core;
    (void)frames;
    (void)generate;
}

static const ClownMDEmu_Callbacks callbacks = {
    .colour_updated = colour_updated,
    .scanline_rendered = scanline_rendered,
    .input_requested = input_requested,
    .fm_audio_to_be_generated = capture_fm,
    .psg_audio_to_be_generated = capture_psg,
    .pcm_audio_to_be_generated = disabled_audio,
    .cdda_audio_to_be_generated = disabled_audio,
};

enum { JAPAN = 1, ASIA = 2, USA = 4, EUROPE = 8 };

static unsigned cartridge_regions(const uint8_t *field)
{
    if (!memcmp(field, "EUROPE", 6)) return EUROPE;
    if (!memcmp(field, "JAPAN", 5)) return JAPAN;
    if (!memcmp(field, "USA", 3)) return USA;

    unsigned regions = 0;
    for (unsigned i = 0; i < 16; ++i) {
        switch (field[i]) {
        case 'J': case 'j': regions |= JAPAN; break;
        case 'U': case 'u': regions |= USA; break;
        case 'E': case 'e': regions |= EUROPE; break;
        }
    }
    if (regions) return regions;

    /* Some cartridges encode regions as one hexadecimal bitmask. */
    for (unsigned i = 0; i < 16; ++i) {
        unsigned c = field[i];
        if (c == ' ') continue;
        if (c >= '0' && c <= '9') return c - '0';
        if (c >= 'A' && c <= 'F') return c - 'A' + 10;
        if (c >= 'a' && c <= 'f') return c - 'a' + 10;
        break;
    }
    return USA;
}

static void close_game(void)
{
    free(emu);
    free(cartridge);
    emu = NULL;
    cartridge = NULL;
    input = 0;
    video = (struct digamma_video){ 0 };
}

static int load(const uint8_t *rom, size_t size)
{
    close_game();
    if (!rom || size < MD_HEADER_END || memcmp(rom + 0x100, "SEGA", 4))
        return GB_CORE_LOAD_BAD_HEADER;
    if (!memcmp(rom + 0x100, "SEGA 32X", 8) || !memcmp(rom + 0x100, "SEGA PICO", 9))
        return GB_CORE_LOAD_UNSUPPORTED;
    if (size == MD_HEADER_END || size > 32u * 1024u * 1024u)
        return GB_CORE_LOAD_ROM_SIZE;

    const uint32_t entry = (uint32_t)rom[4] << 24 | (uint32_t)rom[5] << 16 |
                           (uint32_t)rom[6] << 8 | rom[7];
    if (entry < MD_HEADER_END || (entry & 1) || entry >= size - 1)
        return GB_CORE_LOAD_BAD_HEADER;

    size_t words = (size + 1) / 2;
    emu = calloc(1, sizeof(*emu));
    cartridge = malloc(words * sizeof(*cartridge));
    if (!emu || !cartridge) {
        close_game();
        return GB_CORE_LOAD_MEMORY;
    }
    for (size_t byte = 0; byte < size; byte += 2)
        cartridge[byte / 2] = ((cc_u16l)rom[byte] << 8) | (byte + 1 < size ? rom[byte + 1] : 0xff);

    const unsigned regions = cartridge_regions(rom + 0x1f0);
    const int domestic = !(regions & USA) && (regions & JAPAN);
    const int pal = !(regions & (USA | JAPAN)) && (regions & (EUROPE | ASIA));
    const ClownMDEmu_InitialConfiguration settings = {
        .general = {
            .region = domestic ? CLOWNMDEMU_REGION_DOMESTIC : CLOWNMDEMU_REGION_OVERSEAS,
            .tv_standard = pal ? CLOWNMDEMU_TV_STANDARD_PAL : CLOWNMDEMU_TV_STANDARD_NTSC,
            .low_pass_filter_disabled = cc_true,
            .cd_add_on_enabled = cc_false,
        },
        .controller_manager = { .protocol = CONTROLLER_MANAGER_PROTOCOL_STANDARD },
    };
    for (unsigned i = 0; i < sizeof(palette) / sizeof(palette[0]); ++i)
        palette[i] = UINT32_C(0xff000000);

    static int constants_ready;
    if (!constants_ready) {
        ClownMDEmu_Constant_Initialise();
        constants_ready = 1;
    }
    ClownMDEmu_Initialise(emu, &settings, &callbacks);
    ClownMDEmu_SetCartridge(emu, cartridge, (cc_u32f)words);
    ClownMDEmu_HardReset(emu, cc_true, cc_false);
    return GB_CORE_LOAD_OK;
}

static void emit_audio(void)
{
    if (!audio_sink || !fm_frames) return;

    static int16_t mixed[MD_MAX_FM_FRAMES * CLOWNMDEMU_FM_CHANNEL_COUNT];
    size_t psg_index = 0;
    size_t psg_left = fm_frames;
    for (size_t i = 0; i < fm_frames; ++i) {
        /* Average the faster mono PSG over each FM sample's interval.
         * Both batches cover one video frame, despite different rounding in the chips. */
        int32_t psg_sum = 0;
        for (size_t pending = psg_frames; pending;) {
            size_t span = pending < psg_left ? pending : psg_left;
            psg_sum += (int32_t)psg_audio[psg_index] * (int32_t)span;
            pending -= span;
            psg_left -= span;
            if (!psg_left) {
                ++psg_index;
                psg_left = fm_frames;
            }
        }
        int32_t psg = psg_frames ? psg_sum / (int32_t)psg_frames / CLOWNMDEMU_PSG_VOLUME_DIVISOR : 0;
        for (unsigned ch = 0; ch < CLOWNMDEMU_FM_CHANNEL_COUNT; ++ch) {
            size_t index = i * CLOWNMDEMU_FM_CHANNEL_COUNT + ch;
            int32_t sample = fm_audio[index] / CLOWNMDEMU_FM_VOLUME_DIVISOR + psg;
            if (sample < INT16_MIN) sample = INT16_MIN;
            if (sample > INT16_MAX) sample = INT16_MAX;
            mixed[index] = (int16_t)sample;
        }
    }
    unsigned rate = emu->configuration.tv_standard == CLOWNMDEMU_TV_STANDARD_PAL
        ? CLOWNMDEMU_FM_SAMPLE_RATE_PAL : CLOWNMDEMU_FM_SAMPLE_RATE_NTSC;
    audio_sink(mixed, fm_frames, rate, CLOWNMDEMU_FM_CHANNEL_COUNT);
}

static void set_audio(digamma_audio_sink sink) { audio_sink = sink; }

static void frame(uint16_t keys)
{
    if (!emu) return;

    input = keys;
    memset(pixels, 0, sizeof(pixels));
    video = (struct digamma_video){ .rgba = (const uint8_t *)pixels, .pitch = sizeof(pixels[0]) };
    fm_frames = psg_frames = 0;
    ClownMDEmu_Iterate(emu);
    emit_audio();
}

static struct digamma_video current_video(void) { return video; }

static double frame_rate(void)
{
    if (!emu) return 0.0;
    return emu->configuration.tv_standard == CLOWNMDEMU_TV_STANDARD_PAL ? 50.0 : 60000.0 / 1001.0;
}

static struct digamma_battery battery(void)
{
    if (!emu || !emu->state.external_ram.non_volatile || emu->state.external_ram.data_size == 1 ||
        emu->state.external_ram.device_type != 1)
        return (struct digamma_battery){ 0 };

    return (struct digamma_battery){ emu->state.external_ram.buffer, emu->state.external_ram.size };
}

/* ClownMDEmu's backup excludes the controller handshake and the host's
   converted colors. Neither is guaranteed to be rewritten on the next frame. */
struct md_snapshot {
    ClownMDEmu_StateBackup machine;
    ControllerManager_State controllers;
    uint32_t colors[256];
};

static size_t state_size(void)
{
    return emu ? sizeof(struct md_snapshot) : 0;
}

static int state_write(void *data, size_t size)
{
    struct md_snapshot *state = data;
    if (size != sizeof *state) return -1;
    ClownMDEmu_SaveState(emu, &state->machine);
    state->controllers = emu->controller_manager.state;
    memcpy(state->colors, palette, sizeof palette);
    return 0;
}

static int state_read(const void *data, size_t size)
{
    const struct md_snapshot *state = data;
    if (size != sizeof *state || !state->machine.general.cartridge_inserted ||
        state->machine.general.external_ram.size != emu->state.external_ram.size)
        return -1;
    ClownMDEmu_LoadState(emu, &state->machine);
    emu->controller_manager.state = state->controllers;
    memcpy(palette, state->colors, sizeof palette);
    return 0;
}

const struct digamma_core digamma_genesis_core = {
    .load = load, .frame = frame, .video = current_video, .rate = frame_rate,
    .battery = battery, .close = close_game, .set_audio = set_audio,
    .state_size = state_size, .state_write = state_write, .state_read = state_read,
};
