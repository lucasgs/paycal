use std::env;

use clap::{error::ErrorKind, CommandFactory, Parser, ValueEnum};
use rust_decimal::Decimal;

use crate::{PayInput, WorkSchedule};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum OutputFormat {
    Table,
    Csv,
    Json,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SortBy {
    Rate,
    Weekly,
    Monthly,
    Yearly,
}

#[derive(Debug, Clone, PartialEq, Parser)]
#[command(
    name = "paycal",
    version,
    about = "CLI pay calculator",
    long_about = None,
    after_help = "Examples:\n  paycal --rate 20 --hours 8\n  paycal --rate 20,25,30 --hours 8\n  paycal --rate 20,25 --hours 8 --currency USD\n  paycal --rate 1234.56 --hours 8 --locale de-DE\n  paycal --rate 20,25 --hours 8 --sort yearly\n  paycal --rate 20,25 --hours 8 --days-per-week 4 --weeks-per-year 48 --months-per-year 12\n  paycal --rate 20,25 --hours 8 --format csv\n  paycal --rate 20,25 --hours 8 --format json\n  paycal 20,25 8\n  cargo run -- --rate 20,25,30 --hours 8"
)]
struct CliArgs {
    /// Hourly rates, separated by commas (use a dot for decimals)
    #[arg(
        long,
        value_name = "RATE[,RATE...]",
        allow_negative_numbers = true,
        conflicts_with = "positional_rate"
    )]
    rate: Option<String>,
    /// Hours worked per day (decimals accepted), from 0 to 24 (default: 8)
    #[arg(
        long = "hours",
        value_name = "HOURS_PER_DAY",
        allow_negative_numbers = true,
        conflicts_with = "positional_hours_per_day"
    )]
    hours_per_day: Option<Decimal>,
    /// Output format
    #[arg(long, value_enum, default_value_t = OutputFormat::Table)]
    format: OutputFormat,
    /// Currency label or symbol to display; does not convert amounts
    #[arg(long, value_name = "CURRENCY")]
    currency: Option<String>,
    /// Table number formatting locale, e.g. en-US or de-DE (defaults to environment)
    #[arg(long, value_name = "LOCALE")]
    locale: Option<String>,
    /// Write output to a file instead of stdout
    #[arg(long, value_name = "FILE")]
    output: Option<String>,
    /// Sort rows in ascending order by this field
    #[arg(long, value_enum, value_name = "FIELD")]
    sort: Option<SortBy>,
    /// Working days per week (default: 5; positive decimals accepted)
    #[arg(
        long = "days-per-week",
        conflicts_with = "positional_days_per_week",
        value_name = "DAYS",
        allow_negative_numbers = true
    )]
    days_per_week: Option<Decimal>,
    /// Working weeks per year (default: 52; positive decimals accepted)
    #[arg(
        long = "weeks-per-year",
        conflicts_with = "positional_weeks_per_year",
        value_name = "WEEKS",
        allow_negative_numbers = true
    )]
    weeks_per_year: Option<Decimal>,
    /// Months per year (default: 12; positive decimals accepted)
    #[arg(
        long = "months-per-year",
        conflicts_with = "positional_months_per_year",
        value_name = "MONTHS",
        allow_negative_numbers = true
    )]
    months_per_year: Option<Decimal>,
    #[arg(
        value_name = "RATE[,RATE...]",
        hide = true,
        allow_negative_numbers = true
    )]
    positional_rate: Option<String>,
    #[arg(
        value_name = "HOURS_PER_DAY",
        hide = true,
        allow_negative_numbers = true
    )]
    positional_hours_per_day: Option<Decimal>,
    #[arg(
        value_name = "DAYS_PER_WEEK",
        hide = true,
        allow_negative_numbers = true
    )]
    positional_days_per_week: Option<Decimal>,
    #[arg(
        value_name = "WEEKS_PER_YEAR",
        hide = true,
        allow_negative_numbers = true
    )]
    positional_weeks_per_year: Option<Decimal>,
    #[arg(
        value_name = "MONTHS_PER_YEAR",
        hide = true,
        allow_negative_numbers = true
    )]
    positional_months_per_year: Option<Decimal>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CliAction {
    Help,
    Version,
    Calculate {
        inputs: Vec<PayInput>,
        schedule: WorkSchedule,
        format: OutputFormat,
        currency: Option<String>,
        locale: Option<String>,
        output: Option<String>,
        sort: Option<SortBy>,
    },
}

