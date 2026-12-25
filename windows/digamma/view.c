/* Native-resolution Windows phone UI. SPDX-License-Identifier: GPL-3.0-or-later */
#include "ui.h"
#include "skins.h"
#include "states.h"
#include <windows.h>
#include <stdio.h>
#include <string.h>
#include <stdlib.h>

static HDC dc;
static HBITMAP bitmap, old_bitmap;
static uint8_t *pixels;
#include "surfaces.h"

enum { TITLE, COMPACT, BODY, SMALL, MONO, BRAND, NUMBER, FONTS };
static HFONT fonts[2][FONTS];
static HFONT *face;
static enum menu_style style;
struct palette {
    COLORREF background, panel, line, faint, text, secondary, accent, focus, on_focus, key, warning;
};
static const struct palette palettes[] = {
    [IPHONE] = {
        INK(0xf2f2f7), INK(0xffffff), INK(0xdcdce1), INK(0x93939e), INK(0x121216),
        INK(0x5e5e69), INK(0x0065db), INK(0x0074ed), INK(0xffffff), INK(0xe1e3ed), INK(0x9e4300)
    },
    [IPHONE_DARK] = {
        INK(0x000000), INK(0x1c1c1e), INK(0x38383a), INK(0x919198), INK(0xfafafa),
        INK(0xbdbdc5), INK(0x64b5ff), INK(0x006de0), INK(0xffffff), INK(0x202d40), INK(0xffb34d)
    },
    [LIQUID_GLASS] = {
        INK(0x0a2045), INK(0x173765), INK(0x53779c), INK(0xb1d5f7), INK(0xffffff),
        INK(0xd9edff), INK(0xacfcff), INK(0xe0f6ff), INK(0x082554), INK(0x234976), INK(0xffdd92)
    },
    [LIQUID_GLASS_DARK] = {
        INK(0x070916), INK(0x191c39), INK(0x474d72), INK(0xb4b7db), INK(0xf9faff),
        INK(0xd3d8f8), INK(0xc9c0ff), INK(0xe3ddff), INK(0x191636), INK(0x2d2d53), INK(0xffbda3)
    },
    [GOLDEN_HOUR] = {
        INK(0xfff2e8), INK(0xfff6ee), INK(0xe2bdc4), INK(0x966381), INK(0x331839),
        INK(0x673759), INK(0x813055), INK(0x632967), INK(0xfffaf5), INK(0xffdbca), INK(0x9f322c)
    },
    [VICE_PINK] = {
        INK(0x310f42), INK(0x44154f), INK(0x86517d), INK(0xf4b1d6), INK(0xfff6fd),
        INK(0xffcee4), INK(0xffafd3), INK(0xffd9e7), INK(0x450e46), INK(0x682055), INK(0xffcb83)
    },
    [GOLDEN_HOUR_DARK] = {
        INK(0x0a0d1e), INK(0x17192e), INK(0x494362), INK(0xd2a995), INK(0xfff6eb),
        INK(0xe6cfcb), INK(0xffca80), INK(0xffbf72), INK(0x281526), INK(0x39293a), INK(0xffae87)
    },
    [VICE_PINK_DARK] = {
        INK(0x0e0614), INK(0x1c0d23), INK(0x593453), INK(0xe88cb8), INK(0xfff2fa),
        INK(0xeac4db), INK(0xff83bd), INK(0xff75ae), INK(0x280a20), INK(0x40172f), INK(0xffbe89)
    },
};

static int is_glass(enum menu_style s)
{
    return s == LIQUID_GLASS || s == LIQUID_GLASS_DARK;
}

static const struct palette *look;
#include "coast.h"
static const char *systems[] = {"Game Boy", "Game Boy Color", "Game Boy Advance",
                               "NES", "Super Nintendo", "Sega Genesis"};
static const char *builtins[] = {"binjgb", "binjgb", "mGBA", "FCEUmm", "LakeSnes", "ClownMDEmu"};

void view_destroy(void)
{
    pc_skins_destroy();
    if (old_bitmap) SelectObject(dc, old_bitmap);
    if (bitmap) DeleteObject(bitmap);
    if (dc) DeleteDC(dc);
    destroy_glass();
    destroy_coast();
    for (int s = 0; s < 2; ++s) for (int i = 0; i < FONTS; ++i) {
        if (fonts[s][i]) DeleteObject(fonts[s][i]);
        fonts[s][i] = NULL;
    }
    dc = NULL;
    old_bitmap = bitmap = NULL;
    pixels = NULL;
}

