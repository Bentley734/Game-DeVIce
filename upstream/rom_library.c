#include "rom_library.h"
#include "emulation.h"

#ifndef GD_SHARED_LIBRARY
#include <dirent.h>
#endif
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#ifdef _WIN32
#include <direct.h>
#include <windows.h>
#endif

static const struct rom_folder {
    const char *name;
    const char *probe;
} folders[DIGAMMA_SECTION_COUNT] = {
    [DIGAMMA_SECTION_GB] = {"GB", "cart.gb"},
    [DIGAMMA_SECTION_GBC] = {"GBC", "cart.gbc"},
    [DIGAMMA_SECTION_GBA] = {"GBA", "cart.gba"},
    [DIGAMMA_SECTION_NES] = {"NES", "cart.nes"},
    [DIGAMMA_SECTION_SNES] = {"SNES", "cart.sfc"},
    [DIGAMMA_SECTION_GENESIS] = {"Genesis", "cart.md"},
};

const char *digamma_rom_basename(const char *name)
{
    const char *slash = strrchr(name, '/');
    return slash ? slash + 1 : name;
}

enum digamma_section digamma_rom_section(const char *name)
{
    if (!name) return DIGAMMA_SECTION_COUNT;
    const char *base = digamma_rom_basename(name);
    switch (digamma_rom_system(base)) {
    case DIGAMMA_GB:
        return strlen(strrchr(base, '.')) == 4 ? DIGAMMA_SECTION_GBC : DIGAMMA_SECTION_GB;
    case DIGAMMA_GBA: return DIGAMMA_SECTION_GBA;
    case DIGAMMA_NES: return DIGAMMA_SECTION_NES;
    case DIGAMMA_SNES: return DIGAMMA_SECTION_SNES;
    case DIGAMMA_GENESIS: return DIGAMMA_SECTION_GENESIS;
    default: return DIGAMMA_SECTION_COUNT;
    }
}

const char *digamma_section_folder(enum digamma_section section)
{
    return (unsigned)section < DIGAMMA_SECTION_COUNT ? folders[section].name : NULL;
}

static unsigned char fold(unsigned char c)
{
    return c >= 'A' && c <= 'Z' ? c + ('a' - 'A') : c;
}

static int by_name(const void *left, const void *right)
{
    const unsigned char *a = (const unsigned char *)digamma_rom_basename(left);
    const unsigned char *b = (const unsigned char *)digamma_rom_basename(right);
    while (*a && fold(*a) == fold(*b)) {
        a++;
        b++;
    }
    int order = (int)fold(*a) - (int)fold(*b);
    return order ? order : strcmp(left, right);
}

static int path_mode(const char *path)
{
    struct stat info;
#ifdef _WIN32
    DWORD type = GetFileAttributesA(path);
    if (type == INVALID_FILE_ATTRIBUTES || (type & FILE_ATTRIBUTE_REPARSE_POINT)) return 0;
    return stat(path, &info) == 0 ? info.st_mode : 0;
#else
    return lstat(path, &info) == 0 ? info.st_mode : 0;
#endif
}

int digamma_rom_path(char path[DIGAMMA_PATH_CAP], const char *directory, const char *name, const char *suffix)
{
    if (!directory || !name || !suffix || strchr(name, '\\')) return -1;
    const char *base = digamma_rom_basename(name);
    const char *folder = digamma_section_folder(digamma_rom_section(base));
    if (!folder || strlen(base) > DIGAMMA_ROM_NAME_MAX) return -1;
    if (base != name) {
        size_t length = strlen(folder);
        if ((size_t)(base - name) != length + 1 || strncmp(name, folder, length)) return -1;
    }
    int length = snprintf(path, DIGAMMA_PATH_CAP, "%s/%s%s", directory, name, suffix);
    return length >= 0 && length < DIGAMMA_PATH_CAP ? 0 : -1;
}

static int folder_path(char path[DIGAMMA_PATH_CAP], const char *directory, const char *name)
{
    int size = snprintf(path, DIGAMMA_PATH_CAP, "%s/%s", directory, name);
    return size < 0 || size >= DIGAMMA_PATH_CAP ? -1 : 0;
}

void digamma_rom_create_folders(const char *directory)
{
    for (size_t i = 0; i < sizeof folders / sizeof folders[0]; i++) {
        char path[DIGAMMA_PATH_CAP];
        if (!digamma_rom_system(folders[i].probe) || folder_path(path, directory, folders[i].name)) continue;
#ifdef _WIN32
        _mkdir(path);
#else
        mkdir(path, 0777);
#endif
    }
}

/* The combined Windows build enumerates both front ends via Rust's UTF-8
 * scanner. It only needs the portable key helpers from this translation unit. */
#ifndef GD_SHARED_LIBRARY
static int scan_folder(struct digamma_rom_library *library, const char *directory,
                       const char *path, const struct rom_folder *folder)
{
    DIR *dir = opendir(path);
    if (!dir) return -1;

    int status = 0;
    for (;;) {
        errno = 0;
        const struct dirent *entry = readdir(dir);
        if (!entry) {
            if (errno) status = -1;
            break;
        }
        enum digamma_section section = digamma_rom_section(entry->d_name);
        if (section == DIGAMMA_SECTION_COUNT || strlen(entry->d_name) > DIGAMMA_ROM_NAME_MAX) continue;
        const struct rom_folder *expected = &folders[section];
        if (folder && expected != folder) continue;
        char key[DIGAMMA_ROM_KEY_MAX + 1], file[DIGAMMA_PATH_CAP];
        if (folder) {
            snprintf(key, sizeof key, "%s/%s", folder->name, entry->d_name);
        } else {
            /* The organized copy takes precedence when a name exists in both places. */
            snprintf(key, sizeof key, "%s/%s", expected->name, entry->d_name);
            char subdirectory[DIGAMMA_PATH_CAP];
            if (!folder_path(subdirectory, directory, expected->name) && S_ISDIR(path_mode(subdirectory)) &&
                !digamma_rom_path(file, directory, key, "") && S_ISREG(path_mode(file))) continue;
            strcpy(key, entry->d_name);
        }
        if (digamma_rom_path(file, directory, key, "") || !S_ISREG(path_mode(file))) continue;

        if (library->count < DIGAMMA_ROM_LIMIT) {
            strcpy(library->names[library->count++], key);
        } else {
            library->omitted++;
            library->omitted_by_section[section]++;
        }
    }
    closedir(dir);
    return status;
}

int digamma_rom_scan(struct digamma_rom_library *library, const char *directory)
{
    library->count = library->omitted = 0;
    memset(library->omitted_by_section, 0, sizeof library->omitted_by_section);
    if (scan_folder(library, directory, directory, NULL)) return -1;
    for (size_t i = 0; i < sizeof folders / sizeof folders[0]; i++) {
        char path[DIGAMMA_PATH_CAP];
        if (!digamma_rom_system(folders[i].probe) || folder_path(path, directory, folders[i].name) ||
            !S_ISDIR(path_mode(path))) continue;
        if (scan_folder(library, directory, path, &folders[i])) return -1;
    }
    qsort(library->names, library->count, sizeof library->names[0], by_name);
    return 0;
}
#endif
