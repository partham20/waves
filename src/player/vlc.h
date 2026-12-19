// Single place that includes libVLC, so the MSVC fix lives in one spot.
#pragma once

#if defined(_MSC_VER)
#include <BaseTsd.h>
typedef SSIZE_T ssize_t;
#endif

#include <vlc/vlc.h>
#include <vlc/libvlc_version.h>

#define WAVES_LIBVLC_4 (LIBVLC_VERSION_INT >= LIBVLC_VERSION(4, 0, 0, 0))
