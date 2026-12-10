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
