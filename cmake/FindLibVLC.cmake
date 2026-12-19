# Finds libVLC.
#
# On Windows, point LIBVLC_SDK_DIR at the "sdk" folder of VideoLAN's
# official vlc-3.0.x-win64 build (it holds include/ and lib/).
# Elsewhere, pkg-config is used.
#
# Defines the imported target LibVLC::LibVLC.

set(LIBVLC_SDK_DIR "" CACHE PATH "Path to the libVLC SDK (Windows)")

if(LIBVLC_SDK_DIR)
    find_path(LIBVLC_INCLUDE_DIR vlc/vlc.h PATHS "${LIBVLC_SDK_DIR}/include" NO_DEFAULT_PATH)
    find_library(LIBVLC_LIBRARY NAMES libvlc vlc PATHS "${LIBVLC_SDK_DIR}/lib" NO_DEFAULT_PATH)
else()
    find_package(PkgConfig QUIET)
    if(PkgConfig_FOUND)
        pkg_check_modules(PC_LIBVLC QUIET libvlc)
    endif()
    find_path(LIBVLC_INCLUDE_DIR vlc/vlc.h HINTS ${PC_LIBVLC_INCLUDE_DIRS})
    find_library(LIBVLC_LIBRARY NAMES vlc libvlc HINTS ${PC_LIBVLC_LIBRARY_DIRS})
endif()

include(FindPackageHandleStandardArgs)
find_package_handle_standard_args(LibVLC REQUIRED_VARS LIBVLC_LIBRARY LIBVLC_INCLUDE_DIR)

if(LibVLC_FOUND AND NOT TARGET LibVLC::LibVLC)
    add_library(LibVLC::LibVLC UNKNOWN IMPORTED)
    set_target_properties(LibVLC::LibVLC PROPERTIES
        IMPORTED_LOCATION "${LIBVLC_LIBRARY}"
        INTERFACE_INCLUDE_DIRECTORIES "${LIBVLC_INCLUDE_DIR}")
endif()

mark_as_advanced(LIBVLC_INCLUDE_DIR LIBVLC_LIBRARY)
