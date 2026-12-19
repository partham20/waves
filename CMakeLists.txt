cmake_minimum_required(VERSION 3.21)

project(Waves
    VERSION 0.1.0
    DESCRIPTION "A music-first media player built on libVLC"
    LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)

option(WAVES_BUILD_TESTS "Build unit tests" ON)

# Windows release builds use Qt 6.8 LTS; 6.4 is the floor so Ubuntu 24.04 can build it too.
find_package(Qt6 6.4 REQUIRED COMPONENTS Core Gui Qml Quick QuickControls2 Sql Svg Concurrent)
qt_standard_project_setup()

list(APPEND CMAKE_MODULE_PATH "${CMAKE_CURRENT_SOURCE_DIR}/cmake")
find_package(LibVLC REQUIRED)
find_package(WavesTagLib REQUIRED)

# Core library: everything except main(), so tests can link it.
add_library(waves_core STATIC
    src/player/PlayerEngine.cpp
    src/player/PlayerEngine.h
    src/player/QueueModel.cpp
    src/player/QueueModel.h
    src/player/VideoFrameSource.cpp
    src/player/VideoFrameSource.h
    src/player/VideoItem.cpp
    src/player/VideoItem.h
    src/player/Thumbnailer.cpp
    src/player/Thumbnailer.h
    src/player/vlc.h
    src/library/Track.h
    src/library/TagReader.cpp
    src/library/TagReader.h
    src/library/LibraryDb.cpp
    src/library/LibraryDb.h
    src/library/Scanner.cpp
    src/library/Scanner.h
    src/library/Library.cpp
    src/library/Library.h
    src/library/TrackModel.cpp
    src/library/TrackModel.h
    src/library/AlbumModel.cpp
    src/library/AlbumModel.h
    src/library/ArtistModel.cpp
    src/library/ArtistModel.h
    src/library/PlaylistModel.cpp
    src/library/PlaylistModel.h
    src/lyrics/LrcParser.cpp
    src/lyrics/LrcParser.h
    src/lyrics/LyricsModel.cpp
    src/lyrics/LyricsModel.h
)
target_include_directories(waves_core PUBLIC src)
target_compile_definitions(waves_core PUBLIC WAVES_VERSION="${PROJECT_VERSION}")
target_link_libraries(waves_core PUBLIC
    Qt6::Core Qt6::Gui Qt6::Qml Qt6::Quick Qt6::Sql Qt6::Concurrent
    LibVLC::LibVLC
    Waves::TagLib)

qt_add_executable(Waves WIN32 MACOSX_BUNDLE
    src/main.cpp
    src/platform/MediaControls.cpp
    src/platform/MediaControls.h
)
# System media controls: Windows overlay, MPRIS on Linux.
if(WIN32 AND MSVC)
    target_sources(Waves PRIVATE packaging/windows/waves.rc src/platform/MediaControlsWin.cpp)
    target_link_libraries(Waves PRIVATE windowsapp)
    target_compile_options(Waves PRIVATE /bigobj /permissive-)
elseif(UNIX AND NOT APPLE)
    find_package(Qt6 COMPONENTS DBus QUIET)
    if(Qt6DBus_FOUND)
        target_sources(Waves PRIVATE src/platform/MediaControlsMpris.cpp)
        target_link_libraries(Waves PRIVATE Qt6::DBus)
    else()
        target_sources(Waves PRIVATE src/platform/MediaControlsNone.cpp)
    endif()
else()
    if(WIN32)
        target_sources(Waves PRIVATE packaging/windows/waves.rc)
    endif()
    target_sources(Waves PRIVATE src/platform/MediaControlsNone.cpp)
endif()

set(WAVES_QML_FILES
    Main.qml Theme.qml Sidebar.qml SidebarButton.qml IconButton.qml PlayerBar.qml SeekBar.qml
    CoverImage.qml HomeView.qml SongsView.qml TrackRow.qml AlbumsView.qml AlbumPage.qml
    ArtistsView.qml ArtistPage.qml NowPlayingView.qml LyricsView.qml QueueView.qml
    SettingsView.qml EmptyLibrary.qml VideoView.qml SubtitleDialog.qml PlaylistsView.qml
    PlaylistPage.qml AddToPlaylistMenu.qml SearchView.qml VideosView.qml TextInputDialog.qml)
list(TRANSFORM WAVES_QML_FILES PREPEND "qml/" OUTPUT_VARIABLE WAVES_QML_PATHS)
# Serve the QML files from the module root, next to its qmldir.
foreach(file IN LISTS WAVES_QML_FILES)
    set_source_files_properties(qml/${file} PROPERTIES QT_RESOURCE_ALIAS ${file})
endforeach()
set_source_files_properties(qml/Theme.qml PROPERTIES QT_QML_SINGLETON_TYPE TRUE)

qt_add_qml_module(Waves
    URI Waves
    VERSION 1.0
    RESOURCE_PREFIX /qt/qml
    OUTPUT_DIRECTORY ${CMAKE_CURRENT_BINARY_DIR}/qml/Waves
    QML_FILES ${WAVES_QML_PATHS}
    RESOURCES
        resources/icons/waves.svg
        resources/icons/waves.png
        resources/icons/play.svg
        resources/icons/pause.svg
        resources/icons/play-dark.svg
        resources/icons/pause-dark.svg
        resources/icons/next.svg
        resources/icons/previous.svg
        resources/icons/shuffle.svg
        resources/icons/repeat.svg
        resources/icons/repeat-one.svg
        resources/icons/volume.svg
        resources/icons/volume-mute.svg
        resources/icons/lyrics.svg
        resources/icons/queue.svg
        resources/icons/home.svg
        resources/icons/songs.svg
        resources/icons/album.svg
        resources/icons/artist.svg
        resources/icons/settings.svg
        resources/icons/search.svg
        resources/icons/folder.svg
        resources/icons/back.svg
        resources/icons/playlist.svg
        resources/icons/video.svg
        resources/icons/plus.svg
        resources/icons/open.svg
)

target_link_libraries(Waves PRIVATE waves_core Qt6::Quick Qt6::QuickControls2 Qt6::Svg)

set_target_properties(Waves PROPERTIES
    OUTPUT_NAME Waves
    WIN32_EXECUTABLE ON)

if(WAVES_BUILD_TESTS)
    enable_testing()
    find_package(Qt6 REQUIRED COMPONENTS Test)
    add_subdirectory(tests)
endif()

install(TARGETS Waves RUNTIME DESTINATION .)
