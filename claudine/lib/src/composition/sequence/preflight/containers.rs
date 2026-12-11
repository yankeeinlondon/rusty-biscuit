//! Container lifecycle discovery shares the task command approval policy.

use super::*;
use crate::composition::lifecycle::{LifecycleConfig, LifecycleSignal};
use crate::composition::lifecycle::actions::LifecycleActionKind;
use crate::composition::lifecycle::shell_template::LifecycleShellTemplate;
use darkmatter::lifecycle::{AuthoredSegment, LifecycleCallSite};
use darkmatter::markdown::compose::expression::Expr;

/// The mapping a container's events are written in.
pub(super) struct ContainerOwner<'a> {
    pub(super) values: &'a Map<String, Value>,
    /// The mapping's place in the file that wrote it.
    pub(super) authored: &'a AuthoredTask,
}

impl Loader<'_> {
    /// Check and prepare a container's events. `owner` is `None` for the
    /// root, whose document preparation already checked its calls.
    pub(super) fn prepare_container_events(
        &mut self, lifecycle: &mut LifecycleConfig, owner: Option<ContainerOwner<'_>>, origin: &Path, label: &str,
        state: &EffectiveState, placement: Placement,
    ) -> Result<(), CompositionError> {
        if let Some(owner) = owner {
            self.check_container_calls(&owner, origin)?;
        }
        for signal in LifecycleSignal::ALL {
            let placement = Placement {
                position: if signal == LifecycleSignal::Start { placement.position } else { TaskPosition::Later },
                ..placement
            };
            let mut result = Ok(());
            crate::composition::lifecycle_actions::for_each_action_mut(lifecycle.stack_mut(signal), &mut |action| {
                if result.is_err() { return; }
                let property = action.path.to_string();
                let scope = SiteScope { origin, label, property, state, placement, guard: None };
                result = (|| {
                    match &mut action.kind {
                        LifecycleActionKind::Shell(shell) => {
                            if let Expr::StringLiteral(raw) = &shell.command {
                                let command_start = self.graph.shell_commands.len();
                                let prepared = self.prepare_site(raw, ShellSiteKind::Command, TaskStage::Primary, &scope.property, &scope)?;
                                shell.authored_command = Some(raw.clone());
                                shell.template = prepared.site.template.map(|template| LifecycleShellTemplate::new(
                                    template, prepared.bytes.as_ref().map(|_| self.graph.shell_commands[command_start..].iter().map(|command| command.command.clone()).collect()),
                                ));
                                if let Some(bytes) = prepared.bytes { shell.command = Expr::StringLiteral(bytes); }
                                shell.pre_resolved = true;
                            } else {
                                return Err(CompositionError::SequenceShellResolution {
                                    command: shell.command.to_string(), task: label.into(),
                                    approval_closed: false, message: "container shell commands must be authored strings".into(), source: None,
                                    site: Box::new(scope.error_site()),
                                });
                            }
                        }
                        LifecycleActionKind::RuntimeSet(set) => {
                            for (key, shell) in set.shell_values_mut() {
                                let command_start = self.graph.shell_commands.len();
                                let prepared = self.prepare_site(&shell.authored, ShellSiteKind::SetValue { key: key.clone() },
                                    TaskStage::Primary, &format!("{}.{}", scope.property, key), &scope)?;
                                shell.template = prepared.site.template.map(|template| LifecycleShellTemplate::new(
                                    template, prepared.bytes.as_ref().map(|_| self.graph.shell_commands[command_start..].iter().map(|command| command.command.clone()).collect()),
                                ));
                                shell.resolved = prepared.set_value.or_else(|| darkmatter::markdown::compose::ResolvedShellValue::template_only(
                                    key, &shell.authored, "container template", state.context(),
                                ));
                            }
                        }
                        _ => {}
                    }
                    Ok(())
                })();
            });
            result?;
        }
        self.graph.container_lifecycles.push(lifecycle.clone());
        Ok(())
    }

    /// The call check a document's own events get, over a container's: a
    /// call its guards prove wrong refuses the graph before anything runs.
    fn check_container_calls(&mut self, owner: &ContainerOwner<'_>, origin: &Path) -> Result<(), CompositionError> {
        let events: Map<String, Value> = super::super::grammar::CONTAINER_EVENT_KEYS.iter().copied().chain(["loop"])
            .filter_map(|key| Some((key.to_string(), owner.values.get(key)?.clone())))
            .collect();
        if events.is_empty() {
            return Ok(());
        }
        let schema = self.owner_schema();
        let place = owner.authored.file_address();
        let (path, pointer) = match &place {
            Some((path, pointer)) => (path.unwrap_or(origin), *pointer),
            None => (origin, ""),
        };
        let segments: Vec<AuthoredSegment> = pointer.split('/').skip(1).map(|token| {
            token.parse().map_or_else(|_| AuthoredSegment::Key(token.replace("~1", "/").replace("~0", "~")), AuthoredSegment::Index)
        }).collect();
        let site = LifecycleCallSite {
            source_path: path,
            // A computed row's values are written in no file.
            authored: place.is_some().then(|| self.graph.captured_text(path)).flatten(),
            owner: &segments,
        };
        let warnings = crate::composition::lifecycle::reject_incompatible_container_calls(&Value::Object(events), site, schema.as_deref())?;
        // A real run reports these from its advisory check of the same tree.
        if let Some(check) = self.check.as_mut() {
            check.note_container_warnings(path, pointer, warnings);
        }
        Ok(())
    }
}
