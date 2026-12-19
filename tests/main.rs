mod ground_truth;
use ground_truth::get_test_binary;
use std::{fs, io::Write, path::PathBuf, process::Command};
use tempfile::tempdir;

const INVALID: &str = "# beginning of script comment
let   one   =   1
";
const VALID: &str = "# beginning of script comment
let one = 1
";

/// Filter parser diagnostic noise from stderr that appears when `RUST_LOG` is set.
/// Removes lines that contain parser diagnostic messages from the `nu_parser` module.
fn filter_parser_diagnostics(stderr: &str) -> String {
    stderr
        .lines()
        .filter(|line| !line.contains("nu_parser::"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Run `nufmt --stdin` with optional environment overrides.
fn run_stdin_with_env(input: &str, env: &[(&str, &str)]) -> std::process::Output {
    let mut command = Command::new(get_test_binary());
    command
        .arg("--stdin")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());

    for (key, value) in env {
        command.env(key, value);
    }

    let mut child = command.spawn().expect("Failed to spawn nufmt");

    child
        .stdin
        .as_mut()
        .expect("stdin should be piped")
        .write_all(input.as_bytes())
        .expect("Failed to write stdin");

    child.wait_with_output().expect("Failed to wait for nufmt")
}

/// Run `nufmt --stdin` with default environment.
fn run_stdin(input: &str) -> std::process::Output {
    run_stdin_with_env(input, &[])
}

/// Run `nufmt --stdin` with `RUST_LOG=error` enabled.
fn run_stdin_with_rust_log_error(input: &str) -> std::process::Output {
    run_stdin_with_env(input, &[("RUST_LOG", "error")])
}

/// Assert that a formatter run completed successfully without parser noise.
fn assert_no_parser_error_noise(output: &std::process::Output) {
    let stderr = String::from_utf8_lossy(&output.stderr);
    let cleaned_stderr = filter_parser_diagnostics(&stderr);

    assert_eq!(output.status.code(), Some(0));
    assert!(
        !cleaned_stderr.contains("compile_block_with_id called with parse errors"),
        "unexpected parser error noise on stderr: {cleaned_stderr}"
    );
}

#[test]
fn project_config_discovery() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("project");
    let nested = root.join("src");
    fs::create_dir_all(&nested).unwrap();
    fs::create_dir(root.join(".config")).unwrap();
    fs::write(root.join(".config/nufmt.nuon"), "{unknown: 1}").unwrap();

    let run = |cwd: &std::path::Path, args: &[&str]| {
        Command::new(get_test_binary())
            .current_dir(cwd)
            .env("HOME", dir.path())
            .env("USERPROFILE", dir.path())
            .args(args)
            .arg("--stdin")
            .output()
            .unwrap()
            .status
            .code()
    };

    fs::create_dir(dir.path().join(".config")).unwrap();
    fs::write(dir.path().join(".config/nufmt.nuon"), "{unknown: 1}").unwrap();
    assert_eq!(run(dir.path(), &[]), Some(0));
    assert_eq!(run(&root, &[]), Some(2));
    assert_eq!(run(&nested, &[]), Some(0));
    fs::create_dir(root.join(".git")).unwrap();
    assert_eq!(run(&nested, &[]), Some(2));

    fs::write(root.join("explicit.nuon"), "{}").unwrap();
    assert_eq!(run(&nested, &["--config", "../explicit.nuon"]), Some(0));
    fs::write(root.join("nufmt.nuon"), "{}").unwrap();
    assert_eq!(run(&nested, &[]), Some(0));

    fs::remove_file(root.join("nufmt.nuon")).unwrap();
    fs::remove_file(root.join(".config/nufmt.nuon")).unwrap();
    fs::write(dir.path().join("nufmt.nuon"), "{unknown: 1}").unwrap();
    assert_eq!(run(&nested, &[]), Some(2));
}

#[test]
fn failure_with_invalid_config() {
    let dir = tempdir().unwrap();
    let config_file = dir.path().join("nufmt.nuon");
    fs::write(&config_file, r#"{unknown: 1}"#).unwrap();

    let output = Command::new(get_test_binary())
        .arg("--config")
        .arg(config_file.to_str().unwrap())
        .arg(dir.path().to_str().unwrap())
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(stderr.contains("error"));
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn failure_with_invalid_config_file() {
    let output = Command::new(get_test_binary())
        .arg("--config")
        .arg("path/that/does/not/exist/nufmt.nuon")
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(stderr.contains("error"));
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn failure_with_invalid_file_to_format() {
    let output = Command::new(get_test_binary())
        .arg("path/that/does/not/exist/a.nu")
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(stderr.contains("error"));
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn warning_when_no_files_are_detected() {
    let dir = tempdir().unwrap();

    let output = Command::new(get_test_binary())
        .arg("--dry-run")
        .arg(dir.path().to_str().unwrap())
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(stdout.contains("warning"));
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn warning_is_displayed_when_no_files_are_detected_with_excluded_files() {
    let dir = tempdir().unwrap();
    let config_file = dir.path().join("nufmt.nuon");
    let file_a = dir.path().join("a.nu");
    fs::write(&config_file, r#"{exclude: ["a*"]}"#).unwrap();
    fs::write(&file_a, INVALID).unwrap();

    let output = Command::new(get_test_binary())
        .arg("--config")
        .arg(config_file.to_str().unwrap())
        .arg("--dry-run")
        .arg(dir.path().to_str().unwrap())
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(stdout.contains("warning"));
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn files_are_reformatted() {
    let dir = tempdir().unwrap();
    let config_file = dir.path().join("nufmt.nuon");
    let file_a = dir.path().join("a.nu");
    let file_b = dir.path().join("b.nu");
    fs::write(&config_file, r#"{exclude: ["a*"]}"#).unwrap();
    fs::write(&file_a, INVALID).unwrap();
    fs::write(&file_b, INVALID).unwrap();

    let output = Command::new(get_test_binary())
        .arg("--config")
        .arg(config_file.to_str().unwrap())
        .arg(dir.path().to_str().unwrap())
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(0));
    let file_a_content = fs::read_to_string(file_a).unwrap();
    let file_b_content = fs::read_to_string(file_b).unwrap();
    assert_eq!(file_a_content.as_str(), INVALID);
    assert_eq!(file_b_content.as_str(), VALID);
}

#[test]
fn files_are_checked() {
    let dir = tempdir().unwrap();
    let config_file = dir.path().join("nufmt.nuon");
    let file_a = dir.path().join("a.nu");
    let file_b = dir.path().join("b.nu");
    fs::write(&config_file, r#"{exclude: ["a*"]}"#).unwrap();
    fs::write(&file_a, INVALID).unwrap();
    fs::write(&file_b, INVALID).unwrap();

    let output = Command::new(get_test_binary())
        .arg("--config")
        .arg(config_file.to_str().unwrap())
        .arg("--dry-run")
        .arg(dir.path().to_str().unwrap())
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));
    let file_a_content = fs::read_to_string(file_a).unwrap();
    let file_b_content = fs::read_to_string(file_b).unwrap();
    assert_eq!(file_a_content.as_str(), INVALID);
    assert_eq!(file_b_content.as_str(), INVALID);
}

#[test]
fn format_let_statement() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("test.nu");
    fs::write(&file, "let   x   =   1").unwrap();

    let output = Command::new(get_test_binary())
        .arg(file.to_str().unwrap())
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(0));
    let content = fs::read_to_string(&file).unwrap();
    assert_eq!(content, "let x = 1\n");
}

#[test]
fn format_def_statement() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("test.nu");
    fs::write(&file, "def foo [x: int] { $x + 1 }").unwrap();

    let output = Command::new(get_test_binary())
        .arg(file.to_str().unwrap())
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(0));
    let content = fs::read_to_string(&file).unwrap();
    assert!(content.contains("def foo"));
    assert!(content.contains("$x + 1"));
}

#[test]
fn format_if_else() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("test.nu");
    fs::write(&file, "if true { echo yes } else { echo no }").unwrap();

    let output = Command::new(get_test_binary())
        .arg(file.to_str().unwrap())
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(0));
    let content = fs::read_to_string(&file).unwrap();
    assert!(content.contains("if true"));
    assert!(content.contains("else"));
}

#[test]
fn format_pipeline() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("test.nu");
    fs::write(&file, "ls|get name").unwrap();

    let output = Command::new(get_test_binary())
        .arg(file.to_str().unwrap())
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(0));
    let content = fs::read_to_string(&file).unwrap();
    assert!(content.contains(" | "));
}

