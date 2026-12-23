//! Ground truth tests for nufmt
//!
//! These tests compare formatter output against expected ground truth files.
//! Each construct has a separate input and expected file for easy editing.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

/// Get the path to the test binary
pub fn get_test_binary() -> PathBuf {
    let exe_name = if cfg!(windows) { "nufmt.exe" } else { "nufmt" };

    // Try CARGO_TARGET_DIR first
    if let Ok(target_dir) = std::env::var("CARGO_TARGET_DIR") {
        let path = PathBuf::from(target_dir).join("debug").join(exe_name);
        if path.exists() {
            return path.canonicalize().unwrap_or(path);
        }
    }

    // Try default target directory
    let default_path = PathBuf::from("target").join("debug").join(exe_name);
    if default_path.exists() {
        default_path.canonicalize().unwrap_or(default_path)
    } else {
        panic!(
            "Test binary not found. Please build the project first to create {:?}",
            default_path
        );
    }
}

/// Helper to run the formatter on input and compare with expected output
fn run_ground_truth_test(test_binary: &PathBuf, name: &str) {
    let input_path = PathBuf::from(format!("tests/fixtures/input/{}.nu", name));
    let expected_path = PathBuf::from(format!("tests/fixtures/expected/{}.nu", name));
    let config_path = PathBuf::from(format!("tests/fixtures/config/{}.nuon", name));
    let config = config_path.exists().then_some(config_path.as_path());

    // Ensure files exist
    assert!(
        input_path.exists(),
        "Input file not found: {:?}",
        input_path
    );
    assert!(
        expected_path.exists(),
        "Expected file not found: {:?}",
        expected_path
    );

    // Read input
    let input = fs::read_to_string(&input_path).expect("Failed to read input file");

    // Run formatter via stdin
    let formatted = match format_via_stdin(test_binary, &input, config) {
        Ok(output) => output,
        Err(err) => panic!("Formatter failed for {}: {}", name, err),
    };

    // Read expected output
    let expected = fs::read_to_string(&expected_path).expect("Failed to read expected file");

    let formatted_normalized = formatted.replace("\r\n", "\n");
    let expected_normalized = expected.replace("\r\n", "\n");

    if formatted_normalized != expected_normalized {
        // Print detailed diff
        eprintln!("=== Ground truth test failed for: {} ===", name);
        eprintln!("\n--- Expected ---");
        eprintln!("{}", expected_normalized);
        eprintln!("\n--- Got ---");
        eprintln!("{}", formatted_normalized);
        eprintln!("\n--- Diff ---");

        // Line by line diff
        let expected_lines: Vec<&str> = expected_normalized.split('\n').collect();
        let formatted_lines: Vec<&str> = formatted_normalized.split('\n').collect();

        let max_lines = expected_lines.len().max(formatted_lines.len());
        for i in 0..max_lines {
            let exp = expected_lines.get(i).unwrap_or(&"<missing>");
            let got = formatted_lines.get(i).unwrap_or(&"<missing>");
            if exp != got {
                eprintln!("Line {}: ", i + 1);
                eprintln!("  expected: {:?}", exp);
                eprintln!("  got:      {:?}", got);
            }
        }

        panic!("Ground truth mismatch for {}. See diff above.", name);
    }
}

/// Test that formatting is idempotent (formatting twice gives same result)
fn run_idempotency_test(test_binary: &PathBuf, name: &str) {
    let input_path = PathBuf::from(format!("tests/fixtures/input/{}.nu", name));
    let config_path = PathBuf::from(format!("tests/fixtures/config/{}.nuon", name));
    let config = config_path.exists().then_some(config_path.as_path());

    if !input_path.exists() {
        return; // Skip if input doesn't exist
    }

    let input = fs::read_to_string(&input_path).expect("Failed to read input file");

    // First format
    let first_output = format_via_stdin(test_binary, &input, config);
    if first_output.is_err() {
        return; // Skip if formatting fails
    }
    let first = first_output.unwrap();

    // Second format
    let second_output = format_via_stdin(test_binary, &first, config);
    if second_output.is_err() {
        panic!("Second format failed for {}, but first succeeded", name);
    }
    let second = second_output.unwrap();

    if first != second {
        eprintln!("=== Idempotency test failed for: {} ===", name);
        eprintln!("\n--- First format ---");
        eprintln!("{}", first);
        eprintln!("\n--- Second format ---");
        eprintln!("{}", second);
        panic!("Formatting is not idempotent for {}", name);
    }
}

