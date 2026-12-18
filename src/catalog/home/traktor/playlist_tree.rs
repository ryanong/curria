//! Traktor's playlist tree: `PLAYLISTS` holds the `$ROOT` folder `NODE`, and
//! each folder's `SUBNODES` hold further nodes. A playlist is identified by
//! its `UUID`; a folder, which has none, by its path of names from the root.

use anyhow::{Context, Result, bail};
use std::collections::HashSet;

use crate::catalog::home::traktor::nml::Element;
use crate::catalog::home::{HomePlaylistId, HomeTrackId, PlaylistKind, PlaylistNode};

const ROOT: &str = "$ROOT";

pub struct PlaylistTree<'a> {
    playlists: &'a mut Element,
}

impl<'a> PlaylistTree<'a> {
    pub fn new(playlists: &'a mut Element) -> Self {
        Self { playlists }
    }

    pub fn add_entries(&mut self, playlist: &HomePlaylistId, tracks: &[HomeTrackId]) -> Result<()> {
        let list = find_playlist(self.root_mut()?, &playlist.0)
            .with_context(|| format!("No Traktor playlist {}", playlist.0))?;
        for track in tracks {
            let mut entry = Element::new("ENTRY", &[]);
            entry.push(Element::new(
                "PRIMARYKEY",
                &[("TYPE", "TRACK"), ("KEY", &track.0)],
            ));
            list.push(entry);
        }
        let count = list.elements().filter(|e| e.name == "ENTRY").count();
        list.set_attribute("ENTRIES", &count.to_string());
        Ok(())
    }

    pub fn add_playlist(
        &mut self,
        parent: Option<&HomePlaylistId>,
        name: &str,
    ) -> Result<HomePlaylistId> {
        let uuid = uuid::Uuid::new_v4().simple().to_string();
        let mut node = Element::new("NODE", &[("TYPE", "PLAYLIST"), ("NAME", name)]);
        node.push(Element::new(
            "PLAYLIST",
            &[("ENTRIES", "0"), ("TYPE", "LIST"), ("UUID", &uuid)],
        ));
        self.add_node(parent, node)?;
        Ok(HomePlaylistId(uuid))
    }

    pub fn add_folder(
        &mut self,
        parent: Option<&HomePlaylistId>,
        name: &str,
    ) -> Result<HomePlaylistId> {
        if name.contains('/') {
            bail!("A Traktor folder name cannot hold '/': '{name}'");
        }
        let mut node = Element::new("NODE", &[("TYPE", "FOLDER"), ("NAME", name)]);
        node.push(Element::new("SUBNODES", &[("COUNT", "0")]));
        self.add_node(parent, node)?;
        Ok(HomePlaylistId(format!("{}/{name}", parent_path(parent))))
    }

    fn add_node(&mut self, parent: Option<&HomePlaylistId>, node: Element) -> Result<()> {
        let path = parent_path(parent);
        let name = node.attribute("NAME").unwrap_or_default().to_string();
        let folder = find_folder(self.root_mut()?, ROOT, &path)
            .with_context(|| format!("No Traktor folder {path}"))?;
        let subnodes = folder
            .child_mut("SUBNODES")
            .context("A Traktor folder has SUBNODES")?;
        if subnodes
            .elements()
            .any(|n| n.attribute("NAME") == Some(name.as_str()))
        {
            bail!("'{name}' already exists in {path}");
        }
        subnodes.push(node);
        let count = subnodes.elements().filter(|e| e.name == "NODE").count();
        subnodes.set_attribute("COUNT", &count.to_string());
        Ok(())
    }

    fn root_mut(&mut self) -> Result<&mut Element> {
        self.playlists
            .child_mut("NODE")
            .context("Traktor's playlists have no $ROOT folder")
    }
}

/// Every node under `$ROOT`, parents before children. Members are limited to
/// `tracks`, the collection's local tracks.
pub fn read_nodes(
    playlists: &Element,
    tracks: &HashSet<&HomeTrackId>,
) -> Result<Vec<PlaylistNode>> {
    let root = playlists
        .child("NODE")
        .context("Traktor's playlists have no $ROOT folder")?;
    let mut nodes = Vec::new();
    read_children(root, ROOT, None, tracks, &mut nodes);
    Ok(nodes)
}

fn read_children(
    folder: &Element,
    path: &str,
    parent: Option<&HomePlaylistId>,
    tracks: &HashSet<&HomeTrackId>,
    nodes: &mut Vec<PlaylistNode>,
) {
    let Some(subnodes) = folder.child("SUBNODES") else {
        return;
    };
    for node in subnodes.elements().filter(|e| e.name == "NODE") {
        let name = node.attribute("NAME").unwrap_or_default().to_string();
        let Some((id, kind, list)) = identify(node, path, &name) else {
            continue;
        };
        nodes.push(PlaylistNode {
            id: id.clone(),
            parent: parent.cloned(),
            name: name.clone(),
            kind,
            members: list.map(|l| members(l, tracks)).unwrap_or_default(),
        });
        if kind == PlaylistKind::Folder {
            read_children(node, &id.0, Some(&id), tracks, nodes);
        }
    }
}

/// A node's ID, kind and the element holding its entries.
fn identify<'e>(
    node: &'e Element,
    path: &str,
    name: &str,
) -> Option<(HomePlaylistId, PlaylistKind, Option<&'e Element>)> {
    let list_of = |tag: &str| {
        let list = node.child(tag)?;
        Some((HomePlaylistId(list.attribute("UUID")?.to_string()), list))
    };
    match node.attribute("TYPE")? {
        "FOLDER" => Some((
            HomePlaylistId(format!("{path}/{name}")),
            PlaylistKind::Folder,
            None,
        )),
        "PLAYLIST" => list_of("PLAYLIST").map(|(id, l)| (id, PlaylistKind::Playlist, Some(l))),
        "SMARTLIST" => list_of("SMARTLIST").map(|(id, l)| (id, PlaylistKind::Smart, Some(l))),
        _ => None,
    }
}

fn members(list: &Element, tracks: &HashSet<&HomeTrackId>) -> Vec<HomeTrackId> {
    list.elements()
        .filter(|e| e.name == "ENTRY")
        .filter_map(|entry| entry.child("PRIMARYKEY")?.attribute("KEY"))
        .map(|key| HomeTrackId(key.to_string()))
        .filter(|id| tracks.contains(id))
        .collect()
}

fn parent_path(parent: Option<&HomePlaylistId>) -> String {
    parent
        .map(|p| p.0.clone())
        .unwrap_or_else(|| ROOT.to_string())
}

/// The plain playlist (never a smart list) whose UUID is `uuid`.
fn find_playlist<'e>(node: &'e mut Element, uuid: &str) -> Option<&'e mut Element> {
    if node.attribute("TYPE") == Some("PLAYLIST") {
        return node
            .child_mut("PLAYLIST")
            .filter(|list| list.attribute("UUID") == Some(uuid));
    }
    node.child_mut("SUBNODES")?
        .elements_mut()
        .find_map(|child| find_playlist(child, uuid))
}

fn find_folder<'e>(node: &'e mut Element, own_path: &str, wanted: &str) -> Option<&'e mut Element> {
    if node.attribute("TYPE") != Some("FOLDER") {
        return None;
    }
    if own_path == wanted {
        return Some(node);
    }
    if !wanted.starts_with(&format!("{own_path}/")) {
        return None;
    }
    node.child_mut("SUBNODES")?
        .elements_mut()
        .find_map(|child| {
            let child_path = format!("{own_path}/{}", child.attribute("NAME").unwrap_or_default());
            find_folder(child, &child_path, wanted)
        })
}
