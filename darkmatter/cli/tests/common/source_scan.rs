//! Byte-preserving Rust source sanitizer and production-scope rule shared by
//! the structural gates that read source text: `spawn_site_guard.rs` here,
//! the library's `semantic_results_never_persist.rs`, and every package's
//! `context_construction_guard.rs` (through `context_guard.rs`).
//!
//! A gate answers "does this file *do* X?" by searching source text, and it
//! must not fire on an X that appears in a doc comment or a string literal —
//! the guard's own explanatory prose names the very APIs it forbids.
//! [`sanitize`] blanks comments and literals while keeping every byte offset
//! and newline in place, so a hit in the sanitized buffer indexes straight
//! back into the original source (line numbers, and the literal text a call
//! site passed).
//!
//! [`production_sources`] (and [`production_sources_where`], which keeps only
//! the files a raw-text test accepts) applies the production-scope rule on top: every
//! `#[cfg(test)]` / `#[cfg(all(test, ..))]` item is blanked, and every file
//! such an item declares with `mod name;` (honoring `#[path]`) is dropped
//! along with everything below that module. [`module_tree_sources`] applies
//! the same rule but reaches files by following `mod` declarations from crate
//! roots instead of walking a directory.

// Each gate including this file by `#[path]` uses a different subset.
#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Whether `byte` may appear inside a Rust identifier.
pub fn is_ident(byte: u8) -> bool {
    byte == b'_' || byte.is_ascii_alphanumeric()
}

/// Blanks comments and literals while preserving bytes and newline offsets.
pub fn sanitize(source: &str) -> Vec<u8> {
    let bytes = source.as_bytes();
    let mut output = bytes.to_vec();
    let blank = |output: &mut [u8], from: usize, to: usize| {
        for byte in output.iter_mut().take(to).skip(from) {
            if !matches!(*byte, b'\n' | b'\r') {
                *byte = b' ';
            }
        }
    };

    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'/' && bytes.get(index + 1) == Some(&b'/') {
            let start = index;
            while index < bytes.len() && !matches!(bytes[index], b'\n' | b'\r') {
                index += 1;
            }
            blank(&mut output, start, index);
        } else if bytes[index] == b'/' && bytes.get(index + 1) == Some(&b'*') {
            let start = index;
            let mut depth = 1usize;
            index += 2;
            while index < bytes.len() && depth > 0 {
                if bytes[index] == b'/' && bytes.get(index + 1) == Some(&b'*') {
                    depth += 1;
                    index += 2;
                } else if bytes[index] == b'*' && bytes.get(index + 1) == Some(&b'/') {
                    depth -= 1;
                    index += 2;
                } else {
                    index += 1;
                }
            }
            blank(&mut output, start, index);
        } else if matches!(bytes[index], b'r' | b'b')
            && let Some((content_start, hashes)) = raw_string_open(bytes, index)
        {
            let start = index;
            index = content_start;
            while index < bytes.len() {
                if bytes[index] == b'"'
                    && bytes[index + 1..].len() >= hashes
                    && bytes[index + 1..]
                        .iter()
                        .take(hashes)
                        .all(|&byte| byte == b'#')
                {
                    index += 1 + hashes;
                    break;
                }
                index += 1;
            }
            blank(&mut output, start, index);
        } else if bytes[index] == b'"' {
            let start = index;
            index += 1;
            while index < bytes.len() {
                if bytes[index] == b'\\' {
                    index = (index + 2).min(bytes.len());
                } else if bytes[index] == b'"' {
                    index += 1;
                    break;
                } else {
                    index += 1;
                }
            }
            blank(&mut output, start, index);
        } else if bytes[index] == b'\'' {
            if let Some(end) = char_literal_end(source, index) {
                blank(&mut output, index, end);
                index = end;
            } else {
                index += 1;
            }
        } else {
            index += 1;
        }
    }
    output
}

fn raw_string_open(bytes: &[u8], index: usize) -> Option<(usize, usize)> {
    if index > 0 && is_ident(bytes[index - 1]) {
        return None;
    }
    let mut cursor = index;
    if bytes.get(cursor) == Some(&b'b') {
        cursor += 1;
    }
    if bytes.get(cursor) != Some(&b'r') {
        return None;
    }
    cursor += 1;
    let mut hashes = 0;
    while bytes.get(cursor) == Some(&b'#') {
        hashes += 1;
        cursor += 1;
    }
    (bytes.get(cursor) == Some(&b'"')).then_some((cursor + 1, hashes))
}

