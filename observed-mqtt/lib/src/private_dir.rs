//! Directories and files that only this user can use.
//!
//! The archive and the daemon's endpoint hold broker payloads, and whoever can
//! write to the endpoint's directory can pose as the daemon. Both directories
//! must therefore belong to this user and admit nobody else.
//!
//! For those two only the directory itself is checked. Its parents may be
//! shared, as `/tmp` is, and may be symlinks, as `/var` is on macOS: a user who
//! swaps the directory through a parent cannot make the replacement belong to
//! this user.
//!
//! Editing a configuration is stricter, because a swapped directory could make
//! it write a password in the wrong place: [`verify_ancestors`] also refuses a
//! parent in which another user could rename things.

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

/// Confirm that no other user can replace `directory` or one of its parents.
/// The path must be canonical.
pub(crate) fn verify_ancestors(directory: &Path) -> Result<(), Error> {
    let user = current_user()?;
    for ancestor in directory.ancestors().filter(|path| !path.as_os_str().is_empty()) {
        check_fixed(ancestor, &user).map_err(|problem| Error::path(ancestor, problem))?;
    }
    Ok(())
}

fn unknown_user() -> Error {
    Error::new(crate::ErrorCode::PathUnsafe, "the operating system did not say who this user is")
}

#[cfg(unix)]
mod unix {
    use std::fs::{self, DirBuilder, File, Metadata, OpenOptions};
    use std::io;
    use std::os::unix::fs::{DirBuilderExt as _, MetadataExt as _, OpenOptionsExt as _};
    use std::path::Path;

    use rustix::fs::OFlags;

    use sniff::os::StableUserId;

    use super::unknown_user;
    use crate::error::{Error, PathProblem};

    pub(crate) fn current_user() -> Result<u32, Error> {
        match sniff::os::current_user_id() {
            Ok(StableUserId::UnixUid(uid)) => Ok(uid),
            _ => Err(unknown_user()),
        }
    }

    pub(crate) fn create(path: &Path) -> io::Result<()> {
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

    /// Whether users other than the owner can write to it.
    ///
    /// Many Linux systems give every user a group of their own, with the same
    /// number, and let that group write to all new files. Such a group does not
    /// count as another user.
    fn others_can_write(found: &Metadata, user: u32) -> bool {
        let own_group = found.gid() == user && user != 0;
        found.mode() & if own_group { 0o002 } else { 0o022 } != 0
    }

    /// Confirm that nobody but `user` and root can rename the entries of a
    /// directory that belong to `user`.
    pub(super) fn check_fixed(path: &Path, user: &u32) -> Result<(), PathProblem> {
        const STICKY: u32 = 0o1000;
        let found = fs::symlink_metadata(path).map_err(|_| PathProblem::Unusable)?;
        if found.uid() != *user && found.uid() != 0 {
            Err(PathProblem::ForeignOwner)
        } else if others_can_write(&found, *user) && found.mode() & STICKY == 0 {
            Err(PathProblem::Shared)
        } else {
            Ok(())
        }
    }

    /// Create a file for this user alone. Fails when anything has the name.
    pub(crate) fn create_file(path: &Path) -> io::Result<File> {
        OpenOptions::new().read(true).write(true).create_new(true).mode(0o600).open(path)
    }

    /// Open a file for writing without following a link in its last component.
    pub(crate) fn open_file(path: &Path) -> io::Result<File> {
        // A FIFO in its place must not block.
        let flags = OFlags::NOFOLLOW | OFlags::NONBLOCK;
        OpenOptions::new().read(true).write(true).custom_flags(flags.bits() as i32).open(path)
    }

    /// Confirm that an open file is a regular one with a single name, and that
    /// nobody else owns it or can write to it.
    pub(crate) fn check_file(file: &File) -> Result<(), PathProblem> {
        let user = current_user().map_err(|_| PathProblem::Unusable)?;
        let found = file.metadata().map_err(|_| PathProblem::Unusable)?;
        if !found.is_file() {
            Err(PathProblem::NotFile)
        } else if found.uid() != user {
            Err(PathProblem::ForeignOwner)
        } else if others_can_write(&found, user) {
            Err(PathProblem::Shared)
        } else if found.nlink() != 1 {
            Err(PathProblem::HardLink)
        } else {
            Ok(())
        }
    }

    /// Whether the permissions of the file let other users read it.
    pub(crate) fn others_can_read(path: &Path) -> bool {
        fs::metadata(path).is_ok_and(|found| found.mode() & 0o044 != 0)
    }
}

#[cfg(windows)]
mod windows {
    use std::fs::{File, Metadata, OpenOptions};
    use std::io;
    use std::os::windows::ffi::OsStrExt as _;
    use std::os::windows::fs::{MetadataExt as _, OpenOptionsExt as _};
    use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _};
    use std::path::Path;