fn format_via_stdin(
    test_binary: &PathBuf,
    input: &str,
    config: Option<&std::path::Path>,
) -> Result<String, String> {
    let mut command = Command::new(test_binary);
    command.arg("--stdin");

    if let Some(config_path) = config {
        command.arg("--config").arg(config_path);
    }

    let output = command
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("Failed to spawn nufmt");

    use std::io::Write;
    output
        .stdin
        .as_ref()
        .unwrap()
        .write_all(input.as_bytes())
        .expect("Failed to write to stdin");

    let output = output.wait_with_output().expect("Failed to wait for nufmt");

    if output.status.success() {
        Ok(String::from_utf8(output.stdout).expect("Invalid UTF-8"))
    } else {
        Err(String::from_utf8_lossy(&output.stderr).to_string())
    }
}

// ============================================================================
// Fixture test macros — generate paired ground truth + idempotency tests
// ============================================================================

/// Generate a ground-truth test and an idempotency test for each fixture.
macro_rules! fixture_tests {
    ($(($fixture:literal, $ground_truth_test:ident, $idempotency_test:ident)),+ $(,)?) => {
        $(
            #[test]
            fn $ground_truth_test() {
                let test_binary = get_test_binary();
                run_ground_truth_test(&test_binary, $fixture);
            }

            #[test]
            fn $idempotency_test() {
                let test_binary = get_test_binary();
                run_idempotency_test(&test_binary, $fixture);
            }
        )+
    };
}

// Core language constructs
fixture_tests!(
    (
        "let_statement",
        ground_truth_let_statement,
        idempotency_let_statement
    ),
    (
        "mut_statement",
        ground_truth_mut_statement,
        idempotency_mut_statement
    ),
    (
        "const_statement",
        ground_truth_const_statement,
        idempotency_const_statement
    ),
    (
        "def_statement",
        ground_truth_def_statement,
        idempotency_def_statement
    ),
    (
        "wrapped_signature",
        ground_truth_wrapped_signature,
        idempotency_wrapped_signature
    ),
    (
        "invalid_default_flag_issue228",
        ground_truth_invalid_default_flag_issue228,
        idempotency_invalid_default_flag_issue228
    ),
    (
        "signature_default_association",
        ground_truth_signature_default_association,
        idempotency_signature_default_association
    ),
    (
        "type_alias_in_signature_issue251",
        ground_truth_type_alias_in_signature_issue251,
        idempotency_type_alias_in_signature_issue251
    ),
    (
        "type_imported_alias_in_signature_issue251",
        ground_truth_type_imported_alias_in_signature_issue251,
        idempotency_type_imported_alias_in_signature_issue251
    ),
    (
        "environment_key_with_parentheses",
        ground_truth_environment_key_with_parentheses,
        idempotency_environment_key_with_parentheses
    ),
    (
        "quoted_cell_path_keys_not_unquoted_into_indexes",
        ground_truth_quoted_cell_path_keys_not_unquoted_into_indexes,
        idempotency_quoted_cell_path_keys_not_unquoted_into_indexes
    ),
    (
        "mixed_record_fields",
        ground_truth_mixed_record_fields,
        idempotency_mixed_record_fields
    ),
    (
        "valid_multiline_record",
        ground_truth_valid_multiline_record,
        idempotency_valid_multiline_record
    ),
    (
        "record_comma_not_added_near_other_repairs",
        ground_truth_record_comma_not_added_near_other_repairs,
        idempotency_record_comma_not_added_near_other_repairs
    ),
);

// Control flow
fixture_tests!(
    ("if_else", ground_truth_if_else, idempotency_if_else),
    ("for_loop", ground_truth_for_loop, idempotency_for_loop),
    (
        "while_loop",
        ground_truth_while_loop,
        idempotency_while_loop
    ),
    (
        "loop_statement",
        ground_truth_loop_statement,
        idempotency_loop_statement
    ),
    (
        "match_expr",
        ground_truth_match_expr,
        idempotency_match_expr
    ),
    ("try_catch", ground_truth_try_catch, idempotency_try_catch),
    (
        "break_continue",
        ground_truth_break_continue,
        idempotency_break_continue
    ),
    (
        "return_statement",
        ground_truth_return_statement,
        idempotency_return_statement
    ),
);

