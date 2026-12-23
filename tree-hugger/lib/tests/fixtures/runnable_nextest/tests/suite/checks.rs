use rstest::rstest;

#[test]
fn ordinary() {}

#[test]
#[ignore]
fn ignored() {}

#[rstest]
fn single() {}

#[rstest]
#[case(1)]
#[case(2)]
fn parses(#[case] value: u32) {
    assert!(value > 0);
}

#[rstest]
#[case(3)]
fn parses_more(#[case] value: u32) {
    assert!(value > 0);
}
