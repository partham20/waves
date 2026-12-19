//! The small part of the libVLC 3 C API that Waves uses.
#![allow(non_camel_case_types)]

use std::ffi::{c_char, c_int, c_uint, c_void};

#[repr(C)]
pub struct libvlc_instance_t {
    _private: [u8; 0],
}
#[repr(C)]
pub struct libvlc_media_t {
    _private: [u8; 0],
}
#[repr(C)]
pub struct libvlc_media_player_t {
    _private: [u8; 0],
}

// libvlc_state_t
pub const LIBVLC_OPENING: c_int = 1;
pub const LIBVLC_BUFFERING: c_int = 2;
pub const LIBVLC_PLAYING: c_int = 3;
pub const LIBVLC_PAUSED: c_int = 4;
pub const LIBVLC_STOPPED: c_int = 5;
pub const LIBVLC_ENDED: c_int = 6;
pub const LIBVLC_ERROR: c_int = 7;

pub type libvlc_video_lock_cb = Option<unsafe extern "C" fn(opaque: *mut c_void, planes: *mut *mut c_void) -> *mut c_void>;
pub type libvlc_video_unlock_cb =
    Option<unsafe extern "C" fn(opaque: *mut c_void, picture: *mut c_void, planes: *const *mut c_void)>;
pub type libvlc_video_display_cb = Option<unsafe extern "C" fn(opaque: *mut c_void, picture: *mut c_void)>;
pub type libvlc_video_format_cb = Option<
    unsafe extern "C" fn(
        opaque: *mut *mut c_void,
        chroma: *mut c_char,
        width: *mut c_uint,
        height: *mut c_uint,
        pitches: *mut c_uint,
        lines: *mut c_uint,
    ) -> c_uint,
>;
pub type libvlc_video_cleanup_cb = Option<unsafe extern "C" fn(opaque: *mut c_void)>;

extern "C" {
    pub fn libvlc_new(argc: c_int, argv: *const *const c_char) -> *mut libvlc_instance_t;
    pub fn libvlc_release(p_instance: *mut libvlc_instance_t);
    pub fn libvlc_get_version() -> *const c_char;
    pub fn libvlc_set_user_agent(p_instance: *mut libvlc_instance_t, name: *const c_char, http: *const c_char);

    pub fn libvlc_media_new_path(p_instance: *mut libvlc_instance_t, path: *const c_char) -> *mut libvlc_media_t;
    pub fn libvlc_media_release(p_md: *mut libvlc_media_t);
    pub fn libvlc_media_new_location(p_instance: *mut libvlc_instance_t, psz_mrl: *const c_char) -> *mut libvlc_media_t;
    pub fn libvlc_media_add_option(p_md: *mut libvlc_media_t, psz_options: *const c_char);

    pub fn libvlc_media_player_new(p_instance: *mut libvlc_instance_t) -> *mut libvlc_media_player_t;
    pub fn libvlc_media_player_release(p_mi: *mut libvlc_media_player_t);
    pub fn libvlc_media_player_set_media(p_mi: *mut libvlc_media_player_t, p_md: *mut libvlc_media_t);
    pub fn libvlc_media_player_play(p_mi: *mut libvlc_media_player_t) -> c_int;
    pub fn libvlc_media_player_set_pause(mp: *mut libvlc_media_player_t, do_pause: c_int);
    pub fn libvlc_media_player_stop(p_mi: *mut libvlc_media_player_t);
    pub fn libvlc_media_player_get_length(p_mi: *mut libvlc_media_player_t) -> i64;
    pub fn libvlc_media_player_get_time(p_mi: *mut libvlc_media_player_t) -> i64;
    pub fn libvlc_media_player_set_time(p_mi: *mut libvlc_media_player_t, i_time: i64);
    pub fn libvlc_media_player_get_state(p_mi: *mut libvlc_media_player_t) -> c_int;
    pub fn libvlc_audio_set_volume(p_mi: *mut libvlc_media_player_t, i_volume: c_int) -> c_int;

    pub fn libvlc_video_set_callbacks(
        mp: *mut libvlc_media_player_t,
        lock: libvlc_video_lock_cb,
        unlock: libvlc_video_unlock_cb,
        display: libvlc_video_display_cb,
        opaque: *mut c_void,
    );
    pub fn libvlc_video_set_format_callbacks(
        mp: *mut libvlc_media_player_t,
        setup: libvlc_video_format_cb,
        cleanup: libvlc_video_cleanup_cb,
    );
}
