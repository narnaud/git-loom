use super::*;

#[test]
fn names_round_trip_and_nothing_else_parses() {
    for layout in [PaneLayout::SideBySide, PaneLayout::Stacked] {
        assert_eq!(PaneLayout::parse(layout.as_str()), Some(layout));
    }
    for bad in ["", "Stacked", "vertical", "side_by_side", " stacked"] {
        assert_eq!(PaneLayout::parse(bad), None, "{bad:?}");
    }
}

#[test]
fn flipping_twice_gives_the_layout_back() {
    assert_eq!(PaneLayout::SideBySide.flipped(), PaneLayout::Stacked);
    assert_eq!(PaneLayout::Stacked.flipped(), PaneLayout::SideBySide);
}

#[test]
fn clap_names_match_the_config_names() {
    for layout in [PaneLayout::SideBySide, PaneLayout::Stacked] {
        let value = layout.to_possible_value().unwrap();
        assert_eq!(value.get_name(), layout.as_str());
    }
}

#[test]
fn gui_arguments_give_the_layout_flag_and_ignore_the_rest() {
    let layout = |args: &[&str]| parse_gui_args(args);
    assert_eq!(layout(&[]), Ok(None));
    assert_eq!(layout(&["other", "--x=1"]), Ok(None));
    assert_eq!(
        layout(&["--layout", "stacked"]),
        Ok(Some(PaneLayout::Stacked))
    );
    assert_eq!(
        layout(&["a", "--layout=side-by-side", "b"]),
        Ok(Some(PaneLayout::SideBySide))
    );
}

#[test]
fn gui_arguments_refuse_a_missing_invalid_or_repeated_layout() {
    let layout = |args: &[&str]| parse_gui_args(args);
    for bad in [
        &["--layout"][..],
        &["--layout", "bad"],
        &["--layout=bad"],
        &["--layout="],
        &["--layout", "--other"],
        &["--layout", "Stacked"],
        &["--layout", "stacked", "--layout", "stacked"],
        &["--layout=stacked", "--layout", "side-by-side"],
    ] {
        assert!(layout(bad).is_err(), "{bad:?}");
    }
}
