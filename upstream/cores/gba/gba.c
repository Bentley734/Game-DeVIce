#include <mgba/core/blip_buf.h>
#include <mgba/core/core.h>
#include <mgba/core/log.h>
#include <mgba/gba/core.h>
#include <mgba/internal/gba/gba.h>
#include <mgba/internal/gba/input.h>
#include <mgba-util/vfs.h>

#include "emulation.h"

enum {
    WIDTH = 240,
    HEIGHT = 160,
    MIN_CARTRIDGE_SIZE = 0xcc,
    CART_HEADER_PROBE_SIZE = 512,
    AUDIO_RATE = 48000,
    AUDIO_BATCH_FRAMES = 1024,
};

static struct mCore *core;
static uint8_t *cartridge;
static color_t framebuffer[WIDTH * HEIGHT];
_Static_assert(sizeof(struct GBASavedataRTCBuffer) == 16, "GBA RTC save record size");
static uint8_t save_buffer[SIZE_CART_FLASH1M + sizeof(struct GBASavedataRTCBuffer)];
static bool rtc_pending;
static digamma_audio_sink audio_sink;

static void gba_log(struct mLogger *logger, int category, enum mLogLevel level,
                    const char *format, va_list args)
{
    (void)logger;
    if (level & (mLOG_ERROR | mLOG_FATAL)) {
        fprintf(stderr, "mGBA %s: ", mLogCategoryName(category));
        vfprintf(stderr, format, args);
        fputc('\n', stderr);
    }
}

static struct mLogger logger = { .log = gba_log };

static void close_gba(void)
{
    if (!core)
        return;
    mCoreConfigDeinit(&core->config);
    core->deinit(core);
    core = NULL;
    free(cartridge);
    cartridge = NULL;
}

static int load_gba(const uint8_t *rom, size_t size)
{
    close_gba();
    if (!rom || size < MIN_CARTRIDGE_SIZE || size > SIZE_CART0)
        return GB_CORE_LOAD_ROM_SIZE;

    /* mGBA can update the cart GPIO registers in its mapped ROM buffer. */
    size_t mapped_size = size < CART_HEADER_PROBE_SIZE ? CART_HEADER_PROBE_SIZE : size;
    cartridge = malloc(mapped_size);
    if (!cartridge)
        return GB_CORE_LOAD_MEMORY;
    memcpy(cartridge, rom, size);
    memset(cartridge + size, 0, mapped_size - size);
    struct VFile *vf = VFileFromMemory(cartridge, mapped_size);
    if (!vf) {
        free(cartridge);
        cartridge = NULL;
        return GB_CORE_LOAD_MEMORY;
    }
    if (!GBAIsROM(vf)) {
        vf->close(vf);
        free(cartridge);
        cartridge = NULL;
        return GB_CORE_LOAD_BAD_HEADER;
    }

    mLogSetDefaultLogger(&logger);
    core = GBACoreCreate();
    if (!core || !core->init(core)) {
        free(core);
        core = NULL;
        vf->close(vf);
        free(cartridge);
        cartridge = NULL;
        return GB_CORE_LOAD_MEMORY;
    }
    mCoreInitConfig(core, NULL);
    core->opts.skipBios = true;
    memset(framebuffer, 0, sizeof framebuffer);
    core->setVideoBuffer(core, framebuffer, WIDTH);
    if (!core->loadROM(core, vf)) {
        vf->close(vf);
        close_gba();
        return GB_CORE_LOAD_INIT;
    }

    /* Apply the cartridge overrides before attaching erased battery storage. */
    core->reset(core);
    blip_set_rates(core->getAudioChannel(core, 0), core->frequency(core), AUDIO_RATE);
    blip_set_rates(core->getAudioChannel(core, 1), core->frequency(core), AUDIO_RATE);
    memset(save_buffer, 0xff, sizeof save_buffer);
    struct VFile *save = VFileFromMemory(save_buffer, sizeof save_buffer);
    if (!save) {
        close_gba();
        return GB_CORE_LOAD_MEMORY;
    }
    core->loadSave(core, save);
    rtc_pending = true;
    return GB_CORE_LOAD_OK;
}