int view_init(const wchar_t *root)
{
    if (!pc_skins_init(root)) return 0;
    BITMAPINFO info = {.bmiHeader = {
        .biSize = sizeof(BITMAPINFOHEADER), .biWidth = PC_WIDTH, .biHeight = -PC_HEIGHT,
        .biPlanes = 1, .biBitCount = 32, .biCompression = BI_RGB
    }};
    dc = CreateCompatibleDC(NULL);
    bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, (void **)&pixels, NULL, 0);
    if (!dc || !bitmap) goto fail;
    old_bitmap = SelectObject(dc, bitmap);
    SetBkMode(dc, TRANSPARENT);
    SelectObject(dc, GetStockObject(NULL_PEN));
    SelectObject(dc, GetStockObject(DC_BRUSH));
    static const int sizes[2][FONTS] = {
        {40,30,20,17,15,18,19}, {41,30,20,17,15,18,19}
    };
    for (int s = 0; s < 2; ++s) for (int i = 0; i < FONTS; ++i) {
        int weight = i == TITLE || i == COMPACT ? FW_BOLD :
                     i == BODY || i == NUMBER ? FW_NORMAL : FW_SEMIBOLD;
        fonts[s][i] = CreateFontW(-2 * sizes[s][i], 0, 0, 0, weight,
                               0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS,
                               ANTIALIASED_QUALITY, DEFAULT_PITCH, L"Segoe UI");
        if (!fonts[s][i]) goto fail;
    }
    return 1;
fail:
    view_destroy();
    return 0;
}

/* Layout uses half-size units. GDI rasterizes at the final 864 x 1536. */
static void box(int x, int y, int w, int h, int radius, COLORREF color)
{
    SetDCBrushColor(dc, color);
    if (radius) RoundRect(dc, 2*x, 2*y, 2*(x+w)+1, 2*(y+h)+1, 4*radius, 4*radius);
    else Rectangle(dc, 2*x, 2*y, 2*(x+w)+1, 2*(y+h)+1);
}

static void label(int x, int y, int width, int height, int font, COLORREF color,
                  const char *text, unsigned align)
{
    RECT rect = {x*2, y*2, (x+width)*2, (y+height)*2};
    SelectObject(dc, face[font]);
    SetTextColor(dc, color);
    wchar_t wide[DIGAMMA_PATH_CAP];
    int n = MultiByteToWideChar(CP_UTF8, 0, text, -1, wide, ARRAYSIZE(wide));
    if (!n) return;
    DrawTextW(dc, wide, n-1, &rect, DT_NOPREFIX | align |
              (align & DT_WORDBREAK ? 0 : DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS));
}

#include "mobile_icons.h"

static int measure(const char *text, int font)
{
    SIZE size;
    SelectObject(dc, face[font]);
    wchar_t wide[DIGAMMA_PATH_CAP];
    int n = MultiByteToWideChar(CP_UTF8, 0, text, -1, wide, ARRAYSIZE(wide));
    if (!n || !GetTextExtentPoint32W(dc, wide, n-1, &size)) return 0;
    return (size.cx+1)/2;
}

static void chevron(int x, int y, int direction, COLORREF ink)
{
    GdiFlush();
    for (int j = -15; j <= 15; ++j) for (int i = -4; i <= 16; ++i) {
        float t = max(0,min(12,(i-abs(j)+12)*0.5f));
        float a = i-t, b = abs(j)+t-12;
        uint32_t *p = (uint32_t *)pixels + (y*2+j)*PC_WIDTH+x*2+i*direction;
        *p = tint(*p,INK(ink),2.8f-sqrtf(a*a+b*b));
    }
}

static void cap(int x, int y, const char *key, const char *action)
{
    int w = max(29, measure(key, MONO)+15);
    round_box(x,y,w,26,is_glass(style) ? 13 : 7,look->key);
    label(x,y-1,w,26,MONO,look->accent,key,DT_CENTER);
    label(x+w+9,y-2,184-w,29,SMALL,look->secondary,action,DT_LEFT);
}

static void commands(const struct ui *u)
{
    int pad = u->pad, library = u->page == LIBRARY, home = u->page == HOME;
    if (is_glass(style)) lens(13,666,406,90,26,0);
    else if (is_coast(style)) coast_panel(13,666,406,90,21,0);
    else box(23,668,386,1,0,look->line);
    if (u->page == SETTINGS) {
        cap(25,682,pad ? "D-pad" : "Up / Down","Move");
        if (u->cursor == THEME) cap(219,682,pad ? "Y" : "R","Refresh");
        else cap(219,682,pad ? "A" : "Enter","Change");
        cap(25,718,pad ? "Left / Right" : "< / >","Cycle");
        cap(219,718,pad ? "B" : "Backspace","Back");
        return;
    }
    int pages = library && u->counts[u->section] > ROWS;
    cap(25,682,pages ? "< / >" : pad ? "D-pad" : "Arrows",pages ? "Page" : "Move");
    cap(219,682,pad ? "A" : "Enter",library ? "Play" : "Open");
    cap(25,718,pad ? "Y" : "R","Refresh");
    cap(219,718,pad ? "B" : home ? "Esc" : "Backspace",home ? "Close" : "Back");
}