#[test]
fn format_preserves_comments() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("test.nu");
    fs::write(&file, "# comment\nlet x = 1").unwrap();

    let output = Command::new(get_test_binary())
        .arg(file.to_str().unwrap())
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(0));
    let content = fs::read_to_string(&file).unwrap();
    assert!(content.contains("# comment"));
    assert!(content.contains("let x = 1"));
}

#[test]
fn format_is_idempotent() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("test.nu");
    fs::write(&file, "let x = 1\nlet y = 2").unwrap();

    // First format
    Command::new(get_test_binary())
        .arg(file.to_str().unwrap())
        .output()
        .unwrap();
    let first = fs::read_to_string(&file).unwrap();

    // Second format
    Command::new(get_test_binary())
        .arg(file.to_str().unwrap())
        .output()
        .unwrap();
    let second = fs::read_to_string(&file).unwrap();

    assert_eq!(first, second, "Formatting should be idempotent");
}

#[test]
fn format_for_loop() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("test.nu");
    fs::write(&file, "for x in [1, 2, 3] { print $x }").unwrap();

    let output = Command::new(get_test_binary())
        .arg(file.to_str().unwrap())
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(0));
    let content = fs::read_to_string(&file).unwrap();
    assert!(content.contains("for x in"));
    assert!(content.contains("{ print"));
}