pub fn usage() -> String {
    let mut command = CliArgs::command();
    command.render_long_help().to_string()
}

pub fn read_args() -> Result<CliAction, String> {
    parse_args(env::args().skip(1))
}

pub fn parse_args<I>(args: I) -> Result<CliAction, String>
where
    I: IntoIterator<Item = String>,
{
    let argv: Vec<String> = std::iter::once("paycal".to_string()).chain(args).collect();

    let parsed = match CliArgs::try_parse_from(argv) {
        Ok(parsed) => parsed,
        Err(error) if error.kind() == ErrorKind::DisplayHelp => return Ok(CliAction::Help),
        Err(error) if error.kind() == ErrorKind::DisplayVersion => return Ok(CliAction::Version),
        Err(error) => return Err(error.to_string().trim().to_string()),
    };

    let rate_text = parsed.rate.or(parsed.positional_rate).ok_or_else(|| {
        "either --rate <RATE[,RATE...]> or positional <RATE[,RATE...]> is required".to_string()
    })?;
    let rates = parse_rates(&rate_text)?;

    let hours_per_day = parsed
        .hours_per_day
        .or(parsed.positional_hours_per_day)
        .unwrap_or(Decimal::from(8));
    if hours_per_day < Decimal::ZERO || hours_per_day > Decimal::from(24) {
        return Err("hours_per_day must be between 0 and 24".to_string());
    }

    let days_per_week = parsed
        .days_per_week
        .or(parsed.positional_days_per_week)
        .unwrap_or(Decimal::from(5));
    validate_positive_decimal(days_per_week, "days_per_week")?;

    let weeks_per_year = parsed
        .weeks_per_year
        .or(parsed.positional_weeks_per_year)
        .unwrap_or(Decimal::from(52));
    validate_positive_decimal(weeks_per_year, "weeks_per_year")?;

    let months_per_year = parsed
        .months_per_year
        .or(parsed.positional_months_per_year)
        .unwrap_or(Decimal::from(12));
    validate_positive_decimal(months_per_year, "months_per_year")?;

    let currency = parsed.currency.map(|value| value.trim().to_string());
    if matches!(currency.as_deref(), Some("")) {
        return Err("currency must not be empty".to_string());
    }

    let locale = parsed.locale.map(|value| value.trim().to_string());
    if matches!(locale.as_deref(), Some("")) {
        return Err("locale must not be empty".to_string());
    }

    let output = parsed.output.map(|value| value.trim().to_string());
    if matches!(output.as_deref(), Some("")) {
        return Err("output must not be empty".to_string());
    }

    let inputs = rates
        .into_iter()
        .map(|rate| PayInput {
            rate,
            hours_per_day,
        })
        .collect();

    Ok(CliAction::Calculate {
        inputs,
        schedule: WorkSchedule {
            days_per_week,
            weeks_per_year,
            months_per_year,
        },
        format: parsed.format,
        currency,
        locale,
        output,
        sort: parsed.sort,
    })
}

