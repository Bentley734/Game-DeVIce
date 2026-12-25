/* Drop-in Windows PNG skins. SPDX-License-Identifier: GPL-3.0-or-later */
#define COBJMACROS
#include <windows.h>
#include <wincodec.h>
#include <stdlib.h>
#include <string.h>
#include "skin_png.h"
#include "player.h"

enum { STRIDE = PC_WIDTH * 4, DISPLAY = 778, MAX_PIXELS = 16 * 1024 * 1024 };

/* Premultiplied BGRA already represents the source composited over black. */
static WICRect ink_bounds(const BYTE *pixels, UINT stride, int w, int h)
{
    int left = w, top = h, right = 0, bottom = 0;
    for (int y = 0; y < h; ++y) {
        const BYTE *row = pixels + y * stride;
        for (int x = 0; x < w; ++x) {
            const BYTE *p = row + 4*x;
            if (!(p[0] | p[1] | p[2])) continue;
            left = min(left, x);
            right = max(right, x+1);
            top = min(top, y);
            bottom = y+1;
        }
    }
    return (WICRect){left, top, right-left, bottom-top};
}

/* Intersect consecutive transparent spans enclosed by both sides of a frame.
 * Ignore transparent margins, screw holes, and gaps between controls. */
static int window_rect(const BYTE *image, struct layout *out)
{
    int left = 0, right = PC_WIDTH, top = 0;
    for (int y = 0; y <= PC_HEIGHT; ++y) {
        int a = PC_WIDTH / 2, b = a;
        if (y < PC_HEIGHT) {
            const BYTE *alpha = image + y * STRIDE + 3;
            while (a > 0 && alpha[4*(a-1)] <= 4) --a;
            while (b < PC_WIDTH && alpha[4*b] <= 4) ++b;
        }
        if (a && b < PC_WIDTH && min(right,b) - max(left,a) >= PC_WIDTH/3) {
            left = max(left,a);
            right = min(right,b);
        } else {
            if (y - top >= PC_WIDTH/4) {
                *out = (struct layout){PC_HEIGHT, left, top, right-left, y-top};
                return 1;
            }
            top = y+1;
            left = 0;
            right = PC_WIDTH;
        }
    }
    return 0;
}

static int place_display(const BYTE *image, WICRect dst, int panel, struct layout *out)
{
    if (panel) {
        WICRect ink = ink_bounds(image, STRIDE, PC_WIDTH, PC_HEIGHT);
        int y = min(DISPLAY, ink.Y);
        if (y < PC_HEIGHT / 4 || ink.Height <= 0) return 0;
        *out = (struct layout){PC_HEIGHT-y, 0, 0, PC_WIDTH, y};
        return 1;
    }
    if (window_rect(image, out)) return 1;

    /* SP LCD: 82.5% of the casing width, 3:2, inside the black bezel.
     * Measure from the shell, independent of source padding and color. */
    int h = 2 * MulDiv(dst.Width, 11, 40);
    int w = h * 3 / 2;
    int x = (PC_WIDTH - w) / 2, y = dst.Y + MulDiv(dst.Width, 27, 200);
    if (w < PC_WIDTH / 3 || y + h > dst.Y + dst.Height) return 0;
    for (int j = y+2; j < y+h-2; ++j) {
        for (int i = x+2; i < x+w-2; ++i) {
            const BYTE *p = image + j * STRIDE + 4*i;
            if (p[0] > 12 || p[1] > 12 || p[2] > 12) return 0;
        }
    }
    *out = (struct layout){PC_HEIGHT, x, y, w, h};
    return 1;
}

