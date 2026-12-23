#include "emulation.h"

#include <assert.h>
#include <stdio.h>
#include <string.h>

extern const struct digamma_core digamma_gba_core;

static uint8_t rom[1024];
static uint8_t save[128 * 1024 + 16];
static size_t audio_frames;
static size_t tone_frames;

static void capture_audio(const int16_t *samples, size_t frames, unsigned rate, unsigned channels)
{
    assert(rate == 48000 && channels == 2 && frames > 0);
    audio_frames += frames;
    for (size_t i = 0; i < frames * 2; i += 2)
        tone_frames += samples[i] > 100 && samples[i + 1] > 100;
}

static void expect_color(const struct digamma_core *core, unsigned red, unsigned green, unsigned blue)
{
    struct digamma_video frame = core->video();
    assert(frame.rgba && frame.width == 240 && frame.height == 160 && frame.pitch == 960);
    const uint8_t *pixel = frame.rgba + 100 * frame.pitch + 5 * 4;
    assert(pixel[0] == red && pixel[1] == green && pixel[2] == blue && pixel[3] == 255);
}

int main(int argc, char **argv)
{
    assert(argc == 2);
    FILE *input = fopen(argv[1], "rb");
    assert(input);
    size_t size = fread(rom, 1, sizeof rom, input);
    assert(size == sizeof rom && fgetc(input) == EOF && !ferror(input));
    fclose(input);

    const struct digamma_core *core = &digamma_gba_core;
    assert(core->load(rom, 0x70) == GB_CORE_LOAD_ROM_SIZE);
    assert(core->load(rom + 1, sizeof rom - 1) == GB_CORE_LOAD_BAD_HEADER);
    assert(!core->video().rgba && !core->battery().data);
    assert(core->load(rom, sizeof rom) == GB_CORE_LOAD_OK);
    assert(core->rate() > 59.7 && core->rate() < 59.8);
    core->set_audio(capture_audio);
    struct digamma_battery battery = core->battery();
    assert(battery.data && battery.size == sizeof save && battery.data[0] == 0xff);

    core->frame(0);
    core->frame(0);
    expect_color(core, 255, 0, 0);
    core->frame(DIGAMMA_R);
    expect_color(core, 0, 255, 0);
    core->frame(DIGAMMA_L | DIGAMMA_A);
    expect_color(core, 255, 255, 255);
    assert(battery.data[0] == 0x3a);
    /* The first run after reset can end before a full video frame elapses. */
    assert(audio_frames >= 3 * 795 && audio_frames <= 4 * 810);
    assert(tone_frames > 200);

    audio_frames = 0;
    core->frame_with_video(DIGAMMA_R, 0);
    expect_color(core, 255, 255, 255);
    assert(audio_frames >= 795 && audio_frames <= 810);
    core->frame_with_video(DIGAMMA_R, 1);
    expect_color(core, 0, 255, 0);
    assert(audio_frames >= 2 * 795 && audio_frames <= 2 * 810);
    assert(battery.data[0] == 0x3a);

    core->set_audio(NULL);
    audio_frames = tone_frames = 0;
    for (int i = 0; i < 4; ++i)
        core->frame(DIGAMMA_R);
    assert(audio_frames == 0);
    expect_color(core, 0, 255, 0);
    core->set_audio(capture_audio);
    core->frame(0);
    assert(audio_frames >= 760 && audio_frames <= 850);
    assert(tone_frames > 50);
    core->set_audio(NULL);

    memcpy(save, battery.data, battery.size);
    core->close();
    assert(!core->video().rgba && !core->battery().data);

    assert(core->load(rom, sizeof rom) == GB_CORE_LOAD_OK);
    battery = core->battery();
    assert(battery.data[0] == 0xff);
    memcpy(battery.data, save, battery.size);
    core->frame(0);
    core->frame(0);
    expect_color(core, 0, 0, 255);
    core->close();

    puts("mGBA GBA cartridge, frame skipping, stereo PCM, shoulder input and SRAM restore passed");
}
