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
        // The file and property that wrote the events, as a refused call
        // there is named; `None` for the root and a computed row.
        let written_at = owner.as_ref().and_then(|owner| owner.authored.file_address())
            .map(|(path, pointer)| (path.unwrap_or(origin).to_path_buf(), super::source_resolution::pointer_property(pointer)));
        if let Some(owner) = owner {
            self.check_container_calls(&owner, origin)?;
        }
        for signal in LifecycleSignal::ALL {
            let placement = Placement {
                position: if signal == LifecycleSignal::Start { placement.position } else { TaskPosition::Later },
                ..placement
            };
            let mut result = Ok(());
            let event = crate::composition::lifecycle::claudine_registry().name_of(signal).unwrap_or_default();
            crate::composition::lifecycle_actions::for_each_action_mut(lifecycle.stack_mut(signal), &mut |action| {
                if result.is_err() { return; }
                let property = action.path.to_string();
                let scope = SiteScope { origin, label, property, state, placement, guard: None };
                result = (|| {
                    if let (LifecycleActionKind::Shell(shell), Some(call)) = (&mut action.kind, action.call.as_deref()) {
                        return self.prepare_shell_call(call, shell, &scope, event)
                            .map_err(|error| match (error, &written_at) {
                                (CompositionError::LifecycleCall(mut failure), Some((file, owner))) => {
                                    failure.source_path = file.clone();
                                    failure.property = property_child(owner, &failure.property);
                                    CompositionError::LifecycleCall(failure)
                                }
                                (error, _) => error,
                            });
                    }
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

    /// A container's `shell` call, resolved once, at approval, by the shared
    /// call resolver and recorded as bytes only an exact approval admits.
    /// A read of a value the container's commands cannot know when they are
    /// approved (`seq.index`, a task's late root) refuses it.
    fn prepare_shell_call(
        &mut self, call: &darkmatter::lifecycle::actions::LifecycleCall,
        shell: &mut crate::composition::lifecycle::actions::ShellAction, scope: &SiteScope<'_>, event: &str,
    ) -> Result<(), CompositionError> {
        let source_context = self.source_context_for(scope.origin);
        let files = source_context.as_ref().map(SourceContext::file_resolution_context).unwrap_or(&self.file_resolution_context).clone();
        let resolution = crate::composition::document_expression_resolution_context(scope.origin, Some(&self.context), &files, None)?
            .with_file_values(scope.state.data().bindings());
        let roots = sequence_deferred_roots();
        let bindings = crate::composition::preflight::ClaudineShellAuditBindings {
            enclosing_loop: crate::composition::lifecycle::bindings::EnclosingLoop::Outside,
        };
        let calls = darkmatter::lifecycle::preflight::ShellCallScope {
            source_path: scope.origin, event, bindings: &bindings, state: scope.state, resolution_ctx: &resolution,
            deferred_roots: Some(&roots),
        };
        let bytes = darkmatter::lifecycle::preflight::resolve_shell_call(&calls, None, call, &scope.property)?;
        self.graph.push_shell_command(DiscoveredCommand {
            command: bytes.clone(), source_file: scope.origin.to_path_buf(), origin: scope.label.to_string(),
            property: self.checking().then(|| scope.property.clone()), exact_call: true,
        });
        darkmatter::lifecycle::preflight::stamp_shell_call(shell, bytes);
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