static void heading(const char *title, const char *sub)
{
    int font = measure(title,TITLE) > 265 ? COMPACT : TITLE;
    COLORREF brand = style == GOLDEN_HOUR || style == VICE_PINK ? INK(0xffe0c6) : look->accent;
    mobile_glyph(38,35,PAD,brand);
    label(57,19,200,30,BRAND,brand,"Digamma",DT_LEFT);
    label(25,49,389,56,font,is_coast(style) ? INK(0xffffff) : look->text,title,DT_LEFT);
    label(27,102,350,30,SMALL,is_coast(style) ? INK(0xfff1f1) : look->secondary,sub,DT_LEFT);
}

/* Return the centerline of a row. Group the systems between the optional
 * Quick Resume card and Settings. Keep space for preview and help. */
static int tile(const struct ui *u, int row, int count, int selected)
{
    int settings = u->page == SETTINGS, home = u->page == HOME;
    if (is_glass(style) || is_coast(style)) {
        int y = settings ? 141 + row*42 : 151 + row*63, h = settings ? 39 : 55;
        if (is_coast(style)) coast_panel(17,y,398,h,settings ? 14 : 17,selected);
        else lens(17,y,398,h,settings ? 17 : 23,selected);
        return y+h/2;
    }
    int h = settings ? 41 : 60;
    int start = home ? first_system_row(u) : 0;
    int y = (settings ? 144 : 149) + h*row;
    if (start && row) y += 9;
    if (home && row == count-1) y += 16;
    int first = row <= start || (home && row == count-1);
    int last = row == count-1 || (home && (row < start || row == count-2));
    COLORREF fill = selected ? look->focus : look->panel;
    surface(19,y,394,h,first ? 17 : 0,last ? 17 : 0,fill,fill);
    if (!first && !selected) {
        int previous = settings ? (int)option_at_row(row-1) : row-1+(home ? 0 : u->first);
        if (previous != u->cursor) {
            SetDCBrushColor(dc,look->line);
            Rectangle(dc,158,2*y,827,2*y+2);
        }
    }
    return y+h/2;
}

/* A separate visual language for each mobile style, with stable system colors. */
static void badge(int x, int y, int system, enum symbol id, int selected, int color)
{
    static const COLORREF top[] = {
        INK(0x71d847), INK(0x20d0ed), INK(0xad7dff), INK(0xff6765),
        INK(0xffb73b), INK(0x538eff), INK(0xadb2bc), INK(0x47dc90)
    };
    static const COLORREF bottom[] = {
        INK(0x14ae4a), INK(0x0087dc), INK(0x6c48ef), INK(0xec2957),
        INK(0xff7714), INK(0x2f42c8), INK(0x666c7c), INK(0x12a772)
    };
    COLORREF ink = selected ? look->on_focus : look->text;
    int r = system < 0 && id != RESUME && id != GEAR ? 15 : 18;
    if (is_coast(style)) {
        ink = selected ? look->on_focus : look->accent;
        round_box(x-r,y-r,2*r,2*r,r,selected ? shores[style].badge : look->key);
    } else if (!is_glass(style)) {
        surface(x-r,y-r,2*r,2*r,8,8,top[color],bottom[color]);
        ink = INK(0xffffff);
    }
    if (system >= 0) mobile_device(x,y,system,ink);
    else mobile_glyph(x,y,id,ink);
}

static void home_view(const struct ui *u)
{
    int total = 0;
    char text[80];
    for (int i = 0; i < SYSTEMS; i++) total += u->counts[i];
    snprintf(text,sizeof text,"%d cartridge%s",total,total == 1 ? "" : "s");
    heading("Library",text);
    const char *last = u->loaded[0] ? u->loaded : u->recent;
    int start = first_system_row(u), rows = SYSTEMS+1+start;
    for (int row = 0; row < rows; ++row) {
        int active = u->cursor == row, y = tile(u,row,rows,active);
        int i = row - start, resume = i < 0;
        int system = !resume && i < SYSTEMS;
        COLORREF ink = active ? look->on_focus : look->text;
        COLORREF sub = active ? look->on_focus : look->secondary;
        badge(51,y,system ? i : -1,resume ? RESUME : GEAR,active,resume ? SYSTEMS+1 : i);
        const char *name = system ? systems[i] : resume ? "Quick Resume" : "Settings";
        label(83,y-(resume ? 25 : 19),245,resume ? 28 : 38,BODY,ink,name,DT_LEFT);
        if (system) {
            snprintf(text,sizeof text,"%d",u->counts[i]);
            label(316,y-18,48,36,NUMBER,sub,text,DT_RIGHT);
        } else if (resume)
            label(83,y+1,282,22,MONO,sub,digamma_rom_basename(last),DT_LEFT);
        chevron(382,y,1,active ? ink : look->faint);
    }
    if (!total && !last[0]) {
        if (is_coast(style)) coast_panel(17,592,398,55,17,0);
        label(25,592,382,55,SMALL,look->secondary,"Add games to roms, then refresh.",DT_CENTER);
    }
}

