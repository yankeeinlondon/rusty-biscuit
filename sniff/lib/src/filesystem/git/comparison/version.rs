//! Which Git releases keep `GIT_NO_LAZY_FETCH` during a merge.

/// Whether the Git that printed `output` for `git version` never downloads a
/// missing object when `GIT_NO_LAZY_FETCH` is set.
///
/// `fetch_objects` in upstream's `promisor-remote.c` checks the variable from
/// 2.46.0 on, and in the last patch releases of the seven minors before it. Only
/// a plain release number, alone or with the suffix of Git for Windows or
/// Apple, can be placed in that list; anything else counts as unsupported.
pub(crate) fn honors_no_lazy_fetch(output: &str) -> bool {
    let Some([major, minor, patch]) = release(output) else {
        return false;
    };
    match (major, minor) {
        (3.., _) | (2, 46..) => true,
        (2, 40 | 42) => patch >= 2,
        (2, 39 | 43) => patch >= 4,
        (2, 41 | 44 | 45) => patch >= 1,
        _ => false,
    }
}

fn release(output: &str) -> Option<[u32; 3]> {
    let version = output.strip_prefix("git version ")?.trim_end();
    let version = match version.split_once(" (Apple Git-") {
        Some((version, build)) if build.ends_with(')') => version,
        Some(_) => return None,
        None => version,
    };
    let version = match version.split_once(".windows.") {
        Some((version, build)) => {
            number(build)?;
            version
        }
        None => version,
    };
    let mut parts = version.split('.').map(number);
    let release = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(release)
}

/// Digits only: `u32::from_str` alone would accept a sign.
fn number(text: &str) -> Option<u32> {
    text.bytes().all(|byte| byte.is_ascii_digit()).then(|| text.parse().ok())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_floor_is_accepted_and_its_predecessor_is_not() {
        for (floor, before) in [
            ("2.39.4", "2.39.3"),
            ("2.40.2", "2.40.1"),
            ("2.41.1", "2.41.0"),
            ("2.42.2", "2.42.1"),
            ("2.43.4", "2.43.3"),
            ("2.44.1", "2.44.0"),
            ("2.45.1", "2.45.0"),
            ("2.46.0", "2.38.9"),
            ("3.0.0", "1.99.9"),
        ] {
            assert!(honors_no_lazy_fetch(&format!("git version {floor}\n")), "{floor}");
            assert!(!honors_no_lazy_fetch(&format!("git version {before}\n")), "{before}");
        }
    }

    #[test]
    fn only_release_numbers_with_a_known_vendor_suffix_are_placed() {
        for accepted in ["2.55.0.windows.1", "2.39.5 (Apple Git-154)", "2.50.1\r\n"] {
            assert!(honors_no_lazy_fetch(&format!("git version {accepted}")), "{accepted}");
        }
        for rejected in [
            "2.55.0-rc1", "2.55.0.rc1", "2.55.0-rc1.windows.1", "2.55.0.windows.x", "2.55.0.vfs.0.0", "2.55",
            "2.55.0.12.gabcdef0", "2.55.GIT", "+2.55.0", "2.55.0 (Apple Git-154", "2.55.0 (Other)", "",
            "2.45.0.windows.1", "2.39.3 (Apple Git-146)",
        ] {
            assert!(!honors_no_lazy_fetch(&format!("git version {rejected}")), "{rejected}");
        }
        assert!(!honors_no_lazy_fetch("2.55.0"));
    }
}
