use ezmi2d_core::{read, EncodingSource, ScanOptions, SemanticEntity, TextEncoding};

const GEOMETRY_MI: &[u8] = include_bytes!("../../../tests/data/geometry.mi");
const PHASE5_MI: &[u8] = include_bytes!("../../../tests/data/phase5.mi");
const UNKNOWN_RECORD: &[u8] = b"MYSTERY\n13\nopaque\n|~";
const SHIFT_JIS_TEXT_RECORD: &[u8] = b"TEX\n13\n3\n0\n1\n1\n2\n4\n1\n0\n25\n0\n1\n12\n0\n0\n1\n0\n0\nhp_i3098_v\n0\n0\n3.5\n3.5\n0\n1.5\n0\n1\n\x93\xfa\x96\x7b\x8c\xea\n0\n|~";

#[test]
fn decodes_the_verified_legacy_geometry_subset() {
    let document = read(GEOMETRY_MI, ScanOptions::default()).unwrap();

    let global = document.global.as_ref().unwrap();
    assert_eq!(global.version.as_deref(), Some("2.10"));
    assert_eq!(global.unit.as_deref(), Some("mm"));
    assert_eq!(global.extents.as_ref().unwrap().min.x, 0.0);
    assert_eq!(global.extents.as_ref().unwrap().max.y, 10.0);
    assert_eq!(document.toc_last_entity, Some(13));

    assert_eq!(document.parts.len(), 1);
    assert_eq!(document.top_part_index, Some(0));
    assert_eq!(document.parts[0].name.text.as_deref(), Some("Top"));
    assert_eq!(document.parts[0].point_ids, vec![4, 5, 6, 7, 8, 9]);
    assert_eq!(document.parts[0].graphic_entity_ids, vec![10, 11, 12]);
    assert_eq!(document.parts[0].unsupported_entity_ids, vec![13]);

    let SemanticEntity::Line(line) = document.entity(10).unwrap() else {
        panic!("entity 10 is not a line")
    };
    assert_eq!(line.start.as_ref().unwrap().x, 0.0);
    assert_eq!(line.end.as_ref().unwrap().x, 10.0);
    assert_eq!(line.graphic.property_id, Some(2));

    let SemanticEntity::Arc(arc) = document.entity(11).unwrap() else {
        panic!("entity 11 is not an arc")
    };
    assert_eq!(arc.radius(), Some(5.0));
    assert_eq!(arc.start_angle(), Some(0.0));
    assert_eq!(arc.end_angle(), Some(std::f64::consts::FRAC_PI_2));
    assert_eq!(arc.ccw(), Some(true));
    assert!(arc.graphic.is_some());

    let SemanticEntity::Circle(circle) = document.entity(12).unwrap() else {
        panic!("entity 12 is not a circle")
    };
    assert_eq!(circle.radius(), Some(3.0));

    assert_eq!(
        document
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.code)
            .collect::<Vec<_>>(),
        vec!["MI_UNSUPPORTED_ENTITY"]
    );
}

#[test]
fn normalizes_angles_to_one_positive_turn() {
    let center = ezmi2d_core::Point2::new(0.0, 0.0);
    let below = ezmi2d_core::Point2::new(1.0, -1.0);

    let angle = center.angle_to(&below);
    assert!(angle > std::f64::consts::PI);
    assert!(angle < std::f64::consts::TAU);
}

#[test]
fn decodes_declared_shift_jis_tex_as_a_typed_entity() {
    let mut data = b"#~1\nENCODING:SJIS\n".to_vec();
    data.extend(replace_once(
        GEOMETRY_MI,
        UNKNOWN_RECORD,
        SHIFT_JIS_TEXT_RECORD,
    ));

    let document = read(&data, ScanOptions::default()).unwrap();
    assert_eq!(document.encoding.encoding, Some(TextEncoding::ShiftJis));
    assert_eq!(document.encoding.source, EncodingSource::Declared);
    assert_eq!(document.encoding.declared_name.as_deref(), Some("SJIS"));
    assert_eq!(document.parts[0].graphic_entity_ids, vec![10, 11, 12, 13]);
    assert!(document.parts[0].unsupported_entity_ids.is_empty());

    let SemanticEntity::Text(text) = document.entity(13).unwrap() else {
        panic!("entity 13 is not text")
    };
    assert_eq!(text.content.text.as_deref(), Some("日本語"));
    assert_eq!(text.content.bytes, b"\x93\xfa\x96\x7b\x8c\xea");
    assert_eq!(text.content.encoding, Some(TextEncoding::ShiftJis));
    assert_eq!(text.font_name.text.as_deref(), Some("hp_i3098_v"));
    assert_eq!(text.origin().x, 25.0);
    assert_eq!(text.origin().y, 12.0);
    assert_eq!(text.height(), 3.5);
    assert!(document.diagnostics.is_empty());
}

