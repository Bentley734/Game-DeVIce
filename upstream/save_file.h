#ifndef DIGAMMA_SAVE_FILE_H
#define DIGAMMA_SAVE_FILE_H

#include <stddef.h>
#include <stdint.h>

int digamma_read_save(const char *path, uint8_t *data, size_t size);
int digamma_replace_save(const char *path, const uint8_t *data, size_t size);

#endif
