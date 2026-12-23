#include "../../emulation.h"
#include "vendor/source/clownmdemu.h"

#include <assert.h>
#include <stdio.h>
#include <string.h>

extern const struct digamma_core digamma_genesis_core;

static struct {
    unsigned calls;
    size_t frames;
    int left_min, left_max, pan_min, pan_max;
} audio;
static unsigned expected_rate;

static void receive_audio(const int16_t *samples, size_t frames, unsigned rate, unsigned channels)
{
    assert(channels == 2 && rate == expected_rate && frames);
    ++audio.calls;
    audio.frames += frames;
    for (size_t i = 0; i < frames; ++i) {
        int left = samples[i * channels];
        int pan = samples[i * channels + 1] - left;
        if (left < audio.left_min) audio.left_min = left;
        if (left > audio.left_max) audio.left_max = left;
        if (pan < audio.pan_min) audio.pan_min = pan;
        if (pan > audio.pan_max) audio.pan_max = pan;
    }
}

int main(int argc, char **argv)
{
    assert(argc == 2);
    uint8_t demo[0x8000];
    FILE *stream = fopen(argv[1], "rb");
    assert(stream);
    assert(fread(demo, 1, sizeof(demo), stream) == sizeof(demo));
    assert(fgetc(stream) == EOF);
    fclose(stream);

    const struct digamma_core *md = &digamma_genesis_core;
    assert(md->load(demo, 128) == GB_CORE_LOAD_BAD_HEADER);
    uint8_t original_header = demo[0x100];
    demo[0x100] = 'X';
    assert(md->load(demo, sizeof(demo)) == GB_CORE_LOAD_BAD_HEADER);
    demo[0x100] = original_header;
    for (int pal = 0; pal < 2; ++pal) {
        if (pal) memcpy(demo + 0x1f0, "E               ", 16);
        expected_rate = pal ? CLOWNMDEMU_FM_SAMPLE_RATE_PAL : CLOWNMDEMU_FM_SAMPLE_RATE_NTSC;
        md->set_audio(receive_audio);
        assert(md->load(demo, sizeof(demo)) == GB_CORE_LOAD_OK);
        assert(pal ? md->rate() == 50.0 : (md->rate() > 59.0 && md->rate() < 60.0));
        struct digamma_battery ram = md->battery();
        assert(ram.data && ram.size == 0x1000 && ram.data[1] == 0);
        memset(&audio, 0, sizeof(audio));
        for (unsigned i = 0; i < 3; ++i) md->frame(0);
        double expected_frames = 3 * (double)expected_rate / md->rate();
        assert(audio.calls == 3 && audio.frames > expected_frames - 2 && audio.frames < expected_frames + 2);
        assert(audio.left_max - audio.left_min > 1000 && audio.pan_max > 1000);
        struct digamma_video image = md->video();
        assert(image.rgba && image.width == 320 && image.height == 224 && image.pitch >= 320 * 4);
        const size_t offset = 60 * image.pitch + 64 * 4;
        assert(image.rgba[offset + 2] > 200 && image.rgba[offset + 3] == 255);
        audio.pan_min = 0;
        md->frame(DIGAMMA_A);
        assert(audio.calls == 4 && audio.pan_min < -1000);
        assert(md->video().rgba[offset + 1] > 200 && md->video().rgba[offset + 2] == 0);
        assert(md->battery().data[1] == 0xa5);
        md->set_audio(NULL);
        md->frame(0);
        assert(audio.calls == 4);
        assert(md->video().rgba[offset + 2] > 200);
        md->set_audio(receive_audio);
        md->frame(0);
        assert(audio.calls == 5);
        md->close();
        assert(!md->video().rgba && !md->battery().data);
    }
    puts("Genesis homebrew verified video, controls, SRAM and stereo audio on NTSC and PAL");
    return 0;
}
