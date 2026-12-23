#ifndef DIGAMMA_MGBA_PLATFORM_H
#define DIGAMMA_MGBA_PLATFORM_H

#if defined(__SCE__) || defined(__FreeBSD__) || defined(__linux__)
#define HAVE_LOCALE 1
#define HAVE_USELOCALE 1
#define HAVE_LOCALTIME_R 1
#if defined(__SCE__) || defined(__FreeBSD__)
#define HAVE_XLOCALE 1
#define HAVE_SNPRINTF_L 1
#define HAVE_STRTOF_L 1
#endif
#endif

#endif