// Data structures
fixture_tests!(
    ("list", ground_truth_list, idempotency_list),
    ("record", ground_truth_record, idempotency_record),
    ("table", ground_truth_table, idempotency_table),
    (
        "nested_structures",
        ground_truth_nested_structures,
        idempotency_nested_structures
    ),
);

// Pipelines, expressions, and operators
fixture_tests!(
    ("pipeline", ground_truth_pipeline, idempotency_pipeline),
    (
        "multiline_pipeline",
        ground_truth_multiline_pipeline,
        idempotency_multiline_pipeline
    ),
    (
        "multiline_pipeline_inline_comment_preserved",
        ground_truth_multiline_pipeline_inline_comment_preserved,
        idempotency_multiline_pipeline_inline_comment_preserved
    ),
    (
        "multiline_pipeline_standalone_comment_preserved",
        ground_truth_multiline_pipeline_standalone_comment_preserved,
        idempotency_multiline_pipeline_standalone_comment_preserved
    ),
    ("closure", ground_truth_closure, idempotency_closure),
    (
        "subexpression",
        ground_truth_subexpression,
        idempotency_subexpression
    ),
    (
        "binary_ops",
        ground_truth_binary_ops,
        idempotency_binary_ops
    ),
    (
        "unary_minus",
        ground_truth_unary_minus,
        idempotency_unary_minus
    ),
    ("range", ground_truth_range, idempotency_range),
    (
        "cell_path_literals",
        ground_truth_cell_path_literals,
        idempotency_cell_path_literals
    ),
    ("cell_path", ground_truth_cell_path, idempotency_cell_path),
    ("spread", ground_truth_spread, idempotency_spread),
);

// Strings, comments, types, and values
fixture_tests!(
    (
        "string_interpolation",
        ground_truth_string_interpolation,
        idempotency_string_interpolation
    ),
    ("comment", ground_truth_comment, idempotency_comment),
    (
        "value_with_unit",
        ground_truth_value_with_unit,
        idempotency_value_with_unit
    ),
    ("datetime", ground_truth_datetime, idempotency_datetime),
    ("nothing", ground_truth_nothing, idempotency_nothing),
    (
        "glob_pattern",
        ground_truth_glob_pattern,
        idempotency_glob_pattern
    ),
);

// Modules and imports
fixture_tests!(
    ("module", ground_truth_module, idempotency_module),
    (
        "use_statement",
        ground_truth_use_statement,
        idempotency_use_statement
    ),
    ("export", ground_truth_export, idempotency_export),
    ("source", ground_truth_source, idempotency_source),
    ("hide", ground_truth_hide, idempotency_hide),
    ("overlay", ground_truth_overlay, idempotency_overlay),
);

// Commands, definitions, and special constructs
fixture_tests!(
    ("alias", ground_truth_alias, idempotency_alias),
    ("extern", ground_truth_extern, idempotency_extern),
    (
        "external_call",
        ground_truth_external_call,
        idempotency_external_call
    ),
    ("do_block", ground_truth_do_block, idempotency_do_block),
    (
        "where_clause",
        ground_truth_where_clause,
        idempotency_where_clause
    ),
    (
        "error_make",
        ground_truth_error_make,
        idempotency_error_make
    ),
    (
        "inline_param_comment",
        ground_truth_inline_param_comment_issue77,
        idempotency_inline_param_comment_issue77
    ),
);

