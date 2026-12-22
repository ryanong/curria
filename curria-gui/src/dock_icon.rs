//! Gives the Dock the app's icon when curria runs outside Curria.app, as it
//! does with `cargo run`. Inside the bundle, Info.plist already names it.

const ICON: &[u8] = include_bytes!("../../packaging/Curria.icns");

#[cfg(target_os = "macos")]
pub fn show_in_dock() {
    use objc2::AllocAnyThread;
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::NSData;

    if runs_from_bundle() {
        return;
    }
    let main_thread = MainThreadMarker::new().expect("the Dock icon is set on the main thread");
    let data = NSData::with_bytes(ICON);
    let image =
        NSImage::initWithData(NSImage::alloc(), &data).expect("Curria.icns is a readable image");
    unsafe { NSApplication::sharedApplication(main_thread).setApplicationIconImage(Some(&image)) };
}

#[cfg(not(target_os = "macos"))]
pub fn show_in_dock() {}

#[cfg(target_os = "macos")]
fn runs_from_bundle() -> bool {
    std::env::current_exe()
        .map(|path| path.to_string_lossy().contains(".app/Contents/MacOS/"))
        .unwrap_or(false)
}
