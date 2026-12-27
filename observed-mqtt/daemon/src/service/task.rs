//! Windows: what the task looks like. `scheduler` talks to Windows.

use std::fmt::Write as _;

use roxmltree::{Document, Node};

use super::Definition;

/// The task's XML for `definition`, for the user with this SID.
pub fn render(definition: &Definition, user: &str) -> Option<String> {
    let marker = serde_json::to_string(definition).ok()?;
    Some(format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>MQTT history collector (mqttd). Written by `mqttd service install`.</Description>
    <Documentation>{marker}</Documentation>
  </RegistrationInfo>
  <Triggers>
    <LogonTrigger>
      <Enabled>true</Enabled>
      <UserId>{user}</UserId>
    </LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <UserId>{user}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>LeastPrivilege</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>true</AllowHardTerminate>
    <StartWhenAvailable>false</StartWhenAvailable>
    <RunOnlyIfNetworkAvailable>false</RunOnlyIfNetworkAvailable>
    <IdleSettings>
      <StopOnIdleEnd>false</StopOnIdleEnd>
      <RestartOnIdle>false</RestartOnIdle>
    </IdleSettings>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <Enabled>true</Enabled>
    <Hidden>true</Hidden>
    <RunOnlyIfIdle>false</RunOnlyIfIdle>
    <WakeToRun>false</WakeToRun>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>7</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{program}</Command>
      <Arguments>{arguments}</Arguments>
      <WorkingDirectory>{directory}</WorkingDirectory>
    </Exec>
  </Actions>
</Task>
"#,
        marker = escaped(&marker),
        user = escaped(user),
        program = escaped(definition.program.to_str()?),
        arguments = escaped(&command_line(&definition.arguments("warn"))),
        directory = escaped(definition.directory().to_str()?),
    ))
}

/// The definition in a task that does what [`render`] makes of it, as this
/// user and without more rights.
///
/// Windows adds to the XML of a registered task and leaves out what is the
/// default. It may also write the user's name in place of the SID. So only what
/// decides which program runs, and with which rights, is compared.
pub fn recognize(xml: &str, user: &str) -> Option<Definition> {
    let document = Document::parse(xml).ok()?;
    let task = document.root_element();
    let definition: Definition = serde_json::from_str(text(task, &["RegistrationInfo", "Documentation"])?).ok()?;
    let actions = child(task, "Actions")?;
    let is_same = definition.is_expressible()
        && actions.children().filter(Node::is_element).count() == 1
        && text(actions, &["Exec", "Command"]) == definition.program.to_str()
        && text(actions, &["Exec", "Arguments"]) == Some(&command_line(&definition.arguments("warn")))
        && text(actions, &["Exec", "WorkingDirectory"]) == definition.directory().to_str();
    let principal = child(child(task, "Principals")?, "Principal")?;
    let runs_as = text(principal, &["UserId"]).unwrap_or(user);
    let is_other_user = runs_as.starts_with("S-1-") && runs_as != user;
    let is_limited = matches!(text(principal, &["RunLevel"]), None | Some("LeastPrivilege"))
        && matches!(text(principal, &["LogonType"]), None | Some("InteractiveToken"));
    (is_same && is_limited && !is_other_user).then_some(definition)
}

fn child<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    node.children().find(|child| child.is_element() && child.tag_name().name() == name)
}

fn text<'a>(node: Node<'a, '_>, path: &[&str]) -> Option<&'a str> {
    path.iter().try_fold(node, |node, name| child(node, name))?.text()
}

fn escaped(text: &str) -> String {
    let text = text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    text.replace('"', "&quot;").replace('\'', "&apos;")
}

/// One string that a Windows program takes apart into `arguments` again.
fn command_line(arguments: &[String]) -> String {
    let mut line = String::new();
    for argument in arguments {
        if !line.is_empty() {
            line.push(' ');
        }
        line.push('"');
        let mut backslashes = 0;
        for character in argument.chars() {
            match character {
                '\\' => backslashes += 1,
                '"' => {
                    // Backslashes count double only before a quote.
                    let _ = write!(line, "{}", "\\".repeat(backslashes + 1));
                    backslashes = 0;
                }
                _ => backslashes = 0,
            }
            line.push(character);
        }
        line.push_str(&"\\".repeat(backslashes));
        line.push('"');
    }
    line
}
