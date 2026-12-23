#include "../../emulation.h"

#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

extern const struct digamma_core digamma_nes_core;

static size_t audio_frames;
static int heard_tone;

static void capture_audio(const int16_t *samples, size_t frames, unsigned rate, unsigned channels)
{
    assert(samples && frames && rate == 48000 && channels == 2);
    audio_frames += frames;
    for (size_t i = 0; i < frames * channels; ++i)
        heard_tone |= samples[i] != 0;
}

static void add_tone(uint8_t *rom)
{
    // Replace the demo's initial $4010 write with a call to a pulse-channel setup.
    static const uint8_t original[] = {0x8e, 0x10, 0x40};
    static const uint8_t call[] = {0x20, 0x00, 0x81};
    static const uint8_t tone[] = {
        0x8e, 0x10, 0x40,       // STX $4010
        0xa9, 0x01, 0x8d, 0x15, 0x40, // enable pulse channel 1
        0xa9, 0xbf, 0x8d, 0x00, 0x40, // constant volume and hold length
        0xa9, 0x40, 0x8d, 0x02, 0x40,
        0xa9, 0x08, 0x8d, 0x03, 0x40,
        0x60,
    };
    assert(!memcmp(rom + 16 + 12, original, sizeof original));
    memcpy(rom + 16 + 12, call, sizeof call);
    memcpy(rom + 16 + 0x100, tone, sizeof tone);
}

int main(int argc, char **argv)
{
    assert(argc == 2);
    uint8_t demo[16 + 16384 + 8192];
    FILE *stream = fopen(argv[1], "rb");
    assert(stream);
    assert(fread(demo, 1, sizeof(demo), stream) == sizeof(demo));
    assert(fgetc(stream) == EOF);
    fclose(stream);
    add_tone(demo);

    const struct digamma_core *nes = &digamma_nes_core;
    assert(nes->load(demo, 8) == GB_CORE_LOAD_BAD_HEADER);
    assert(nes->load(demo, sizeof(demo) - 1) == GB_CORE_LOAD_ROM_SIZE);
    for (int run = 0; run < 2; ++run) {
        demo[9] = run;
        assert(nes->load(demo, sizeof(demo)) == GB_CORE_LOAD_OK);
        assert(run ? (nes->rate() > 49.0 && nes->rate() < 51.0) : (nes->rate() > 59.0 && nes->rate() < 61.0));
        assert(nes->battery().size == 0);
        audio_frames = 0;
        heard_tone = 0;
        nes->set_audio(capture_audio);
        for (int f = 0; f < 6; ++f)
            nes->frame(0);
        assert(audio_frames > 4000 && heard_tone);
        struct digamma_video video = nes->video();
        assert(video.rgba && video.width == 256 && video.height == 240 && video.pitch == 256 * 4);
        const size_t offset = 60 * video.pitch + 64 * 4;
        assert(video.rgba[offset + 3] == 255);
        uint8_t color[4];
        memcpy(color, video.rgba + offset, sizeof(color));
        size_t before_mute = audio_frames;
        nes->set_audio(NULL);
        for (int f = 0; f < 4; ++f)
            nes->frame(DIGAMMA_A);
        assert(audio_frames == before_mute);
        assert(memcmp(color, nes->video().rgba + offset, sizeof(color)) != 0);
        nes->set_audio(capture_audio);
        for (int f = 0; f < 4; ++f)
            nes->frame(0);
        assert(audio_frames > before_mute + 3000 && audio_frames < before_mute + 4000);
        assert(memcmp(color, nes->video().rgba + offset, sizeof(color)) == 0);
        nes->close();
        assert(!nes->video().rgba && !nes->battery().data);
    }
    puts("NES homebrew controller video and stereo PCM passed for NTSC and PAL, including mute and reopen");
    return 0;
}
