use super::super::*;

fn profile(provider: Provider) -> &'static dyn WrapperProfile {
    profile_for_provider(provider).unwrap()
}

#[test]
fn codex_sandbox_injects_the_flag_with_its_required_mode() {
    let p = profile(Provider::Codex);
    let mut args = vec!["exec".to_string(), "--json".to_string()];

    assert_eq!(p.apply_sandbox(&mut args), None);

    assert_eq!(args, vec!["exec", "--json", "--sandbox", "workspace-write"]);
}

#[test]
fn codex_sandbox_keeps_a_caller_chosen_mode() {
    let p = profile(Provider::Codex);
    let mut args = vec![
        "exec".to_string(),
        "--sandbox".to_string(),
        "read-only".to_string(),
    ];

    assert_eq!(p.apply_sandbox(&mut args), None);

    assert_eq!(args, vec!["exec", "--sandbox", "read-only"]);
}
