//! `sqlx::migrate!` embeds the migrations, but Cargo does not know that the
//! crate reads them. Without this, a changed or added file is not picked up.

fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