#[test]
fn decodes_phase5_curves_annotations_and_part_structure() {
    let document = read(PHASE5_MI, ScanOptions::default()).unwrap();

    let SemanticEntity::Fillet(fillet) = document.entity(20).unwrap() else {
        panic!("entity 20 is not a fillet")
    };
    assert_eq!(fillet.radius(), Some(1.0));

    let SemanticEntity::BSpline(spline) = document.entity(21).unwrap() else {
        panic!("entity 21 is not a B-spline")
    };
    assert_eq!(spline.order, 4);
    assert_eq!(spline.degree(), 3);
    assert_eq!(spline.parameter_domain(), Some((0.0, 1.0)));
    assert_eq!(spline.closed, None);
    assert_eq!(spline.periodic, None);
    assert_eq!(spline.rational, None);
    assert_eq!(spline.weights, None);
    assert_eq!(
        spline.evaluate(0.5),
        Some(ezmi2d_core::Point2::new(0.5, 0.75))
    );
    assert_eq!(spline.samples.len(), 2);

    assert!(matches!(
        document.entity(30),
        Some(SemanticEntity::DimensionTolerance(_))
    ));
    let SemanticEntity::Dimension(dimension) = document.entity(31).unwrap() else {
        panic!("entity 31 is not a dimension")
    };
    assert_eq!(dimension.reference_geometry_ids, vec![20, 20]);
    assert_eq!(dimension.reference_point_ids, vec![10, 11]);
    assert_eq!(dimension.measurement, std::f64::consts::FRAC_PI_2);
    assert_eq!(dimension.formatted_text.text.as_deref(), Some("90"));
    // The drawn form after the formatted text, with the text position (0.5, 0.5) added.
    let graphics = dimension.graphics.as_ref().expect("dimension graphics");
    let near = |point: &ezmi2d_core::Point2, x: f64, y: f64| {
        (point.x - x).abs() < 1e-12 && (point.y - y).abs() < 1e-12
    };
    assert!(near(&graphics.text_origin, 0.3, 0.4));
    let tolerance = graphics.tolerance.as_ref().expect("tolerance placement");
    assert_eq!((tolerance.layout_value, tolerance.tolerance_id), (2, 30));
    assert!(near(&tolerance.upper_origin, 0.55, 0.52));
    assert!(near(&tolerance.lower_origin, 0.55, 0.34));
    assert_eq!(
        graphics
            .arrows
            .iter()
            .map(|arrow| (arrow.display_value, arrow.style_id))
            .collect::<Vec<_>>(),
        vec![(1, 18), (0, 18)]
    );
    assert!(near(&graphics.arrows[0].tip, 1.0, 0.0));
    assert_eq!(graphics.arrows[0].angle, std::f64::consts::FRAC_PI_2);
    assert_eq!(graphics.line_style_id, 19);
    assert_eq!(
        (
            graphics.lines.len(),
            graphics.extension_lines.len(),
            graphics.arcs.len()
        ),
        (0, 4, 2)
    );
    assert!(near(&graphics.arcs[1].end, 0.0, 1.0));
    assert!(near(&graphics.arcs[1].center, 0.0, 0.0));
    assert_eq!(
        graphics
            .text_parts
            .iter()
            .map(|part| (part.slot, part.text.text.as_deref(), part.text_attribute_id))
            .collect::<Vec<_>>(),
        vec![(1, Some("ca."), 9), (4, Some("(TYP)"), 17)]
    );
    let SemanticEntity::Leader(leader) = document.entity(32).unwrap() else {
        panic!("entity 32 is not a leader")
    };
    assert_eq!(leader.points.len(), 2);
    assert_eq!(
        leader.points[1].location,
        ezmi2d_core::Point2::new(1.0, 0.0)
    );
    let SemanticEntity::Hatch(hatch) = document.entity(33).unwrap() else {
        panic!("entity 33 is not a hatch")
    };
    assert_eq!(hatch.boundary_loop_ids, vec![35]);
    assert_eq!(hatch.spacing, 1.0);
    let SemanticEntity::Symbol(symbol) = document.entity(34).unwrap() else {
        panic!("entity 34 is not a symbol")
    };
    assert_eq!(symbol.component_ids, vec![20, 21, 20]);
    let SemanticEntity::Contour(contour) = document.entity(35).unwrap() else {
        panic!("entity 35 is not a contour")
    };
    assert!(contour.closed);
    assert_eq!(contour.component_ids, vec![20]);
    let SemanticEntity::HatchAssociation(association) = document.entity(36).unwrap() else {
        panic!("entity 36 is not a hatch association")
    };
    assert_eq!((association.hatch_id, association.outer_loop_id), (33, 35));
    let SemanticEntity::Property(pattern) = document.entity(7).unwrap() else {
        panic!("entity 7 is not a hatch pattern property")
    };
    let pattern = pattern.hatch_pattern.as_ref().unwrap();
    assert_eq!(pattern.lines.len(), 1);
    assert_eq!(pattern.lines[0].distance, 1.0);

    assert_eq!(document.top_part_index, Some(3));
    assert_eq!(document.root_part_indices, vec![3]);
    assert_eq!(document.sheet_part_indices, vec![1, 2]);
    assert_eq!(document.parts[0].parent_part_indices, vec![1, 2]);
    assert_eq!(document.parts[3].child_part_indices, vec![1, 2]);
    let SemanticEntity::Assembly(root) = document.entity(6).unwrap() else {
        panic!("entity 6 is not an assembly")
    };
    assert_eq!(root.instances.len(), 2);
    assert!(root.instances.iter().all(|instance| instance.is_sheet));
    assert_eq!(root.instances[1].target_part_index, Some(2));
}

