use std::{
    env, fs,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn run_paycal(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_paycal"))
        .env("LC_ALL", "en_US.UTF-8")
        .env("LANG", "en_US.UTF-8")
        .args(args)
        .output()
        .expect("failed to run paycal")
}

fn temp_output_path(extension: &str) -> String {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time should move forward")
        .as_nanos();
    env::temp_dir()
        .join(format!("paycal_test_{timestamp}.{extension}"))
        .to_string_lossy()
        .into_owned()
}

#[test]
fn fractional_hours_work_in_both_argument_forms_and_all_formats() {
    for args in [vec!["--rate", "20", "--hours", "7.5"], vec!["20", "7.5"]] {
        for format in ["table", "csv", "json"] {
            let mut args = args.clone();
            args.extend(["--format", format]);
            let output = run_paycal(&args);
            assert!(output.status.success(), "{args:?}: {output:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            match format {
                "json" => {
                    let payload: serde_json::Value = serde_json::from_str(&stdout).unwrap();
                    assert_eq!(payload["metadata"]["schema_version"], 2);
                    assert_eq!(payload["metadata"]["hours_per_day"], "7.5");
                    assert_eq!(payload["results"][0]["weekly"], "750.00");
                    assert_eq!(payload["results"][0]["monthly"], "3250.00");
                    assert_eq!(payload["results"][0]["yearly"], "39000.00");
                }
                "csv" => {
                    assert!(stdout.contains("hours_per_day,7.5\n"));
                    assert!(stdout.contains("20,750.00,3250.00,39000.00\n"));
                }
                _ => assert!(stdout.contains("| 20.00 | 750.00 | 3,250.00 | 39,000.00 |")),
            }
        }
    }
}

#[test]
fn decimal_hours_validate_range_and_preserve_precision() {
    for hours in ["-0.1", "24.01", "abc", "NaN", "inf"] {
        for args in [vec!["20", hours], vec!["--rate", "20", "--hours", hours]] {
            let output = run_paycal(&args);
            assert!(!output.status.success(), "{args:?}");
            assert!(output.stdout.is_empty());
        }
    }
    for hours in ["0", "24", "0.00001", "23.99999"] {
        let output = run_paycal(&["20", hours, "--format", "json"]);
        assert!(output.status.success(), "{hours}: {output:?}");
        let payload: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(payload["metadata"]["hours_per_day"], hours);
    }
}

#[test]
fn exports_preserve_inputs_and_round_pay_with_midpoint_to_even() {
    let args = [
        "--rate",
        "1.005,1.015",
        "--hours",
        "1",
        "--days-per-week",
        "1",
        "--weeks-per-year",
        "1",
        "--months-per-year",
        "1.00001",
    ];
    let mut json_args = args.to_vec();
    json_args.extend(["--format", "json", "--currency", "USD", "--locale", "de-DE"]);
    let output = run_paycal(&json_args);
    assert!(output.status.success());
    let payload: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(payload["metadata"]["schema_version"], 2);
    assert_eq!(payload["schedule"]["months_per_year"], "1.00001");
    assert_eq!(payload["results"][0]["rate"], "1.005");
    assert_eq!(payload["results"][0]["weekly"], "1.00");
    assert_eq!(payload["results"][1]["weekly"], "1.02");
    let mut csv_args = args.to_vec();
    csv_args.extend(["--format", "csv", "--currency", "€", "--locale", "fr-FR"]);
    let output = run_paycal(&csv_args);
    assert!(output.status.success());
    let csv = String::from_utf8(output.stdout).unwrap();
    assert!(csv.starts_with("schema_version,2\n"));
    assert!(csv.contains("months_per_year,1.00001\n"));
    assert!(csv.contains("1.005,1.00,1.00,1.00\n"));
    assert!(csv.contains("1.015,1.02,1.01,1.02\n"));
}

#[test]
fn duplicate_inputs_are_rejected_instead_of_silently_overridden() {
    for args in [
        vec!["20", "--rate", "25"],
        vec!["20", "8", "--hours", "6"],
        vec!["20", "8", "5", "--days-per-week", "4"],
        vec!["20", "8", "5", "52", "--weeks-per-year", "48"],
        vec!["20", "8", "5", "52", "12", "--months-per-year", "13"],
        vec!["--rate", "20", "--rate", "25"],
        vec!["20", "--hours", "8", "--hours", "6"],
    ] {
        let output = run_paycal(&args);
        assert!(!output.status.success(), "{args:?}");
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8(output.stderr)
            .unwrap()
            .contains("cannot be used"));
    }
}

