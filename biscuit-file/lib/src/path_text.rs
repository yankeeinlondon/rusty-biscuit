//! The path→text boundary: rendering OS paths with forward slashes.

use std::path::Path;

/// Rewrite path separators with forward slashes, or return `None` for a
/// Windows prefix that requires its native spelling.
///
/// Returns `None` exactly when [`to_forward_slash_string`] would fall back to the
/// native spelling: a Windows UNC, device-namespace, or verbatim path that
/// [`dunce::simplified`] declined to reduce. Callers that must not emit a
/// native spelling — a Markdown link destination, for instance — branch on
/// this rather than inspecting the rendered string.
pub fn try_forward_slash_string(path: &Path) -> Option<String> {
    let reduced = dunce::simplified(path);

    #[cfg(windows)]
    {
        // A prefix surviving `simplified` is one `dunce` declined to reduce,
        // or a namespace with no faithful slash-separated form. Replacing
        // separators here would produce `//?/C:/CON` — neither a path nor a
        // URL — from a path the caller had every reason to think was fine.
        if has_non_disk_prefix(reduced) {
            return None;
        }
    }

    Some(reduced.to_string_lossy().replace('\\', "/"))
}

/// Rewrite path separators with forward slashes, with a native Windows
/// fallback. For a verified file reference, use `PortablePath`.
///
/// On Windows, a safely reducible verbatim-disk prefix is removed through
/// [`dunce::simplified`]. Disk, rooted, and relative paths are then rendered
/// with `/` separators. UNC, device-namespace, and verbatim paths that cannot
/// be reduced faithfully retain their native spelling; use
/// [`try_forward_slash_string`] when that fallback is not acceptable.
///
/// The result uses [`Path::to_string_lossy`]: non-Unicode data is replaced
/// with U+FFFD. On Unix, `\` is a legal filename character and is rendered as
/// `/`.
pub fn to_forward_slash_string(path: &Path) -> String {
    // `try_forward_slash_string` returns `None` only for a prefix `simplified`
    // left untouched, so the fallback can render `path` itself.
    try_forward_slash_string(path).unwrap_or_else(|| path.to_string_lossy().into_owned())
}

/// The text of `path` that names exactly the same path when read back, with
/// `/` separators wherever converting them preserves every filename; `None`
/// when the path is not valid Unicode.
///
/// Unlike [`to_forward_slash_string`], nothing is renamed or replaced:
///
/// - **Unix:** the native text, verbatim. `/` already separates components,
///   and `\` is an ordinary filename character (`my\report.md` stays one
///   name).
/// - **Windows:** a disk path, or a verbatim-disk path [`dunce::simplified`]
///   reduces faithfully, gets `/` separators (`C:/repo/docs/x.md`). A UNC,
///   device, or verbatim path that cannot be reduced keeps its native text,
///   because no slash-separated form names it.
///
/// ## Examples
///
/// ```
/// use std::path::Path;
/// use biscuit_file::faithful_path_text;
///
/// assert_eq!(faithful_path_text(Path::new("docs/x.md")).as_deref(), Some("docs/x.md"));
/// ```
pub fn faithful_path_text(path: &Path) -> Option<String> {
    #[cfg(windows)]
    {
        let reduced = dunce::simplified(path);
        if has_non_disk_prefix(reduced) {
            return path.to_str().map(str::to_owned);
        }
        reduced.to_str().map(|text| text.replace('\\', "/"))
    }
    #[cfg(not(windows))]
    {
        path.to_str().map(str::to_owned)
    }
}

/// Canonicalize `path` and reduce a Windows verbatim-disk (`\\?\C:\...`)
/// result to its legacy spelling when the reduction is faithful.
///
/// `std::fs::canonicalize` yields a verbatim path on Windows, which never
/// compares equal — lexically or by component — to spellings from other
/// producers (gix discovery, environment variables, CLI arguments). Any
/// canonicalization whose result crosses a comparison or containment
/// boundary should go through this function. On non-Windows hosts it is
/// exactly `std::fs::canonicalize`.
///
/// ## Errors
///
/// Propagates the underlying `std::fs::canonicalize` error (for example,
/// when `path` does not exist).
pub fn canonicalize_simplified(path: &Path) -> std::io::Result<std::path::PathBuf> {
    dunce::canonicalize(path)
}

