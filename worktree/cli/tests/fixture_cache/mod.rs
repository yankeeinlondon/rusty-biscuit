use std::path::Path;

/// A Git checkout under Cargo's deps directory makes sweep skip the entire
/// target. Keep templates beside deps, even for a relocated nextest archive.
pub fn root(exe: &Path) -> &Path {
    let bin = exe.parent().expect("test binary directory");
    if bin.ends_with("deps") {
        bin.parent().expect("Cargo profile directory")
    } else {
        bin
    }
}