#[test]
fn reads_assembly_child_counts_written_as_ones_complement() {
    // The tree of phase5.mi, with the child counts of the root (2), one sheet (1) and the
    // leaf (0) written as -3, -2 and -1.
    let data = replace_once(
        PHASE5_MI,
        b"Drawing\n0\n0\n0\n0\n0\n2\n",
        b"Drawing\n0\n0\n0\n0\n0\n-3\n",
    );
    let data = replace_once(
        &data,
        b"SheetA\n0\n0\n0\n0\n0\n1\n",
        b"SheetA\n0\n0\n0\n0\n0\n-2\n",
    );
    let data = replace_once(
        &data,
        b"Leaf\n0\n0\n0\n0\n0\n0\n|~",
        b"Leaf\n0\n0\n0\n0\n0\n-1\n|~",
    );

    let plain = read(PHASE5_MI, ScanOptions::default()).unwrap();
    let document = read(&data, ScanOptions::default()).unwrap();

    assert_eq!(document.top_part_index, Some(3));
    assert_eq!(document.root_part_indices, vec![3]);
    assert_eq!(document.sheet_part_indices, vec![1, 2]);
    assert_eq!(document.parts[0].parent_part_indices, vec![1, 2]);
    assert_eq!(document.parts[3].child_part_indices, vec![1, 2]);
    for id in [3, 4, 6] {
        let SemanticEntity::Assembly(assembly) = document.entity(id).unwrap() else {
            panic!("entity {id} is not an assembly")
        };
        let SemanticEntity::Assembly(expected) = plain.entity(id).unwrap() else {
            panic!("entity {id} is not an assembly")
        };
        assert_eq!(assembly.instances, expected.instances);
    }
    // The written value stays readable: the meaning of the complemented form is not established.
    let SemanticEntity::Assembly(root) = document.entity(6).unwrap() else {
        panic!("entity 6 is not an assembly")
    };
    assert!(root.values.iter().any(|value| value.as_slice() == b"-3"));
    assert_eq!(document.diagnostics.len(), plain.diagnostics.len());
}

