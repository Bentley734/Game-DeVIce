/* Embedded and drop-in gameplay skins. SPDX-License-Identifier: GPL-3.0-or-later */
#include "skins.h"
#include "ui.h"
#include <windows.h>
#include <stdlib.h>
#include <wchar.h>

extern const uint8_t *gd_skin(unsigned id, unsigned *length);
static const struct layout panel = {PC_HEIGHT-778, 0, 0, PC_WIDTH, 778};
static const struct layout plain = {0, 0, 0, PC_WIDTH, PC_HEIGHT};
static const struct layout gba_sp = {PC_HEIGHT, 102, 108, 660, 440};
static struct skin builtin[SKIN_COUNT] = {
    [SKIN_BLACK]        = {L"Pocket Black", &panel, NULL},
    [SKIN_PINK]         = {L"Atomic Pink", &panel, NULL},
    [SKIN_PLAIN]        = {L"Plain", &plain, NULL},
    [SKIN_PIKACHU]      = {L"Pikachu", &panel, NULL},
    [SKIN_BULBASAUR]    = {L"Bulbasaur", &panel, NULL},
    [SKIN_CHARMANDER]   = {L"Charmander", &panel, NULL},
    [SKIN_SQUIRTLE]     = {L"Squirtle", &panel, NULL},
    [SKIN_RAYQUAZA_SP]  = {L"Rayquaza SP", &gba_sp, NULL}
};

/* THEME is a byte. Only keep the most recently viewed images decoded. */
enum { MAX_CUSTOM = 256-SKIN_COUNT, CACHE_SIZE = 10 };
struct file_skin {
    wchar_t name[MAX_PATH];
    FILETIME modified;
    DWORD size;
    int seen, valid;
    uint64_t used;
    struct layout area;
    struct skin skin;
};
static wchar_t folder[DIGAMMA_PATH_CAP];
static struct file_skin files[MAX_CUSTOM], *order[MAX_CUSTOM];
static int count, cached;
static uint64_t serial;

int pc_skins_init(const wchar_t *root)
{
    for (int i = 0; i < SKIN_COUNT; ++i) {
        int height = builtin[i].layout->art_height;
        if (!height) continue;
        unsigned length = 0;
        builtin[i].art = gd_skin(10+i, &length);
        if (!builtin[i].art || length != PC_WIDTH * (unsigned)height * 4u) return 0;
    }
    if (!root || !*root || wcslen(root) >= DIGAMMA_PATH_CAP-8) return 0;
    wcscpy(folder, root);
    wcscat(folder, L"\\skins");
    CreateDirectoryW(folder,NULL);
    return 1;
}

static void release(struct file_skin *f)
{
    if (!f->skin.art) return;
    free((void *)f->skin.art);
    f->skin.art = NULL;
    --cached;
}

void pc_skins_destroy(void)
{
    for (int i = 0; i < MAX_CUSTOM; ++i) release(&files[i]);
    memset(files,0,sizeof files);
    count = 0;
}

static int decode(struct file_skin *f)
{
    f->used = ++serial;
    if (f->skin.art) return 1;
    wchar_t path[DIGAMMA_PATH_CAP + MAX_PATH + 8];
    swprintf(path,ARRAYSIZE(path),L"%ls\\%ls.png",folder,f->name);
    uint8_t *art = skin_png_load(path,&f->area);
    if (!art) return 0;
    if (cached >= CACHE_SIZE) {
        struct file_skin *oldest = NULL;
        for (int i = 0; i < MAX_CUSTOM; ++i)
            if (files[i].skin.art && (!oldest || files[i].used < oldest->used)) oldest = &files[i];
        if (oldest) release(oldest);
    }
    f->skin = (struct skin){f->name, &f->area, art};
    ++cached;
    return 1;
}

int pc_skin_count(void) { return SKIN_COUNT + count; }

const struct skin *pc_skin_get(int index)
{
    if (index < 0 || index >= pc_skin_count()) return &builtin[SKIN_BLACK];
    if (index < SKIN_COUNT) return &builtin[index];
    struct file_skin *f = order[index-SKIN_COUNT];
    if (!decode(f)) return &builtin[SKIN_BLACK];
    return &f->skin;
}

static int compare_names(const wchar_t *a, const wchar_t *b)
{
    return CompareStringOrdinal(a,-1,b,-1,TRUE)-CSTR_EQUAL;
}

int pc_skin_find(const wchar_t *name)
{
    for (int i = 0; i < count; ++i)
        if (!compare_names(name,order[i]->name)) return SKIN_COUNT+i;
    return SKIN_BLACK;
}

static int compare_files(const void *a, const void *b)
{
    const struct file_skin *left = *(struct file_skin *const *)a;
    const struct file_skin *right = *(struct file_skin *const *)b;
    return compare_names(left->name,right->name);
}

/* Poll only in Settings. Remember failed decodes until the file changes or
 * the user requests a refresh, including files still being copied. */
int pc_skins_scan(int force)
{
    wchar_t pattern[DIGAMMA_PATH_CAP+8];
    swprintf(pattern,ARRAYSIZE(pattern),L"%ls\\*.png",folder);
    for (int i = 0; i < MAX_CUSTOM; ++i) files[i].seen = 0;
    int changed = 0;
    WIN32_FIND_DATAW data;
    HANDLE search = FindFirstFileW(pattern,&data);
    if (search != INVALID_HANDLE_VALUE) {
        do {
            if ((data.dwFileAttributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT))
                || data.nFileSizeHigh || !data.nFileSizeLow || data.nFileSizeLow > 32*1024*1024)
                continue;
            wchar_t *ext = wcsrchr(data.cFileName,L'.');
            if (!ext || ext == data.cFileName || _wcsicmp(ext,L".png")) continue;
            *ext = 0;
            struct file_skin *f = NULL;
            for (int i = 0; i < MAX_CUSTOM; ++i) {
                if (!files[i].name[0]) {
                    if (!f) f = &files[i];
                } else if (!compare_names(files[i].name,data.cFileName)) {
                    f = &files[i];
                    break;
                }
            }
            if (!f) continue;
            f->seen = 1;
            if (!force && f->size == data.nFileSizeLow &&
                !CompareFileTime(&f->modified,&data.ftLastWriteTime) && !wcscmp(f->name,data.cFileName))
                continue;
            changed = 1;
            release(f);
            wcscpy(f->name,data.cFileName);
            f->size = data.nFileSizeLow;
            f->modified = data.ftLastWriteTime;
            f->valid = decode(f);
        } while (FindNextFileW(search,&data));
        FindClose(search);
    }
    count = 0;
    for (int i = 0; i < MAX_CUSTOM; ++i) {
        struct file_skin *f = &files[i];
        if (!f->seen && f->name[0]) {
            release(f);
            *f = (struct file_skin){0};
            changed = 1;
        }
        if (f->valid) order[count++] = f;
    }
    qsort(order,count,sizeof order[0],compare_files);
    return changed;
}
