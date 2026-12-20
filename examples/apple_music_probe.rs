//! Spike for the Apple Music home: does iTunesLibrary load from an unsigned
//! `cargo run` binary, and does a JXA add reach Music?
//!
//! `cargo run --example apple_music_probe` prints counts.
//! `cargo run --example apple_music_probe -- add "<scratch playlist name>"`
//! also adds the first local song to that (existing, plain) playlist.

#[cfg(target_os = "macos")]
fn main() {
    use objc2_foundation::NSString;
    use objc2_itunes_library::{
        ITLibDistinguishedPlaylistKind, ITLibMediaItemMediaKind, ITLibPlaylistKind, ITLibrary,
    };

    let library = unsafe { ITLibrary::libraryWithAPIVersion_error(&NSString::from_str("1.1")) }
        .unwrap_or_else(|error| panic!("iTunesLibrary refused: {error:?}"));

    let items = unsafe { library.allMediaItems() };
    let (mut songs, mut cloud_only, mut protected) = (0, 0, 0);
    let mut first_local_song = None;
    for item in items.iter() {
        if unsafe { item.mediaKind() } != ITLibMediaItemMediaKind::KindSong {
            continue;
        }
        songs += 1;
        let location = unsafe { item.location() };
        if location.is_none() {
            cloud_only += 1;
        }
        let path = location.and_then(|url| url.path()).map(|p| p.to_string());
        let is_m4p = path.as_deref().is_some_and(|p| p.ends_with(".m4p"));
        if unsafe { item.isDRMProtected() } || is_m4p {
            protected += 1;
        } else if first_local_song.is_none() && path.is_some() {
            first_local_song = Some(hex_id(unsafe { item.persistentID().as_u64() }));
        }
    }

    let playlists = unsafe { library.allPlaylists() };
    let (mut user, mut folders, mut smart, mut built_in) = (0, 0, 0, 0);
    let mut by_name = std::collections::HashMap::new();
    for playlist in playlists.iter() {
        let distinguished = unsafe { playlist.distinguishedKind() };
        if unsafe { playlist.isPrimary() }
            || distinguished != ITLibDistinguishedPlaylistKind::KindNone
        {
            built_in += 1;
            continue;
        }
        match unsafe { playlist.kind() } {
            ITLibPlaylistKind::Folder => folders += 1,
            ITLibPlaylistKind::Smart => smart += 1,
            _ => user += 1,
        }
        println!(
            "{}: {} songs",
            unsafe { playlist.name() },
            unsafe { playlist.items() }.count()
        );
        by_name.insert(
            unsafe { playlist.name() }.to_string(),
            hex_id(unsafe { playlist.persistentID().as_u64() }),
        );
    }

    println!("songs: {songs}  cloud-only: {cloud_only}  protected: {protected}");
    println!(
        "playlists: {user}  folders: {folders}  smart: {smart}  built-in (hidden): {built_in}"
    );

    println!("user playlists: {:?}", by_name.keys().collect::<Vec<_>>());

    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [command, name] = args.as_slice()
        && command == "add"
    {
        let playlist_id = by_name.get(name).expect("no such playlist");
        let track_id = first_local_song.expect("no local song");
        add_with_jxa(&track_id, playlist_id);
        let reloaded =
            unsafe { ITLibrary::libraryWithAPIVersion_error(&NSString::from_str("1.1")) }.unwrap();
        let count = unsafe { reloaded.allPlaylists() }
            .iter()
            .find(|p| unsafe { p.name() }.to_string() == *name)
            .map(|p| unsafe { p.items() }.count());
        println!("after reload in this process: {count:?} songs");
    }
}

#[cfg(target_os = "macos")]
fn hex_id(id: u64) -> String {
    format!("{id:016X}")
}

#[cfg(target_os = "macos")]
fn add_with_jxa(track_id: &str, playlist_id: &str) {
    const SCRIPT: &str = r#"
function run(argv) {
  const music = Application("Music");
  const track = music.libraryPlaylists[0].tracks.whose({persistentID: argv[0]})[0];
  const playlist = music.userPlaylists.whose({persistentID: argv[1]})[0];
  track.duplicate({to: playlist});
  return "added " + track.name() + " to " + playlist.name();
}"#;
    let output = std::process::Command::new("osascript")
        .args(["-l", "JavaScript", "-e", SCRIPT, track_id, playlist_id])
        .output()
        .expect("osascript");
    println!("status: {}", output.status);
    println!("stdout: {}", String::from_utf8_lossy(&output.stdout).trim());
    println!("stderr: {}", String::from_utf8_lossy(&output.stderr).trim());
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("Apple Music needs macOS");
}