static const char *style_names[MENU_STYLES] = {
    "iPhone","iPhone Dark","Liquid Glass","Liquid Glass Dark","Golden Hour","Vice Pink",
    "Golden Hour Dark","Vice Pink Dark"
};

static void style_picker(void)
{
    static const char *const captions[MENU_STYLES][2] = {
        {"iPhone","Light"}, {"iPhone","Dark"}, {"Glass","Light"},
        {"Glass","Dark"}, {"Golden","Hour"}, {"Vice","Pink"},
        {"Golden","Hour Dark"}, {"Vice Pink","Dark"}
    };
    /* Keep the selection centered, with two neighbors in each direction. */
    for (int offset = -2; offset <= 2; ++offset) {
        int i = (style + MENU_STYLES + offset) % MENU_STYLES;
        const struct palette *p = &palettes[i];
        int x = 190+offset*77, active = offset == 0;
        COLORREF top = p->background, bottom = p->background;
        if (i == LIQUID_GLASS) top = INK(0x2786c9);
        if (i == LIQUID_GLASS_DARK) top = INK(0x45408c);
        if (is_coast(i)) { top = INK(shores[i].sky[0]); bottom = INK(shores[i].sky[3]); }
        if (active) round_box(x-3,535,59,71,14,look->accent);
        round_box(x,538,53,65,11,active ? look->background : look->line);
        surface(x+3,541,47,59,8,8,top,bottom);
        round_box(x+8,548,21,4,2,is_coast(i) ? INK(0xffffff) : p->text);
        for (int k = 0; k < 2; ++k) {
            int y = 559+k*17;
            COLORREF ink = k ? p->secondary : p->on_focus;
            round_box(x+7,y,39,14,is_glass(i) ? 7 : 4,k ? p->panel : p->focus);
            round_box(x+11,y+4,6,6,2,k ? p->accent : ink);
            round_box(x+20,y+5,18-4*k,4,2,ink);
        }
        COLORREF ink = active ? look->accent : look->secondary;
        label(x-12,608,77,21,MONO,ink,captions[i][0],DT_CENTER);
        label(x-12,628,77,21,MONO,ink,captions[i][1],DT_CENTER);
    }
}

/* Skin labels come directly from Windows filenames, including Unicode. */
static void skin_label(int x, int y, int width, int height, int font, COLORREF color,
                       const wchar_t *name, unsigned align)
{
    RECT rect = {2*x,2*y,2*(x+width),2*(y+height)};
    SelectObject(dc,face[font]);
    SetTextColor(dc,color);
    DrawTextW(dc,name,-1,&rect,align|DT_NOPREFIX|DT_SINGLELINE|DT_VCENTER|DT_END_ELLIPSIS);
}

/* Show the full panels so bottom-corner artwork remains visible. The
 * neighboring panels follow the same wraparound order as the controls. */
static void skin_picker(int selected)
{
    BITMAPINFO info = {.bmiHeader = {.biSize = sizeof(BITMAPINFOHEADER),
        .biWidth = PC_WIDTH, .biPlanes = 1, .biBitCount = 32}};
    SetStretchBltMode(dc,HALFTONE);
    SetBrushOrgEx(dc,0,0,NULL);
    int count = pc_skin_count();
    for (int offset = -1; offset <= 1; ++offset) {
        const struct skin *skin = pc_skin_get((selected+offset+count)%count);
        int center = 216+offset*134;
        int w = offset ? 82 : 104, h = offset ? 72 : 91;
        int height = skin->layout->art_height;
        if (height && h*PC_WIDTH < height*w) w = (h*PC_WIDTH+height/2)/height;
        else if (height) h = max(1,(w*height+PC_WIDTH/2)/PC_WIDTH);
        int x = center-w/2, y = 584-h/2;
        round_box(x-5,y-5,w+10,h+10,10,offset ? look->line : look->accent);
        round_box(x-2,y-2,w+4,h+4,7,look->background);
        if (skin->art) {
            info.bmiHeader.biHeight = -height;
            StretchDIBits(dc,2*x,2*y,2*w,2*h,0,0,PC_WIDTH,height,
                          skin->art,&info,DIB_RGB_COLORS,SRCCOPY);
        } else {
            mobile_glyph(center,584,SCREEN,look->secondary);
        }
        skin_label(center-64,634,128,26,MONO,offset ? look->secondary : look->accent,skin->name,DT_CENTER);
    }
    chevron(148,584,-1,look->secondary);
    chevron(284,584,1,look->secondary);
}

static void volume_slider(const struct ui *u, int x, int y, int width, COLORREF ink)
{
    unsigned gain = volume_level(u);
    int filled = (int)gain*width/100;
    round_box(x,y-3,width,6,3,look->faint);
    if (filled) round_box(x,y-3,filled,6,3,ink);
    round_box(x+filled-7,y-7,14,14,7,ink);
    char text[12];
    snprintf(text,sizeof text,"%u%%",gain);
    label(x+width+12,y-16,51,32,SMALL,ink,text,DT_RIGHT);
}