#[test]
fn rejects_a_complemented_assembly_child_count_that_does_not_fit_the_record() {
    // -4 announces three children; the record holds two.
    let data = replace_once(
        PHASE5_MI,
        b"Drawing\n0\n0\n0\n0\n0\n2\n",
        b"Drawing\n0\n0\n0\n0\n0\n-4\n",
    );

    let document = read(&data, ScanOptions::default()).unwrap();

    assert!(document.diagnostics.iter().any(|diagnostic| {
        diagnostic.code == "MI_INVALID_ENTITY_RECORD"
            && diagnostic.message.contains("ASSE entity 6")
            && diagnostic.message.contains("declares 3 children")
    }));
}

#[test]
fn reads_the_scale_and_offset_a_part_is_drawn_with() {
    // phase5.mi writes zeros after the part names. Here SheetB is drawn at 1:2, moved by
    // (3, -4) on the sheet.
    let data = replace_once(
        PHASE5_MI,
        b"SheetB\n0\n0\n0\n0\n0\n1\n",
        b"SheetB\n0.5\n3\n-4\n7\n8\n1\n",
    );

    let document = read(&data, ScanOptions::default()).unwrap();

    let SemanticEntity::Assembly(sheet_b) = document.entity(5).unwrap() else {
        panic!("entity 5 is not an assembly")
    };
    let placement = sheet_b.placement.as_ref().unwrap();
    assert_eq!(placement.scale, 0.5);
    assert_eq!((placement.offset.x, placement.offset.y), (3.0, -4.0));
    // A scale that is not a positive number is not a scale: the fixture's zeros say nothing.
    let SemanticEntity::Assembly(sheet_a) = document.entity(4).unwrap() else {
        panic!("entity 4 is not an assembly")
    };
    assert!(sheet_a.placement.is_none());
    // The tree is as before.
    assert_eq!(document.top_part_index, Some(3));
    assert_eq!(document.sheet_part_indices, vec![1, 2]);
}