uint8_t *skin_png_load(const wchar_t *path, struct layout *layout)
{
    if (!path || !*path || !layout) return NULL;
    HRESULT co = CoInitializeEx(NULL, COINIT_MULTITHREADED);
    if (FAILED(co) && co != RPC_E_CHANGED_MODE) return NULL;
    IWICImagingFactory *factory = NULL;
    IWICStream *stream = NULL;
    IWICBitmapDecoder *decoder = NULL;
    IWICBitmapFrameDecode *frame = NULL;
    IWICBitmapSource *converted = NULL;
    IWICBitmap *bitmap = NULL;
    IWICBitmapLock *lock = NULL;
    IWICBitmapClipper *clip = NULL;
    IWICBitmapScaler *scale = NULL;
    BYTE *source, *canvas = NULL, *result = NULL;
    UINT width, height, stride, bytes;
    STATSTG stat;
#define TRY(call) do { if (FAILED(call)) goto done; } while (0)
    TRY(CoCreateInstance(&CLSID_WICImagingFactory, NULL, CLSCTX_INPROC_SERVER,
                         &IID_IWICImagingFactory, (void **)&factory));
    TRY(IWICImagingFactory_CreateStream(factory, &stream));
    TRY(IWICStream_InitializeFromFilename(stream, path, GENERIC_READ));
    TRY(IWICStream_Stat(stream, &stat, STATFLAG_NONAME));
    if (stat.cbSize.QuadPart > 32 * 1024 * 1024) goto done;
    TRY(CoCreateInstance(&CLSID_WICPngDecoder, NULL, CLSCTX_INPROC_SERVER,
                         &IID_IWICBitmapDecoder, (void **)&decoder));
    TRY(IWICBitmapDecoder_Initialize(decoder, (IStream *)stream, WICDecodeMetadataCacheOnDemand));
    TRY(IWICBitmapDecoder_GetFrame(decoder, 0, &frame));
    TRY(IWICBitmapFrameDecode_GetSize(frame, &width, &height));
    if (width < 32 || height < 32 || width > 8192 || height > 8192 || width*height > MAX_PIXELS)
        goto done;
    TRY(WICConvertBitmapSource(&GUID_WICPixelFormat32bppPBGRA, (IWICBitmapSource *)frame, &converted));
    TRY(IWICImagingFactory_CreateBitmapFromSource(factory, converted, WICBitmapCacheOnLoad, &bitmap));
    TRY(IWICBitmap_Lock(bitmap, NULL, WICBitmapLockRead, &lock));
    TRY(IWICBitmapLock_GetStride(lock, &stride));
    TRY(IWICBitmapLock_GetDataPointer(lock, &bytes, &source));
    WICRect src = ink_bounds(source, stride, width, height);
    IWICBitmapLock_Release(lock);
    lock = NULL;
    if (src.Width <= 0 || src.Height <= 0) goto done;

    int panel = src.Height * 5 <= src.Width * 6;
    WICRect dst = {0, 0, PC_WIDTH, PC_HEIGHT};
    if (panel) {
        /* Match the original bottom-aligned 9:16 crop, retaining its padding. */
        int rows = min((int)height, MulDiv(width, PC_HEIGHT, PC_WIDTH));
        src = (WICRect){0, height-rows, width, rows};
        dst.Height = min(PC_HEIGHT, MulDiv(rows, PC_WIDTH, width));
        dst.Y = PC_HEIGHT - dst.Height;
    } else if (src.Height * PC_WIDTH > src.Width * PC_HEIGHT) {
        dst.Width = MulDiv(src.Width, PC_HEIGHT, src.Height);
        dst.X = (PC_WIDTH - dst.Width) / 2;
    } else {
        dst.Height = MulDiv(src.Height, PC_WIDTH, src.Width);
        dst.Y = (PC_HEIGHT - dst.Height) / 2;
    }
    TRY(IWICImagingFactory_CreateBitmapClipper(factory, &clip));
    TRY(IWICBitmapClipper_Initialize(clip, (IWICBitmapSource *)bitmap, &src));
    TRY(IWICImagingFactory_CreateBitmapScaler(factory, &scale));
    TRY(IWICBitmapScaler_Initialize(scale, (IWICBitmapSource *)clip, dst.Width, dst.Height,
        dst.Width > src.Width ? WICBitmapInterpolationModeCubic : WICBitmapInterpolationModeFant));
    /* Reserve a full stride past the last row's centered starting point. */
    canvas = calloc(PC_HEIGHT + 1, STRIDE);
    if (!canvas) goto done;
    TRY(IWICBitmapScaler_CopyPixels(scale, NULL, STRIDE, dst.Height * STRIDE,
                                    canvas + dst.Y * STRIDE + 4*dst.X));
    struct layout bounds;
    if (!place_display(canvas, dst, panel, &bounds)) goto done;
    result = malloc(STRIDE * bounds.art_height);
    if (!result) goto done;
    memcpy(result, canvas + (PC_HEIGHT - bounds.art_height) * STRIDE, STRIDE * bounds.art_height);
    if (!panel) {
        for (int j = bounds.y; j < bounds.y + bounds.h; ++j)
            memset(result + j * STRIDE + 4 * bounds.x, 0, 4 * bounds.w);
    }
    for (int i = 3; i < STRIDE * bounds.art_height; i += 4) result[i] = 255;
    *layout = bounds;
done:
    free(canvas);
    if (scale) IWICBitmapScaler_Release(scale);
    if (clip) IWICBitmapClipper_Release(clip);
    if (lock) IWICBitmapLock_Release(lock);
    if (bitmap) IWICBitmap_Release(bitmap);
    if (converted) IWICBitmapSource_Release(converted);
    if (frame) IWICBitmapFrameDecode_Release(frame);
    if (decoder) IWICBitmapDecoder_Release(decoder);
    if (stream) IWICStream_Release(stream);
    if (factory) IWICImagingFactory_Release(factory);
    if (SUCCEEDED(co)) CoUninitialize();
    return result;
#undef TRY
}