#[test]
fn format_closure() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("test.nu");
    fs::write(&file, "{|x| $x * 2 }").unwrap();

    let output = Command::new(get_test_binary())
        .arg(file.to_str().unwrap())
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(0));
    let content = fs::read_to_string(&file).unwrap();
    assert!(content.contains("{|x|"));
}

#[test]
fn format_fixtures_basic() {
    // Test that the basic fixture can be formatted without errors
    let fixture_path = PathBuf::from("tests/fixtures/basic.nu");
    if fixture_path.exists() {
        let output = Command::new(get_test_binary())
            .arg("--dry-run")
            .arg(fixture_path.to_str().unwrap())
            .output()
            .unwrap();

        // Should either succeed or report would-reformat
        assert!(output.status.code() == Some(0) || output.status.code() == Some(1));
    }
}

#[test]
fn mixed_use_and_def_does_not_emit_parser_errors_issue136() {
    let output = run_stdin("use a.nu\ndef abc [] { }\ndef xyz [] { }\n");
    assert_no_parser_error_noise(&output);
}

#[test]
fn cell_path_in_def_block_does_not_emit_parser_errors_issue141() {
    let output = run_stdin("def main [] {\n$var.state\n}\n");
    assert_no_parser_error_noise(&output);
}

#[test]
fn cli_tests_do_not_fail_when_rust_log_error_is_set_issue190() {
    let output = run_stdin_with_rust_log_error("use a.nu\ndef abc [] { }\ndef xyz [] { }\n");
    assert_no_parser_error_noise(&output);
}

#[test]
fn margin_two_keeps_adjacent_use_statements_tight_issue126() {
    let dir = tempdir().unwrap();
    let config_file = dir.path().join("nufmt.nuon");
    let file = dir
        .path()
        .join("margin_two_keeps_adjacent_use_statements_tight_issue126.nu");

    fs::write(
        &config_file,
        "{\n    indent: 2\n    line_length: 80\n    margin: 2\n}\n",
    )
    .unwrap();
    fs::write(&file, "use a.nu\nuse b.nu\n").unwrap();

    let output = Command::new(get_test_binary())
        .arg("--config")
        .arg(config_file.to_str().unwrap())
        .arg(file.to_str().unwrap())
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(0));
    let content = fs::read_to_string(&file).unwrap();
    assert_eq!(content, "use a.nu\nuse b.nu\n");
}