fn parse_rates(value: &str) -> Result<Vec<Decimal>, String> {
    let parts: Vec<&str> = value.split(',').map(str::trim).collect();
    if parts.is_empty() || parts.iter().any(|part| part.is_empty()) {
        return Err("rate must be a comma-separated list of numbers".to_string());
    }

    let mut rates = Vec::with_capacity(parts.len());
    for part in parts {
        let rate: Decimal = part
            .parse()
            .map_err(|_| format!("invalid rate '{part}' in comma-separated rate list"))?;
        if rate < Decimal::ZERO {
            return Err("rate must be non-negative".to_string());
        }
        rates.push(rate);
    }

    Ok(rates)
}

fn validate_positive_decimal(value: Decimal, name: &str) -> Result<(), String> {
    if value <= Decimal::ZERO {
        return Err(format!("{name} must be greater than 0"));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::{parse_args, CliAction, OutputFormat, SortBy};
    use crate::{PayInput, WorkSchedule};

    #[test]
    fn parse_help_flag() {
        let action = parse_args(["--help".to_string()]).unwrap();
        assert!(matches!(action, CliAction::Help));
    }

    #[test]
    fn parse_rejects_missing_args() {
        let err = parse_args(Vec::<String>::new()).unwrap_err();
        assert!(err
            .contains("either --rate <RATE[,RATE...]> or positional <RATE[,RATE...]> is required"));
    }

    #[test]
    fn parse_rejects_negative_rate() {
        let err = parse_args([
            "--rate".to_string(),
            "-1".to_string(),
            "--hours".to_string(),
            "8".to_string(),
        ])
        .unwrap_err();
        assert_eq!(err, "rate must be non-negative");
    }

    #[test]
    fn parse_rejects_invalid_rate() {
        let err = parse_args([
            "--rate".to_string(),
            "abc".to_string(),
            "--hours".to_string(),
            "8".to_string(),
        ])
        .unwrap_err();
        assert_eq!(err, "invalid rate 'abc' in comma-separated rate list");
    }

    #[test]
    fn parse_rejects_invalid_rate_list() {
        let err = parse_args([
            "--rate".to_string(),
            "20,,30".to_string(),
            "--hours".to_string(),
            "8".to_string(),
        ])
        .unwrap_err();
        assert_eq!(err, "rate must be a comma-separated list of numbers");
    }

    #[test]
    fn parse_rejects_invalid_hours() {
        let err = parse_args([
            "--rate".to_string(),
            "20".to_string(),
            "--hours".to_string(),
            "abc".to_string(),
        ])
        .unwrap_err();
        assert!(err.contains("invalid value 'abc' for '--hours <HOURS_PER_DAY>'"));
    }

    #[test]
    fn parse_rejects_unrealistic_hours() {
        let err = parse_args([
            "--rate".to_string(),
            "20".to_string(),
            "--hours".to_string(),
            "25".to_string(),
        ])
        .unwrap_err();
        assert_eq!(err, "hours_per_day must be between 0 and 24");
    }

    #[test]
    fn parse_accepts_named_args_with_defaults() {
        let action = parse_args([
            "--rate".to_string(),
            "20,25".to_string(),
            "--hours".to_string(),
            "8".to_string(),
        ])
        .unwrap();

        assert_eq!(
            action,
            CliAction::Calculate {
                inputs: vec![
                    PayInput {
                        rate: dec!(20.0),
                        hours_per_day: dec!(8),
                    },
                    PayInput {
                        rate: dec!(25.0),
                        hours_per_day: dec!(8),
                    },
                ],
                schedule: WorkSchedule::default(),
                format: OutputFormat::Table,
                currency: None,
                locale: None,
                output: None,
                sort: None,
            }
        );
    }

    #[test]
    fn parse_accepts_currency() {
        let action = parse_args([
            "--rate".to_string(),
            "20,25".to_string(),
            "--hours".to_string(),
            "8".to_string(),
            "--currency".to_string(),
            "USD".to_string(),
        ])
        .unwrap();

        assert_eq!(
            action,
            CliAction::Calculate {
                inputs: vec![
                    PayInput {
                        rate: dec!(20.0),
                        hours_per_day: dec!(8),
                    },
                    PayInput {
                        rate: dec!(25.0),
                        hours_per_day: dec!(8),
                    },
                ],
                schedule: WorkSchedule::default(),
                format: OutputFormat::Table,
                currency: Some("USD".to_string()),
                locale: None,
                output: None,
                sort: None,
            }
        );
    }

    #[test]
    fn parse_accepts_export_format() {
        let action = parse_args([
            "--rate".to_string(),
            "20,25".to_string(),
            "--hours".to_string(),
            "8".to_string(),
            "--format".to_string(),
            "csv".to_string(),
        ])
        .unwrap();

        assert_eq!(
            action,
            CliAction::Calculate {
                inputs: vec![
                    PayInput {
                        rate: dec!(20.0),
                        hours_per_day: dec!(8),
                    },
                    PayInput {
                        rate: dec!(25.0),
                        hours_per_day: dec!(8),
                    },
                ],
                schedule: WorkSchedule::default(),
                format: OutputFormat::Csv,
                currency: None,
                locale: None,
                output: None,
                sort: None,
            }
        );
    }

    #[test]
    fn parse_accepts_output_path() {
        let action = parse_args([
            "--rate".to_string(),
            "20,25".to_string(),
            "--hours".to_string(),
            "8".to_string(),
            "--output".to_string(),
            "report.csv".to_string(),
        ])
        .unwrap();

        assert_eq!(
            action,
            CliAction::Calculate {
                inputs: vec![
                    PayInput {
                        rate: dec!(20.0),
                        hours_per_day: dec!(8),
                    },
                    PayInput {
                        rate: dec!(25.0),
                        hours_per_day: dec!(8),
                    },
                ],
                schedule: WorkSchedule::default(),
                format: OutputFormat::Table,
                currency: None,
                locale: None,
                output: Some("report.csv".to_string()),
                sort: None,
            }
        );
    }

    #[test]
    fn parse_accepts_sort_field() {
        let action = parse_args([
            "--rate".to_string(),
            "20,25".to_string(),
            "--hours".to_string(),
            "8".to_string(),
            "--sort".to_string(),
            "yearly".to_string(),
        ])
        .unwrap();

        assert_eq!(
            action,
            CliAction::Calculate {
                inputs: vec![
                    PayInput {
                        rate: dec!(20.0),
                        hours_per_day: dec!(8),
                    },
                    PayInput {
                        rate: dec!(25.0),
                        hours_per_day: dec!(8),
                    },
                ],
                schedule: WorkSchedule::default(),
                format: OutputFormat::Table,
                currency: None,
                locale: None,
                output: None,
                sort: Some(SortBy::Yearly),
            }
        );
    }

    #[test]
    fn parse_accepts_custom_schedule_flags() {
        let action = parse_args([
            "--rate".to_string(),
            "20,25".to_string(),
            "--hours".to_string(),
            "8".to_string(),
            "--days-per-week".to_string(),
            "4".to_string(),
            "--weeks-per-year".to_string(),
            "48".to_string(),
            "--months-per-year".to_string(),
            "12".to_string(),
        ])
        .unwrap();

        assert_eq!(
            action,
            CliAction::Calculate {
                inputs: vec![
                    PayInput {
                        rate: dec!(20.0),
                        hours_per_day: dec!(8),
                    },
                    PayInput {
                        rate: dec!(25.0),
                        hours_per_day: dec!(8),
                    },
                ],
                schedule: WorkSchedule {
                    days_per_week: dec!(4.0),
                    weeks_per_year: dec!(48.0),
                    months_per_year: dec!(12.0),
                },
                format: OutputFormat::Table,
                currency: None,
                locale: None,
                output: None,
                sort: None,
            }
        );
    }

    #[test]
    fn parse_accepts_positional_args_for_backwards_compatibility() {
        let action = parse_args([
            "20,25".to_string(),
            "8".to_string(),
            "4".to_string(),
            "48".to_string(),
            "12".to_string(),
        ])
        .unwrap();

        assert_eq!(
            action,
            CliAction::Calculate {
                inputs: vec![
                    PayInput {
                        rate: dec!(20.0),
                        hours_per_day: dec!(8),
                    },
                    PayInput {
                        rate: dec!(25.0),
                        hours_per_day: dec!(8),
                    },
                ],
                schedule: WorkSchedule {
                    days_per_week: dec!(4.0),
                    weeks_per_year: dec!(48.0),
                    months_per_year: dec!(12.0),
                },
                format: OutputFormat::Table,
                currency: None,
                locale: None,
                output: None,
                sort: None,
            }
        );
    }

    #[test]
    fn parse_rejects_invalid_days_per_week() {
        let err = parse_args([
            "--rate".to_string(),
            "20".to_string(),
            "--hours".to_string(),
            "8".to_string(),
            "--days-per-week".to_string(),
            "0".to_string(),
        ])
        .unwrap_err();
        assert_eq!(err, "days_per_week must be greater than 0");
    }

    #[test]
    fn parse_rejects_invalid_weeks_per_year() {
        let err = parse_args([
            "--rate".to_string(),
            "20".to_string(),
            "--hours".to_string(),
            "8".to_string(),
            "--weeks-per-year".to_string(),
            "0".to_string(),
        ])
        .unwrap_err();
        assert_eq!(err, "weeks_per_year must be greater than 0");
    }

    #[test]
    fn parse_rejects_invalid_months_per_year() {
        let err = parse_args([
            "--rate".to_string(),
            "20".to_string(),
            "--hours".to_string(),
            "8".to_string(),
            "--months-per-year".to_string(),
            "0".to_string(),
        ])
        .unwrap_err();
        assert_eq!(err, "months_per_year must be greater than 0");
    }

    #[test]
    fn parse_accepts_decimal_rate() {
        let action = parse_args([
            "--rate".to_string(),
            "22.75,30.50".to_string(),
            "--hours".to_string(),
            "7".to_string(),
            "--format".to_string(),
            "json".to_string(),
        ])
        .unwrap();

        assert_eq!(
            action,
            CliAction::Calculate {
                inputs: vec![
                    PayInput {
                        rate: dec!(22.75),
                        hours_per_day: dec!(7),
                    },
                    PayInput {
                        rate: dec!(30.50),
                        hours_per_day: dec!(7),
                    },
                ],
                schedule: WorkSchedule::default(),
                format: OutputFormat::Json,
                currency: None,
                locale: None,
                output: None,
                sort: None,
            }
        );
    }

    #[test]
    fn parse_accepts_locale() {
        let action = parse_args([
            "--rate".to_string(),
            "20,25".to_string(),
            "--hours".to_string(),
            "8".to_string(),
            "--locale".to_string(),
            "de-DE".to_string(),
        ])
        .unwrap();

        assert_eq!(
            action,
            CliAction::Calculate {
                inputs: vec![
                    PayInput {
                        rate: dec!(20.0),
                        hours_per_day: dec!(8),
                    },
                    PayInput {
                        rate: dec!(25.0),
                        hours_per_day: dec!(8),
                    },
                ],
                schedule: WorkSchedule::default(),
                format: OutputFormat::Table,
                currency: None,
                locale: Some("de-DE".to_string()),
                output: None,
                sort: None,
            }
        );
    }

    #[test]
    fn parse_defaults_hours_to_eight() {
        for args in [vec!["--rate", "20,25"], vec!["20,25"]] {
            let action = parse_args(args.into_iter().map(str::to_string)).unwrap();
            let CliAction::Calculate { inputs, .. } = action else {
                panic!("expected calculation");
            };
            assert_eq!(inputs.len(), 2);
            assert!(inputs.iter().all(|input| input.hours_per_day == dec!(8)));
        }
    }
}