static void settings_view(const struct ui *u)
{
    static const char *names[OPTION_IDS] = {
        [THEME]="Game skin", [SCALING]="Scale", [VIDEO]="Video", [SWAP]="Buttons",
        [MUTE]="Volume", [MENU_STYLE]="Menu style", [GTA_STICKS]="GTA sticks",
        [SPEED]="Fast-forward", [FAST_MODE]="Fast-forward mode"
    };
    static const char *values[OPTION_IDS][2] = {
        [SCALING] = {"Fit","Integer"}, [VIDEO] = {"Native","30 FPS"},
        [SWAP] = {"Standard","Swap A / B"}, [MUTE] = {"On","Muted"},
        [GTA_STICKS] = {"Off","On"}, [FAST_MODE] = {"Hold","Toggle"}
    };
    static const enum symbol icons[OPTION_IDS] = {
        [THEME]=PALETTE, [SCALING]=SCALE, [VIDEO]=SCREEN, [SWAP]=PAD, [MUTE]=SPEAKER,
        [MENU_STYLE]=STYLE, [GTA_STICKS]=STICKS, [SPEED]=FORWARD, [FAST_MODE]=PAD
    };
    static const int colors[OPTION_IDS] = {
        [THEME]=4, [SCALING]=1, [VIDEO]=5, [SWAP]=2, [MUTE]=3,
        [MENU_STYLE]=0, [GTA_STICKS]=7, [SPEED]=4, [FAST_MODE]=1
    };
    static const char *notes[OPTION_IDS][2] = {
        [SCALING] = {"Fit fills the available space and keeps the original proportions.",
                     "Integer scaling preserves an even grid of square pixels."},
        [VIDEO] = {"Show each frame at the cartridge's original speed.",
                   "Limit display updates to 30 FPS. The game still runs at its original speed."},
        [SWAP] = {"The two main buttons follow the controls shown in the help screen.",
                  "Swap the two main buttons on both keyboard and controller."},
        [GTA_STICKS] = {"Both sticks are disabled during controller lock. Turn on to move and look around in GTA VI.",
                        "While locked on the phone, move and look with the sticks. L1 sends A, L2 sends B. Hold L3 and press L2 for Game tools."},
        [FAST_MODE] = {"Hold R3 or Tab to speed up. Release to return to normal speed and sound.",
                       "Tap R3 or Tab to switch speed on or off. With shortcuts on, hold and release R3 instead. A quick tap goes back."},
        [MUTE] = {"Left and right adjust Digamma in 5% steps. Press A or Enter to mute. GTA VI keeps its own volume.",
                  "Press A or Enter to restore the previous volume. Right starts at 5%."},
    };
    char subtitle[64] = "Saved automatically";
    if (u->cursor == MENU_STYLE)
        snprintf(subtitle,sizeof subtitle,"Style %d of %d  /  Auto-save on",style+1,MENU_STYLES);
    if (u->cursor == THEME)
        snprintf(subtitle,sizeof subtitle,"Skin %d of %d  /  Auto-save on",u->prefs[THEME]+1,pc_skin_count());
    heading("Settings",subtitle);
    for (int row = 0; row < OPTIONS; ++row) {
        int i = option_at_row(row), active = u->cursor == i, y = tile(u,row,OPTIONS,active);
        COLORREF ink = active ? look->on_focus : look->text;
        badge(51,y,-1,i == MUTE && u->prefs[MUTE] ? MUTED : icons[i],active,colors[i]);
        int w;
        if (i == MUTE) {
            label(82,y-18,100,36,BODY,ink,names[i],DT_LEFT);
            volume_slider(u,198,y,118,active ? ink : look->accent);
            continue;
        } else if (i == THEME) {
            const wchar_t *name = pc_skin_get(u->prefs[i])->name;
            SIZE size = {0};
            SelectObject(dc,face[SMALL]);
            GetTextExtentPoint32W(dc,name,(int)wcslen(name),&size);
            w = min(148,(size.cx+1)/2+3);
            skin_label(369-w,y-20,w,40,SMALL,active ? ink : look->secondary,name,DT_RIGHT);
        } else {
            const char *value = i == MENU_STYLE ? style_names[style] :
                i == SPEED ? speed_label(u) :
                i == FAST_MODE ? values[i][u->fast_toggle] : values[i][u->prefs[i]];
            w = measure(value,SMALL)+3;
            label(369-w,y-20,w,40,SMALL,active ? ink : look->secondary,value,DT_RIGHT);
        }
        label(82,y-20,266-w,40,BODY,ink,names[i],DT_LEFT);
        chevron(382,y,1,active ? ink : look->faint);
        if (active) chevron(356-w,y,-1,ink);
    }
    if (is_coast(style)) coast_panel(13,526,406,135,20,0);
    if (u->cursor == MENU_STYLE) {
        style_picker();
    } else if (u->cursor == THEME) {
        skin_picker(u->prefs[THEME]);
    } else {
        label(27,539,365,28,MONO,look->accent,"ABOUT THIS SETTING",DT_LEFT);
        const char *note = u->cursor == SPEED ? "Choose a target speed from 1.5x to 8x. Game audio pauses during fast-forward." :
            u->cursor == FAST_MODE ? notes[FAST_MODE][u->fast_toggle] :
            notes[u->cursor][u->prefs[u->cursor]];
        label(27,572,370,82,SMALL,look->secondary,note,DT_WORDBREAK);
    }
}