#[test]
fn margin_one_preserves_vertical_spacing_groups_issue127() {
    let dir = tempdir().unwrap();
    let config_file = dir.path().join("nufmt.nuon");
    let file = dir
        .path()
        .join("margin_one_preserves_vertical_spacing_groups_issue127.nu");

    fs::write(
        &config_file,
        "{\n    indent: 2\n    line_length: 80\n    margin: 1\n}\n",
    )
    .unwrap();
    fs::write(&file, "use a.nu\n\ndef foo[] {1}\n\n\ndef boo[] {2}\n").unwrap();

    let output = Command::new(get_test_binary())
        .arg("--config")
        .arg(config_file.to_str().unwrap())
        .arg(file.to_str().unwrap())
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(0));
    let content = fs::read_to_string(&file).unwrap();
    assert_eq!(content, "use a.nu\n\ndef foo[] {1}\n\ndef boo[] {2}\n");
}

#[test]
fn mixed_line_string_literal_and_pipeline_repair_are_safe_issue145() {
    let output =
        run_stdin("let x = \"((pwd) | where true)\"; let search_path = ((pwd) | where true)\n");
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert_eq!(output.status.code(), Some(0));
    assert!(
        stdout.contains("let x = \"((pwd) | where true)\""),
        "string literal content should be preserved: {stdout}"
    );
    assert!(
        stdout.contains("let search_path = pwd | where true"),
        "pipeline repair should still apply to executable code: {stdout}"
    );
}

#[test]
fn margin_one_enforces_one_blank_line_and_margin_zero_is_supported_issue169() {
    let dir = tempdir().unwrap();
    let config_margin_one = dir.path().join("nufmt-margin-one.nuon");
    let config_margin_zero = dir.path().join("nufmt-margin-zero.nuon");
    let margin_one_file = dir.path().join("margin_one_issue169.nu");
    let margin_zero_file = dir.path().join("margin_zero_issue169.nu");

    fs::write(
        &config_margin_one,
        "{\n    indent: 4\n    line_length: 80\n    margin: 1\n}\n",
    )
    .unwrap();
    fs::write(
        &config_margin_zero,
        "{\n    indent: 4\n    line_length: 80\n    margin: 0\n}\n",
    )
    .unwrap();

    fs::write(&margin_one_file, "echo one\necho two\n").unwrap();
    fs::write(&margin_zero_file, "echo one\necho two\n").unwrap();

    let margin_one_output = Command::new(get_test_binary())
        .arg("--config")
        .arg(config_margin_one.to_str().unwrap())
        .arg(margin_one_file.to_str().unwrap())
        .output()
        .unwrap();

    assert_eq!(margin_one_output.status.code(), Some(0));
    let margin_one_content = fs::read_to_string(&margin_one_file).unwrap();
    assert_eq!(margin_one_content, "echo one\n\necho two\n");

    let margin_zero_output = Command::new(get_test_binary())
        .arg("--config")
        .arg(config_margin_zero.to_str().unwrap())
        .arg(margin_zero_file.to_str().unwrap())
        .output()
        .unwrap();

    assert_eq!(margin_zero_output.status.code(), Some(0));
    let margin_zero_content = fs::read_to_string(&margin_zero_file).unwrap();
    assert_eq!(margin_zero_content, "echo one\necho two\n");
}

#[test]
fn alias_invocation_in_def_does_not_duplicate_expanded_rhs_issue171() {
    let output = run_stdin(
        "alias ez = eza --git --git-repos --long --header --all --time-style=relative --group\n\
def ezt [level: int = 2] {\n\
    ez --git --git-repos --long --header --time-style=relative --group --tree --level $level\n\
}\n",
    );
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert_eq!(output.status.code(), Some(0));
    assert!(
        stdout.contains(
            "ez --git --git-repos --long --header --time-style=relative --group --tree --level $level"
        ),
        "expected explicit alias invocation args to be preserved: {stdout}"
    );
    assert!(
        !stdout.contains("--group --git --git-repos --long --header --time-style=relative --group"),
        "unexpected duplicated alias expansion detected: {stdout}"
    );
}

#[test]
fn unary_not_condition_keeps_required_subexpression_parens_issue172() {
    let output = run_stdin(
        "def has [cmd: string] {\n\
    which $cmd | is-not-empty\n\
}\n\
\n\
if not (has systemctl) {\n\
    print ok\n\
}\n",
    );
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert_eq!(output.status.code(), Some(0));
    assert!(
        stdout.contains("if not (has systemctl) {"),
        "parenthesized condition should not be rewritten into invalid syntax: {stdout}"
    );
}

