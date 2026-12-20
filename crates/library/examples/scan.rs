//! cargo run -p waves-library --example scan -- <folder>
fn main() {
    let folder = std::env::args().nth(1).expect("folder");
    let lib = waves_library::Library::open_in_memory().unwrap();
    let r = waves_library::scan(
        &lib,
        &[folder.into()],
        &std::env::temp_dir().join("waves-probe-covers"),
        |_| {},
    )
    .unwrap();
    println!("{r:?}");
    for t in lib.tracks(&Default::default()).unwrap() {
        println!(
            "{} | {} | {} | {} | #{} | {}ms | cover={}",
            t.title,
            t.artist,
            t.album,
            t.album_artist,
            t.track_no,
            t.duration_ms,
            t.cover.is_some()
        );
    }
}