static void shelf_view(const struct ui *u)
{
    int n = u->counts[u->section];
    char text[96];
    if (n) snprintf(text,sizeof text,"Cartridge %d of %d",u->cursor+1,n);
    else snprintf(text,sizeof text,"No cartridges");
    heading(systems[u->section],text);
    if (!n) {
        if (is_glass(style)) lens(19,278,394,156,26,0);
        if (is_coast(style)) coast_panel(19,278,394,156,20,0);
        mobile_glyph(216,312,CART,look->accent);
        label(22,334,388,45,BODY,look->text,"This shelf is empty",DT_CENTER);
        snprintf(text,sizeof text,"Add games to roms/%s and refresh.",digamma_section_folder(u->section));
        label(20,380,392,36,SMALL,look->secondary,text,DT_CENTER);
        return;
    }
    int rows = min(n-u->first,ROWS);
    for (int i = u->first; i < u->first+rows; ++i) {
        int active = u->cursor == i, y = tile(u,i-u->first,rows,active);
        int loaded = !strcmp(u->loaded,u->games[i]);
        COLORREF ink = active ? look->on_focus : look->text;
        mobile_glyph(49,y,loaded ? RESUME : CART,active ? ink : loaded ? look->accent : look->faint);
        char title[DIGAMMA_PATH_CAP];
        snprintf(title,sizeof title,"%s",digamma_rom_basename(u->games[i]));
        char *suffix = strrchr(title,'.');
        if (suffix && suffix != title) *suffix = '\0';
        label(79,y-18,293,36,measure(title,BODY) > 293 ? SMALL : BODY,ink,title,DT_LEFT);
        chevron(382,y,1,active ? ink : look->faint);
    }
    const char *file = digamma_rom_basename(u->games[u->cursor]);
    if (is_coast(style)) coast_panel(13,592,406,69,17,0);
    label(25,599,382,59,MONO,look->secondary,file,DT_WORDBREAK | DT_EDITCONTROL | DT_END_ELLIPSIS);
}

/* Both the skin viewport and the slot previews use nearest-neighbor scaling. */
static void blit_game(uint8_t *dst, int stride, int width, int height,
                      struct digamma_video v, int integer)
{
    if (!v.rgba || !v.width || !v.height || v.pitch < 4*(size_t)v.width) return;
    double scale = (double)width/v.width;
    if (scale*v.height > height) scale = (double)height/v.height;
    if (integer && scale >= 1) scale = (int)scale;
    int w = (int)(v.width*scale+0.5), h = (int)(v.height*scale+0.5);
    if (!w || !h) return;
    int x0 = (width-w)/2, y0 = (height-h)/2;
    unsigned offset[PC_WIDTH];
    for (int x = 0; x < w; ++x) offset[x] = 4*((2*x+1)*v.width / (2*w));
    for (int y = 0; y < h; ++y) {
        const uint8_t *src = v.rgba + ((2*y+1)*v.height / (2*h))*v.pitch;
        uint8_t *out = dst + ((y+y0)*stride+x0)*4;
        for (int x = 0; x < w; ++x, out += 4) {
            const uint8_t *p = src + offset[x];
            out[0] = p[2]; out[1] = p[1]; out[2] = p[0]; out[3] = 255;
        }
    }
}

static void tool_panel(int y, int h, int selected)
{
    if (is_glass(style)) lens(17,y,398,h,16,selected);
    else if (is_coast(style)) coast_panel(17,y,398,h,15,selected);
    else round_box(17,y,398,h,14,selected ? look->focus : look->panel);
}

