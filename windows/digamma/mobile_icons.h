/* Single-ink phone pictograms. SPDX-License-Identifier: GPL-3.0-or-later */
#pragma once
#include <math.h>

enum symbol { CART, GEAR, RESUME, PAUSE, PALETTE, SCALE, SCREEN, PAD, SPEAKER, CHIP, MUTED, STICKS, FORWARD, APP_GRID, ICON_LINK, STYLE };

/* Shape coordinates are logical units relative to the icon center.
 * Round rectangles take half-extents, lines take a stroke radius. */
static int mi_disk(float x, float y, float r)
{
    return x*x + y*y <= r*r;
}

static int mi_rect(float x, float y, float w, float h, float r)
{
    return mi_disk(fmaxf(0, fabsf(x)-w+r), fmaxf(0, fabsf(y)-h+r), r);
}

static int mi_line(float x, float y, float x0, float y0, float x1, float y1, float r)
{
    float dx = x1-x0, dy = y1-y0;
    float t = ((x-x0)*dx + (y-y0)*dy) / (dx*dx + dy*dy);
    t = fminf(1, fmaxf(0, t));
    return mi_disk(x-x0-t*dx, y-y0-t*dy, r);
}

static int mi_cross(float x, float y, float r)
{
    return mi_rect(x,y,r,r*.32f,.35f) || mi_rect(x,y,r*.32f,r,.35f);
}

static int mi_device(float x, float y, int section)
{
    float a = fabsf(x);
    switch (section) {
    case DIGAMMA_SECTION_GB:
        /* Squared shell with one swept corner and slanted Start/Select. */
        return mi_rect(x,y,7.7f,11.5f,1.5f) &&
               !(x>3 && y>6.8f && !mi_disk(x-3,y-6.8f,4.7f)) &&
               !mi_rect(x,y+4.65f,5.4f,4.35f,.8f) &&
               !mi_cross(x+3.7f,y-3.65f,2.55f) &&
               !mi_disk(x-2,y-4.4f,1.3f) && !mi_disk(x-5,y-2.85f,1.3f) &&
               !mi_line(x,y,-2.75f,8.65f,-1.4f,8,.6f) &&
               !mi_line(x,y,.1f,8.65f,1.45f,8,.6f);
    case DIGAMMA_SECTION_GBC:
        /* Rounded chin and a glint in the curved display. */
        return mi_rect(x,y,8.4f,11.6f,2.65f) && y<11.6f-.024f*x*x &&
               (!mi_rect(x,y+4.65f,6.1f,4.65f,1.7f) ||
                 mi_line(x,y,-3.65f,-4.6f,-1.4f,-6.85f,.78f)) &&
               !mi_cross(x+4,y-3.7f,2.75f) &&
               !mi_disk(x-2.15f,y-4.55f,1.4f) && !mi_disk(x-5.4f,y-3,1.4f) &&
               !mi_rect(a-1.7f,y-8.25f,1.15f,.67f,.65f);
    case DIGAMMA_SECTION_GBA:
        return mi_rect(x*(1+.019f*y),y,11.9f,7.75f,5.6f) &&
               !mi_rect(x,y+.6f,4.85f,4.1f,.85f) &&
               !mi_cross(x+8.25f,y+.35f,2.2f) &&
               !mi_disk(x-7.15f,y-.6f,1.15f) && !mi_disk(x-9.65f,y+1.1f,1.15f) &&
               !mi_rect(x,y-5.3f,1.65f,.55f,.55f);
    case DIGAMMA_SECTION_NES:
        return mi_rect(x,y,12,6.2f,1.6f) && !mi_cross(x+7,y,3.15f) &&
               !mi_disk(x-5.05f,y-1,1.55f) && !mi_disk(x-9,y-1,1.55f) &&
               !mi_rect(x+.35f,y+4,3,.75f,.6f) &&
               !mi_rect(fabsf(x+.35f)-1.5f,y-1.45f,1,.72f,.65f);
    case DIGAMMA_SECTION_SNES:
        return (mi_disk(a-5.65f,y,6.4f) || (a<5.65f && y>=-6.4f && y<3)) &&
               !mi_cross(x+6.2f,y,3.1f) && !mi_disk(fabsf(x-6.35f)-2.55f,y,1.14f) &&
               !mi_disk(x-6.35f,fabsf(y)-2.55f,1.14f) &&
               !mi_line(x,y,-1.65f,1.25f,-.8f,.1f,.57f) &&
               !mi_line(x,y,.5f,1.25f,1.35f,.1f,.57f);
    case DIGAMMA_SECTION_GENESIS:
        /* Curved grips and a rising row of three face buttons. */
        return (mi_rect(x,y+2.35f-.028f*x*x,11.95f,6.15f,4.2f) ||
                mi_line(a,y,7.8f,-1.5f,9.15f,5.3f,2.9f)) && y<2.3f+.1f*x*x &&
               !mi_cross(x+6.5f,y+.65f,3.15f) && !mi_rect(x,y+4.8f,1.85f,.78f,.75f) &&
               !mi_disk(x-3.2f,y-1,1.3f) && !mi_disk(x-6.1f,y+.8f,1.3f) &&
               !mi_disk(x-9.25f,y+1.6f,1.3f);
    default: return 0;
    }
}

