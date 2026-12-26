use overlay_core::maps;
use std::path::Path;

fn main() {
    check_pictures();
    tauri_build::build()
}

/// Stops the build if a map picture is missing.
fn check_pictures() {
    println!("cargo:rerun-if-changed=../ui/maps");
    for map in maps::realms().iter().flat_map(|realm| &realm.maps) {
        for layer in ["floor", "marks", "thumb"] {
            let file = format!("../ui/maps/{}-{layer}.webp", map.id);
            assert!(
                Path::new(&file).exists(),
                "the map picture {file} is missing"
            );
        }
    }
}