    use sniff::os::StableUserId;
    use windows::Win32::Foundation::{
        ERROR_ALREADY_EXISTS, ERROR_SUCCESS, GENERIC_ALL, GENERIC_READ, GENERIC_WRITE, HANDLE, HLOCAL,
        LocalFree, WIN32_ERROR,
    };
    use windows::Win32::Security::Authorization::{
        ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
        GetNamedSecurityInfoW, GetSecurityInfo, SDDL_REVISION_1, SE_FILE_OBJECT, SE_KERNEL_OBJECT,
    };
    use windows::Win32::Security::{
        ACCESS_ALLOWED_ACE, ACE_HEADER, ACL, DACL_SECURITY_INFORMATION, GetAce, INHERIT_ONLY_ACE,
        OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES,
    };
    use windows::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, CREATE_NEW, CreateDirectoryW, CreateFileW, DELETE,
        FILE_APPEND_DATA, FILE_ATTRIBUTE_NORMAL, FILE_ATTRIBUTE_REPARSE_POINT, FILE_DELETE_CHILD,
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_DATA, FILE_SHARE_READ,
        FILE_SHARE_WRITE, FILE_WRITE_DATA, GetFileInformationByHandle, WRITE_DAC,
        WRITE_OWNER,
    };
    use windows::core::{PCWSTR, PWSTR};

    use super::unknown_user;
    use crate::error::{Error, PathProblem};

    /// SYSTEM and the Administrators group. They can open anything whatever its
    /// access list says, and an elevated process creates files that belong to
    /// the group rather than to the user.
    const PRIVILEGED: [&str; 2] = ["S-1-5-18", "S-1-5-32-544"];

    /// The Windows installer, which owns the root of the system drive.
    const INSTALLER: &str = "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464";

    /// Rights that let their holder replace a directory or an entry in it.
    const REPLACE: u32 =
        DELETE.0 | FILE_DELETE_CHILD.0 | WRITE_DAC.0 | WRITE_OWNER.0 | GENERIC_ALL.0;

    /// Rights that let their holder change a file.
    const CHANGE: u32 = FILE_WRITE_DATA.0
        | FILE_APPEND_DATA.0
        | DELETE.0
        | WRITE_DAC.0
        | WRITE_OWNER.0
        | GENERIC_WRITE.0
        | GENERIC_ALL.0;

    const READ: u32 = FILE_READ_DATA.0 | GENERIC_READ.0 | GENERIC_ALL.0;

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

    pub(crate) fn create(path: &Path) -> io::Result<()> {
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

    /// The SID that owns an open pipe or event, or `None` when it cannot be read.
    pub(crate) fn owner_of(object: HANDLE) -> Option<String> {
        let mut owner = PSID::default();
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // SAFETY: `object` is open. `owner` points into `descriptor`, which is
        // freed at the end of this function.
        let status = unsafe {
            GetSecurityInfo(
                object,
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

    /// Who owns an object and who may do what with it.
    struct Security {
        owner: String,
        list: *mut ACL,
        /// Holds what `list` points to.
        _descriptor: Allocation,
    }

    impl Security {
        fn of_path(path: &Path) -> Result<Self, PathProblem> {
            let name = wide(path);
            Self::read(|owner, list, descriptor| {
                // SAFETY: `name` ends with a NUL, and `read` passes valid
                // places for the results.
                unsafe {
                    GetNamedSecurityInfoW(
                        PCWSTR(name.as_ptr()),
                        SE_FILE_OBJECT,
                        OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
                        Some(owner),
                        None,
                        Some(list),
                        None,
                        descriptor,
                    )
                }
            })
        }

        fn of_file(file: &File) -> Result<Self, PathProblem> {
            let handle = HANDLE(file.as_raw_handle());
            Self::read(|owner, list, descriptor| {
                // SAFETY: the handle is open, and `read` passes valid places
                // for the results.
                unsafe {
                    GetSecurityInfo(
                        handle,
                        SE_FILE_OBJECT,
                        OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
                        Some(owner),
                        None,
                        Some(list),
                        None,
                        Some(descriptor),
                    )
                }
            })
        }

        fn read(
            query: impl FnOnce(*mut PSID, *mut *mut ACL, *mut PSECURITY_DESCRIPTOR) -> WIN32_ERROR,
        ) -> Result<Self, PathProblem> {
            let mut owner = PSID::default();
            let mut list: *mut ACL = std::ptr::null_mut();
            let mut descriptor = PSECURITY_DESCRIPTOR::default();
            if query(&raw mut owner, &raw mut list, &raw mut descriptor) != ERROR_SUCCESS {
                return Err(PathProblem::Unusable);
            }
            // `owner` and `list` point into this.
            let descriptor = Allocation(descriptor.0);
            let owner = sid_text(owner).ok_or(PathProblem::Unusable)?;
            Ok(Self { owner, list, _descriptor: descriptor })
        }

        /// Whether the list gives anyone who is not `trusted` one of `rights`.
        /// `None` asks for any right, and also counts entries that only new
        /// children inherit.
        fn admits_others(
            &self,
            trusted: impl Fn(&str) -> bool,
            rights: Option<u32>,
        ) -> Result<bool, PathProblem> {
            // No list at all means that everyone has access.
            if self.list.is_null() {
                return Ok(true);
            }
            // SAFETY: Windows returned a valid list.
            let entries = unsafe { (*self.list).AceCount };
            for index in 0..u32::from(entries) {
                let mut entry = std::ptr::null_mut();
                // SAFETY: `index` is below the number of entries.
                unsafe { GetAce(self.list, index, &raw mut entry) }.map_err(|_| PathProblem::Unusable)?;
                // SAFETY: every entry starts with a header.
                let header = unsafe { *entry.cast::<ACE_HEADER>() };
                if rights.is_some() && u32::from(header.AceFlags) & INHERIT_ONLY_ACE.0 != 0 {
                    continue;
                }
                match header.AceType {
                    DENY => {}
                    ALLOW => {
                        let entry = entry.cast::<ACCESS_ALLOWED_ACE>();
                        // SAFETY: this kind of entry has this layout, and its
                        // SID starts at `SidStart`.
                        let (mask, sid) = unsafe { ((*entry).Mask, &raw mut (*entry).SidStart) };
                        if rights.is_some_and(|rights| mask & rights == 0) {
                            continue;
                        }
                        let sid = sid_text(PSID(sid.cast())).ok_or(PathProblem::Unusable)?;
                        if !trusted(&sid) && !OWNER_ALIASES.contains(&sid.as_str()) {
                            return Ok(true);
                        }
                    }
                    // Conditional and object entries are not worth interpreting.
                    _ => return Ok(true),
                }
            }
            Ok(false)
        }
    }

    fn check(
        security: &Security,
        trusted: impl Fn(&str) -> bool,
        rights: Option<u32>,
    ) -> Result<(), PathProblem> {
        if !trusted(&security.owner) {
            return Err(PathProblem::ForeignOwner);
        }
        if security.admits_others(trusted, rights)? { Err(PathProblem::Shared) } else { Ok(()) }
    }

    fn is_trusted(sid: &str, user: &str) -> bool {
        sid == user || PRIVILEGED.contains(&sid)
    }

    pub(super) fn check_access(path: &Path, _: &Metadata, user: &String) -> Result<(), PathProblem> {
        check(&Security::of_path(path)?, |sid| is_trusted(sid, user), None)
    }

    /// Like [`check_access`], for a directory that stays open.
    pub(crate) fn check_directory(directory: &File) -> Result<(), PathProblem> {
        let user = current_user().map_err(|_| PathProblem::Unusable)?;
        let found = directory.metadata().map_err(|_| PathProblem::Unusable)?;
        if found.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
            return Err(PathProblem::Symlink);
        }
        if !found.is_dir() {
            return Err(PathProblem::NotDirectory);
        }
        check(&Security::of_file(directory)?, |sid| is_trusted(sid, &user), None)
    }

    /// Confirm that nobody but `user` and administrators can replace the
    /// directory or its entries.
    pub(super) fn check_fixed(path: &Path, user: &String) -> Result<(), PathProblem> {
        let trusted = |sid: &str| is_trusted(sid, user) || sid == INSTALLER;
        check(&Security::of_path(path)?, trusted, Some(REPLACE))
    }

    /// Open a directory so that it cannot be renamed or deleted meanwhile, nor
    /// can its parents.
    pub(crate) fn open_directory(path: &Path) -> io::Result<File> {
        OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
            .open(path)
    }

    /// Create a file for this user alone. Fails when anything has the name.
    pub(crate) fn create_file(path: &Path) -> io::Result<File> {
        let user = current_user().map_err(io::Error::other)?;
        let descriptor = Descriptor::only(&user)?;
        let attributes = descriptor.attributes();
        let name = wide(path);
        // SAFETY: `name` ends with a NUL, and both it and `attributes` outlive
        // the call.
        let handle = unsafe {
            CreateFileW(
                PCWSTR(name.as_ptr()),
                GENERIC_READ.0 | GENERIC_WRITE.0,
                // Whoever waits for a new lock file must be able to open it.
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                Some(&raw const attributes),
                CREATE_NEW,
                FILE_ATTRIBUTE_NORMAL | FILE_FLAG_OPEN_REPARSE_POINT,
                None,
            )
        }
        .map_err(|error| win32_error(&error))?;
        // SAFETY: the handle is open and has no other owner.
        Ok(unsafe { File::from_raw_handle(handle.0) })
    }

    /// Open a file for writing without following a link in its last component.
    pub(crate) fn open_file(path: &Path) -> io::Result<File> {
        OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
            .open(path)
    }

    /// Confirm that an open file is a regular one with a single name, and that
    /// nobody else owns it or can write to it.
    pub(crate) fn check_file(file: &File) -> Result<(), PathProblem> {
        let user = current_user().map_err(|_| PathProblem::Unusable)?;
        let found = file.metadata().map_err(|_| PathProblem::Unusable)?;
        if found.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 || !found.is_file() {
            return Err(PathProblem::NotFile);
        }
        check(&Security::of_file(file)?, |sid| is_trusted(sid, &user), Some(CHANGE))?;
        let mut facts = BY_HANDLE_FILE_INFORMATION::default();
        // SAFETY: the handle is open, and `facts` outlives the call.
        unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &raw mut facts) }
            .map_err(|_| PathProblem::Unusable)?;
        if facts.nNumberOfLinks == 1 { Ok(()) } else { Err(PathProblem::HardLink) }
    }

    /// Whether the access list of the file lets other users read it.
    pub(crate) fn others_can_read(path: &Path) -> bool {
        let Ok(user) = current_user() else { return false };
        Security::of_path(path)
            .and_then(|security| security.admits_others(|sid| is_trusted(sid, &user), Some(READ)))
            .unwrap_or(false)
    }

    /// The error with its Win32 code, which gives it a useful `kind`.
    pub(crate) fn win32_error(error: &windows::core::Error) -> io::Error {
        match WIN32_ERROR::from_error(error) {
            Some(code) => io::Error::from_raw_os_error(code.0 as i32),
            None => io::Error::other(error.clone()),
        }
    }
}
