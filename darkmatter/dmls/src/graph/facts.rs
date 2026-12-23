//! What an open document's diagnostics take from the rest of the graph,
//! reduced to one number per document.
//!
//! Two snapshots giving a document the same number give it the same
//! graph-derived findings, so only a document whose number changed is
//! refreshed. The number is a pure function of the snapshot. It never holds
//! a [`DocumentId`] or [`NodeId`], which a rebuild renumbers.

use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::path::Path;

use biscuit_hash::XxHasher;

use super::arena::{DocumentId, WorkspaceGraph};
use super::edge::{EdgeKind, EdgeTarget};
use super::node::{Node, NodeId, NodeKind, WikiResolution};

/// One snapshot's facts for any number of its documents.
///
/// Building it reads every node once, so build one per snapshot compared
/// rather than one per document.
pub struct GraphFacts<'g> {
    graph: &'g WorkspaceGraph,
    /// Each document's referencing nodes, by document position.
    references: Vec<Vec<NodeId>>,
}

impl<'g> GraphFacts<'g> {
    pub fn new(graph: &'g WorkspaceGraph) -> Self {
        let mut references = vec![Vec::new(); graph.document_count()];
        for position in 0..graph.node_count() as u32 {
            let id = NodeId(position);
            if let Some(node) = graph.node(id)
                && matches!(
                    node.kind,
                    NodeKind::Link | NodeKind::WikiLink | NodeKind::FileReference | NodeKind::TransclusionTarget
                )
                && let Some(nodes) = references.get_mut(node.document.0 as usize)
            {
                nodes.push(id);
            }
        }
        Self { graph, references }
    }

    /// The facts of the document at `path`. Every path that is no graph
    /// document (a YAML file, an untitled buffer) has the same constant
    /// facts.
    pub fn of(&self, path: &Path) -> u64 {
        let Some(document) = self.graph.document_id(path) else {
            return 0;
        };
        let mut facts = XxHasher::new();
        for &id in self.references_of(document) {
            let Some(node) = self.graph.node(id) else { continue };
            match node.kind {
                NodeKind::Link => self.hash_link(id, &mut facts),
                NodeKind::WikiLink => self.hash_wiki_link(node, &mut facts),
                NodeKind::FileReference => self.hash_targets(id, EdgeKind::UsesFile, &mut facts),
                NodeKind::TransclusionTarget => self.hash_targets(id, EdgeKind::Transcludes, &mut facts),
                _ => {}
            }
        }
        self.hash_documents(self.graph.portability_twins(document), &mut facts);
        self.hash_inclusions(document, &mut facts);
        facts.finish()
    }

    fn references_of(&self, document: DocumentId) -> &[NodeId] {
        self.references.get(document.0 as usize).map_or(&[], Vec::as_slice)
    }

    fn hash_link(&self, id: NodeId, facts: &mut XxHasher) {
        "link".hash(facts);
        for edge in self.graph.outgoing(id, EdgeKind::References) {
            self.hash_target(&edge.target, facts);
            self.heading(&edge.target).is_some().hash(facts);
        }
    }

    fn hash_wiki_link(&self, node: &Node, facts: &mut XxHasher) {
        "wiki".hash(facts);
        let Some(link) = node.as_wiki_link() else { return };
        std::mem::discriminant(&link.resolution).hash(facts);
        match &link.resolution {
            WikiResolution::Resolved(target)
            | WikiResolution::HeadingMissing(target)
            | WikiResolution::EmptyHeading(Some(target)) => self.hash_node(*target, facts),
            WikiResolution::Ambiguous(candidates) => {
                candidates.len().hash(facts);
                for candidate in candidates {
                    self.hash_node(*candidate, facts);
                }
            }
            _ => {}
        }
        link.info.as_ref().map(std::mem::discriminant).hash(facts);
    }

    fn hash_targets(&self, id: NodeId, kind: EdgeKind, facts: &mut XxHasher) {
        (kind as u8).hash(facts);
        for edge in self.graph.outgoing(id, kind) {
            self.hash_target(&edge.target, facts);
        }
    }