static void set_gba_audio(digamma_audio_sink sink)
{
    audio_sink = sink;
}

static void drain_audio(void)
{
    blip_t *left = core->getAudioChannel(core, 0);
    blip_t *right = core->getAudioChannel(core, 1);
    int left_frames = blip_samples_avail(left);
    int right_frames = blip_samples_avail(right);
    int available = left_frames < right_frames ? left_frames : right_frames;

    while (available > 0) {
        int16_t samples[AUDIO_BATCH_FRAMES * 2];
        int frames = available < AUDIO_BATCH_FRAMES ? available : AUDIO_BATCH_FRAMES;
        blip_read_samples(left, samples, frames, 1);
        blip_read_samples(right, samples + 1, frames, 1);
        if (audio_sink)
            audio_sink(samples, (size_t)frames, AUDIO_RATE, 2);
        available -= frames;
    }
}

static void frame_gba_with_video(uint16_t keys, int draw_video)
{
    if (!core)
        return;
    struct GBA *gba = core->board;
    if (rtc_pending) {
        /* The caller has now restored the save bytes, including any RTC record. */
        struct GBASavedata *savedata = &gba->memory.savedata;
        size_t rtc_offset = GBASavedataSize(savedata) & ~(size_t)0xff;
        if ((savedata->gpio->devices & HW_RTC) && rtc_offset > 0 &&
            rtc_offset <= sizeof save_buffer - sizeof(struct GBASavedataRTCBuffer) &&
            save_buffer[rtc_offset] != 0xff)
            GBASavedataRTCRead(savedata);
        rtc_pending = false;
    }
    /* The direction and face-button nibbles trade places in KEYINPUT. */
    uint32_t native = ((keys & 0x000f) << GBA_KEY_RIGHT) | ((keys & 0x00f0) >> 4);
    if (keys & DIGAMMA_L)
        native |= 1u << GBA_KEY_L;
    if (keys & DIGAMMA_R)
        native |= 1u << GBA_KEY_R;
    core->setKeys(core, native);
    /* mGBA's own frame-skip gate preserves timing, DMA, and sound. */
    gba->video.frameskipCounter = !draw_video;
    core->runFrame(core);
    drain_audio();
}

static void frame_gba(uint16_t keys)
{
    frame_gba_with_video(keys, 1);
}

static struct digamma_video video_gba(void)
{
    if (!core)
        return (struct digamma_video){0};
    /* mGBA produces RGBX in little-endian 32-bit mode. */
    for (size_t i = 0; i < WIDTH * HEIGHT; ++i)
        framebuffer[i] |= M_COLOR_ALPHA;
    return (struct digamma_video){(const uint8_t *)framebuffer, WIDTH, HEIGHT,
                                    WIDTH * sizeof(color_t)};
}

static double rate_gba(void)
{
    return (double)GBA_ARM7TDMI_FREQUENCY / VIDEO_TOTAL_LENGTH;
}

static struct digamma_battery battery_gba(void)
{
    return core ? (struct digamma_battery){save_buffer, sizeof save_buffer}
                : (struct digamma_battery){0};
}

/* A snapshot can precede the first frame's deferred RTC initialization. */
static size_t gba_state_size(void)
{
    return core ? core->stateSize(core) + 1 : 0;
}

static int gba_state_write(void *data, size_t size)
{
    if (!core->saveState(core, data)) return -1;
    ((uint8_t *)data)[size - 1] = rtc_pending;
    return 0;
}

static int gba_state_read(const void *data, size_t size)
{
    if (!core->loadState(core, data)) return -1;
    rtc_pending = ((const uint8_t *)data)[size - 1] != 0;
    blip_clear(core->getAudioChannel(core, 0));
    blip_clear(core->getAudioChannel(core, 1));
    return 0;
}

const struct digamma_core digamma_gba_core = {
    .load = load_gba,
    .frame = frame_gba,
    .video = video_gba,
    .rate = rate_gba,
    .battery = battery_gba,
    .close = close_gba,
    .set_audio = set_gba_audio,
    .frame_with_video = frame_gba_with_video,
    .state_size = gba_state_size, .state_write = gba_state_write, .state_read = gba_state_read,
};
