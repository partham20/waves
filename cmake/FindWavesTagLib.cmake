# Finds TagLib 1.11+ or 2.x and exposes it as Waves::TagLib.
# Works with TagLib's own CMake config (2.x, vcpkg), pkg-config (Linux distros)
# or a plain header/library search.

if(NOT TARGET Waves::TagLib)
    find_package(TagLib CONFIG QUIET)
    if(TARGET TagLib::tag)
        add_library(Waves::TagLib INTERFACE IMPORTED)
        set_target_properties(Waves::TagLib PROPERTIES INTERFACE_LINK_LIBRARIES TagLib::tag)
        set(WavesTagLib_FOUND TRUE)
    else()
        find_package(PkgConfig QUIET)
        if(PkgConfig_FOUND)
            pkg_check_modules(PC_TAGLIB QUIET taglib)
        endif()
        find_path(TAGLIB_INCLUDE_DIR taglib/fileref.h HINTS ${PC_TAGLIB_INCLUDE_DIRS} PATH_SUFFIXES ..)
        if(NOT TAGLIB_INCLUDE_DIR)
            find_path(TAGLIB_INCLUDE_DIR fileref.h HINTS ${PC_TAGLIB_INCLUDE_DIRS} PATH_SUFFIXES taglib)
            if(TAGLIB_INCLUDE_DIR)
                get_filename_component(TAGLIB_INCLUDE_DIR "${TAGLIB_INCLUDE_DIR}/.." ABSOLUTE)
            endif()
        endif()
        find_library(TAGLIB_LIBRARY NAMES tag taglib HINTS ${PC_TAGLIB_LIBRARY_DIRS})

        include(FindPackageHandleStandardArgs)
        find_package_handle_standard_args(WavesTagLib REQUIRED_VARS TAGLIB_LIBRARY TAGLIB_INCLUDE_DIR)

        if(WavesTagLib_FOUND)
            add_library(Waves::TagLib UNKNOWN IMPORTED)
            set_target_properties(Waves::TagLib PROPERTIES
                IMPORTED_LOCATION "${TAGLIB_LIBRARY}"
                INTERFACE_INCLUDE_DIRECTORIES "${TAGLIB_INCLUDE_DIR};${TAGLIB_INCLUDE_DIR}/taglib")
        endif()
        mark_as_advanced(TAGLIB_INCLUDE_DIR TAGLIB_LIBRARY)
    endif()
endif()