#[test]
fn unary_minus_with_malformed_operand_preserves_source() {
    let input = "let x  =  1\n-(1 +)\n";
    let output = run_stdin(input);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&output.stdout), input);
}

#[test]
fn no_args_prints_help_instead_of_formatting_current_directory_issue182() {
    let output = Command::new(get_test_binary()).output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert_eq!(output.status.code(), Some(0));
    assert!(
        stdout.contains("Usage:"),
        "expected help/usage output when no args are provided: {stdout}"
    );
}

#[test]
fn all_formats_only_current_directory_nu_files_issue182() {
    let dir = tempdir().unwrap();
    let nested = dir.path().join("nested");
    fs::create_dir_all(&nested).unwrap();

    let root_nu = dir.path().join("root.nu");
    let nested_nu = nested.join("child.nu");

    fs::write(&root_nu, INVALID).unwrap();
    fs::write(&nested_nu, INVALID).unwrap();

    let output = Command::new(get_test_binary())
        .current_dir(dir.path())
        .arg("--all")
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(fs::read_to_string(&root_nu).unwrap(), VALID);
    assert_eq!(fs::read_to_string(&nested_nu).unwrap(), INVALID);
}

#[test]
fn all_recurse_formats_current_directory_tree_nu_files_issue182() {
    let dir = tempdir().unwrap();
    let nested = dir.path().join("nested");
    fs::create_dir_all(&nested).unwrap();

    let root_nu = dir.path().join("root.nu");
    let nested_nu = nested.join("child.nu");

    fs::write(&root_nu, INVALID).unwrap();
    fs::write(&nested_nu, INVALID).unwrap();

    let output = Command::new(get_test_binary())
        .current_dir(dir.path())
        .arg("--all-recurse")
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(fs::read_to_string(&root_nu).unwrap(), VALID);
    assert_eq!(fs::read_to_string(&nested_nu).unwrap(), VALID);
}

#[test]
fn help_includes_all_and_all_recurse_flags_issue182() {
    let output = Command::new(get_test_binary())
        .arg("--help")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert_eq!(output.status.code(), Some(0));
    assert!(
        stdout.contains("--all"),
        "help missing --all flag: {stdout}"
    );
    assert!(
        stdout.contains("--all-recurse"),
        "help missing --all-recurse flag: {stdout}"
    );
    assert!(
        stdout.contains("--stdin"),
        "help missing --stdin flag: {stdout}"
    );
}

#[test]
fn stdin_output_ending_in_comment_has_no_extra_blank_line() {
    let output = run_stdin("let x = 1\n# trailing comment\n");

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "let x = 1\n# trailing comment\n"
    );
}

#[test]
fn stdin_output_matches_file_mode_and_is_stable() {
    for (input, expected) in [
        ("let x = 1\n# c\n\n\n", "let x = 1\n# c\n"),
        ("let x = (1 +\n\n\n", "let x = (1 +\n"),
        ("# a\n# b\n\n# c\n\n", "# a\n# b\n\n# c\n"),
        ("\n\necho hi", "echo hi\n"),
        ("", "\n"),
        ("\n\n", "\n"),
        ("\n\r", "\n"),
    ] {
        let dir = tempdir().unwrap();
        let file = dir.path().join("input.nu");
        fs::write(&file, input).unwrap();
        let status = Command::new(get_test_binary())
            .arg(&file)
            .output()
            .expect("Failed to run nufmt");
        assert!(status.status.success(), "file mode failed for {input:?}");
        let file_output = fs::read_to_string(&file).unwrap();
        assert_eq!(file_output, expected, "file mode output for {input:?}");

        let first = String::from_utf8(run_stdin(input).stdout).unwrap();
        assert_eq!(
            first, file_output,
            "stdin and file mode differ for {input:?}"
        );
        let second = String::from_utf8(run_stdin(&first).stdout).unwrap();
        assert_eq!(second, first, "stdin output is not stable for {input:?}");
    }
}