static void tools_view(const struct ui *u)
{
    heading("Game tools",digamma_rom_basename(u->loaded));
    for (int slot = 0; slot <= 3; ++slot) {
        int y = 145 + slot*86, active = u->tool == slot;
        COLORREF ink = active ? look->on_focus : look->text;
        COLORREF sub = active ? ink : look->secondary;
        char stamp[32], title[24];
        uint8_t preview[PC_STATE_WIDTH*PC_STATE_HEIGHT*4];
        int filled = !pc_state_preview(slot,preview,stamp,sizeof stamp);
        tool_panel(y,72,active);
        if (filled) {
            GdiFlush();
            struct digamma_video v = {preview, PC_STATE_WIDTH, PC_STATE_HEIGHT, PC_STATE_WIDTH*4};
            blit_game(pixels + 8*((y+8)*PC_WIDTH+28),PC_WIDTH,168,112,v,0);
        } else {
            round_box(28,y+8,84,56,8,active ? look->key : look->background);
            mobile_glyph(70,y+36,slot ? CART : RESUME,look->accent);
        }
        snprintf(title,sizeof title,"Save slot %d",slot);
        label(128,y+7,242,29,BODY,ink,slot ? title : "Quick Resume",DT_LEFT);
        const char *detail = filled ? (*stamp ? stamp : "Saved") : slot ? "Empty" : "No automatic save yet";
        if (!pc_state_available()) detail = "Unavailable for this core";
        if (active && u->confirm) detail = u->confirm == 1 ? "Replace this save?" : "Restore this save?";
        else if (active && u->feedback[0]) detail = u->feedback;
        label(128,y+36,260,28,SMALL,sub,detail,DT_LEFT);
        if (active) chevron(385,y+36,1,ink);
    }
    static const char *names[] = {"Volume","Fast-forward"};
    static const enum symbol icons[] = {SPEAKER,FORWARD};
    for (int i = TOOL_VOLUME; i < TOOL_COUNT; ++i) {
        int y = 493+(i-TOOL_VOLUME)*72, active = u->tool == i;
        COLORREF ink = active ? look->on_focus : look->text;
        tool_panel(y,56,active);
        mobile_glyph(46,y+28,i == TOOL_VOLUME && u->prefs[MUTE] ? MUTED : icons[i-TOOL_VOLUME],
                     active ? ink : look->accent);
        label(70,y+8,165,40,BODY,ink,names[i-TOOL_VOLUME],DT_LEFT);
        if (i == TOOL_VOLUME) volume_slider(u,188,y+28,136,active ? ink : look->accent);
        else {
            const char *speed = speed_label(u);
            label(233,y+8,132,40,SMALL,active ? ink : look->secondary,speed,DT_RIGHT);
            chevron(383,y+28,1,active ? ink : look->faint);
            if (active) chevron(350-measure(speed,SMALL),y+28,-1,ink);
        }
    }
    if (is_glass(style)) lens(13,657,406,98,24,0);
    else if (is_coast(style)) coast_panel(13,657,406,98,20,0);
    else box(23,657,386,1,0,look->line);
    int pad = u->pad;
    if (u->tool <= SLOT_THREE) {
        cap(25,675,pad ? "A" : "Enter",u->confirm == 2 ? "Confirm load" : "Load state");
        if (u->tool != SLOT_AUTO)
            cap(220,675,pad ? "X" : "S",u->confirm == 1 ? "Confirm save" : "Save state");
        else cap(220,675,pad ? "R3" : "Tab","Fast-forward");
    } else {
        cap(25,675,pad ? "Left / Right" : "< / >","Adjust");
        if (u->tool == TOOL_VOLUME) cap(220,675,pad ? "A" : "Enter",u->prefs[MUTE] ? "Unmute" : "Mute");
        else cap(220,675,pad ? "R3" : "Tab",u->fast_toggle ? "Toggle in game" : "Hold in game");
    }
    cap(25,715,pad ? "D-pad" : "Up / Down","Move");
    cap(220,715,pad ? "B" : "Backspace",u->confirm ? "Cancel" : "Resume");
}

static void menu_view(const struct ui *u)
{
    if (is_glass(style)) make_glass(style == LIQUID_GLASS_DARK);
    if (is_coast(style)) coast_background();
    else if (is_glass(style) && glass) memcpy(pixels,glass->full,sizeof glass->full);
    else box(0,0,432,768,0,look->background);
    if (u->tools) {
        tools_view(u);
        return;
    }
    if (u->page == HOME) home_view(u);
    else if (u->page == SETTINGS) settings_view(u);
    else shelf_view(u);
    commands(u);
}