fn char_literal_end(source: &str, index: usize) -> Option<usize> {
    let bytes = source.as_bytes();
    let mut cursor = index + 1;
    if bytes.get(cursor) == Some(&b'\\') {
        cursor += 1;
        if bytes.get(cursor) == Some(&b'u') && bytes.get(cursor + 1) == Some(&b'{') {
            cursor += 2;
            while cursor < bytes.len() && bytes[cursor] != b'}' {
                cursor += 1;
            }
        }
        cursor += 1;
    } else {
        // The opening ASCII apostrophe leaves the cursor on a character boundary.
        let width = source[cursor..].chars().next()?.len_utf8();
        cursor += width;
    }
    (bytes.get(cursor) == Some(&b'\'')).then_some(cursor + 1)
}

/// 1-indexed line holding `offset`.
pub fn line_at(source: &str, offset: usize) -> usize {
    source.as_bytes()[..offset.min(source.len())]
        .iter()
        .filter(|&&byte| byte == b'\n')
        .count()
        + 1
}

/// Byte offsets of `ident` on identifier boundaries, so `FileStoreX` is not
/// `FileStore`.
pub fn ident_offsets(text: &str, ident: &str) -> Vec<usize> {
    let bytes = text.as_bytes();
    text.match_indices(ident)
        .map(|(offset, _)| offset)
        .filter(|&offset| {
            let before = offset.checked_sub(1).map(|at| bytes[at]);
            let after = bytes.get(offset + ident.len()).copied();
            !before.is_some_and(is_ident) && !after.is_some_and(is_ident)
        })
        .collect()
}

/// Production source per `/`-separated path relative to `src`, with comments,
/// literals, and test-only code blanked (byte offsets preserved).
pub fn production_sources(src: &Path) -> BTreeMap<String, String> {
    production_sources_where(src, |_| true)
}

/// [`production_sources`] for only the files whose unsanitized text `keep`
/// accepts, under the same production-scope rule.
///
/// Blanking only turns bytes into spaces and never joins or splits an
/// identifier, so a `keep` that accepts every file whose raw text holds an
/// identifier a gate searches for loses no hit. Only the kept files and those
/// that could declare one of them test-only are sanitized: a file with a
/// test-only annotation whose module directory holds a kept file at any
/// depth, or one with a `#[path]` attribute, which can point anywhere.
pub fn production_sources_where(src: &Path, keep: impl Fn(&str) -> bool) -> BTreeMap<String, String> {
    let mut files = Vec::new();
    let mut pending = vec![src.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).unwrap_or_else(|error| panic!("read {}: {error}", dir.display())) {
            let path = entry.expect("directory entry").path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                let text =
                    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
                let kept = keep(&text);
                files.push((path, text, kept));
            }
        }
    }
    let kept_directories: BTreeSet<PathBuf> = files
        .iter()
        .filter(|(_, _, kept)| *kept)
        .map(|(path, _, _)| path.parent().expect("a file has a parent").to_path_buf())
        .collect();

    let mut blanked = BTreeMap::new();
    let mut test_modules = BTreeSet::new();
    for (path, text, kept) in files {
        let may_declare = || {
            let module_directory = module_directory(&path);
            (kept_directories.iter().any(|kept| kept.starts_with(&module_directory)) || text.contains("#[path"))
                && (text.contains("#[cfg(test)]") || text.contains("#[cfg(all(test"))
        };
        if !kept && !may_declare() {
            continue;
        }
        let mut bytes = sanitize(&text);
        for declared in blank_test_items(&text, &mut bytes) {
            test_modules.insert(test_module_path(&path, &declared));
        }
        if kept {
            blanked.insert(path, String::from_utf8(bytes).expect("blanking keeps UTF-8"));
        }
    }

    blanked
        .into_iter()
        .filter(|(path, _)| !test_modules.iter().any(|module| is_within_test_module(path, module)))
        .map(|(path, text)| (relative_key(src, &path), text))
        .collect()
}

/// A `mod name;` declaration found under a test-only annotation.
struct DeclaredModule {
    name: String,
    path_attribute: Option<String>,
}

