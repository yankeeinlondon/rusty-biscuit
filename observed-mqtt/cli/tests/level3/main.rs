//! `mqtt` with keys that the operating system delivers, so that the terminal
//! itself decides what the program reads.
//!
//! The keys go to a private X display and never to the desktop of whoever runs
//! this. Only Linux has such a display, so elsewhere there is nothing here.

#[cfg(target_os = "linux")]
#[allow(dead_code)]
#[path = "../common/dialogue.rs"]
mod dialogue;
#[cfg(target_os = "linux")]
mod level3_setup_keys;
#[cfg(target_os = "linux")]
#[path = "../../../lib/tests/common/private_temp.rs"]
mod private_temp;
#[cfg(target_os = "linux")]
#[allow(dead_code)]
#[path = "../common/site.rs"]
mod site;
