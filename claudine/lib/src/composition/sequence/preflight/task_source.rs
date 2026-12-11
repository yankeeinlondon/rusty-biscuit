//! A task's authored order and reread address travel through the graph.
//! Data-file and computed rows keep the sequence consumer's resolution scope.

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use darkmatter::markdown::MappingOrders;
use serde_json::{Map, Value};

use crate::composition::CompositionError;
use crate::composition::authored_order::AuthoredOrder;
use crate::composition::sequence::{SequenceSource, SourceOperator};

/// Authored mapping order and reread address of a task in the preflight graph.
#[derive(Debug, Clone, Default)]
pub struct AuthoredTask {
    order: AuthoredOrder,
    row: Option<RowAddress>,
}

#[derive(Debug, Clone)]
struct RowAddress {
    source: Arc<RowSource>,
    pointer: String,
}

#[derive(Debug)]
enum RowSource {
    Selected(SelectedRow),
    Computed(Value),
}

#[derive(Debug)]
struct SelectedRow {
    path: PathBuf,
    ordinal: usize,
    pointer_len: usize,
    property: String,
    field_map: Option<SourceOperator>,
}

impl From<AuthoredOrder> for AuthoredTask {
    fn from(order: AuthoredOrder) -> Self {
        Self { order, row: None }
    }
}

impl AuthoredTask {
    pub(crate) fn order(&self) -> &AuthoredOrder {
        &self.order
    }

    pub(super) fn pointer(&self) -> &str {
        self.order.pointer()
    }

    /// The file (when it is not the enclosing document) and the pointer the
    /// values are written at; `None` for a computed row, which no file holds.
    pub(super) fn file_address(&self) -> Option<(Option<&Path>, &str)> {
        match &self.row {
            None => Some((None, self.pointer())),
            Some(row) => row.selected().map(|selected| (Some(selected.path.as_path()), row.pointer.as_str())),
        }
    }

    pub(crate) fn child(&self, segment: &str) -> Self {
        let row = self.row.as_ref().map(|row| {
            let authored = match row.selected_at_root().and_then(|selected| selected.field_map.as_ref()) {
                Some(SourceOperator::Map { from, to }) if segment == to => from,
                _ => segment,
            };
            RowAddress {
                source: Arc::clone(&row.source),
                pointer: MappingOrders::child_pointer(&row.pointer, authored),
            }
        });
        Self { order: self.order.child(segment), row }
    }

    pub(super) fn at(&self, index: usize) -> Self {
        self.child(&index.to_string())
    }

    pub(super) fn sequence_row(&self, source: &SequenceSource, ordinal: usize, raw: &Value) -> Self {
        let mut child = self.at(ordinal);
        match source {
            SequenceSource::DataFile { path, list, operator } => {
                let pointer = if list.is_empty() {
                    String::new()
                } else {
                    list.split('.').fold(String::new(), |pointer, key| MappingOrders::child_pointer(&pointer, key))
                };
                // Naming operators only supply the row's already-frozen name.
                let field_map = operator.as_ref().filter(|op| matches!(op, SourceOperator::Map { .. })).cloned();
                let pointer = MappingOrders::child_pointer(&pointer, &ordinal.to_string());
                child.row = Some(RowAddress {
                    source: Arc::new(RowSource::Selected(SelectedRow {
                        path: path.clone(), ordinal, pointer_len: pointer.len(), property: format!("{list}[{ordinal}]"), field_map,
                    })),
                    pointer,
                });
            }
            SequenceSource::Expression => {
                // An expression can supply tasks without a file address.
                // Its typed row already belongs to the approved plan.
                child.row = Some(RowAddress { source: Arc::new(RowSource::Computed(raw.clone())), pointer: String::new() });
            }
            _ => {}
        }
        child
    }

    pub(super) fn selected_path(&self) -> Option<&Path> {
        self.row.as_ref()?.selected().map(|selected| selected.path.as_path())
    }

    pub(super) fn selected_location(&self) -> Option<(&Path, String)> {
        let row = self.row.as_ref()?;
        let selected = row.selected()?;
        let suffix = super::source_resolution::pointer_property(&row.pointer[selected.pointer_len..]);
        let property = if suffix.is_empty() {
            selected.property.clone()
        } else {
            super::property_child(&selected.property, &suffix)
        };
        Some((&selected.path, property))
    }

    /// The task's raw values at the reread boundary. A mapping operator
    /// applies at the row root. Descendant addresses already use the source
    /// field that supplied their values.
    pub(super) fn object<'a>(&'a self, document: &'a Value) -> Result<Option<Cow<'a, Map<String, Value>>>, CompositionError> {
        let (document, pointer) = match &self.row {
            None => (document, self.order.pointer()),
            Some(row) => match row.source.as_ref() {
                RowSource::Selected(_) => (document, row.pointer.as_str()),
                RowSource::Computed(value) => (value, row.pointer.as_str()),
            },
        };
        let Some(raw) = document.pointer(pointer).and_then(Value::as_object) else { return Ok(None) };
        let Some(selected) = self.row.as_ref().and_then(RowAddress::selected_at_root) else {
            return Ok(Some(Cow::Borrowed(raw)));
        };
        let Some(operator @ SourceOperator::Map { from, to }) = selected.field_map.as_ref() else {
            return Ok(Some(Cow::Borrowed(raw)));
        };
        let mut projected = raw.clone();
        if !darkmatter::markdown::lists::reference::project_field(&mut projected, from, to, true) {
            return Err(super::super::data::missing_operator_field(from, operator, selected.ordinal)
                .locate_sequence(&selected.path, &selected.property, None));
        }
        Ok(Some(Cow::Owned(projected)))
    }
}

impl RowAddress {
    fn selected(&self) -> Option<&SelectedRow> {
        match self.source.as_ref() {
            RowSource::Selected(selected) => Some(selected),
            RowSource::Computed(_) => None,
        }
    }

    fn selected_at_root(&self) -> Option<&SelectedRow> {
        self.selected().filter(|selected| self.pointer.len() == selected.pointer_len)
    }
}