/// Blanks every `#[cfg(test)]` / `#[cfg(all(test, ..))]` item or statement in
/// `sanitized`, returning the modules those annotations declare: out-of-line
/// `mod name;` items, and inline `mod name { .. }` items, whose own
/// out-of-line children sit in the module's directory.
/// `original` supplies `#[path]` values, which `sanitized` has blanked.
fn blank_test_items(original: &str, sanitized: &mut [u8]) -> Vec<DeclaredModule> {
    const MARKERS: [&[u8]; 2] = [b"#[cfg(test)]", b"#[cfg(all(test"];
    let mut declared = Vec::new();
    let mut index = 0;
    while index < sanitized.len() {
        if sanitized[index] != b'#'
            || !MARKERS.iter().any(|marker| sanitized[index..].starts_with(marker))
        {
            index += 1;
            continue;
        }
        let start = index;
        let mut cursor = index;
        let end = loop {
            match sanitized.get(cursor) {
                None => break sanitized.len(),
                Some(b';') => {
                    let item = &original[start..=cursor];
                    if let Some(name) = out_of_line_module(&original[..=cursor]) {
                        declared.push(DeclaredModule { name, path_attribute: path_attribute(item) });
                    }
                    break cursor + 1;
                }
                Some(b'{') => {
                    // An inline test module's out-of-line children live in its
                    // directory, so the whole directory is test-only.
                    let header = &original[start..cursor];
                    if let Some(name) = out_of_line_module(&format!("{};", header.trim_end())) {
                        declared.push(DeclaredModule { name, path_attribute: path_attribute(header) });
                    }
                    break matching_brace(sanitized, cursor) + 1;
                }
                Some(_) => cursor += 1,
            }
        };
        for byte in &mut sanitized[start..end] {
            if !matches!(*byte, b'\n' | b'\r') {
                *byte = b' ';
            }
        }
        index = end;
    }
    declared
}

/// Offset of the `}` closing the `{` at `open`; braces inside comments and
/// literals are already blanked.
pub fn matching_brace(bytes: &[u8], open: usize) -> usize {
    let mut depth = 0usize;
    for (offset, byte) in bytes.iter().enumerate().skip(open) {
        match byte {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return offset;
                }
            }
            _ => {}
        }
    }
    bytes.len() - 1
}

/// The module name when the text ends in `mod <name>;`.
fn out_of_line_module(through_semicolon: &str) -> Option<String> {
    let before = through_semicolon.strip_suffix(';')?.trim_end();
    let name_start = before.rfind(|character: char| !(character == '_' || character.is_ascii_alphanumeric()))? + 1;
    let name = &before[name_start..];
    before[..name_start].trim_end().ends_with("mod").then(|| name.to_string())
}

fn path_attribute(item: &str) -> Option<String> {
    let start = item.find("#[path")?;
    let open = start + item[start..].find('"')? + 1;
    let close = open + item[open..].find('"')?;
    Some(item[open..close].to_string())
}

/// The file (or directory) a test-only `mod` declaration in `declaring` names.
fn test_module_path(declaring: &Path, declared: &DeclaredModule) -> PathBuf {
    if let Some(path) = &declared.path_attribute {
        return declaring.parent().expect("a file has a parent").join(path);
    }
    module_directory(declaring).join(&declared.name)
}

/// The directory a `mod name;` in `declaring` (without `#[path]`) looks in.
fn module_directory(declaring: &Path) -> PathBuf {
    let directory = declaring.parent().expect("a file has a parent");
    let owns_directory = declaring
        .file_name()
        .is_some_and(|name| name == "mod.rs" || name == "lib.rs" || name == "main.rs");
    if owns_directory {
        directory.to_path_buf()
    } else {
        directory.join(declaring.file_stem().expect("a file has a stem"))
    }
}

/// Whether `path` is the test module `module` (`module.rs`, a `#[path]`
/// target) or lies below its directory.
fn is_within_test_module(path: &Path, module: &Path) -> bool {
    path == module || path == module.with_extension("rs") || path.starts_with(module)
}

