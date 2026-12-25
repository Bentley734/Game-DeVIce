/* Pixel art for the test cartridge preview. Colors here are BGRX
 * words, written directly into the top-down DIB. SPDX-License-Identifier: GPL-3.0-or-later */
#pragma once

enum { SKY_W = 216, SKY_H = 76 };
static uint32_t skyline[SKY_H][SKY_W];

#include "mix.h"

static void dot(int x, int y, uint32_t c)
{
    if ((unsigned)x < SKY_W && (unsigned)y < SKY_H) skyline[y][x] = c;
}

static void palm(int x, int y, int height, int lean)
{
    const uint32_t ink = 0x0e1026;
    for (int i = 0; i <= height; i++) {
        int dx = lean*i*i/(height*height);
        for (int w = -1; w < 1 + i*3/height; ++w) dot(x+dx+w, y+i, ink);
    }
    /* Each frond follows a small arch with a broken fringe of leaves. */
    static const int branches[][3] = {
        {-23,5,8}, {-16,-6,7}, {-8,-10,3}, {12,-8,4},
        {22,-2,5}, {19,10,9}, {-14,16,10}, {8,14,5}
    };
    for (unsigned b = 0; b < sizeof branches/sizeof *branches; b++) {
        for (int i = 0; i <= 32; ++i) {
            int dx = branches[b][0]*i*height/(32*38);
            int dy = (branches[b][1]*i*8 - branches[b][2]*i*(32-i))*height/(256*38);
            int len = (i < 28) + (i < 23) + (i < 14) + (i%5 < 2);
            for (int j = 0; j <= len*height/38; j++)
                dot(x + dx, y + dy+j, ink);
        }
    }
}

static void make_sunset(void)
{
    enum { SUN_X = 160, SUN_Y = 37, SEA = 51 };
    for (int y = 0; y < SKY_H; ++y) {
        for (int x = 0; x < SKY_W; ++x) {
            int dx = x-SUN_X, dy = y-SUN_Y, d = dx*dx + dy*dy;
            uint32_t c = y < 27 ? mix(0x191535, 0x6541a1, y, 27) :
                         mix(0x6541a1, 0xff7094, y-27, SEA-27);
            c = mix(c, 0xff6683, 1700-d, 2900);
            if (d <= 17*17 && (dy < -4 || (dy+6)%4 != 0))
                c = mix(0xffebb1, 0xff7666, dy+17, 30);
            if (y >= SEA) {
                c = mix(0x563983, 0x161938, y-SEA, 21);
                int jitter = ((y*21 + x/5)*131)%37;
                if (dx*dx < (17-y%5)*(17-y%5) && jitter < 21)
                    c = mix(0xff8591, c, y-SEA, 17);
            }
            skyline[y][x] = c;
        }
    }
    static const int stars[][2] = {
        {83,14},{103,24},{116,11},{123,29},{138,20},{154,8},{172,13},
        {182,22},{198,6},{209,12},{129,4},{104,9},{96,31},{143,11}
    };
    for (unsigned i = 0; i < sizeof stars/sizeof *stars; i++) {
        int x = stars[i][0], y = stars[i][1];
        if (i%4 == 2) for (int k = -1; k <= 1; ++k) {
            dot(x+k,y,0xb498df);
            dot(x,y+k,0xb498df);
        }
        dot(x,y,0xffedcc);
    }
    /* Two layers of towers along the shore. */
    static const int towers[][3] = {
        {83,10,12},{94,12,18},{107,8,12},{116,9,23},{126,7,16},
        {134,6,11},{141,7,7},{150,6,4},{172,5,8},{180,9,15},{190,8,11},
        {94,14,10},{112,10,14},{124,8,10},{134,6,18},{141,7,11},{149,9,6},
        {166,7,4},{175,6,10},{184,8,18},{195,15,15}
    };
    for (unsigned i = 0; i < sizeof towers/sizeof *towers; ++i) {
        int x = towers[i][0], w = towers[i][1], h = towers[i][2];
        uint32_t color = i < 11 ? 0x563166 : 0x261f48;
        if (h >= 18) {
            for (int k = -4; k <= 0; ++k) dot(x+w/2,SEA-h+k,color);
            for (int k = 2; k < w-1; ++k) dot(x+k,SEA-h-1,color);
            dot(x+w/2, SEA-h-5, 0xffac97);
        }
        for (int row = 0; row < h; row++) for (int j = 0; j < w; j++) {
            int light = (row*13+j*5+i*23)%17;
            int lit = j%2 && j < w-1 && row%3 == 1 && light < 7;
            dot(x+j,SEA-h+row,lit ? (light < 3 ? 0xffba89 : 0xab83d4) : color);
        }
    }
    for (int x = 78; x < SKY_W; ++x) {
        dot(x,SEA,0x282047);
        if (x%7 == 2) dot(x,SEA,0xf68aa5);
    }
    for (int i = 0; i < 90; i++) {
        int x = 95 + (i*73)%115, y = SEA+1+(i*i+i*3+5)%19;
        for (int j = 0; j < 1+i%6; ++j)
            dot(x+j,y,mix(skyline[y][x],i%3 ? 0xb195ff : 0xff8090,1,3));
    }
    palm(190,22,43,11);
    palm(211,36,30,-4);
    for (int y = 0; y < SKY_H; ++y) for (int x = 0; x < SKY_W; ++x) {
        uint32_t c = skyline[y][x];
        int shore = 66 - (x-173)*(x-173)/122;
        if (x > 170 && y >= shore + x%3) c = 0x0e1026;
        c = mix(0x101322,c,x-63,76);
        skyline[y][x] = mix(c,0x0e101b,y-53,SKY_H-54);
    }
}
