//! The Git settings that can change a merge's outcome, read as data.

use gix::bstr::{BString, ByteSlice as _};
use gix::config::{Boolean, File, Integer};

/// Merge settings by effective value, `None` where Git's own default applies.
/// Commands (merge drivers, filters) are never part of it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct MergeSettings {
    /// `merge.default`, whatever it names.
    pub(crate) default_driver: Option<BString>,
    pub(crate) renormalize: bool,
    /// `merge.renames`, else `diff.renames`. Copy detection is only rename
    /// detection to a merge.
    pub(crate) renames: Option<bool>,
    /// `merge.renameLimit`, else `diff.renameLimit`.
    pub(crate) rename_limit: Option<i32>,
    pub(crate) directory_renames: Option<&'static str>,
    /// Decides the text of a virtual merge base, which a later merge reads.
    pub(crate) conflict_style: Option<&'static str>,
    pub(crate) ignore_case: Option<bool>,
}

/// A setting Git would reject. It rules out a prediction, but not counting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InvalidSetting {
    pub(crate) key: &'static str,
    /// Quoted, or `(no value)` for a key written without `=`.
    pub(crate) value: String,
}

/// A value as written; the inner `None` is a key without `=`.
type Raw = Option<BString>;

impl MergeSettings {
    pub(crate) fn read(config: &File) -> Result<Self, InvalidSetting> {
        let renames = |key| setting(config, key, renames);
        let limit = |key| setting(config, key, limit);
        Ok(Self {
            default_driver: setting(config, "merge.default", Clone::clone)?,
            renormalize: boolean(config, "merge.renormalize")?.unwrap_or(false),
            renames: renames("diff.renames").and_then(|diff| Ok(renames("merge.renames")?.or(diff)))?,
            rename_limit: limit("diff.renameLimit").and_then(|diff| Ok(limit("merge.renameLimit")?.or(diff)))?,
            directory_renames: setting(config, "merge.directoryRenames", directory_renames)?,
            conflict_style: setting(config, "merge.conflictStyle", |raw| {
                ["merge", "diff3", "zdiff3"].into_iter().find(|style| raw.as_ref().is_some_and(|raw| raw == style))
            })?,
            ignore_case: boolean(config, "core.ignoreCase")?,
        })
    }
}

/// The boolean at `key`, by Git's rules: a key without `=` is true and an
/// empty value false.
pub(crate) fn boolean(config: &File, key: &'static str) -> Result<Option<bool>, InvalidSetting> {
    setting(config, key, parse_boolean)
}

fn setting<T>(
    config: &File,
    key: &'static str,
    parse: impl Fn(&Raw) -> Option<T>,
) -> Result<Option<T>, InvalidSetting> {
    let Some(raw) = config.string_implicit(key) else {
        return Ok(None);
    };
    parse(&raw).map(Some).ok_or_else(|| InvalidSetting {
        key,
        value: raw.map_or_else(|| "(no value)".to_owned(), |value| format!("'{value}'")),
    })
}

fn parse_boolean(raw: &Raw) -> Option<bool> {
    match raw {
        None => Some(true),
        Some(value) => Boolean::try_from(value.as_bstr()).ok().map(|value| value.is_true()),
    }
}

fn renames(raw: &Raw) -> Option<bool> {
    let copies = |value: &BString| value.eq_ignore_ascii_case(b"copy") || value.eq_ignore_ascii_case(b"copies");
    if raw.as_ref().is_some_and(copies) { Some(true) } else { parse_boolean(raw) }
}

fn limit(raw: &Raw) -> Option<i32> {
    let limit = Integer::from_bytes::<i32>(raw.as_ref()?.as_bstr()).ok()?;
    (limit >= 0).then_some(limit)
}

fn directory_renames(raw: &Raw) -> Option<&'static str> {
    if raw.as_ref().is_some_and(|value| value.eq_ignore_ascii_case(b"conflict")) {
        return Some("conflict");
    }
    parse_boolean(raw).map(|on| if on { "true" } else { "false" })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(config: &str) -> Result<MergeSettings, InvalidSetting> {
        MergeSettings::read(&File::try_from(config).unwrap())
    }

    #[test]
    fn absent_settings_leave_gits_defaults() {
        assert_eq!(read("[user]\nname = x\n[merge \"text\"]\ndriver = x\n").unwrap(), MergeSettings::default());
    }

    #[test]
    fn merge_settings_outrank_diff_settings_key_by_key() {
        let settings = read("[merge]\nrenames = no\n[diff]\nrenames = copies\nrenameLimit = 2k\n").unwrap();
        assert_eq!((settings.renames, settings.rename_limit), (Some(false), Some(2048)));
        let settings = read("[merge]\nrenameLimit = 0\n[diff]\nrenames = Copy\nrenameLimit = 5\n").unwrap();
        assert_eq!((settings.renames, settings.rename_limit), (Some(true), Some(0)));
    }

    #[test]
    fn the_last_value_wins_and_each_mode_is_normalized() {
        let settings = read(
            "[merge]\ndefault = \"union\"\ndefault = text\nrenormalize\ndirectoryRenames = Conflict\n\
             conflictStyle = zdiff3\n[core]\nignoreCase =\n",
        )
        .unwrap();
        assert!(settings.default_driver.is_some_and(|name| name == "text"));
        assert!(settings.renormalize);
        assert_eq!((settings.directory_renames, settings.conflict_style), (Some("conflict"), Some("zdiff3")));
        assert_eq!(settings.ignore_case, Some(false));
        assert_eq!(read("[merge]\ndirectoryRenames\n").unwrap().directory_renames, Some("true"));
        assert_eq!(read("[merge]\ndirectoryRenames = 0\n").unwrap().directory_renames, Some("false"));
        assert_eq!(read("[merge]\nrenameLimit = 2147483647\n").unwrap().rename_limit, Some(i32::MAX));
    }

    #[test]
    fn a_value_git_rejects_is_named() {
        for (config, key, value) in [
            ("[merge]\nrenormalize = maybe\n", "merge.renormalize", "'maybe'"),
            ("[core]\nignoreCase = null\n", "core.ignoreCase", "'null'"),
            ("[merge]\nrenames = moves\n", "merge.renames", "'moves'"),
            // Named even where `merge.renames` would outrank it, as Git does.
            ("[diff]\nrenames = moves\n[merge]\nrenames = true\n", "diff.renames", "'moves'"),
            ("[merge]\nrenameLimit\n", "merge.renameLimit", "(no value)"),
            ("[merge]\nrenameLimit =\n", "merge.renameLimit", "''"),
            ("[merge]\nrenameLimit = -1\n", "merge.renameLimit", "'-1'"),
            ("[diff]\nrenameLimit = 2g\n", "diff.renameLimit", "'2g'"),
            ("[merge]\ndirectoryRenames = some\n", "merge.directoryRenames", "'some'"),
            ("[merge]\nconflictStyle = diff4\n", "merge.conflictStyle", "'diff4'"),
            ("[merge]\ndefault\n", "merge.default", "(no value)"),
        ] {
            assert_eq!(read(config), Err(InvalidSetting { key, value: value.into() }), "{config}");
        }
    }
}
