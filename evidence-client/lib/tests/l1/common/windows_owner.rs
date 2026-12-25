//! The default owner Windows gives this process's new files.
//!
//! An elevated native process (an SSH session on the Windows build host)
//! owns new files as `Administrators`, while one started under Cygwin's
//! `bash` (the `just` recipes there) owns them as the user, so a test that
//! relies on the ambient default proves the `Administrators` case only in
//! some launches. Nextest runs every test in its own process, so changing
//! the token here reaches no other test.

use windows::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::ConvertStringSidToSidW;
use windows::Win32::Security::{PSID, SetTokenInformation, TOKEN_ADJUST_DEFAULT, TOKEN_OWNER, TokenOwner};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::w;

/// The built-in `Administrators` group.
pub const ADMINISTRATORS: &str = "S-1-5-32-544";

/// Makes `Administrators` the owner of every file this process creates
/// from now on. `false` when the token may not name that group as owner
/// (a process that is not elevated), leaving the default unchanged.
pub fn make_administrators_the_default_owner() -> bool {
    let mut token = HANDLE::default();
    // SAFETY: the pseudo-handle of this process needs no closing; `token`
    // is closed below.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_DEFAULT, &raw mut token) }.expect("the process token opens");
    let mut sid = PSID::default();
    // SAFETY: a literal SID string; on success `sid` is LocalAlloc'd and
    // freed below.
    unsafe { ConvertStringSidToSidW(w!("S-1-5-32-544"), &raw mut sid) }.expect("a well-known SID");
    let owner = TOKEN_OWNER { Owner: sid };
    // SAFETY: `owner` and the SID it points to outlive the call, which
    // copies them into the token.
    let set = unsafe {
        SetTokenInformation(
            token,
            TokenOwner,
            (&raw const owner).cast(),
            u32::try_from(size_of::<TOKEN_OWNER>()).expect("a small struct"),
        )
    };
    // SAFETY: each was allocated above and is released exactly once.
    let _ = unsafe { LocalFree(Some(HLOCAL(sid.0))) };
    let _ = unsafe { CloseHandle(token) };
    set.is_ok()
}