#[test]
fn unknown_options_and_missing_values_are_not_consumed_as_numbers() {
    for args in [
        vec!["--raet", "20"],
        vec!["20", "--unknown"],
        vec!["--rate", "--hours", "8"],
        vec!["20", "--days-per-week", "--format", "json"],
    ] {
        let output = run_paycal(&args);
        assert!(!output.status.success(), "{args:?}");
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(!stderr.contains("invalid rate"), "{stderr}");
        assert!(
            stderr.contains("unexpected argument") || stderr.contains("a value is required"),
            "{stderr}"
        );
    }
}

#[test]
fn mixed_arguments_fill_distinct_fields_without_shifting_positions() {
    let output = run_paycal(&[
        "20",
        "--hours",
        "6",
        "--days-per-week",
        "4",
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let payload: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(payload["metadata"]["hours_per_day"], "6");
}

#[test]
fn arithmetic_overflow_returns_errors_without_partial_output() {
    let max = "79228162514264337593543950335";
    let cases = [
        (
            vec!["--rate", "1", "--days-per-week", max],
            "hours per week",
        ),
        (vec!["--rate", max], "weekly pay"),
        (
            vec!["--rate", max, "--hours", "1", "--days-per-week", "1"],
            "yearly pay",
        ),
        (
            vec![
                "--rate",
                max,
                "--hours",
                "1",
                "--days-per-week",
                "1",
                "--weeks-per-year",
                "1",
                "--months-per-year",
                "0.1",
            ],
            "monthly pay",
        ),
    ];
    for (args, stage) in cases {
        for format in ["table", "csv", "json"] {
            let mut args = args.clone();
            args.extend(["--format", format]);
            let output = run_paycal(&args);
            assert_eq!(output.status.code(), Some(1), "{args:?}: {output:?}");
            assert!(output.stdout.is_empty());
            let stderr = String::from_utf8(output.stderr).unwrap();
            assert!(stderr.contains(stage), "{stderr}");
            assert!(stderr.contains("supported numeric range"), "{stderr}");
            assert!(!stderr.contains("panicked"), "{stderr}");
        }
    }
}

#[test]
fn overflow_preserves_existing_output_file() {
    let path = temp_output_path("json");
    fs::write(&path, "existing report").unwrap();
    let output = run_paycal(&[
        "--rate",
        "20,79228162514264337593543950335",
        "--format",
        "json",
        "--sort",
        "yearly",
        "--output",
        &path,
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert_eq!(fs::read_to_string(&path).unwrap(), "existing report");
    fs::remove_file(path).unwrap();
}

#[test]
fn omitted_hours_default_to_eight_and_explicit_hours_take_precedence() {
    for (args, hours) in [
        (vec!["--rate", "20"], 8),
        (vec!["20"], 8),
        (vec!["--rate", "20", "--hours", "6"], 6),
        (vec!["20", "6"], 6),
        (vec!["--rate", "20", "--hours", "0"], 0),
    ] {
        let mut args = args;
        args.extend(["--format", "json"]);
        let output = run_paycal(&args);
        assert!(output.status.success(), "{args:?}: {output:?}");
        let payload: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(payload["metadata"]["hours_per_day"], hours.to_string());
    }
}

#[test]
fn version_flags_succeed_without_calculation_arguments() {
    for flag in ["--version", "-V"] {
        let output = run_paycal(&[flag]);
        assert!(output.status.success(), "{flag}: {:?}", output);
        assert!(output.stderr.is_empty());
        assert_eq!(
            String::from_utf8(output.stdout).unwrap(),
            format!("paycal {}\n", env!("CARGO_PKG_VERSION"))
        );
    }
}

#[test]
fn every_help_example_runs_successfully() {
    let help = run_paycal(&["--help"]);
    let help = String::from_utf8(help.stdout).unwrap();
    let mut count = 0;
    for line in help.lines() {
        if let Some(args) = line.trim().strip_prefix("paycal ") {
            let output = run_paycal(&args.split_whitespace().collect::<Vec<_>>());
            assert!(output.status.success(), "{line}: {:?}", output);
            count += 1;
        }
    }
    assert!(count >= 9);
}

#[test]
fn all_calculation_options_work_together() {
    for sort in ["rate", "weekly", "monthly", "yearly"] {
        let path = temp_output_path("json");
        let output = run_paycal(&[
            "--rate",
            "25,20",
            "--hours",
            "8",
            "--format",
            "json",
            "--currency",
            "USD",
            "--locale",
            "de-DE",
            "--output",
            &path,
            "--sort",
            sort,
            "--days-per-week",
            "4",
            "--weeks-per-year",
            "48",
            "--months-per-year",
            "12",
        ]);
        assert!(output.status.success(), "{sort}: {:?}", output);
        assert!(output.stdout.is_empty());
        assert!(output.stderr.is_empty());
        let payload: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        fs::remove_file(path).unwrap();
        assert_eq!(payload["metadata"]["sort"], sort);
        assert_eq!(payload["schedule"]["days_per_week"], "4");
        assert_eq!(payload["schedule"]["weeks_per_year"], "48");
        assert_eq!(payload["schedule"]["months_per_year"], "12");
        assert_eq!(payload["results"][0]["rate"], "20");
        assert_eq!(payload["results"][0]["weekly"], "640.00");
        assert_eq!(payload["results"][0]["monthly"], "2560.00");
        assert_eq!(payload["results"][0]["yearly"], "30720.00");
    }
}

#[test]
fn help_output_succeeds() {
    let output = run_paycal(&["--help"]);

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be utf8");
    assert!(stdout.contains("Usage: paycal [OPTIONS]"));
    assert!(
        stdout.contains("--rate <RATE[,RATE...] >") || stdout.contains("--rate <RATE[,RATE...]>")
    );
    assert!(stdout.contains("--hours <HOURS_PER_DAY>"));
    assert!(stdout.contains("--format <FORMAT>"));
    assert!(stdout.contains("--currency <CURRENCY>"));
    assert!(stdout.contains("--locale <LOCALE>"));
    assert!(stdout.contains("--output <FILE>"));
    assert!(stdout.contains("--sort <FIELD>"));
}

#[test]
fn named_args_render_expected_table() {
    let output = run_paycal(&["--rate", "20", "--hours", "8"]);

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be utf8");
    assert!(stdout.contains("Rate"));
    assert!(stdout.contains("Weekly"));
    assert!(stdout.contains("Monthly"));
    assert!(stdout.contains("Yearly"));
    assert!(stdout.contains("| 20.00 | 800.00 | 3,466.67 | 41,600.00 |"));
    assert!(!stdout.contains("Hourly"));
}

#[test]
fn sorting_by_yearly_reorders_rows() {
    let output = run_paycal(&["--rate", "25,20,30", "--hours", "8", "--sort", "yearly"]);

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be utf8");
    let twenty = stdout
        .find("20.00 |   800.00 | 3,466.67 | 41,600.00")
        .unwrap();
    let twenty_five = stdout
        .find("25.00 | 1,000.00 | 4,333.33 | 52,000.00")
        .unwrap();
    let thirty = stdout
        .find("30.00 | 1,200.00 | 5,200.00 | 62,400.00")
        .unwrap();
    assert!(twenty < twenty_five && twenty_five < thirty);
}

#[test]
fn currency_code_formats_all_output_columns() {
    let output = run_paycal(&["--rate", "20,25", "--hours", "8", "--currency", "USD"]);

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be utf8");
    assert!(stdout.contains("Rate"));
    assert!(stdout.contains("Weekly"));
    assert!(stdout.contains("Monthly"));
    assert!(stdout.contains("Yearly"));
    assert!(stdout.contains("| USD 20.00 |   USD 800.00 | USD 3,466.67 | USD 41,600.00 |"));
    assert!(stdout.contains("| USD 25.00 | USD 1,000.00 | USD 4,333.33 | USD 52,000.00 |"));
}

#[test]
fn currency_symbol_formats_all_output_columns() {
    let output = run_paycal(&["--rate", "20", "--hours", "8", "--currency", "$"]);

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be utf8");
    assert!(stdout.contains("Rate"));
    assert!(stdout.contains("Weekly"));
    assert!(stdout.contains("Monthly"));
    assert!(stdout.contains("Yearly"));
    assert!(stdout.contains("| $20.00 | $800.00 | $3,466.67 | $41,600.00 |"));
}

#[test]
fn locale_flag_formats_table_output() {
    let output = run_paycal(&[
        "--rate",
        "1234.56",
        "--hours",
        "8",
        "--currency",
        "€",
        "--locale",
        "de-DE",
    ]);

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be utf8");
    assert!(stdout.contains("€1.234,56"));
    assert!(stdout.contains("€49.382,40"));
    assert!(stdout.contains("€213.990,40"));
    assert!(stdout.contains("€2.567.884,80"));
}

#[test]
fn csv_export_works() {
    let output = run_paycal(&["--rate", "20,25", "--hours", "8", "--format", "csv"]);

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be utf8");
    assert!(stdout.contains("format,csv"));
    assert!(stdout.contains("locale,en-US"));
    assert!(stdout.contains("hours_per_day,8"));
    assert!(stdout.contains("days_per_week,5"));
    assert!(stdout.contains("weeks_per_year,52"));
    assert!(stdout.contains("months_per_year,12"));
    assert!(stdout.contains("generated_at_unix_seconds,"));
    assert!(stdout.contains("rate,weekly,monthly,yearly"));
    assert!(stdout.contains("20,800.00,3466.67,41600.00"));
    assert!(stdout.contains("25,1000.00,4333.33,52000.00"));
}

#[test]
fn csv_export_includes_sort_metadata() {
    let output = run_paycal(&[
        "--rate", "25,20", "--hours", "8", "--format", "csv", "--sort", "rate",
    ]);

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be utf8");
    assert!(stdout.contains("sort,rate"));
    let twenty = stdout.find("20,800.00,3466.67,41600.00").unwrap();
    let twenty_five = stdout.find("25,1000.00,4333.33,52000.00").unwrap();
    assert!(twenty < twenty_five);
}

#[test]
fn csv_export_with_currency_works() {
    let output = run_paycal(&[
        "--rate",
        "20,25",
        "--hours",
        "8",
        "--format",
        "csv",
        "--currency",
        "USD",
    ]);

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be utf8");
    assert!(stdout.contains("currency,USD"));
    assert!(stdout.contains("20,800.00,3466.67,41600.00"));
}

#[test]
fn csv_export_ignores_locale_for_numeric_values() {
    let output = run_paycal(&[
        "--rate", "1234.56", "--hours", "8", "--format", "csv", "--locale", "de-DE",
    ]);

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be utf8");
    assert!(stdout.contains("locale,de-DE"));
    assert!(stdout.contains("days_per_week,5"));
    assert!(stdout.contains("1234.56,49382.40,213990.40,2567884.80"));
}

#[test]
fn json_export_works() {
    let output = run_paycal(&["--rate", "20,25", "--hours", "8", "--format", "json"]);

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be utf8");
    assert!(stdout.contains("\"metadata\""));
    assert!(stdout.contains("\"format\": \"json\""));
    assert!(stdout.contains("\"locale\": \"en-US\""));
    assert!(stdout.contains("\"hours_per_day\": \"8\""));
    assert!(stdout.contains("\"generated_at_unix_seconds\":"));
    assert!(stdout.contains("\"schedule\""));
    assert!(stdout.contains("\"results\""));
    assert!(stdout.contains("\"rate\": \"20\""));
    assert!(stdout.contains("\"yearly\": \"52000.00\""));
    assert!(!stdout.contains("\"hourly\""));
}

#[test]
fn json_export_includes_sort_metadata() {
    let output = run_paycal(&[
        "--rate", "25,20", "--hours", "8", "--format", "json", "--sort", "yearly",
    ]);

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be utf8");
    assert!(stdout.contains("\"sort\": \"yearly\""));
    assert!(stdout.contains("\"format\": \"json\""));
    let twenty = stdout.find("\"rate\": \"20\"").unwrap();
    let twenty_five = stdout.find("\"rate\": \"25\"").unwrap();
    assert!(twenty < twenty_five);
}

#[test]
fn json_export_with_currency_works() {
    let output = run_paycal(&[
        "--rate",
        "20,25",
        "--hours",
        "8",
        "--format",
        "json",
        "--currency",
        "USD",
    ]);

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be utf8");
    assert!(stdout.contains("\"currency\": \"USD\""));
    assert!(stdout.contains("\"hours_per_day\": \"8\""));
    assert!(stdout.contains("\"rate\": \"20\""));
    assert!(stdout.contains("\"yearly\": \"52000.00\""));
}

#[test]
fn json_export_ignores_locale_for_numeric_values() {
    let output = run_paycal(&[
        "--rate", "1234.56", "--hours", "8", "--format", "json", "--locale", "de-DE",
    ]);

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be utf8");
    assert!(stdout.contains("\"locale\": \"de-DE\""));
    assert!(stdout.contains("\"rate\": \"1234.56\""));
    assert!(stdout.contains("\"yearly\": \"2567884.80\""));
}

#[test]
fn output_file_writes_csv_and_suppresses_stdout() {
    let path = temp_output_path("csv");
    let output = run_paycal(&[
        "--rate", "20,25", "--hours", "8", "--format", "csv", "--output", &path,
    ]);

    assert!(output.status.success());
    assert!(output.stdout.is_empty());

    let written = fs::read_to_string(&path).expect("output file should exist");
    assert!(written.contains("format,csv"));
    assert!(written.contains("generated_at_unix_seconds,"));
    assert!(written.contains("rate,weekly,monthly,yearly"));
    assert!(written.contains("20,800.00,3466.67,41600.00"));

    let _ = fs::remove_file(path);
}

#[test]
fn positional_args_still_work() {
    let output = run_paycal(&["20,25", "8", "4", "48", "12"]);

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout should be utf8");
    assert!(stdout.contains("| 20.00 | 640.00 | 2,560.00 | 30,720.00 |"));
    assert!(stdout.contains("| 25.00 | 800.00 | 3,200.00 | 38,400.00 |"));
}

#[test]
fn invalid_input_shows_friendly_error() {
    let output = run_paycal(&["--rate", "-1", "--hours", "8"]);

    assert!(!output.status.success());

    let stderr = String::from_utf8(output.stderr).expect("stderr should be utf8");
    assert!(stderr.contains("Error: rate must be non-negative"));
}
