// Native PCM supplied by the emulator cores. GPL-3.0-or-later.
#ifndef DIGAMMA_AUDIO_INPUT_H
#define DIGAMMA_AUDIO_INPUT_H

#include <stddef.h>
#include <stdint.h>

// Samples are interleaved signed PCM, with one or two channels per frame.
typedef void (*digamma_audio_sink)(const int16_t *samples, size_t frames,
                                   unsigned rate, unsigned channels);

#endif