static void play_view(const struct ui *u, struct digamma_video v)
{
    const struct skin *skin = pc_skin_get(u->prefs[THEME]);
    const struct layout *area = skin->layout;
    int unframed = PC_HEIGHT - area->art_height;
    uint32_t *screen = (uint32_t *)pixels;
    for (int i = 0; i < unframed*PC_WIDTH; ++i) screen[i] = 0xff000000;
    if (skin->art) memcpy(screen + unframed*PC_WIDTH,skin->art,area->art_height*PC_WIDTH*4);
    blit_game(pixels + (area->y*PC_WIDTH + area->x)*4,PC_WIDTH,area->w,area->h,v,u->prefs[SCALING]);
    if (u->fast || u->feedback[0]) {
        char speed[24];
        snprintf(speed,sizeof speed,">>  %s",speed_label(u));
        int w = u->fast ? 110 : 176;
        round_box(216-w/2,599,w,40,17,INK(0x101824));
        label(216-w/2,599,w,40,BRAND,INK(0x82f3d1),u->fast ? speed : u->feedback,DT_CENTER);
    }
    if (u->pad_hint && !u->help) {
        int unlocked = u->pad_shortcuts;
        COLORREF accent = unlocked ? INK(0xffd38a) : INK(0x82f3d1);
        round_box(22,650,388,97,20,INK(0x526076));
        round_box(23,651,386,95,19,INK(0x101824));
        mobile_glyph(54,699,PAD,accent);
        label(81,658,314,25,BRAND,accent,
              unlocked ? "Controller shortcuts on" :
              u->prefs[GTA_STICKS] ? "Buttons locked  /  GTA sticks on" :
              "Controller locked to game",DT_LEFT);
        label(81,684,314,25,SMALL,INK(0xf4f7ff),unlocked ? "RB Start    L3 + LT Sound" :
              gta_buttons(u) ? "L1 = A     L2 = B     L3 + L2  Tools" :
              "LT  Game tools     R3  Fast-forward",DT_LEFT);
        label(81,709,314,25,SMALL,INK(0xf4f7ff),
              unlocked ? "Tap R3 Back   L3 Help   L3 + R3 Lock" :
              u->fast_toggle ? "Tap R3 for speed     L3 + R3 Unlock" :
              "Hold R3 for speed     L3 + R3 Unlock",DT_LEFT);
    }
    if (!u->help) return;
    int section = digamma_rom_section(u->loaded);
    const char *name = section >= SYSTEMS ? "" : builtins[section];
    if (is_glass(style)) {
        make_glass(style == LIQUID_GLASS_DARK);
        lens(12,401,408,349,28,0);
    } else {
        round_box(12,401,408,349,22,look->line);
        round_box(13,402,406,347,21,look->background);
    }
    mobile_glyph(43,430,PAUSE,look->accent);
    label(65,413,206,34,MONO,look->accent,"PAUSED",DT_LEFT);
    label(207,413,190,34,MONO,look->secondary,name,DT_RIGHT);
    label(32,445,369,37,BODY,look->text,digamma_rom_basename(u->loaded),DT_LEFT);
    box(32,489,365,1,0,look->line);
    int pad = u->pad, locked = pad && !u->pad_shortcuts;
    cap(31,508,pad ? "A / B" : "Z / X",u->prefs[SWAP] ? "B / A" : "A / B");
    cap(221,508,pad ? "D-pad" : "Arrows","Move");
    cap(31,546,locked ? "Menu" : pad ? "Menu / RB" : "Enter","Start");
    cap(221,546,pad ? "View" : "Shift",section == DIGAMMA_SECTION_GENESIS ? "Mode" : "Select");
    if (locked) {
        cap(31,584,"L3 + R3","Unlock");
        cap(221,584,gta_buttons(u) ? "L3 + L2" : "LT","Game tools");
    }
    else {
        cap(31,584,pad ? "Tap R3" : "Backspace","Back");
        cap(221,584,pad ? "L3 + LT" : "M",u->prefs[MUTE] ? "Unmute" : "Mute");
    }
    if (section == DIGAMMA_SECTION_GENESIS) {
        cap(31,622,locked ? "RB" : pad ? "X" : "A","C");
        cap(221,622,gta_buttons(u) && pad ? "X/Y/L3+L1" : locked ? "X/Y/LB" : pad ? "LB/LT/Y" : "Q/W/S","X / Y / Z");
    } else {
        if (section == DIGAMMA_SECTION_GBA || section == DIGAMMA_SECTION_SNES)
            cap(31,622,gta_buttons(u) && pad ? "L3+L1 / R1" : locked ? "LB / RB" : pad ? "LB / LT" : "Q / W","L / R");
        if (section == DIGAMMA_SECTION_SNES) cap(221,622,pad ? "X / Y" : "A / S","X / Y");
    }
    round_box(31,682,370,47,10,look->panel);
    label(31,682,370,47,SMALL,look->accent,pad && !locked ? "Release L3 to play" :
          pad && gta_buttons(u) ? "L1 = A    L2 = B    R3 Speed    F1 Resume" :
          pad ? "R3  Fast-forward     F1  Resume" : "F2  Game tools     Tab  Fast-forward",DT_CENTER);
}

const uint8_t *view_draw(const struct ui *u, struct digamma_video video)
{
    style = u->prefs[MENU_STYLE] < MENU_STYLES ? u->prefs[MENU_STYLE] : IPHONE;
    face = fonts[is_glass(style)];
    look = &palettes[style];
    if (u->page == PLAY && !u->tools) play_view(u, video);
    else menu_view(u);
    if (u->notice[0]) {
        box(19,535,394,126,12,look->warning);
        box(21,537,390,122,10,look->background);
        label(36,546,360,102,SMALL,look->warning,u->notice,DT_WORDBREAK | DT_CENTER);
    }
    GdiFlush();
    return pixels;
}
