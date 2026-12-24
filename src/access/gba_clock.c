/* The Game Boy Advance core with a way to the clock on its cartridges (Ruby, Sapphire, Emerald and others have one);
 * compiled in place of gba.c, which is included as it is. That clock shows the computer's date and time, plus what it was
 * set ahead by. */
#include "cores/gba/gba.c"

/* How many seconds it is ahead of the computer's clock. */
int64_t digamma_gba_clock_ahead(void)
{
    return core && core->rtc.override == RTC_WALLCLOCK_OFFSET ? core->rtc.value / 1000 : 0;
}

void digamma_gba_clock_set(int64_t ahead)
{
    if (!core)
        return;
    core->rtc.override = RTC_WALLCLOCK_OFFSET;
    core->rtc.value = ahead * 1000;
}

/* 1 when the loaded cartridge has a clock. A save that comes from a real cartridge or another emulator can say how far that
 * one's clock was off. The core reads this before the first frame; here it is done at once, and put into the one number
 * above, which is then all there is to know. */
int digamma_gba_clock(void)
{
    if (!core)
        return 0;
    struct GBAMemory *memory = &((struct GBA *)core->board)->memory;
    if (!(memory->hw.devices & HW_RTC))
        return 0;
    size_t at = GBASavedataSize(&memory->savedata) & ~(size_t)0xff;
    if (rtc_pending && at > 0 && at <= sizeof save_buffer - sizeof(struct GBASavedataRTCBuffer) && save_buffer[at] != 0xff)
        GBASavedataRTCRead(&memory->savedata);
    rtc_pending = false;
    digamma_gba_clock_set(digamma_gba_clock_ahead() - memory->hw.rtc.offset);
    memory->hw.rtc.offset = 0;
    return 1;
}