static int mi_wave(float x, float y, float r)
{
    y = fabsf(y);
    if (y>x) return mi_disk(x-r*.7071f,y-r*.7071f,1.05f);
    return mi_disk(x,y,r+1.05f) && !mi_disk(x,y,r-1.05f);
}

static int mi_glyph(float x, float y, enum symbol id)
{
    float a = fabsf(x), b = fabsf(y);
    switch (id) {
    case CART:
        return mi_rect(x,y,9.5f,10.5f,2) && x-y<17 &&
               !mi_rect(x,y+3.5f,6.9f,4.55f,.95f) &&
               !(y>5 && (a<.85f || fabsf(a-3.6f)<.85f));
    case GEAR:
        return (mi_disk(x,y,8.6f) || mi_rect(a-9,b,2.2f,2.05f,.9f) ||
                mi_rect(a,b-9,2.05f,2.2f,.9f) ||
                mi_rect((a+b)*.7071f-9,(a-b)*.7071f,2.2f,2.05f,.9f)) &&
               !mi_disk(x,y,4.1f);
    case RESUME:
        return (x>=-6 && x+1.8f*b<=8.4f) || mi_line(x,b,-6,8,8.4f,0,1.6f) ||
               mi_rect(x+6,y,1.6f,9.6f,1.6f);
    case PAUSE:
        return mi_rect(a-4.65f,y,2.9f,9.8f,1.65f);
    case PALETTE:
        return mi_disk(x,y,10.65f) && !(x>6 && y>2) &&
               !mi_disk(x-6,y-5.7f,3.7f) && !mi_disk(x-4.8f,y+4.8f,1.65f) &&
               !mi_disk(x+.55f,y+6.55f,1.65f) && !mi_disk(x+5.55f,y+3.65f,1.65f) &&
               !mi_disk(x+6.35f,y-1.9f,1.65f);
    case SCALE:
        return mi_rect(a-6.65f,b-9,3.6f,1.25f,1.25f) ||
               mi_rect(a-9,b-6.65f,1.25f,3.6f,1.25f);
    case SCREEN:
        return (mi_rect(x,y+1.8f,11.25f,7.75f,2.5f) &&
                !mi_rect(x,y+1.8f,9,5.5f,.75f)) ||
               (a<1.35f && y>5 && y<9) || mi_rect(x,y-9,5.55f,1.1f,1.1f);
    case PAD:
        return (mi_rect(x,y+1.8f,9.9f,5.65f,4.9f) ||
                mi_line(a,y,6.25f,-2.8f,8.5f,4.7f,3.35f)) &&
               !mi_cross(x+5.5f,y+1.6f,2.9f) &&
               !mi_disk(x-4,y+.6f,1.4f) && !mi_disk(x-7.2f,y+2.65f,1.4f);
    case SPEAKER:
    case MUTED:
        if (mi_rect(x+7.5f,y,3.5f,3.9f,1.2f) ||
            (x>=-6 && x<=.3f && b<=8.6f+x*.85f) || mi_rect(x+.55f,y,1,8.3f,1)) return 1;
        if (id == MUTED) return mi_line(x,b,4,3.05f,7.05f,0,1.15f) ||
                                mi_line(x,b,7.05f,0,10.1f,3.05f,1.15f);
        return mi_wave(x+1,y,6) || mi_wave(x+1,y,11);
    case CHIP:
        return (mi_rect(x,y,8,8,2.1f) &&
                (!mi_rect(x,y,5.6f,5.6f,.85f) || mi_rect(x,y,3.4f,3.4f,.65f))) ||
               ((a<1 || fabsf(a-4.65f)<1) && b>7 && b<11) ||
               ((b<1 || fabsf(b-4.65f)<1) && a>7 && a<11);
    case FORWARD:
        return (x >= -10 && x+1.33f*b < .4f) || (x >= .4f && x+1.33f*b < 11);
    case STICKS:
        /* Two thumbsticks in diagonal sockets. */
        if (x < 0) { x = -x; y = -y; }
        return mi_disk(x-5.8f,y-2.9f,3.1f) ||
               (mi_disk(x-5.8f,y-2.9f,6) && !mi_disk(x-5.8f,y-2.9f,4.45f));
    case APP_GRID:
        return mi_disk(a-5.35f,b-5.35f,4.25f);
    case ICON_LINK:
        return mi_rect(x,y,5.5f,1,1) ||
               (mi_rect(a-6,y,5.9f,5,5) && !mi_rect(a-6,y,4,3.1f,3.1f) && (a>3 || b>2.1f));
    case STYLE:
        return mi_rect((x+2*y+10)*.7071f,(x-2*y-10)*.7071f,7.6f,7.6f,1.35f) ||
               mi_line(a,y,0,4.75f,9.75f,-.125f,1.1f) ||
               mi_line(a,y,0,9.75f,9.75f,4.875f,1.1f);
    default: return 0;
    }
}

