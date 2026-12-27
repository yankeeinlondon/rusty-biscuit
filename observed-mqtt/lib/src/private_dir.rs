//! Directories that only this user can use.
//!
//! The archive and the daemon's endpoint hold broker payloads, and whoever can
//! write to the endpoint's directory can pose as the daemon. Both directories
//! must therefore belong to this user and admit nobody else.
//!
//! Only the directory itself is checked. Its parents may be shared, as `/tmp`
//! is, and may be symlinks, as `/var` is on macOS: a user who swaps the
//! directory through a parent cannot make the replacement belong to this user.

use std::fs;
use std::io;
use std::path::Path;

use crate::error::{Error, PathProblem};

#[cfg(unix)]
pub(crate) use unix::*;
#[cfg(windows)]
pub(crate) use windows::*;

/// Create `path` for this user alone, with any missing parents, or confirm
/// that the existing directory is private.
pub(crate) fn ensure(path: &Path) -> Result<(), Error> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            create(path).map_err(|_| Error::path(path, PathProblem::Unusable))?;
        }
        _ => {}
    }
    // Checked even when just created: someone else may have been faster.
    verify(path)
}

/// Confirm that `path` is a directory that only this user can use.
pub(crate) fn verify(path: &Path) -> Result<(), Error> {
    let refuse = |problem| Error::path(path, problem);
    let found = fs::symlink_metadata(path).map_err(|_| refuse(PathProblem::Unusable))?;
    if found.file_type().is_symlink() {
        return Err(refuse(PathProblem::Symlink));
    }
    if !found.is_dir() {
        return Err(refuse(PathProblem::NotDirectory));
    }
    check_access(path, &found, &current_user()?).map_err(refuse)
}

fn unknown_user() -> Error {
    Error::new(crate::ErrorCode::PathUnsafe, "the operating system did not say who this user is")
}

#[cfg(unix)]
mod unix {
    use std::fs::{DirBuilder, Metadata};
    use std::io;
    use std::os::unix::fs::{DirBuilderExt as _, MetadataExt as _};
    use std::path::Path;

    use sniff::os::StableUserId;

    use super::unknown_user;
    use crate::error::{Error, PathProblem};

    pub(crate) fn current_user() -> Result<u32, Error> {
        match sniff::os::current_user_id() {
            Ok(StableUserId::UnixUid(uid)) => Ok(uid),
            _ => Err(unknown_user()),
        }
    }

    pub(super) fn create(path: &Path) -> io::Result<()> {
        DirBuilder::new().recursive(true).mode(0o700).create(path)
    }

    pub(super) fn check_access(_: &Path, found: &Metadata, user: &u32) -> Result<(), PathProblem> {
        if found.uid() != *user {
            Err(PathProblem::ForeignOwner)
        } else if found.mode() & 0o077 != 0 {
            Err(PathProblem::Shared)
        } else {
            Ok(())
        }
    }
}

#[cfg(windows)]
mod windows {
    use std::fs::Metadata;
    use std::io;
    use std::os::windows::ffi::OsStrExt as _;
    use std::path::Path;