    /// A file reads the same whether or not it is a graph document: reading
    /// one for its headings must not look like a change to its referrer.
    fn hash_target(&self, target: &EdgeTarget, facts: &mut XxHasher) {
        match target {
            EdgeTarget::Node(node) => self.hash_path_of(*node, facts),
            EdgeTarget::File(path) => Some(path.as_path()).hash(facts),
            EdgeTarget::Unresolved(_) => None::<&Path>.hash(facts),
        }
    }

    fn hash_node(&self, id: NodeId, facts: &mut XxHasher) {
        self.hash_path_of(id, facts);
        self.heading(&EdgeTarget::Node(id)).hash(facts);
    }

    fn hash_path_of(&self, id: NodeId, facts: &mut XxHasher) {
        self.graph.node(id).and_then(|node| self.path(node.document)).hash(facts);
    }

    fn heading(&self, target: &EdgeTarget) -> Option<&'g str> {
        let node = self.graph.node(target.node()?)?;
        node.as_heading().map(|heading| heading.slug.as_str())
    }

    fn path(&self, document: DocumentId) -> Option<&'g Path> {
        self.graph.document(document).map(|record| record.path.as_path())
    }

    fn hash_documents(&self, documents: &[DocumentId], facts: &mut XxHasher) {
        documents.len().hash(facts);
        for &document in documents {
            self.path(document).hash(facts);
        }
    }

    /// Every document `start` includes, directly or through another, with
    /// its content, and the cycle that leads back to `start`.
    fn hash_inclusions(&self, start: DocumentId, facts: &mut XxHasher) {
        let mut visited = HashSet::from([start]);
        let mut frontier = vec![start];
        while let Some(document) = frontier.pop() {
            for &id in self.references_of(document) {
                for edge in self.graph.outgoing(id, EdgeKind::Transcludes) {
                    let Some(target) = edge.target.node().and_then(|node| self.graph.node(node)) else {
                        continue;
                    };
                    if visited.insert(target.document) {
                        frontier.push(target.document);
                        if let Some(record) = self.graph.document(target.document) {
                            (record.path, record.content_hash).hash(facts);
                        }
                    }
                }
            }
        }
        if visited.len() > 1 {
            let cycle = self.graph.transclusion_cycle(start).unwrap_or_default();
            self.hash_documents(&cycle, facts);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::test_support::{abs, workspace_contexts};
    use crate::graph::index_document;
    use std::collections::BTreeMap;

    fn graph(documents: &[(&str, &str)]) -> WorkspaceGraph {
        let indices: BTreeMap<_, _> = documents
            .iter()
            .map(|(path, source)| (abs(path), index_document(&abs(path), source)))
            .collect();
        WorkspaceGraph::build(&indices, 1, &workspace_contexts())
    }

    fn facts(documents: &[(&str, &str)], path: &str) -> u64 {
        GraphFacts::new(&graph(documents)).of(&abs(path))
    }

    #[test]
    fn a_heading_broken_and_restored_changes_its_referrers_facts_and_back() {
        let linked = |target: &str| facts(&[("/w/a.md", "[b](b.md#title)\n"), ("/w/b.md", target)], "/w/a.md");
        let wiki = |target: &str| facts(&[("/w/a.md", "[[b#Title]]\n"), ("/w/b.md", target)], "/w/a.md");
        for facts_with in [&linked as &dyn Fn(&str) -> u64, &wiki] {
            let intact = facts_with("# Title\n");
            assert_ne!(intact, facts_with("# Renamed\n"));
            assert_eq!(intact, facts_with("Intro.\n\n# Title\n\nMore text.\n"));
        }
    }

    #[test]
    fn a_second_wiki_candidate_changes_facts() {
        let one = [("/w/a.md", "[[note]]\n"), ("/w/x/note.md", "# N\n")];
        let two = [one[0], one[1], ("/w/y/note.md", "# N\n")];
        let three = [one[0], one[1], two[2], ("/w/z/note.md", "# N\n")];
        assert_ne!(facts(&one, "/w/a.md"), facts(&two, "/w/a.md"));
        assert_ne!(facts(&two, "/w/a.md"), facts(&three, "/w/a.md"));
    }

    #[test]
    fn retargeting_a_reference_changes_facts() {
        let others = [("/w/b.md", "# T\n"), ("/w/c.md", "# T\n")];
        for [first, second] in [
            ["[x](b.md)\n", "[x](c.md)\n"],
            ["[[b]]\n", "[[c]]\n"],
            ["::file ./b.md\n", "::file ./c.md\n"],
            ["![x](b.md)\n", "![x](c.md)\n"],
        ] {
            let with = |source| facts(&[("/w/a.md", source), others[0], others[1]], "/w/a.md");
            assert_ne!(with(first), with(second), "{first:?} and {second:?}");
        }
    }

    #[test]
    fn a_transitively_included_documents_content_changes_facts() {
        let with = |leaf| facts(&[("/w/a.md", "::file ./b.md\n"), ("/w/b.md", "::file ./c.md\n"), ("/w/c.md", leaf)], "/w/a.md");
        assert_ne!(with("one\n"), with("two\n"));
    }

    #[test]
    fn a_cycle_appearing_and_clearing_changes_every_members_facts_and_back() {
        let with = |leaf| {
            let graph = graph(&[("/w/a.md", "::file ./b.md\n"), ("/w/b.md", "::file ./c.md\n"), ("/w/c.md", leaf)]);
            let facts = GraphFacts::new(&graph);
            ["/w/a.md", "/w/b.md", "/w/c.md"].map(|path| facts.of(&abs(path)))
        };
        let (open, closed) = (with("done\n"), with("::file ./a.md\n"));
        for (before, after) in open.iter().zip(&closed) {
            assert_ne!(before, after);
        }
        assert_eq!(open, with("done\n"));
    }

    #[test]
    fn a_cycle_that_never_returns_to_the_document_ends_the_walk() {
        let documents = [("/w/a.md", "::file ./b.md\n"), ("/w/b.md", "::file ./c.md\n"), ("/w/c.md", "::file ./b.md\n")];
        assert_ne!(facts(&documents, "/w/a.md"), 0);
    }

    #[test]
    fn an_edit_leaves_unrelated_documents_facts_alone() {
        let with = |sibling| {
            let graph = graph(&[
                ("/w/a.md", "::file ./b.md\n"),
                ("/w/b.md", "shared\n"),
                ("/w/sibling.md", sibling),
                ("/w/other.md", "[a](a.md)\n"),
            ]);
            let facts = GraphFacts::new(&graph);
            ["/w/a.md", "/w/b.md", "/w/other.md"].map(|path| facts.of(&abs(path)))
        };
        assert_eq!(with("::file ./b.md\n"), with("# New\n\n# Headings\n\n[b](b.md)\n"));
    }

    #[test]
    fn a_documents_position_in_the_snapshot_is_not_a_fact() {
        let documents = [("/w/m.md", "[n](n.md#t)\n\n[[n]]\n\n::file ./n.md\n"), ("/w/n.md", "# T\n")];
        let shifted = [documents[0], documents[1], ("/w/0.md", "# Earlier\n")];
        assert_eq!(facts(&documents, "/w/m.md"), facts(&documents, "/w/m.md"));
        assert_eq!(facts(&documents, "/w/m.md"), facts(&shifted, "/w/m.md"));
    }

    #[test]
    fn a_portability_twin_changes_facts() {
        let alone = [("/w/a/Note.md", "# N\n")];
        let twins = [alone[0], ("/w/a/note.md", "# N\n")];
        assert_ne!(facts(&alone, "/w/a/Note.md"), facts(&twins, "/w/a/Note.md"));
    }

    #[test]
    fn a_path_outside_the_graph_has_constant_facts() {
        let documents = [("/w/a.md", "# A\n")];
        assert_eq!(facts(&documents, "/w/config.yaml"), facts(&[], "/w/config.yaml"));
    }
}
