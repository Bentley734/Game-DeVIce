/* The Game Boy core together with a way into its memory, for the save editor, and a cartridge clock that
 * keeps real time. The core's own file is included as it is; the build compiles this one in its place,
 * because the machine's layout is private to it. */
#include "vendor/binjgb/emulator.c"

#include <time.h>

uint8_t *digamma_binjgb_work_ram(Emulator *e, size_t *size)
{
    *size = sizeof e->state.wram.data;
    return e->state.wram.data;
}

uint8_t *digamma_binjgb_cartridge_ram(Emulator *e, size_t *size)
{
    *size = e->state.ext_ram.size;
    return e->state.ext_ram.data;
}

/* The clock on an MBC3 cartridge. The core works it out from how long the machine has run, so it stands
 * still while the Game Boy is put away, races in fast forward and starts over with a restart; it also
 * answers the ninth bit of the day count with the first one. This one goes on like the battery-driven
 * clock it stands for. All times are in seconds. */
static struct {
    int64_t since;   /* when the count was 0, in real time */
    int64_t halted;  /* the count while the game has the clock stopped, else -1 */
    int64_t at;      /* the last time the game took a reading (the core's tick, real time, count) */
    int64_t count;
    Ticks latch;
} rtc;

enum { RTC_SECONDS = 8, RTC_MINUTES, RTC_HOURS, RTC_DAYS, RTC_FLAGS, RTC_DAY = 24 * 60 * 60 };

/* Is it the clock that the game looks at? Then its reading is there. */
static int rtc_chosen(Emulator *e)
{
    const Mbc3 *mbc3 = &MMAP_STATE.mbc3;
    if (!MMAP_STATE.ext_ram_enabled || !mbc3->latched || mbc3->rtc_reg < RTC_SECONDS || mbc3->rtc_reg > RTC_FLAGS)
        return 0;
    if (rtc.latch != mbc3->latch_ticks) {
        rtc.latch = mbc3->latch_ticks;
        rtc.at = time(NULL);
        rtc.count = rtc.halted >= 0 ? rtc.halted : rtc.at > rtc.since ? rtc.at - rtc.since : 0;
    }
    return 1;
}

static u8 rtc_read(Emulator *e, MaskedAddress addr)
{
    if (!rtc_chosen(e))
        return mbc3_read_ext_ram(e, addr);
    int64_t day = rtc.count / RTC_DAY;
    switch (MMAP_STATE.mbc3.rtc_reg) {
    case RTC_SECONDS: return rtc.count % 60;
    case RTC_MINUTES: return rtc.count / 60 % 60;
    case RTC_HOURS: return rtc.count / 3600 % 24;
    case RTC_DAYS: return day & 0xff;
    default: return (day >> 8 & 1) | (rtc.halted >= 0) << 6 | (day >= 512) << 7;
    }
}

static void rtc_write(Emulator *e, MaskedAddress addr, u8 value)
{
    if (!rtc_chosen(e)) {
        mbc3_write_ext_ram(e, addr, value);
        return;
    }
    int64_t day = rtc.count / RTC_DAY, over = day >= 512, halt = rtc.halted >= 0;
    int64_t hours = rtc.count / 3600 % 24, minutes = rtc.count / 60 % 60, seconds = rtc.count % 60;
    day %= 512;
    switch (MMAP_STATE.mbc3.rtc_reg) {
    case RTC_SECONDS: seconds = value % 60; break;
    case RTC_MINUTES: minutes = value % 60; break;
    case RTC_HOURS: hours = value % 24; break;
    case RTC_DAYS: day = (day & 0x100) | value; break;
    default:
        day = (day & 0xff) | (value & 1) << 8;
        halt = value >> 6 & 1;
        over = value >> 7;
    }
    rtc.count = (((over * 512 + day) * 24 + hours) * 60 + minutes) * 60 + seconds;
    rtc.since = rtc.at - rtc.count;
    rtc.halted = halt ? rtc.count : -1;
}

/* Puts this clock into the cartridge, standing where the core's own one stands; 0 = the cartridge has none. */
int digamma_binjgb_clock(Emulator *e)
{
    if (e->memory_map.read_ext_ram != mbc3_read_ext_ram)
        return 0;
    const Mbc3 *mbc3 = &MMAP_STATE.mbc3;
    int64_t count = (mbc3->offset_ticks + (mbc3->rtc_halt ? 0 : TICKS)) / CPU_TICKS_PER_SECOND;
    rtc.since = time(NULL) - count;
    rtc.halted = mbc3->rtc_halt ? count : -1;
    rtc.latch = ~(Ticks)0;
    e->memory_map.read_ext_ram = rtc_read;
    e->memory_map.write_ext_ram = rtc_write;
    return 1;
}

void digamma_gb_clock_read(int64_t *since, int64_t *halted)
{
    *since = rtc.since;
    *halted = rtc.halted;
}

void digamma_gb_clock_set(int64_t since, int64_t halted)
{
    rtc.since = since;
    rtc.halted = halted;
    rtc.latch = ~(Ticks)0;
}
