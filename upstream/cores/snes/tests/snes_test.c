#include "../../../emulation.h"

#include <assert.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

extern const struct digamma_core digamma_snes_core;

enum { COPIER_HEADER = 512, LOROM_BANK = 32768, HEADER = 0x7fc0 };
static uint8_t cartridge[COPIER_HEADER + LOROM_BANK];
static uint8_t hirom[2 * LOROM_BANK];
static size_t audio_frames;
static unsigned expected_rate;

static void capture_audio(const int16_t *samples, size_t frames, unsigned rate, unsigned channels)
{
    assert(samples && frames && frames <= 2048 && rate == expected_rate && channels == 2);
    audio_frames += frames;
}

/* Original 65816 program. B changes the backdrop from blue to red and
 * writes $5a to battery RAM. The controller is read during vblank. */
static const uint8_t program[] = {
    /* SEI, disable interrupts, set a blue backdrop and enable display. */
    0x78, 0x9c, 0x00, 0x42, 0x9c, 0x21, 0x21, 0x9c, 0x22, 0x21, 0xa9,
    0x7c, 0x8d, 0x22, 0x21, 0xa9, 0x0f, 0x8d, 0x00, 0x21,
    /* Wait for vblank and strobe the controller. */
    0xad, 0x12, 0x42, 0x10, 0xfb, 0xa9, 0x01, 0x8d, 0x16, 0x40,
    0x9c, 0x16, 0x40, 0xad, 0x16, 0x40, 0x29, 0x01, 0xf0, 0x13,
    /* B down: set red, write $5a to SRAM and skip the blue branch. */
    0x9c, 0x21, 0x21, 0xa9, 0x1f, 0x8d, 0x22, 0x21, 0x9c, 0x22, 0x21,
    0xa9, 0x5a, 0x8f, 0x00, 0x00, 0x70, 0x80, 0x0b,
    /* B up: set blue. Wait for active display, then loop. */
    0x9c, 0x21, 0x21, 0x9c, 0x22, 0x21, 0xa9, 0x7c, 0x8d, 0x22, 0x21,
    0xad, 0x12, 0x42, 0x30, 0xfb, 0x80, 0xc7,
};

static void make_cartridge(uint8_t *rom)
{
    memset(rom, 0, LOROM_BANK);
    memcpy(rom, program, sizeof(program));
    memcpy(rom + HEADER, "DIGAMMA COLOR SAMPLE ", 21);
    rom[HEADER + 0x15] = 0x20; /* LoROM */
    rom[HEADER + 0x16] = 2;    /* RAM with battery */
    rom[HEADER + 0x17] = 5;    /* 32 KiB ROM */
    rom[HEADER + 0x18] = 3;    /* 8 KiB RAM */
    rom[HEADER + 0x19] = 1;    /* NTSC */
    rom[HEADER + 0x3d] = 0x80; /* Reset vector $8000 */
    unsigned sum = 0;
    for (unsigned i = 0; i < LOROM_BANK; i++)
        sum += rom[i];
    sum = (sum + 0x1fe) & 0xffff; /* the checksum bytes and their complement */
    rom[HEADER + 0x1c] = ~sum;
    rom[HEADER + 0x1d] = ~sum >> 8;
    rom[HEADER + 0x1e] = sum;
    rom[HEADER + 0x1f] = sum >> 8;
}

static void check_color(unsigned red, unsigned blue)
{
    struct digamma_video video = digamma_snes_core.video();
    assert(video.rgba && video.width == 512 && video.height == 448 && video.pitch == 2048);
    const uint8_t *pixel = video.rgba + video.height / 2 * video.pitch + video.width / 2 * 4;
    assert(pixel[0] == red && pixel[1] == 0 && pixel[2] == blue && pixel[3] == 255);
}

int main(int argc, char **argv)
{
    const struct digamma_core *core = &digamma_snes_core;
    uint8_t *rom = cartridge + COPIER_HEADER;
    if (argc == 3 && strcmp(argv[1], "--write-rom") == 0) {
        make_cartridge(rom);
        FILE *out = fopen(argv[2], "wb");
        if (!out) return 1;
        size_t bytes = fwrite(rom, 1, LOROM_BANK, out);
        return fclose(out) != 0 || bytes != LOROM_BANK;
    }
    if (argc != 1) return 1;
    assert(core->load(rom, LOROM_BANK) == GB_CORE_LOAD_BAD_HEADER);
    make_cartridge(rom);
    assert(core->load(rom, 20) == GB_CORE_LOAD_ROM_SIZE);
    assert(core->load(rom, LOROM_BANK) == GB_CORE_LOAD_OK);
    assert(core->rate() > 60.0 && core->rate() < 60.2);
    expected_rate = 32093;
    core->set_audio(capture_audio);
    for (int i = 0; i < 4; i++) core->frame(0);
    assert(audio_frames > 1900 && audio_frames < 2200);
    check_color(0, 255);
    struct digamma_battery battery = core->battery();
    assert(battery.data && battery.size == 8192 && battery.data[0] == 0);
    size_t before_mute = audio_frames;
    core->set_audio(NULL);
    for (int i = 0; i < 4; i++) core->frame(DIGAMMA_B);
    assert(audio_frames == before_mute);
    check_color(255, 0);
    assert(battery.data[0] == 0x5a);

    const clock_t start = clock();
    core->set_audio(capture_audio);
    for (int i = 0; i < 120; i++) core->frame(0);
    assert(audio_frames - before_mute > 63900 && audio_frames - before_mute < 64300);
    const double millis_per_frame = (clock() - start) * (1000.0 / CLOCKS_PER_SEC) / 120;
    check_color(0, 255);
    core->close();
    assert(!core->video().rgba && !core->battery().data);

    rom[HEADER + 0x16] = 0x13; /* Super FX */
    assert(core->load(rom, LOROM_BANK) == GB_CORE_LOAD_UNSUPPORTED);
    rom[HEADER + 0x16] = 0;
    rom[HEADER + 0x19] = 2; /* PAL */
    assert(core->load(cartridge, sizeof(cartridge)) == GB_CORE_LOAD_OK);
    assert(core->rate() > 50.0 && core->rate() < 50.1);
    assert(!core->battery().data && core->battery().size == 0);
    audio_frames = 0;
    expected_rate = 32044;
    for (int i = 0; i < 4; i++) core->frame(0);
    assert(audio_frames > 2200 && audio_frames < 2700);
    check_color(0, 255);

    memcpy(hirom + LOROM_BANK, rom, LOROM_BANK);
    hirom[LOROM_BANK + HEADER + 0x15] = 0x31;
    assert(core->load(hirom, sizeof(hirom)) == GB_CORE_LOAD_OK);
    for (int i = 0; i < 4; i++) core->frame(0);
    check_color(0, 255);

    rom[HEADER + 0x16] = 0xf3; /* Extended chipset */
    rom[HEADER + 0x1a] = 0x33; /* Read extended header */
    rom[HEADER - 1] = 0x10;    /* CX4 */
    assert(core->load(rom, LOROM_BANK) == GB_CORE_LOAD_OK);
    for (int i = 0; i < 4; i++) core->frame(0);
    check_color(0, 255);
    core->close();
    core->close();
    printf("SNES color, input, battery, NTSC/PAL audio, copier header, HiROM, CX4, and reload passed (%.2f ms/frame)\n",
           millis_per_frame);
}
