//! Folders that sets are kept in: made, moved and deleted without losing a set.

use curria::Library;
use curria::catalog::{TrackId, TrackMetadata};
use curria::sets::{FolderId, Place, SetFolder, SetId};

fn add_track(library: &Library, path: &str) -> TrackId {
    library
        .catalog()
        .upsert_track(&TrackMetadata {
            path: path.to_string(),
            ..Default::default()
        })
        .unwrap()
}

fn folder(library: &Library, id: FolderId) -> SetFolder {
    let folders = library.set_folders().list().unwrap();
    folders
        .into_iter()
        .find(|folder| folder.id == id)
        .expect("no such folder")
}

fn listed_folder_of(library: &Library, set: SetId) -> Option<FolderId> {
    let sets = library.sets().list().unwrap();
    sets.iter().find(|entry| entry.id == set).unwrap().folder
}

// ── Making and naming ───────────────────────────────────────────────────

#[test]
fn a_set_in_a_folder_in_a_folder_is_there_after_reopening() {
    let path = std::env::temp_dir().join(format!("curria-set-folders-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let library = Library::open_with(&path, Default::default()).unwrap();
    let gigs = library.set_folders().create("Gigs", None).unwrap();
    let year = library.set_folders().create("2026", Some(gigs)).unwrap();
    let friday = library.create_set("Friday", None).unwrap();
    library
        .set_folders()
        .move_set(friday.id, Some(year))
        .unwrap();
    drop(library);

    let reopened = Library::open_with(&path, Default::default()).unwrap();

    assert_eq!(listed_folder_of(&reopened, friday.id), Some(year));
    assert_eq!(folder(&reopened, year).parent, Some(gigs));
    let _ = std::fs::remove_file(&path);
}

#[test]
fn folders_are_listed_by_name_whatever_their_case_and_accents() {
    let library = Library::in_memory().unwrap();
    for name in ["Winter", "été", "Gigs", "dawn"] {
        library.set_folders().create(name, None).unwrap();
    }

    let folders = library.set_folders().list().unwrap();

    let names: Vec<_> = folders.iter().map(|folder| folder.name.as_str()).collect();
    assert_eq!(names, ["dawn", "été", "Gigs", "Winter"]);
}

#[test]
fn a_renamed_folder_keeps_its_new_name() {
    let library = Library::in_memory().unwrap();
    let gigs = library.set_folders().create("Gigs", None).unwrap();

    library.set_folders().rename(gigs, " Nights ").unwrap();

    assert_eq!(folder(&library, gigs).name, "Nights");
}

#[test]
fn a_folder_needs_a_name() {
    let library = Library::in_memory().unwrap();

    assert!(library.set_folders().create("  ", None).is_err());
}

#[test]
fn an_expanded_folder_stays_expanded() {
    let library = Library::in_memory().unwrap();
    let gigs = library.set_folders().create("Gigs", None).unwrap();

    library.set_folders().expand(gigs, true).unwrap();

    assert!(folder(&library, gigs).is_expanded);
}

#[test]
fn saving_a_set_keeps_its_folder() {
    let library = Library::in_memory().unwrap();
    let gigs = library.set_folders().create("Gigs", None).unwrap();
    let mut friday = library.create_set("Friday", Some(gigs)).unwrap();
    friday.rename("Friday night").unwrap();

    library.save_set(&friday).unwrap();

    assert_eq!(listed_folder_of(&library, friday.id), Some(gigs));
}

// ── Moving ──────────────────────────────────────────────────────────────

#[test]
fn a_moved_set_keeps_its_songs() {
    let library = Library::in_memory().unwrap();
    let song = add_track(&library, "/music/a.mp3");
    let gigs = library.set_folders().create("Gigs", None).unwrap();
    let mut friday = library.create_set("Friday", None).unwrap();
    friday.place(song, Place::new(0, 0)).unwrap();
    library.save_set(&friday).unwrap();

    library
        .set_folders()
        .move_set(friday.id, Some(gigs))
        .unwrap();

    assert_eq!(listed_folder_of(&library, friday.id), Some(gigs));
    assert_eq!(library.sets().open(friday.id).unwrap(), friday);
}

#[test]
fn a_folder_moves_out_of_every_folder() {
    let library = Library::in_memory().unwrap();
    let gigs = library.set_folders().create("Gigs", None).unwrap();
    let year = library.set_folders().create("2026", Some(gigs)).unwrap();

    library.set_folders().move_folder(year, None).unwrap();

    assert_eq!(folder(&library, year).parent, None);
}

#[test]
fn a_folder_cannot_move_into_itself() {
    let library = Library::in_memory().unwrap();
    let gigs = library.set_folders().create("Gigs", None).unwrap();

    assert!(library.set_folders().move_folder(gigs, Some(gigs)).is_err());
    assert_eq!(folder(&library, gigs).parent, None);
}

#[test]
fn a_folder_cannot_move_into_a_folder_inside_it() {
    let library = Library::in_memory().unwrap();
    let gigs = library.set_folders().create("Gigs", None).unwrap();
    let year = library.set_folders().create("2026", Some(gigs)).unwrap();
    let spring = library.set_folders().create("Spring", Some(year)).unwrap();

    assert!(
        library
            .set_folders()
            .move_folder(gigs, Some(spring))
            .is_err()
    );
    assert_eq!(folder(&library, gigs).parent, None);
}

// ── Deleting ────────────────────────────────────────────────────────────

#[test]
fn deleting_an_outermost_folder_leaves_its_contents_outside_any_folder() {
    let library = Library::in_memory().unwrap();
    let gigs = library.set_folders().create("Gigs", None).unwrap();
    let year = library.set_folders().create("2026", Some(gigs)).unwrap();
    let friday = library.create_set("Friday", Some(gigs)).unwrap();

    library.delete_set_folder(gigs).unwrap();

    assert_eq!(listed_folder_of(&library, friday.id), None);
    assert_eq!(folder(&library, year).parent, None);
}

#[test]
fn deleting_a_folder_in_a_folder_moves_its_contents_up_one() {
    let library = Library::in_memory().unwrap();
    let gigs = library.set_folders().create("Gigs", None).unwrap();
    let year = library.set_folders().create("2026", Some(gigs)).unwrap();
    let spring = library.set_folders().create("Spring", Some(year)).unwrap();
    let friday = library.create_set("Friday", Some(year)).unwrap();

    library.delete_set_folder(year).unwrap();

    assert_eq!(listed_folder_of(&library, friday.id), Some(gigs));
    assert_eq!(folder(&library, spring).parent, Some(gigs));
    assert_eq!(library.set_folders().list().unwrap().len(), 2);
}

// ── New sets ────────────────────────────────────────────────────────────

#[test]
fn a_new_set_is_made_in_the_given_folder() {
    let library = Library::in_memory().unwrap();
    let gigs = library.set_folders().create("Gigs", None).unwrap();

    let friday = library.create_set("Friday", Some(gigs)).unwrap();

    assert_eq!(listed_folder_of(&library, friday.id), Some(gigs));
}

#[test]
fn a_duplicate_is_made_in_the_originals_folder() {
    let library = Library::in_memory().unwrap();
    let gigs = library.set_folders().create("Gigs", None).unwrap();
    let friday = library.create_set("Friday", Some(gigs)).unwrap();

    let copy = library.duplicate_set(&friday).unwrap();

    assert_eq!(copy.name, "Friday copy");
    assert_eq!(listed_folder_of(&library, copy.id), Some(gigs));
}
