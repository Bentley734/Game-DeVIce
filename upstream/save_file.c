#include "save_file.h"

#include <errno.h>
#include <stdio.h>
#ifdef _WIN32
#include <process.h>
#include <windows.h>
#else
#include <unistd.h>
#endif

#include "gb_core.h"
#include "rom_library.h"

int digamma_read_save(const char *path, uint8_t *data, size_t size)
{
    FILE *file = fopen(path, "rb");
    if (!file) return errno == ENOENT ? GB_CORE_LOAD_OK : GB_CORE_LOAD_SAVE_READ;
    size_t count = fread(data, 1, size, file);
    int extra = fgetc(file);
    int result = GB_CORE_LOAD_OK;
    if (ferror(file)) result = GB_CORE_LOAD_SAVE_READ;
    else if (count != size || extra != EOF) result = GB_CORE_LOAD_SAVE_FORMAT;
    fclose(file);
    return result;
}

int digamma_replace_save(const char *path, const uint8_t *data, size_t size)
{
    char temporary[DIGAMMA_PATH_CAP + 32];
    static unsigned serial;
#ifdef _WIN32
    unsigned pid = (unsigned)_getpid();
#else
    unsigned pid = (unsigned)getpid();
#endif
    FILE *file = NULL;
    for (unsigned i = 0; i < 32 && !file; ++i) {
        int length = snprintf(temporary, sizeof temporary, "%s.%x.%x.tmp", path, pid, ++serial);
        if (length < 0 || (size_t)length >= sizeof temporary) return -1;
        file = fopen(temporary, "wbx");
        if (!file && errno != EEXIST) break;
    }
    if (!file) return -1;
    int okay = fwrite(data, 1, size, file) == size;
    if (fclose(file) != 0) okay = 0;
#ifdef _WIN32
    if (okay) okay = MoveFileExA(temporary, path, MOVEFILE_REPLACE_EXISTING) != 0;
#else
    if (okay) okay = rename(temporary, path) == 0;
#endif
    if (!okay) remove(temporary);
    return okay ? 0 : -1;
}
