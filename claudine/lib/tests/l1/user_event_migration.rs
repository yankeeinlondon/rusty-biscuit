//! F2/L1: Claudine's complete published inventory joins the shared migration table.

#[test]
fn published_claudine_codes_have_exact_replacements_or_routine_contracts() {
    for spec in claudine::diagnostics::CODES {
        assert!(darkmatter::user_events::migration::replacement(spec.code).is_some(), "unmapped Claudine code: {}", spec.code);
    }
}