    use sniff::os::StableUserId;
    use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, ERROR_SUCCESS, HANDLE, HLOCAL, LocalFree};
    use windows::Win32::Security::Authorization::{
        ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
        GetNamedSecurityInfoW, GetSecurityInfo, SDDL_REVISION_1, SE_FILE_OBJECT, SE_KERNEL_OBJECT,
    };
    use windows::Win32::Security::{
        ACCESS_ALLOWED_ACE, ACE_HEADER, ACL, DACL_SECURITY_INFORMATION, GetAce,
        OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES,
    };
    use windows::Win32::Storage::FileSystem::CreateDirectoryW;
    use windows::core::{PCWSTR, PWSTR};

    use super::unknown_user;
    use crate::error::{Error, PathProblem};

    /// SYSTEM and the Administrators group. They can open anything whatever its
    /// access list says, and an elevated process creates files that belong to
    /// the group rather than to the user.
    const PRIVILEGED: [&str; 2] = ["S-1-5-18", "S-1-5-32-544"];

    /// "Creator owner" and "owner rights": stand-ins for the owner.
    const OWNER_ALIASES: [&str; 2] = ["S-1-3-0", "S-1-3-4"];

    /// The kinds of access list entry that allow and deny one plain SID.
    const ALLOW: u8 = 0;
    const DENY: u8 = 1;

    pub(crate) fn current_user() -> Result<String, Error> {
        match sniff::os::current_user_id() {
            Ok(StableUserId::WindowsSid(sid)) => Ok(sid),
            _ => Err(unknown_user()),
        }
    }

    pub(super) fn create(path: &Path) -> io::Result<()> {
        let user = current_user().map_err(io::Error::other)?;
        let descriptor = Descriptor::only(&user)?;
        let missing: Vec<&Path> =
            path.ancestors().take_while(|path| !path.as_os_str().is_empty() && !path.exists()).collect();
        for directory in missing.into_iter().rev() {
            let name = wide(directory);
            let attributes = descriptor.attributes();
            // SAFETY: `name` ends with a NUL, and both it and `attributes`
            // outlive the call.
            let created = unsafe { CreateDirectoryW(PCWSTR(name.as_ptr()), Some(&raw const attributes)) };
            match created {
                Err(error) if error.code() != ERROR_ALREADY_EXISTS.to_hresult() => {
                    return Err(io::Error::other(error));
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn wide(path: &Path) -> Vec<u16> {
        path.as_os_str().encode_wide().chain(Some(0)).collect()
    }

    /// Frees what Windows allocated with `LocalAlloc`.
    struct Allocation(*mut std::ffi::c_void);

    impl Drop for Allocation {
        fn drop(&mut self) {
            // SAFETY: the pointer came from an API that allocates with
            // `LocalAlloc`, and this is its only owner.
            let _ = unsafe { LocalFree(Some(HLOCAL(self.0))) };
        }
    }

    /// An access list with one entry. Windows only reads it.
    pub(crate) struct Descriptor(Allocation);

    // SAFETY: immutable once made, and not tied to a thread.
    unsafe impl Send for Descriptor {}
    // SAFETY: as above.
    unsafe impl Sync for Descriptor {}

    impl Descriptor {
        /// Owned by `user`, who alone has access. New files and directories
        /// inside inherit that; nothing is inherited from the parent.
        pub(crate) fn only(user: &str) -> io::Result<Self> {
            let text: Vec<u16> =
                format!("O:{user}D:P(A;OICI;GA;;;{user})").encode_utf16().chain(Some(0)).collect();
            let mut descriptor = PSECURITY_DESCRIPTOR::default();
            // SAFETY: `text` ends with a NUL and outlives the call.
            unsafe {
                ConvertStringSecurityDescriptorToSecurityDescriptorW(
                    PCWSTR(text.as_ptr()),
                    SDDL_REVISION_1,
                    &raw mut descriptor,
                    None,
                )
            }
            .map_err(io::Error::other)?;
            Ok(Self(Allocation(descriptor.0)))
        }

        /// Valid for as long as `self` is.
        pub(crate) fn attributes(&self) -> SECURITY_ATTRIBUTES {
            SECURITY_ATTRIBUTES {
                nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: self.0.0,
                bInheritHandle: false.into(),
            }
        }
    }

    fn sid_text(sid: PSID) -> Option<String> {
        let mut text = PWSTR::null();
        // SAFETY: the caller passes a valid SID. Windows allocates `text`.
        unsafe { ConvertSidToStringSidW(sid, &raw mut text) }.ok()?;
        let _text = Allocation(text.0.cast());
        // SAFETY: Windows wrote a string that ends with a NUL.
        unsafe { text.to_string() }.ok()
    }

    /// The SID that owns an open pipe, or `None` when it cannot be read.
    pub(crate) fn pipe_owner(pipe: HANDLE) -> Option<String> {
        let mut owner = PSID::default();
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // SAFETY: `pipe` is open. `owner` points into `descriptor`, which is
        // freed at the end of this function.
        let status = unsafe {
            GetSecurityInfo(
                pipe,
                SE_KERNEL_OBJECT,
                OWNER_SECURITY_INFORMATION,
                Some(&raw mut owner),
                None,
                None,
                None,
                Some(&raw mut descriptor),
            )
        };
        if status != ERROR_SUCCESS {
            return None;
        }
        let _descriptor = Allocation(descriptor.0);
        sid_text(owner)
    }

    pub(super) fn check_access(path: &Path, _: &Metadata, user: &String) -> Result<(), PathProblem> {
        let name = wide(path);
        let mut owner = PSID::default();
        let mut list: *mut ACL = std::ptr::null_mut();
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // SAFETY: `name` ends with a NUL. `owner` and `list` point into
        // `descriptor`, which is freed at the end of this function.
        let status = unsafe {
            GetNamedSecurityInfoW(
                PCWSTR(name.as_ptr()),
                SE_FILE_OBJECT,
                OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
                Some(&raw mut owner),
                None,
                Some(&raw mut list),
                None,
                &raw mut descriptor,
            )
        };
        if status != ERROR_SUCCESS {
            return Err(PathProblem::Unusable);
        }
        let _descriptor = Allocation(descriptor.0);

        let trusted = |sid: &str| sid == user || PRIVILEGED.contains(&sid);
        let owner = sid_text(owner).ok_or(PathProblem::Unusable)?;
        if !trusted(&owner) {
            return Err(PathProblem::ForeignOwner);
        }
        // No list at all means that everyone has access.
        if list.is_null() {
            return Err(PathProblem::Shared);
        }
        // SAFETY: Windows returned a valid list.
        let entries = unsafe { (*list).AceCount };
        for index in 0..u32::from(entries) {
            let mut entry = std::ptr::null_mut();
            // SAFETY: `index` is below the number of entries.
            unsafe { GetAce(list, index, &raw mut entry) }.map_err(|_| PathProblem::Unusable)?;
            // SAFETY: every entry starts with a header.
            let kind = unsafe { (*entry.cast::<ACE_HEADER>()).AceType };
            match kind {
                DENY => {}
                ALLOW => {
                    // SAFETY: this kind of entry has this layout, and its SID
                    // starts at `SidStart`.
                    let sid = unsafe { &raw mut (*entry.cast::<ACCESS_ALLOWED_ACE>()).SidStart };
                    let sid = sid_text(PSID(sid.cast())).ok_or(PathProblem::Unusable)?;
                    if !trusted(&sid) && !OWNER_ALIASES.contains(&sid.as_str()) {
                        return Err(PathProblem::Shared);
                    }
                }
                // Conditional and object entries are not worth interpreting.
                _ => return Err(PathProblem::Shared),
            }
        }
        Ok(())
    }
}