/* Cache 4x4 coverage, so cutouts and edges retain the underlying tile color
 * even over a gradient or a glass highlight. Only B, G and R are changed. */
static void mi_paint(int x, int y, int id, COLORREF ink)
{
    enum { SIDE = 52, COUNT = SYSTEMS + STYLE + 1 };
    static uint8_t ready[COUNT], masks[COUNT][SIDE][SIDE];
    if ((unsigned)id >= COUNT) return;
    if (!ready[id]) {
        for (int j = 0; j < 4*SIDE; ++j) for (int i = 0; i < 4*SIDE; ++i) {
            float u = (i+.5f)/8-SIDE*.25f, v = (j+.5f)/8-SIDE*.25f;
            masks[id][j/4][i/4] += id < SYSTEMS ? mi_device(u,v,id) :
                                   mi_glyph(u,v,(enum symbol)(id-SYSTEMS));
        }
        ready[id] = 1;
    }
    const uint8_t color[] = {GetBValue(ink), GetGValue(ink), GetRValue(ink)};
    GdiFlush();
    for (int j = 0; j < SIDE; ++j) for (int i = 0; i < SIDE; ++i) {
        unsigned alpha = masks[id][j][i];
        int px = 2*x+i-SIDE/2, py = 2*y+j-SIDE/2;
        if (!alpha || (unsigned)px >= PC_WIDTH || (unsigned)py >= PC_HEIGHT) continue;
        uint8_t *dst = pixels+4*(py*PC_WIDTH+px);
        for (int c = 0; c < 3; ++c)
            dst[c] = (uint8_t)((color[c]*alpha + dst[c]*(16-alpha) + 8)/16);
    }
}

static void mobile_device(int x, int y, int section, COLORREF ink)
{
    if ((unsigned)section < SYSTEMS) mi_paint(x,y,section,ink);
}

static void mobile_glyph(int x, int y, enum symbol id, COLORREF ink)
{
    mi_paint(x,y,SYSTEMS+id,ink);
}
