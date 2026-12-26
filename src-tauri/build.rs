use overlay_core::maps;
use std::path::Path;

fn main() {
    check_drawings();
    tauri_build::build()
}

/// Stops the build if a map's drawing is missing.
fn check_drawings() {
    println!("cargo:rerun-if-changed=../ui/maps");
    for map in maps::realms().iter().flat_map(|realm| &realm.maps) {
        let file = format!("../ui/maps/{}.svg", map.id);
        assert!(Path::new(&file).exists(), "the drawing {file} is missing");
    }
}
