#include "../../emulation.h"
#include "upstream/snes/snes.h"

#include <string.h>

enum { SNES_WIDTH = 512, SNES_ROWS = 480, SNES_PITCH = SNES_WIDTH * 4 };

static Snes *console;
static uint8_t pixels[SNES_PITCH * SNES_ROWS];
static digamma_audio_sink audio_sink;
static size_t snapshot_size;

static void snes_set_audio(digamma_audio_sink sink) { audio_sink = sink; }

static void drain_audio(void)
{
    Dsp *dsp = console->apu->dsp;
    const unsigned capacity = sizeof dsp->sampleBuffer / sizeof dsp->sampleBuffer[0] / 2;
    unsigned frames = dsp->sampleCount;
    dsp->sampleCount = 0;
    if (!audio_sink || !frames) return;
    if (frames > capacity) frames = capacity;

    // LakeSnes generates 32,040 samples/sec at 60/50 frames/sec. Use the
    // effective rate at Digamma's PAL and NTSC frame pacing.
    const unsigned rate = console->palTiming ? 32044 : 32093;
    const unsigned start = (dsp->sampleOffset + capacity - frames) % capacity;
    const unsigned first = frames < capacity - start ? frames : capacity - start;
    audio_sink(dsp->sampleBuffer + start * 2, first, rate, 2);
    if (frames > first) audio_sink(dsp->sampleBuffer, frames - first, rate, 2);
}

static void snes_close(void)
{
    if (console) {
        snes_free(console);
        console = NULL;
        snapshot_size = 0;
    }
}

static int snes_load(const uint8_t *rom, size_t size)
{
    snes_close();
    if (!rom)
        return GB_CORE_LOAD_ARGS;
    if (size < 0x8000 || size > 0x800200)
        return GB_CORE_LOAD_ROM_SIZE;
    if (memcmp(rom, "PK\x03\x04", 4) == 0 ||
        memcmp(rom, "7z\xbc\xaf\x27\x1c", 6) == 0)
        return GB_CORE_LOAD_ARCHIVE;

    console = snes_init();
    if (!console)
        return GB_CORE_LOAD_MEMORY;
    enum snes_rom_status status = snes_loadRom(console, rom, (int)size);
    if (status == snes_rom_ok)
        return GB_CORE_LOAD_OK;

    snes_close();
    switch (status) {
    case snes_rom_unsupported: return GB_CORE_LOAD_UNSUPPORTED;
    case snes_rom_memory: return GB_CORE_LOAD_MEMORY;
    default: return GB_CORE_LOAD_BAD_HEADER;
    }
}

static void snes_frame(uint16_t keys)
{
    static const uint16_t buttons[] = {
        DIGAMMA_B, DIGAMMA_Y, DIGAMMA_SELECT, DIGAMMA_START,
        DIGAMMA_UP, DIGAMMA_DOWN, DIGAMMA_LEFT, DIGAMMA_RIGHT,
        DIGAMMA_A, DIGAMMA_X, DIGAMMA_L, DIGAMMA_R,
    };
    for (int i = 0; i < (int)(sizeof(buttons) / sizeof(buttons[0])); i++)
        snes_setButtonState(console, 1, i, (keys & buttons[i]) != 0);
    snes_runFrame(console);
    drain_audio();
}

static struct digamma_video snes_video(void)
{
    if (!console)
        return (struct digamma_video){0};
    snes_setPixels(console, pixels);
    const bool overscan = console->ppu->frameOverscan;
    return (struct digamma_video){
        .rgba = pixels + (overscan ? 2 : 16) * SNES_PITCH,
        .width = SNES_WIDTH, .height = overscan ? 478 : 448, .pitch = SNES_PITCH,
    };
}

static double snes_rate(void)
{
    return console && console->palTiming ? 50.007 : 60.099;
}

static struct digamma_battery snes_battery(void)
{
    if (!console || !console->cart->hasBattery)
        return (struct digamma_battery){0};
    return (struct digamma_battery){console->cart->ram, console->cart->ramSize};
}

static size_t snes_state_size(void)
{
    /* LakeSnes computes the size by serializing the whole machine. The
       length is fixed for each cartridge's hardware and RAM layout. */
    if (console && !snapshot_size) snapshot_size = snes_saveState(console, NULL);
    return snapshot_size;
}

static int snes_state_write(void *data, size_t size)
{
    return snes_saveState(console, data) == (int)size ? 0 : -1;
}

static int snes_state_read(const void *data, size_t size)
{
    return snes_loadState(console, (uint8_t *)data, (int)size) ? 0 : -1;
}

const struct digamma_core digamma_snes_core = {
    .load = snes_load,
    .frame = snes_frame,
    .video = snes_video,
    .rate = snes_rate,
    .battery = snes_battery,
    .close = snes_close,
    .set_audio = snes_set_audio,
    .state_size = snes_state_size, .state_write = snes_state_write, .state_read = snes_state_read,
};
