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

#[repr(C)]
pub struct libvlc_track_description_t {
    pub i_id: c_int,
    pub psz_name: *mut c_char,
    pub p_next: *mut libvlc_track_description_t,
}

#[repr(C)]
pub struct libvlc_equalizer_t {
    _private: [u8; 0],
}

#[repr(C)]
pub struct libvlc_audio_output_device_t {
    pub p_next: *mut libvlc_audio_output_device_t,
    pub psz_device: *mut c_char,
    pub psz_description: *mut c_char,
}

// libvlc_state_t
pub const LIBVLC_OPENING: c_int = 1;
pub const LIBVLC_BUFFERING: c_int = 2;
pub const LIBVLC_PLAYING: c_int = 3;
pub const LIBVLC_PAUSED: c_int = 4;
pub const LIBVLC_STOPPED: c_int = 5;
pub const LIBVLC_ENDED: c_int = 6;
pub const LIBVLC_ERROR: c_int = 7;

pub type libvlc_video_lock_cb =
    Option<unsafe extern "C" fn(opaque: *mut c_void, planes: *mut *mut c_void) -> *mut c_void>;
pub type libvlc_video_unlock_cb = Option<
    unsafe extern "C" fn(opaque: *mut c_void, picture: *mut c_void, planes: *const *mut c_void),
>;
pub type libvlc_video_display_cb =
    Option<unsafe extern "C" fn(opaque: *mut c_void, picture: *mut c_void)>;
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
    pub fn libvlc_set_user_agent(
        p_instance: *mut libvlc_instance_t,
        name: *const c_char,
        http: *const c_char,
    );

    pub fn libvlc_media_new_path(
        p_instance: *mut libvlc_instance_t,
        path: *const c_char,
    ) -> *mut libvlc_media_t;
    pub fn libvlc_media_release(p_md: *mut libvlc_media_t);
    pub fn libvlc_media_new_location(
        p_instance: *mut libvlc_instance_t,
        psz_mrl: *const c_char,
    ) -> *mut libvlc_media_t;
    pub fn libvlc_media_add_option(p_md: *mut libvlc_media_t, psz_options: *const c_char);

    pub fn libvlc_media_player_new(
        p_instance: *mut libvlc_instance_t,
    ) -> *mut libvlc_media_player_t;
    pub fn libvlc_media_player_release(p_mi: *mut libvlc_media_player_t);
    pub fn libvlc_media_player_set_media(
        p_mi: *mut libvlc_media_player_t,
        p_md: *mut libvlc_media_t,
    );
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

    pub fn libvlc_audio_equalizer_get_preset_count() -> c_uint;
    pub fn libvlc_audio_equalizer_get_preset_name(u_index: c_uint) -> *const c_char;
    pub fn libvlc_audio_equalizer_get_band_count() -> c_uint;
    pub fn libvlc_audio_equalizer_get_band_frequency(u_index: c_uint) -> f32;
    pub fn libvlc_audio_equalizer_new() -> *mut libvlc_equalizer_t;
    pub fn libvlc_audio_equalizer_new_from_preset(u_index: c_uint) -> *mut libvlc_equalizer_t;
    pub fn libvlc_audio_equalizer_release(p_equalizer: *mut libvlc_equalizer_t);
    pub fn libvlc_audio_equalizer_set_preamp(
        p_equalizer: *mut libvlc_equalizer_t,
        f_preamp: f32,
    ) -> c_int;
    pub fn libvlc_audio_equalizer_get_preamp(p_equalizer: *mut libvlc_equalizer_t) -> f32;
    pub fn libvlc_audio_equalizer_set_amp_at_index(
        p_equalizer: *mut libvlc_equalizer_t,
        f_amp: f32,
        u_band: c_uint,
    ) -> c_int;
    pub fn libvlc_audio_equalizer_get_amp_at_index(
        p_equalizer: *mut libvlc_equalizer_t,
        u_band: c_uint,
    ) -> f32;
    pub fn libvlc_media_player_set_equalizer(
        p_mi: *mut libvlc_media_player_t,
        p_equalizer: *mut libvlc_equalizer_t,
    ) -> c_int;

    pub fn libvlc_audio_output_device_enum(
        mp: *mut libvlc_media_player_t,
    ) -> *mut libvlc_audio_output_device_t;
    pub fn libvlc_audio_output_device_list_release(p_list: *mut libvlc_audio_output_device_t);
    pub fn libvlc_audio_output_device_set(
        mp: *mut libvlc_media_player_t,
        module: *const c_char,
        device_id: *const c_char,
    );

    pub fn libvlc_media_player_set_rate(p_mi: *mut libvlc_media_player_t, rate: f32) -> c_int;
    pub fn libvlc_track_description_list_release(
        p_track_description: *mut libvlc_track_description_t,
    );
    pub fn libvlc_audio_get_track_description(
        p_mi: *mut libvlc_media_player_t,
    ) -> *mut libvlc_track_description_t;
    pub fn libvlc_audio_get_track(p_mi: *mut libvlc_media_player_t) -> c_int;
    pub fn libvlc_audio_set_track(p_mi: *mut libvlc_media_player_t, i_track: c_int) -> c_int;
    pub fn libvlc_video_get_spu_description(
        p_mi: *mut libvlc_media_player_t,
    ) -> *mut libvlc_track_description_t;
    pub fn libvlc_video_get_spu(p_mi: *mut libvlc_media_player_t) -> c_int;
    pub fn libvlc_video_set_spu(p_mi: *mut libvlc_media_player_t, i_spu: c_int) -> c_int;
    pub fn libvlc_media_player_add_slave(
        p_mi: *mut libvlc_media_player_t,
        i_type: c_int,
        psz_uri: *const c_char,
        b_select: bool,
    ) -> c_int;
}
