use super::*;

#[test]
fn a_date_offset_parses_in_both_directions_and_refuses_other_shapes() {
    assert_eq!(parse_utc_offset("+0530"), Some(19_800));
    assert_eq!(parse_utc_offset("-0700"), Some(-25_200));
    for bad in ["", "0700", "+xx00", "+07", "+07xx"] {
        assert_eq!(parse_utc_offset(bad), None, "{bad:?}");
    }
}

#[test]
fn the_machine_offset_is_within_a_day() {
    assert!(local_utc_offset_secs().abs() < 86_400);
}
