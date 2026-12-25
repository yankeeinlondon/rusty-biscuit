use std::{collections::BTreeMap, path::Path};

use crate::Violation;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Entry {
    pub mode: u16,
    pub id: gix::ObjectId,
}

pub(crate) type Tree = BTreeMap<Vec<u8>, Entry>;

pub(crate) fn open(path: &Path) -> Result<gix::Repository, Violation> {
    gix::open_opts(path, gix::open::Options::isolated().bail_if_untrusted(true))
        .map_err(|error| unavailable("", error))
}

pub(crate) fn commit_tree<'repo>(repo: &'repo gix::Repository, sha: &str) -> Result<gix::Tree<'repo>, Violation> {
    if sha.len() != 40 || !sha.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
        return Err(Violation::new("", "invalid-input", "expected a full lower-case SHA-1 commit ID"));
    }
    let id = gix::ObjectId::from_hex(sha.as_bytes()).map_err(|error| unavailable("", error))?;
    let commit = repo.find_commit(id).map_err(|error| unavailable("", error))?;
    commit.tree().map_err(|error| unavailable("", error))
}

pub(crate) fn entries(tree: &gix::Tree<'_>) -> Result<Tree, Violation> {
    let mut entries = Tree::new();
    walk(tree, &[], &mut entries)?;
    Ok(entries)
}

pub(crate) fn updated_entries(before: &gix::Tree<'_>, after: &gix::Tree<'_>, entries: &Tree) -> Result<Tree, Violation> {
    let mut result = entries.clone();
    update(before, after, &[], &mut result)?;
    Ok(result)
}

fn children(tree: &gix::Tree<'_>, prefix: &[u8]) -> Result<Tree, Violation> {
    let mut children = Tree::new();
    for entry in tree.iter() {
        let entry = entry.map_err(|error| unavailable(&escaped(prefix), error))?;
        let name = entry.filename().to_vec();
        let value = Entry { mode: entry.mode().value(), id: entry.object_id() };
        if children.insert(name, value).is_some() {
            return Err(unavailable(&escaped(prefix), "duplicate tree entry"));
        }
    }
    Ok(children)
}

fn walk(tree: &gix::Tree<'_>, prefix: &[u8], entries: &mut Tree) -> Result<(), Violation> {
    for (name, entry) in children(tree, prefix)? {
        let path = [prefix, &name].concat();
        if entry.mode == 0o40000 {
            let subtree = subtree(tree, entry, &path)?;
            walk(&subtree, &[path.as_slice(), b"/"].concat(), entries)?;
        } else {
            entries.insert(path, entry);
        }
    }
    Ok(())
}

fn subtree<'repo>(tree: &gix::Tree<'repo>, entry: Entry, path: &[u8]) -> Result<gix::Tree<'repo>, Violation> {
    tree.repo.find_tree(entry.id).map_err(|err| unavailable(&escaped(path), err))
}

fn update(before: &gix::Tree<'_>, after: &gix::Tree<'_>, prefix: &[u8], result: &mut Tree) -> Result<(), Violation> {
    if before.id == after.id {
        return Ok(());
    }
    let old = children(before, prefix)?;
    let new = children(after, prefix)?;
    for name in old.keys().chain(new.keys()).collect::<std::collections::BTreeSet<_>>() {
        let prior = old.get(name).copied();
        let next = new.get(name).copied();
        if prior == next {
            continue;
        }
        let path = [prefix, name.as_slice()].concat();
        let directory = [path.as_slice(), b"/"].concat();
        if let (Some(prior), Some(next)) = (prior, next)
            && prior.mode == 0o40000 && next.mode == 0o40000
        {
            update(&subtree(before, prior, &path)?, &subtree(after, next, &path)?, &directory, result)?;
            continue;
        }
        if prior.is_some_and(|entry| entry.mode == 0o40000) {
            let removed = result.range(directory.clone()..).take_while(|(path, _)| path.starts_with(&directory))
                .map(|(path, _)| path.clone()).collect::<Vec<_>>();
            for path in removed {
                result.remove(&path);
            }
        } else {
            result.remove(&path);
        }
        match next {
            Some(entry) if entry.mode == 0o40000 => walk(&subtree(after, entry, &path)?, &directory, result)?,
            Some(entry) => { result.insert(path, entry); }
            None => (),
        }
    }
    Ok(())
}

pub(crate) fn escaped(path: &[u8]) -> String {
    path.iter().flat_map(|byte| std::ascii::escape_default(*byte)).map(char::from).collect()
}

pub(crate) fn text(repo: &gix::Repository, tree: &Tree, path: &str) -> Result<String, Violation> {
    let entry = tree.get(path.as_bytes()).filter(|entry| entry.mode == 0o100644)
        .ok_or_else(|| Violation::new(path, "unsupported-path", "expected a tracked regular file"))?;
    let blob = repo.find_blob(entry.id).map_err(|error| unavailable(path, error))?;
    String::from_utf8(blob.data.clone())
        .map_err(|error| Violation::new(path, "invalid-input", error.to_string()))
}

fn unavailable(path: &str, error: impl std::fmt::Display) -> Violation {
    Violation::new(path, "object-unavailable", error.to_string())
}