#[test]
fn legacy_assembly_records_state_no_scale() {
    // geometry.mi ends its ASSE record after three values: no scale is written there.
    let document = read(GEOMETRY_MI, ScanOptions::default()).unwrap();

    let assemblies = document
        .entities
        .iter()
        .filter_map(|entity| match entity {
            SemanticEntity::Assembly(assembly) => Some(assembly),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(!assemblies.is_empty());
    assert!(assemblies
        .iter()
        .all(|assembly| assembly.placement.is_none()));
}

#[test]
fn decodes_modern_variable_prefix_arc_from_terminal_point_fields() {
    let legacy = b"ARC\n11\n3\n0\n1\n1\n2\n6\n7\n8\n0\n|~";
    let modern = b"ARC\n11\n7\n0\n0.5\n0\n7\n422\n677\n847\n120\n122\n99\n6\n7\n8\n0\n|~";
    let data = replace_once(GEOMETRY_MI, legacy, modern);

    let document = read(&data, ScanOptions::default()).unwrap();
    let SemanticEntity::Arc(arc) = document.entity(11).unwrap() else {
        panic!("entity 11 is not an arc")
    };
    assert!(arc.graphic.is_none());
    assert_eq!(arc.prefix_values.len(), 11);
    assert_eq!((arc.center_id, arc.start_id, arc.end_id), (6, 7, 8));
    assert_eq!(arc.ccw(), Some(true));
    assert!(arc.center.is_some());
    assert!(arc.start.is_some());
    assert!(arc.end.is_some());
}

const LEGACY_ARC: &[u8] = b"ARC\n11\n3\n0\n1\n1\n2\n6\n7\n8\n0\n|~";

#[test]
fn decodes_arcs_whose_header_lists_any_number_of_properties() {
    // geometry.mi writes the legacy header with one property, which starts the terminal
    // center/start/end/orientation tuple at field 7. Every further property moves it by one.
    let cases: [(&[u8], usize, &[u64], bool); 5] = [
        (b"ARC\n11\n3\n0\n1\n0\n1\n2\n6\n7\n8\n0\n|~", 8, &[2], true),
        (
            b"ARC\n11\n3\n0\n1\n0\n2\n2\n1\n6\n7\n8\n0\n|~",
            9,
            &[2, 1],
            true,
        ),
        (
            b"ARC\n11\n3\n0\n1\n0\n3\n2\n0\n1\n6\n7\n8\n0\n|~",
            10,
            &[2, 1],
            true,
        ),
        (
            b"ARC\n11\n3\n0\n1\n0\n5\n2\n1\n2\n1\n2\n6\n7\n8\n0\n|~",
            12,
            &[2, 1, 2, 1, 2],
            true,
        ),
        (
            b"ARC\n11\n3\n0\n1\n2\n2\n1\n6\n7\n8\n0\n|~",
            8,
            &[2, 1],
            false,
        ),
    ];
    for (record, terminal_start, property_ids, modern) in cases {
        let data = replace_once(GEOMETRY_MI, LEGACY_ARC, record);
        let document = read(&data, ScanOptions::default()).unwrap();

        let SemanticEntity::Arc(arc) = document.entity(11).unwrap() else {
            panic!("entity 11 is not an arc when the tuple starts at field {terminal_start}")
        };
        assert_eq!(arc.prefix_values.len(), terminal_start - 2);
        assert_eq!((arc.center_id, arc.start_id, arc.end_id), (6, 7, 8));
        assert_eq!(arc.ccw(), Some(true));
        assert_eq!(arc.radius(), Some(5.0));
        let graphic = arc
            .graphic
            .as_ref()
            .expect("the prefix is a graphic header");
        assert_eq!(graphic.property_ids, property_ids);
        assert_eq!((graphic.color, graphic.linetype), (3, 0));
        // The modern header has one more value before the property count.
        assert_eq!(graphic.visibility_value.is_some(), modern);
        assert_eq!(graphic.display_values.is_some(), !modern);
        assert!(!document
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "MI_INVALID_ENTITY_RECORD"));
    }
}

#[test]
fn decodes_fillets_whose_header_lists_several_properties() {
    let fillet = b"FIL\n11\n3\n0\n1\n0\n2\n2\n1\n6\n7\n8\n0\n|~";
    let data = replace_once(GEOMETRY_MI, LEGACY_ARC, fillet);

    let document = read(&data, ScanOptions::default()).unwrap();

    let SemanticEntity::Fillet(fillet) = document.entity(11).unwrap() else {
        panic!("entity 11 is not a fillet")
    };
    assert_eq!(
        (fillet.center_id, fillet.start_id, fillet.end_id),
        (6, 7, 8)
    );
    assert_eq!(fillet.ccw(), Some(true));
    assert_eq!(fillet.graphic.as_ref().unwrap().property_ids, [2, 1]);
}

#[test]
fn leaves_an_arc_untyped_when_a_short_prefix_is_not_a_graphic_header() {
    // Two properties are announced, one is written: the list does not end at the tuple.
    let short_list = b"ARC\n11\n3\n0\n1\n0\n2\n2\n6\n7\n8\n0\n|~";
    // Field 5 announces two properties as the legacy header does, and field 6 announces one
    // as the modern header does. Both end at the tuple, so neither is chosen.
    let either_header = b"ARC\n11\n3\n0\n1\n2\n1\n2\n6\n7\n8\n0\n|~";
    for (record, reason) in [
        (
            &short_list[..],
            "ARC terminal layout starts at field 8, but graphic property list does not end at \
             content field 8",
        ),
        (
            &either_header[..],
            "ARC terminal layout starts at field 8, but graphic header matches both legacy and \
             modern layouts",
        ),
    ] {
        let data = replace_once(GEOMETRY_MI, LEGACY_ARC, record);
        let document = read(&data, ScanOptions::default()).unwrap();

        assert!(matches!(
            document.entity(11),
            Some(SemanticEntity::Unsupported(_))
        ));
        assert!(document.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "MI_INVALID_ENTITY_RECORD" && diagnostic.message.ends_with(reason)
        }));
    }
}

fn replace_once(input: &[u8], old: &[u8], new: &[u8]) -> Vec<u8> {
    let offset = input
        .windows(old.len())
        .position(|window| window == old)
        .expect("fixture marker is present");
    let mut result = Vec::with_capacity(input.len() - old.len() + new.len());
    result.extend_from_slice(&input[..offset]);
    result.extend_from_slice(new);
    result.extend_from_slice(&input[offset + old.len()..]);
    result
}