fn relative_key(src: &Path, path: &Path) -> String {
    path.strip_prefix(src)
        .expect("under src")
        .components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// Production source reachable from crate roots, followed through the module
/// tree the way rustc loads it, with comments, literals, and test-only items
/// blanked. Keys and `roots` are relative to `base`, `/`-separated, and
/// lexically normalized ([`normalize_relative`]); a key may start with `..`
/// when a `#[path]` leaves `base`. The `Vec` holds one problem per root or
/// declared module whose file is missing or unreadable, each naming
/// `label`-prefixed keys.
///
/// Unlike [`production_sources`], nothing is walked: a file is scanned only
/// because a root is, or because a scanned file declares it with `mod name;`.
/// So a root at the package top does not pull in `tests/`, and a `#[path]`
/// module outside the root's directory is not missed.
///
/// ## Module resolution
///
/// - A root, a `mod.rs`, and a file loaded through `#[path]` own their
///   directory: `mod x;` is `x.rs` or `x/mod.rs` beside them. Any other file
///   `a/b.rs` looks in `a/b/`.
/// - `mod x;` inside inline `mod m { .. }` blocks looks one directory deeper
///   per block (the block's own `#[path]`, else its name).
/// - `#[path = "p"]` is relative to the declaring file's directory, or, inside
///   inline blocks, to the directory those blocks select (for a non-`mod.rs`
///   file, starting from `a/b/`).
/// - `#[cfg_attr(pred, path = "p")]` is followed on every branch: each such
///   `p` is required, and the default `x.rs` / `x/mod.rs` is scanned when it
///   exists. A plain `#[path]` wins over both.
/// - `#[cfg(test)]` / `#[cfg(all(test, ..))]` declarations are blanked before
///   declarations are read, so test-only module files are never reached.
///   Every other `#[cfg(..)]` is followed.
///
/// ## Notes
///
/// `include!` targets, modules a macro declares, and modules a build script
/// generates (`include!(concat!(env!("OUT_DIR"), ..))`) are not followed.
/// Normalization is lexical: a symlinked directory followed by `..` is read
/// where the text says, not where the filesystem goes.
pub fn module_tree_sources(base: &Path, label: &str, roots: &[String]) -> (BTreeMap<String, String>, Vec<String>) {
    let mut files = BTreeMap::new();
    let mut problems = Vec::new();
    let mut visited = BTreeSet::new();
    let mut pending: Vec<(String, bool)> = roots.iter().map(|root| (normalize_relative(root), true)).collect();
    pending.reverse();
    let shown = |key: &str| normalize_relative(&format!("{label}/{key}"));
    while let Some((key, owns_directory)) = pending.pop() {
        if !visited.insert((key.clone(), owns_directory)) {
            continue;
        }
        let text = match std::fs::read_to_string(base.join(&key)) {
            Ok(text) => text,
            Err(error) => {
                problems.push(format!("production source {} is unreadable: {error}", shown(&key)));
                continue;
            }
        };
        let mut bytes = sanitize(&text);
        blank_test_items(&text, &mut bytes);
        let blanked = String::from_utf8(bytes).expect("blanking keeps UTF-8");
        let directory = key.rsplit_once('/').map_or("", |(directory, _)| directory);
        let stem = key.rsplit('/').next().unwrap_or_default().trim_end_matches(".rs");
        let own_directory = if owns_directory { directory.to_string() } else { format!("{directory}/{stem}") };
        for declaration in module_declarations(&text, &blanked) {
            let inline: Vec<&str> = declaration.inline.iter().map(String::as_str).collect();
            let module_directory = normalize_relative(&[own_directory.as_str()].into_iter().chain(inline.iter().copied()).collect::<Vec<_>>().join("/"));
            let path_base = if inline.is_empty() { directory.to_string() } else { module_directory.clone() };
            let at = format!("{}:{}", shown(&key), line_at(&text, declaration.offset));
            let attributed = |path: &str| normalize_relative(&format!("{path_base}/{path}"));
            if let Some(path) = &declaration.path {
                pending.push((attributed(path), true));
                continue;
            }
            for path in &declaration.cfg_paths {
                pending.push((attributed(path), true));
            }
            let flat = normalize_relative(&format!("{module_directory}/{}.rs", declaration.name));
            let nested = normalize_relative(&format!("{module_directory}/{}/mod.rs", declaration.name));
            if base.join(&flat).is_file() {
                pending.push((flat, false));
            } else if base.join(&nested).is_file() {
                pending.push((nested, true));
            } else if declaration.cfg_paths.is_empty() {
                problems.push(format!(
                    "production module `{}` declared at {at} has no source: neither {} nor {} exists",
                    declaration.name,
                    shown(&flat),
                    shown(&nested)
                ));
            }
        }
        files.insert(key, blanked);
    }
    (files, problems)
}

/// An out-of-line `mod name;` that survived test-only blanking.
struct ModuleDeclaration {
    name: String,
    offset: usize,
    path: Option<String>,
    cfg_paths: Vec<String>,
    /// Directory segment per enclosing inline module, outermost first.
    inline: Vec<String>,
}

/// Every production `mod name;` in a file. `blanked` is `original` after
/// [`sanitize`] and test-only blanking; `original` supplies the attribute
/// string values `blanked` has erased.
fn module_declarations(original: &str, blanked: &str) -> Vec<ModuleDeclaration> {
    let bytes = blanked.as_bytes();
    let mut inline_blocks = Vec::new();
    let mut declarations = Vec::new();
    for offset in ident_offsets(blanked, "mod") {
        let mut cursor = offset + 3;
        while bytes.get(cursor).is_some_and(u8::is_ascii_whitespace) {
            cursor += 1;
        }
        if bytes[cursor..].starts_with(b"r#") {
            cursor += 2;
        }
        let name_start = cursor;
        while bytes.get(cursor).copied().is_some_and(is_ident) {
            cursor += 1;
        }
        if cursor == name_start {
            continue;
        }
        let name = blanked[name_start..cursor].to_string();
        while bytes.get(cursor).is_some_and(u8::is_ascii_whitespace) {
            cursor += 1;
        }
        let attributes = attributes_before(original, bytes, offset);
        let path = attributes
            .iter()
            .filter(|attribute| attribute_name(attribute) == "path")
            .find_map(|attribute| attribute_paths(attribute).into_iter().next());
        match bytes.get(cursor) {
            Some(b';') => {
                let cfg_paths = attributes
                    .iter()
                    .filter(|attribute| attribute_name(attribute) == "cfg_attr")
                    .flat_map(|attribute| attribute_paths(attribute))
                    .collect();
                declarations.push(ModuleDeclaration { name, offset, path, cfg_paths, inline: Vec::new() });
            }
            Some(b'{') => inline_blocks.push((offset, matching_brace(bytes, cursor), path.unwrap_or(name))),
            _ => {}
        }
    }
    for declaration in &mut declarations {
        declaration.inline = inline_blocks
            .iter()
            .filter(|(start, end, _)| *start < declaration.offset && declaration.offset < *end)
            .map(|(_, _, segment)| segment.clone())
            .collect();
    }
    declarations
}

/// The original text of each `#[..]` attribute directly before the item
/// keyword at `keyword`, skipping visibility (`pub`, `pub(crate)`).
fn attributes_before(original: &str, bytes: &[u8], keyword: usize) -> Vec<String> {
    let mut attributes = Vec::new();
    let mut cursor = keyword;
    loop {
        while cursor > 0 && bytes[cursor - 1].is_ascii_whitespace() {
            cursor -= 1;
        }
        let before = &bytes[..cursor];
        if before.ends_with(b")") {
            let Some(open) = matching_open(bytes, cursor - 1, b'(', b')') else { break };
            let head = bytes[..open].trim_ascii_end();
            if head.ends_with(b"pub") {
                cursor = head.len() - 3;
                continue;
            }
            break;
        }
        if before.ends_with(b"pub") && (cursor == 3 || !is_ident(bytes[cursor - 4])) {
            cursor -= 3;
            continue;
        }
        if before.ends_with(b"]") {
            let Some(open) = matching_open(bytes, cursor - 1, b'[', b']') else { break };
            if open == 0 || bytes[open - 1] != b'#' {
                break;
            }
            attributes.push(original[open - 1..cursor].to_string());
            cursor = open - 1;
            continue;
        }
        break;
    }
    attributes.reverse();
    attributes
}

/// Offset of the `open` byte matching the `close` byte at `at`, scanning back.
fn matching_open(bytes: &[u8], at: usize, open: u8, close: u8) -> Option<usize> {
    let mut depth = 0usize;
    for index in (0..=at).rev() {
        if bytes[index] == close {
            depth += 1;
        } else if bytes[index] == open {
            depth -= 1;
            if depth == 0 {
                return Some(index);
            }
        }
    }
    None
}

/// The attribute's name: `path` for `#[path = ".."]`.
fn attribute_name(attribute: &str) -> &str {
    let inner = attribute.trim_start_matches("#[").trim_start();
    &inner[..inner.bytes().take_while(|&byte| is_ident(byte)).count()]
}

/// Every `path = "<value>"` value in one attribute's original text.
fn attribute_paths(attribute: &str) -> Vec<String> {
    let mut paths = Vec::new();
    for offset in ident_offsets(attribute, "path") {
        let rest = attribute[offset + 4..].trim_start();
        let Some(rest) = rest.strip_prefix('=') else { continue };
        let Some(rest) = rest.trim_start().strip_prefix('"') else { continue };
        if let Some(end) = rest.find('"') {
            paths.push(rest[..end].to_string());
        }
    }
    paths
}

/// `path` without `.` segments, each `..` folding the segment before it (a
/// leading `..` stays), `/`-joined; `/` and `\` both separate. Lexical only:
/// the path guard polices canonicalization, so it never canonicalizes.
pub fn normalize_relative(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.join("/")
}