#[cfg(windows)]
fn has_non_disk_prefix(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    matches!(
        path.components().next(),
        Some(Component::Prefix(prefix)) if !matches!(prefix.kind(), Prefix::Disk(_))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_backslash_path_becomes_forward_slashes() {
        assert_eq!(
            to_forward_slash_string(Path::new(r"docs\file.md")),
            "docs/file.md"
        );
    }

    #[test]
    fn relative_forward_slash_path_is_unchanged() {
        assert_eq!(
            to_forward_slash_string(Path::new("docs/file.md")),
            "docs/file.md"
        );
    }

    #[test]
    fn rooted_path_is_unchanged() {
        assert_eq!(
            to_forward_slash_string(Path::new("/repo/file.md")),
            "/repo/file.md"
        );
    }

    /// Pins the accepted limitation: on Unix `\` is an ordinary filename
    /// character, and the renderer converts it anyway.
    #[test]
    #[cfg(not(windows))]
    fn unix_literal_backslash_in_a_filename_is_converted() {
        assert_eq!(
            to_forward_slash_string(Path::new(r"my\report.md")),
            "my/report.md"
        );
    }

    #[test]
    #[cfg(not(windows))]
    fn unix_non_unicode_input_matches_lossy_conversion() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        let path = Path::new(OsStr::from_bytes(b"bad\xFF.md"));
        let expected = path.to_string_lossy().replace('\\', "/");
        assert_eq!(to_forward_slash_string(path), expected);
    }

    #[test]
    #[cfg(windows)]
    fn windows_non_unicode_input_matches_lossy_conversion() {
        use std::ffi::OsString;
        use std::os::windows::ffi::OsStringExt;

        // 0xD800 is an unpaired high surrogate: valid UTF-16 storage, not
        // representable in UTF-8.
        let raw: Vec<u16> = "bad"
            .encode_utf16()
            .chain([0xD800])
            .chain(".md".encode_utf16())
            .collect();
        let os_string = OsString::from_wide(&raw);
        let path = Path::new(&os_string);
        let expected = path.to_string_lossy().replace('\\', "/");
        assert_eq!(to_forward_slash_string(path), expected);
    }

    #[test]
    #[cfg(windows)]
    fn windows_disk_path_becomes_forward_slashes() {
        assert_eq!(
            to_forward_slash_string(Path::new(r"C:\repo\file.md")),
            "C:/repo/file.md"
        );
    }

    #[test]
    #[cfg(windows)]
    fn windows_safe_verbatim_disk_path_is_reduced() {
        assert_eq!(
            to_forward_slash_string(Path::new(r"\\?\C:\repo\docs\file.md")),
            "C:/repo/docs/file.md"
        );
    }

    /// The load-bearing case. Under `\\?\`, `.` is a literal name rather than
    /// a self-reference, so `dunce` declines; a renderer that collapsed it
    /// lexically — or that replaced separators unconditionally after
    /// `simplified` — would silently rename the path.
    #[test]
    #[cfg(windows)]
    fn windows_verbatim_dot_component_stays_native() {
        let input = r"\\?\C:\repo\.\docs";
        assert_eq!(to_forward_slash_string(Path::new(input)), input);
    }

    #[test]
    #[cfg(windows)]
    fn windows_unreducible_verbatim_disk_paths_stay_native() {
        let long_tail = "a".repeat(300);
        let over_max_path = format!(r"\\?\C:\repo\{long_tail}");
        let inputs = [
            r"\\?\C:\CON",
            r"\\?\C:\repo\trailing.",
            r"\\?\C:\repo\trailing ",
            over_max_path.as_str(),
        ];

        for input in inputs {
            let rendered = to_forward_slash_string(Path::new(input));
            assert_eq!(rendered, input, "{input} should keep its native spelling");
            assert!(
                rendered.starts_with(r"\\?\"),
                "{input} should keep `\\\\?\\`"
            );
        }
    }

    #[test]
    #[cfg(windows)]
    fn windows_unc_and_device_paths_stay_native() {
        let inputs = [
            r"\\server\share\file.md",
            r"\\?\UNC\server\share\file.md",
            r"\\.\COM1",
        ];

        for input in inputs {
            assert_eq!(to_forward_slash_string(Path::new(input)), input);
        }
    }

    /// The helper's contract for an ordinary existing directory, which also
    /// holds without `file-reference` (`just test-minimal` runs this module).
    #[test]
    fn canonicalize_simplified_yields_a_usable_portable_canonical_path() {
        let temp = tempfile::tempdir().unwrap();
        let authored = temp.path().join("docs");
        std::fs::create_dir(&authored).unwrap();

        let canonical = canonicalize_simplified(&authored).unwrap();

        assert!(canonical.is_absolute(), "{}", canonical.display());
        std::fs::write(canonical.join("note.md"), b"note").unwrap();
        assert_eq!(std::fs::read(authored.join("note.md")).unwrap(), b"note");
        assert!(
            try_forward_slash_string(&canonical).is_some(),
            "{} has no portable spelling",
            canonical.display()
        );
        // The real target, not the authored spelling: on macOS the temporary
        // directory is `/var/...` and its target `/private/var/...`.
        assert_eq!(
            std::fs::canonicalize(&canonical).unwrap(),
            std::fs::canonicalize(&authored).unwrap()
        );
        assert_eq!(canonicalize_simplified(&canonical).unwrap(), canonical);
        #[cfg(not(windows))]
        assert_eq!(canonical, std::fs::canonicalize(&authored).unwrap());
    }

    #[test]
    #[cfg(unix)]
    fn canonicalize_simplified_resolves_a_symlink_to_its_target() {
        let temp = tempfile::tempdir().unwrap();
        let target = temp.path().join("target");
        std::fs::create_dir(&target).unwrap();
        let link = temp.path().join("link");
        std::os::unix::fs::symlink(&target, &link).unwrap();

        let canonical = canonicalize_simplified(&link).unwrap();

        assert_eq!(canonical, canonicalize_simplified(&target).unwrap());
        assert_ne!(canonical, link);
    }

    #[test]
    fn canonicalize_simplified_reports_a_missing_path_as_an_io_error() {
        let temp = tempfile::tempdir().unwrap();

        let error = canonicalize_simplified(&temp.path().join("missing")).unwrap_err();

        assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    }

    #[test]
    #[cfg(windows)]
    fn canonicalize_simplified_agrees_for_verbatim_and_legacy_disk_spellings() {
        let temp = tempfile::tempdir().unwrap();
        let legacy = std::fs::canonicalize(temp.path()).unwrap();
        let legacy = dunce::simplified(&legacy).join("docs");
        std::fs::create_dir(&legacy).unwrap();
        let verbatim = std::path::PathBuf::from(format!(r"\\?\{}", legacy.display()));

        let from_legacy = canonicalize_simplified(&legacy).unwrap();
        let from_verbatim = canonicalize_simplified(&verbatim).unwrap();

        assert_eq!(from_legacy, from_verbatim);
        assert!(
            !from_legacy.to_string_lossy().starts_with(r"\\?\"),
            "{} kept its verbatim prefix",
            from_legacy.display()
        );
    }

    /// Needs a Windows volume that generates 8.3 names; many disable
    /// generation, and then there is no alias to test, so the test reports
    /// that and returns.
    #[test]
    #[cfg(windows)]
    fn canonicalize_simplified_reaches_one_target_through_a_short_name_alias() {
        use std::os::windows::process::CommandExt;

        let temp = tempfile::tempdir().unwrap();
        let long = temp.path().join("Long Directory Name");
        std::fs::create_dir(&long).unwrap();
        let output = std::process::Command::new("cmd")
            .raw_arg(format!(r#"/C for %I in ("{}") do @echo %~sI"#, long.display()))
            .output()
            .unwrap();
        assert!(output.status.success(), "cmd failed: {output:?}");
        let short = std::path::PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
        if short == long {
            eprintln!("8.3 name generation is disabled for {}; no alias to test", long.display());
            return;
        }

        assert_eq!(
            canonicalize_simplified(&short).unwrap(),
            canonicalize_simplified(&long).unwrap()
        );
    }

    /// A canonical result `dunce` cannot reduce keeps its verbatim prefix;
    /// handed back to the reference grammar, it is the grammar's explicit
    /// device-prefix error, never a panic or an accepted path.
    #[test]
    #[cfg(feature = "file-reference-syntax")]
    fn an_unsimplifiable_result_fed_back_as_a_reference_is_an_explicit_error() {
        let long_tail = "a".repeat(300);
        let over_max_path = format!(r"\\?\C:\repo\{long_tail}");
        let spellings = vec![
            over_max_path,
            r"\\?\C:\CON".to_string(),
            r"\\?\UNC\server\share\x.md".to_string(),
        ];

        #[cfg(windows)]
        let (spellings, _temp) = {
            // A real result past MAX_PATH, which `dunce` declines to reduce.
            let mut spellings = spellings;
            let temp = tempfile::tempdir().unwrap();
            let mut long = temp.path().to_path_buf();
            for _ in 0..6 {
                long.push("a".repeat(60));
            }
            std::fs::create_dir_all(&long).unwrap();
            let canonical = canonicalize_simplified(&long).unwrap();
            assert!(try_forward_slash_string(&canonical).is_none(), "{}", canonical.display());
            spellings.push(canonical.to_string_lossy().into_owned());
            (spellings, temp)
        };

        for spelling in spellings {
            match crate::FileReference::new(&spelling) {
                Err(crate::FileReferenceError::InvalidSyntax(message)) => assert!(
                    message.contains("device-prefix paths are not supported"),
                    "{spelling}: {message}"
                ),
                other => panic!("{spelling} should be the device-prefix error, got {other:?}"),
            }
        }
    }

    #[test]
    fn faithful_text_keeps_a_relative_or_rooted_forward_slash_path() {
        assert_eq!(faithful_path_text(Path::new("docs/file.md")).as_deref(), Some("docs/file.md"));
        assert_eq!(faithful_path_text(Path::new("/repo/file.md")).as_deref(), Some("/repo/file.md"));
    }

    /// The display renderer converts a Unix `\\` (see
    /// `unix_literal_backslash_in_a_filename_is_converted`); faithful text
    /// must not, or the text names a different file.
    #[test]
    #[cfg(not(windows))]
    fn faithful_text_keeps_a_unix_literal_backslash() {
        assert_eq!(faithful_path_text(Path::new(r"my\report.md")).as_deref(), Some(r"my\report.md"));
        assert_eq!(faithful_path_text(Path::new(r"/repo/a\b/c.md")).as_deref(), Some(r"/repo/a\b/c.md"));
    }

    #[test]
    #[cfg(not(windows))]
    fn faithful_text_refuses_a_unix_non_unicode_path() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        assert_eq!(faithful_path_text(Path::new(OsStr::from_bytes(b"bad\xFF.md"))), None);
    }

    #[test]
    #[cfg(windows)]
    fn faithful_text_uses_forward_slashes_for_disk_and_reducible_verbatim_paths() {
        assert_eq!(faithful_path_text(Path::new(r"C:\repo\file.md")).as_deref(), Some("C:/repo/file.md"));
        assert_eq!(faithful_path_text(Path::new(r"docs\file.md")).as_deref(), Some("docs/file.md"));
        assert_eq!(
            faithful_path_text(Path::new(r"\\?\C:\repo\docs\file.md")).as_deref(),
            Some("C:/repo/docs/file.md")
        );
    }

    #[test]
    #[cfg(windows)]
    fn faithful_text_keeps_an_irreducible_prefix_native() {
        for input in [r"\\?\C:\repo\.\docs", r"\\?\C:\CON", r"\\server\share\file.md", r"\\.\COM1"] {
            assert_eq!(faithful_path_text(Path::new(input)).as_deref(), Some(input));
        }
    }

    #[test]
    #[cfg(windows)]
    fn faithful_text_refuses_a_windows_non_unicode_path() {
        use std::ffi::OsString;
        use std::os::windows::ffi::OsStringExt;

        let raw: Vec<u16> = "bad".encode_utf16().chain([0xD800]).chain(".md".encode_utf16()).collect();
        assert_eq!(faithful_path_text(Path::new(&OsString::from_wide(&raw))), None);
    }

    /// The predicate and the renderer must never disagree: every consumer
    /// branch built on the decline assumes the fallback is exactly the lossy
    /// native spelling.
    #[test]
    fn try_and_lossy_renderers_agree() {
        #[cfg(windows)]
        let long_tail = "a".repeat(300);
        #[cfg(windows)]
        let over_max_path = format!(r"\\?\C:\repo\{long_tail}");

        let cases: Vec<(&str, Option<&str>)> = vec![
            (r"docs\file.md", Some("docs/file.md")),
            ("docs/file.md", Some("docs/file.md")),
            ("/repo/file.md", Some("/repo/file.md")),
            #[cfg(not(windows))]
            (r"my\report.md", Some("my/report.md")),
            #[cfg(windows)]
            (r"C:\repo\file.md", Some("C:/repo/file.md")),
            #[cfg(windows)]
            (r"\\?\C:\repo\docs\file.md", Some("C:/repo/docs/file.md")),
            #[cfg(windows)]
            (r"\\?\C:\repo\.\docs", None),
            #[cfg(windows)]
            (r"\\?\C:\CON", None),
            #[cfg(windows)]
            (r"\\?\C:\repo\trailing.", None),
            #[cfg(windows)]
            (r"\\?\C:\repo\trailing ", None),
            #[cfg(windows)]
            (over_max_path.as_str(), None),
            #[cfg(windows)]
            (r"\\server\share\file.md", None),
            #[cfg(windows)]
            (r"\\?\UNC\server\share\file.md", None),
            #[cfg(windows)]
            (r"\\.\COM1", None),
        ];

        for (input, expected) in cases {
            let path = Path::new(input);
            assert_eq!(
                try_forward_slash_string(path).as_deref(),
                expected,
                "unexpected decline decision for {input}"
            );
            match expected {
                Some(portable) => assert_eq!(to_forward_slash_string(path), portable),
                None => assert_eq!(to_forward_slash_string(path), path.to_string_lossy()),
            }
        }
    }
}
