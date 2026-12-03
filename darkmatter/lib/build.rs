#[path = "src/user_events/inventory_check.rs"]
mod inventory_check;

fn main() {
    let library = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("Cargo manifest directory"));
    let tree = library.join("../user-events");
    let inventory = library.join("src/user_events/embedded_templates.rs");
    for path in [&tree, &inventory, &library.join("src/user_events/classification_table.rs"), &library.join("src/user_events/inventory_check.rs")] {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    let source = std::fs::read_to_string(&inventory).unwrap_or_else(|error| {
        panic!("{}: {error}; run `just user-event-catalog --write` from darkmatter", inventory.display())
    });
    let watched = inventory_check::check(&tree, &source).unwrap_or_else(|error| panic!("{error}; run `just user-event-catalog --write` from darkmatter"));
    for path in watched {
        println!("cargo:rerun-if-changed={}", path.display());
    }
}