// Issue regression tests
fixture_tests!(
    (
        "double_parentheses_for_subexpression_issue76",
        ground_truth_double_parentheses_for_subexpression_issue76,
        idempotency_double_parentheses_for_subexpression_issue76
    ),
    (
        "def_with_pipeline_double_parens_issue82",
        ground_truth_def_with_pipeline,
        idempotency_def_with_pipeline_double_parens_issue82
    ),
    (
        "custom_completion_signature_preserved_issue81",
        ground_truth_custom_completion_signature_preserved_issue81,
        idempotency_custom_completion_signature_preserved_issue81
    ),
    (
        "optional_access_question_mark_position_preserved_issue85",
        ground_truth_optional_access_question_mark_position_preserved_issue85,
        idempotency_optional_access_question_mark_position_preserved_issue85
    ),
    (
        "closure_type_hint_not_rewritten_as_call_issue86",
        ground_truth_closure_type_hint_not_rewritten_as_call_issue86,
        idempotency_closure_type_hint_not_rewritten_as_call_issue86
    ),
    (
        "extern_completion_annotations_preserved_issue87",
        ground_truth_extern_completion_annotations_preserved_issue87,
        idempotency_extern_completion_annotations_preserved_issue87
    ),
    (
        "pipeline_io_signature_preserved_issue92",
        ground_truth_pipeline_io_signature_preserved_issue92,
        idempotency_pipeline_io_signature_preserved_issue92
    ),
    (
        "if_pipeline_condition_parentheses_preserved_issue93",
        ground_truth_if_pipeline_condition_parentheses_preserved_issue93,
        idempotency_if_pipeline_condition_parentheses_preserved_issue93
    ),
    (
        "variable_type_annotations_preserved_issue94",
        ground_truth_variable_type_annotations_preserved_issue94,
        idempotency_variable_type_annotations_preserved_issue94
    ),
    (
        "flag_equals_subexpression_syntax_preserved_issue95",
        ground_truth_flag_equals_subexpression_syntax_preserved_issue95,
        idempotency_flag_equals_subexpression_syntax_preserved_issue95
    ),
    (
        "optional_access_order_preserved_issue97",
        ground_truth_optional_access_order_preserved_issue97,
        idempotency_optional_access_order_preserved_issue97
    ),
    (
        "at_category_attribute_preserved_issue100",
        ground_truth_at_category_attribute_preserved_issue100,
        idempotency_at_category_attribute_preserved_issue100
    ),
    (
        "where_in_def_does_not_emit_parser_errors_issue101",
        ground_truth_where_in_def_does_not_emit_parser_errors_issue101,
        idempotency_where_in_def_does_not_emit_parser_errors_issue101
    ),
    (
        "space_separated_list_literals_preserved_issue108",
        ground_truth_space_separated_list_literals_preserved_issue108,
        idempotency_space_separated_list_literals_preserved_issue108
    ),
    (
        "for_loop_multiline_block_body_preserved_issue109",
        ground_truth_for_loop_multiline_block_body_preserved_issue109,
        idempotency_for_loop_multiline_block_body_preserved_issue109
    ),
    (
        "multiline_call_arguments_preserved_issue110",
        ground_truth_multiline_call_arguments_preserved_issue110,
        idempotency_multiline_call_arguments_preserved_issue110
    ),
    (
        "let_rhs_pipeline_parentheses_preserved_issue116",
        ground_truth_let_rhs_pipeline_parentheses_preserved_issue116,
        idempotency_let_rhs_pipeline_parentheses_preserved_issue116
    ),
    (
        "if_pipeline_condition_avoids_parser_noise_issue119",
        ground_truth_if_pipeline_condition_avoids_parser_noise_issue119,
        idempotency_if_pipeline_condition_avoids_parser_noise_issue119
    ),
    (
        "tightly_packed_if_else_spacing_normalized_issue120",
        ground_truth_tightly_packed_if_else_spacing_normalized_issue120,
        idempotency_tightly_packed_if_else_spacing_normalized_issue120
    ),
    (
        "invalid_if_else_parse_recovery_is_safe_issue121",
        ground_truth_invalid_if_else_parse_recovery_is_safe_issue121,
        idempotency_invalid_if_else_parse_recovery_is_safe_issue121
    ),
    (
        "parse_recovery_preserves_record_strings_issue122",
        ground_truth_parse_recovery_preserves_record_strings_issue122,
        idempotency_parse_recovery_preserves_record_strings_issue122
    ),
    (
        "margin_two_keeps_adjacent_use_statements_tight_issue126",
        ground_truth_margin_two_keeps_adjacent_use_statements_tight_issue126,
        idempotency_margin_two_keeps_adjacent_use_statements_tight_issue126
    ),
    (
        "margin_one_preserves_vertical_spacing_groups_issue127",
        ground_truth_margin_one_preserves_vertical_spacing_groups_issue127,
        idempotency_margin_one_preserves_vertical_spacing_groups_issue127
    ),
    (
        "module_doc_comment_spacing_preserved_issue128",
        ground_truth_module_doc_comment_spacing_preserved_issue128,
        idempotency_module_doc_comment_spacing_preserved_issue128
    ),
    (
        "single_line_record_literals_preserved_issue129",
        ground_truth_single_line_record_literals_preserved_issue129,
        idempotency_single_line_record_literals_preserved_issue129
    ),
    (
        "empty_record_literals_normalized_issue130",
        ground_truth_empty_record_literals_normalized_issue130,
        idempotency_empty_record_literals_normalized_issue130
    ),
    (
        "return_subexpression_parentheses_preserved_issue131",
        ground_truth_return_subexpression_parentheses_preserved_issue131,
        idempotency_return_subexpression_parentheses_preserved_issue131
    ),
    (
        "for_loop_type_annotation_preserved_issue132",
        ground_truth_for_loop_type_annotation_preserved_issue132,
        idempotency_for_loop_type_annotation_preserved_issue132
    ),
    (
        "inline_comment_after_subexpression_preserved_issue133",
        ground_truth_inline_comment_after_subexpression_preserved_issue133,
        idempotency_inline_comment_after_subexpression_preserved_issue133
    ),
    (
        "pipeline_subexpression_parentheses_and_layout_preserved_issue134",
        ground_truth_pipeline_subexpression_parentheses_and_layout_preserved_issue134,
        idempotency_pipeline_subexpression_parentheses_and_layout_preserved_issue134
    ),
    (
        "mixed_use_and_def_does_not_emit_parser_errors_issue136",
        ground_truth_mixed_use_and_def_does_not_emit_parser_errors_issue136,
        idempotency_mixed_use_and_def_does_not_emit_parser_errors_issue136
    ),
    (
        "export_const_type_annotation_preserved_issue137",
        ground_truth_export_const_type_annotation_preserved_issue137,
        idempotency_export_const_type_annotation_preserved_issue137
    ),
    (
        "compact_function_parameter_list_preserved_issue138",
        ground_truth_compact_function_parameter_list_preserved_issue138,
        idempotency_compact_function_parameter_list_preserved_issue138
    ),
    (
        "match_guards_preserved_issue139",
        ground_truth_match_guards_preserved_issue139,
        idempotency_match_guards_preserved_issue139
    ),
    (
        "match_guard_paren_does_not_hoist_comments",
        ground_truth_match_guard_paren_does_not_hoist_comments,
        idempotency_match_guard_paren_does_not_hoist_comments
    ),
    (
        "match_inter_arm_comment_not_hoisted_into_guard",
        ground_truth_match_inter_arm_comment_not_hoisted_into_guard,
        idempotency_match_inter_arm_comment_not_hoisted_into_guard
    ),
    (
        "match_in_pipeline_parens_preserved",
        ground_truth_match_in_pipeline_parens_preserved,
        idempotency_match_in_pipeline_parens_preserved
    ),
    (
        "nested_record_comments_preserved",
        ground_truth_nested_record_comments_preserved,
        idempotency_nested_record_comments_preserved
    ),
    (
        "raw_string_hash_delimiter_preserves_comments",
        ground_truth_raw_string_hash_delimiter_preserves_comments,
        idempotency_raw_string_hash_delimiter_preserves_comments
    ),
    (
        "catch_block_indentation_and_closing_brace_preserved_issue140",
        ground_truth_catch_block_indentation_and_closing_brace_preserved_issue140,
        idempotency_catch_block_indentation_and_closing_brace_preserved_issue140
    ),
    (
        "cell_path_in_def_block_does_not_emit_parser_errors_issue141",
        ground_truth_cell_path_in_def_block_does_not_emit_parser_errors_issue141,
        idempotency_cell_path_in_def_block_does_not_emit_parser_errors_issue141
    ),
    (
        "compact_cell_path_lists_preserved_issue142",
        ground_truth_compact_cell_path_lists_preserved_issue142,
        idempotency_compact_cell_path_lists_preserved_issue142
    ),
    (
        "if_condition_call_parentheses_preserved_issue143",
        ground_truth_if_condition_call_parentheses_preserved_issue143,
        idempotency_if_condition_call_parentheses_preserved_issue143
    ),
    (
        "long_command_calls_wrap_to_line_length_issue144",
        ground_truth_long_command_calls_wrap_to_line_length_issue144,
        idempotency_long_command_calls_wrap_to_line_length_issue144
    ),
    (
        "indentation_respects_line_length",
        ground_truth_indentation_respects_line_length,
        idempotency_indentation_respects_line_length
    ),
    (
        "redundant_pipeline_parentheses_simplified_issue145",
        ground_truth_redundant_pipeline_parentheses_simplified_issue145,
        idempotency_redundant_pipeline_parentheses_simplified_issue145
    ),
    (
        "if_else_comment_and_statement_placement_preserved_issue146",
        ground_truth_if_else_comment_and_statement_placement_preserved_issue146,
        idempotency_if_else_comment_and_statement_placement_preserved_issue146
    ),
    (
        "match_arm_alignment_preserved_issue106",
        ground_truth_match_arm_alignment_preserved_issue106,
        idempotency_match_arm_alignment_preserved_issue106
    ),
    (
        "comment_spacing_before_toplevel_statements_issue150",
        ground_truth_comment_spacing_before_toplevel_statements_issue150,
        idempotency_comment_spacing_before_toplevel_statements_issue150
    ),
    (
        "side_comments_in_multiline_lists_preserved_issue195",
        ground_truth_side_comments_in_multiline_lists_preserved_issue195,
        idempotency_side_comments_in_multiline_lists_preserved_issue195
    ),
    (
        "list_flag_value_pairing_preserved_issue151",
        ground_truth_list_flag_value_pairing_preserved_issue151,
        idempotency_list_flag_value_pairing_preserved_issue151
    ),
    (
        "multiline_list_layout_preserved_issue152",
        ground_truth_multiline_list_layout_preserved_issue152,
        idempotency_multiline_list_layout_preserved_issue152
    ),
    (
        "consecutive_let_const_grouping_normalized_issue153",
        ground_truth_consecutive_let_const_grouping_normalized_issue153,
        idempotency_consecutive_let_const_grouping_normalized_issue153
    ),
    (
        "margin_respected_inside_nested_blocks_issue154",
        ground_truth_margin_respected_inside_nested_blocks_issue154,
        idempotency_margin_respected_inside_nested_blocks_issue154
    ),
    (
        "nested_pipeline_expansion_rules_applied_issue155",
        ground_truth_nested_pipeline_expansion_rules_applied_issue155,
        idempotency_nested_pipeline_expansion_rules_applied_issue155
    ),
    (
        "assignment_pipeline_redundant_parens_removed_issue156",
        ground_truth_assignment_pipeline_redundant_parens_removed_issue156,
        idempotency_assignment_pipeline_redundant_parens_removed_issue156
    ),
    (
        "identifier_safe_match_patterns_unquoted_issue157",
        ground_truth_identifier_safe_match_patterns_unquoted_issue157,
        idempotency_identifier_safe_match_patterns_unquoted_issue157
    ),
    (
        "single_item_list_inline_and_if_layout_preserved_issue158",
        ground_truth_single_item_list_inline_and_if_layout_preserved_issue158,
        idempotency_single_item_list_inline_and_if_layout_preserved_issue158
    ),
    (
        "nested_closure_indentation_normalized_issue159",
        ground_truth_nested_closure_indentation_normalized_issue159,
        idempotency_nested_closure_indentation_normalized_issue159
    ),
    (
        "closure_argument_pipe_spacing_normalized_issue160",
        ground_truth_closure_argument_pipe_spacing_normalized_issue160,
        idempotency_closure_argument_pipe_spacing_normalized_issue160
    ),
    (
        "parens_stripping_boolean_exprs_issue162",
        ground_truth_parens_stripping_boolean_exprs_issue162,
        idempotency_parens_stripping_boolean_exprs_issue162
    ),
    (
        "empty_lines_between_comments_and_blocks_preserved_issue165",
        ground_truth_empty_lines_between_comments_and_blocks_preserved_issue165,
        idempotency_empty_lines_between_comments_and_blocks_preserved_issue165
    ),
    (
        "alias_references_do_not_duplicate_rhs_issue167",
        ground_truth_alias_references_do_not_duplicate_rhs_issue167,
        idempotency_alias_references_do_not_duplicate_rhs_issue167
    ),
    (
        "multiline_record_comments_preserved_issue168",
        ground_truth_multiline_record_comments_preserved_issue168,
        idempotency_multiline_record_comments_preserved_issue168
    ),
    (
        "margin_one_sets_single_blank_line_issue169",
        ground_truth_margin_one_sets_single_blank_line_issue169,
        idempotency_margin_one_sets_single_blank_line_issue169
    ),
    (
        "margin_zero_allows_no_blank_line_issue169",
        ground_truth_margin_zero_allows_no_blank_line_issue169,
        idempotency_margin_zero_allows_no_blank_line_issue169
    ),
    (
        "alias_invocation_in_def_does_not_duplicate_expanded_rhs_issue171",
        ground_truth_alias_invocation_in_def_does_not_duplicate_expanded_rhs_issue171,
        idempotency_alias_invocation_in_def_does_not_duplicate_expanded_rhs_issue171
    ),
    (
        "unary_not_condition_keeps_required_subexpression_parens_issue172",
        ground_truth_unary_not_condition_keeps_required_subexpression_parens_issue172,
        idempotency_unary_not_condition_keeps_required_subexpression_parens_issue172
    ),
    (
        "if_call_parentheses_preserved_after_if_issue176",
        ground_truth_if_call_parentheses_preserved_after_if_issue176,
        idempotency_if_call_parentheses_preserved_after_if_issue176
    ),
    (
        "try_block_comment_spacing_preserved_issue178",
        ground_truth_try_block_comment_spacing_preserved_issue178,
        idempotency_try_block_comment_spacing_preserved_issue178
    ),
    (
        "signature_default_string_quotes_preserved_issue179",
        ground_truth_signature_default_string_quotes_preserved_issue179,
        idempotency_signature_default_string_quotes_preserved_issue179
    ),
    (
        "alias_invocation_in_def_keeps_authored_tokens_issue180",
        ground_truth_alias_invocation_in_def_keeps_authored_tokens_issue180,
        idempotency_alias_invocation_in_def_keeps_authored_tokens_issue180
    ),
    (
        "stderr_pipeline_redirection_pipe_not_duplicated_issue181",
        ground_truth_stderr_pipeline_redirection_pipe_not_duplicated_issue181,
        idempotency_stderr_pipeline_redirection_pipe_not_duplicated_issue181
    ),
    (
        "list_closure_type_annotation_issue187",
        ground_truth_list_closure_type_annotation_issue187,
        idempotency_list_closure_type_annotation_issue187
    ),
    (
        "extraneous_spaces_in_multi_word_function_stripped_issue188",
        ground_truth_extraneous_spaces_in_multi_word_function_stripped_issue188,
        idempotency_extraneous_spaces_in_multi_word_function_stripped_issue188
    ),
    (
        "match_arm_formatting_is_idempotent_issue189",
        ground_truth_match_arm_formatting_is_idempotent_issue189,
        idempotency_match_arm_formatting_is_idempotent_issue189
    ),
    (
        "tab_indentation_via_config_issue196",
        ground_truth_tab_indentation_via_config_issue196,
        idempotency_tab_indentation_via_config_issue196
    ),
    (
        "single_quoted_double_quote_does_not_break_interpolation_issue201",
        ground_truth_single_quoted_double_quote_does_not_break_interpolation_issue201,
        idempotency_single_quoted_double_quote_does_not_break_interpolation_issue201
    ),
    (
        "comment_apostrophe_does_not_break_interpolation_issue201",
        ground_truth_comment_apostrophe_does_not_break_interpolation_issue201,
        idempotency_comment_apostrophe_does_not_break_interpolation_issue201
    ),
    (
        "mid_file_comment_apostrophe_does_not_break_interpolation_issue201",
        ground_truth_mid_file_comment_apostrophe_does_not_break_interpolation_issue201,
        idempotency_mid_file_comment_apostrophe_does_not_break_interpolation_issue201
    ),
    (
        "multiple_apostrophes_in_comment_does_not_break_interpolation_issue201",
        ground_truth_multiple_apostrophes_in_comment_does_not_break_interpolation_issue201,
        idempotency_multiple_apostrophes_in_comment_does_not_break_interpolation_issue201
    ),
    (
        "multiline_tables_preserved_issue198",
        ground_truth_multiline_tables_preserved_issue198,
        idempotency_multiline_tables_preserved_issue198
    ),
    (
        "list_closure_trailing_comments_preserved_issue199",
        ground_truth_list_closure_trailing_comments_preserved_issue199,
        idempotency_list_closure_trailing_comments_preserved_issue199
    ),
    (
        "record_pipeline_subexpr_parens_preserved_issue200",
        ground_truth_record_pipeline_subexpr_parens_preserved_issue200,
        idempotency_record_pipeline_subexpr_parens_preserved_issue200
    ),
    (
        "signature_defaults_preserved_issue204",
        ground_truth_signature_defaults_preserved_issue204,
        idempotency_signature_defaults_preserved_issue204
    ),
    (
        "alias_prefer_builtin_percent_preserved_issue211",
        ground_truth_alias_prefer_builtin_percent_preserved_issue211,
        idempotency_alias_prefer_builtin_percent_preserved_issue211
    ),
    (
        "signature_default_backtick_string_preserved",
        ground_truth_signature_default_backtick_string_preserved,
        idempotency_signature_default_backtick_string_preserved
    ),
    (
        "signature_default_raw_string_preserved",
        ground_truth_signature_default_raw_string_preserved,
        idempotency_signature_default_raw_string_preserved
    ),
    (
        "signature_default_flag_name_in_string_not_matched",
        ground_truth_signature_default_flag_name_in_string_not_matched,
        idempotency_signature_default_flag_name_in_string_not_matched
    ),
    (
        "optional_positional_unresolvable_default_preserved",
        ground_truth_optional_positional_unresolvable_default_preserved,
        idempotency_optional_positional_unresolvable_default_preserved
    ),
    (
        "signature_default_param_name_matches_type",
        ground_truth_signature_default_param_name_matches_type,
        idempotency_signature_default_param_name_matches_type
    ),
    (
        "signature_default_glued_short_flag",
        ground_truth_signature_default_glued_short_flag,
        idempotency_signature_default_glued_short_flag
    ),
    (
        "signature_custom_completions",
        ground_truth_signature_custom_completions,
        idempotency_signature_custom_completions
    ),
    (
        "comment_only_file_preserved_issue231",
        ground_truth_comment_only_file_preserved_issue231,
        idempotency_comment_only_file_preserved_issue231
    ),
    (
        "signature_default_with_io_types_issue236",
        ground_truth_signature_default_with_io_types_issue236,
        idempotency_signature_default_with_io_types_issue236
    ),
    (
        "export_env_block_formatted_issue233",
        ground_truth_export_env_block_formatted_issue233,
        idempotency_export_env_block_formatted_issue233
    ),
    (
        "trailing_block_comments_preserved_issue232",
        ground_truth_trailing_block_comments_preserved_issue232,
        idempotency_trailing_block_comments_preserved_issue232
    ),
    (
        "nested_quotes_in_interpolation_issue220",
        ground_truth_nested_quotes_in_interpolation_issue220,
        idempotency_nested_quotes_in_interpolation_issue220
    ),
    (
        "redundant_pipeline_parens_kept_when_required",
        ground_truth_redundant_pipeline_parens_kept_when_required,
        idempotency_redundant_pipeline_parens_kept_when_required
    ),
    (
        "conditional_subexpression_inline_comment_outside_parens",
        ground_truth_conditional_subexpression_inline_comment_outside_parens,
        idempotency_conditional_subexpression_inline_comment_outside_parens
    ),
    (
        "consistent_branches_single_line_issue217",
        ground_truth_consistent_branches_single_line_issue217,
        idempotency_consistent_branches_single_line_issue217
    ),
    (
        "consistent_branches_always_issue217",
        ground_truth_consistent_branches_always_issue217,
        idempotency_consistent_branches_always_issue217
    ),
    (
        "consistent_branches_never_issue217",
        ground_truth_consistent_branches_never_issue217,
        idempotency_consistent_branches_never_issue217
    ),
    (
        "postprocess_keeps_required_parens_and_string_text",
        ground_truth_postprocess_keeps_required_parens_and_string_text,
        idempotency_postprocess_keeps_required_parens_and_string_text
    ),
    (
        "comment_in_multiline_subexpression_not_duplicated",
        ground_truth_comment_in_multiline_subexpression_not_duplicated,
        idempotency_comment_in_multiline_subexpression_not_duplicated
    ),
    (
        "nushell_0116_parser_compatibility",
        ground_truth_nushell_0116_parser_compatibility,
        idempotency_nushell_0116_parser_compatibility
    ),
    (
        "long_record_wraps_to_line_length_issue241",
        ground_truth_long_record_wraps_to_line_length_issue241,
        idempotency_long_record_wraps_to_line_length_issue241
    ),
    (
        "call_with_multiline_record_wraps_idempotently_issue242",
        ground_truth_call_with_multiline_record_wraps_idempotently_issue242,
        idempotency_call_with_multiline_record_wraps_idempotently_issue242
    ),
    (
        "list_in_inline_if_block_is_idempotent_issue245",
        ground_truth_list_in_inline_if_block_is_idempotent_issue245,
        idempotency_list_in_inline_if_block_is_idempotent_issue245
    ),
    (
        "subexpression_in_inline_block_is_idempotent",
        ground_truth_subexpression_in_inline_block_is_idempotent,
        idempotency_subexpression_in_inline_block_is_idempotent
    ),
    (
        "comparison_argument_parens_kept_in_condition",
        ground_truth_comparison_argument_parens_kept_in_condition,
        idempotency_comparison_argument_parens_kept_in_condition
    ),
);
