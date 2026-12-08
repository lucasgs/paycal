# paycal

CLI pay calculator.

Calculations that exceed the supported decimal range return an error without
printing partial results or overwriting the output file. Library calculation
methods return a `Result` so callers can handle arithmetic errors.

## Installation

First, install [Rust](https://www.rust-lang.org/tools/install).

Then clone this repo and run the CLI with your parameters.

## Usage

Preferred named-flag form:

```bash
cargo run -- --rate 20 --hours 8
```

Hours accept decimals from 0 to 24, using a dot separator, e.g.
`paycal --rate 20 --hours 7.5` or `paycal 20 7.5`.
Hours default to 8 per day when omitted, in both named and positional forms:

```bash
cargo run -- --rate 20
cargo run -- 20
```

Argument rules:

- Positional fields always mean `rate hours days weeks months`, in that order.
- Named and positional arguments can fill different fields, e.g. `paycal 20 --hours 6`.
- Supplying the same field twice, including once positionally and once by flag,
  is an error. Named flags do not shift positional fields.
- Repeated flags, unknown options, and missing option values are errors.

Export contract (schema version 2):

- CSV/JSON use a dot decimal separator, without grouping or currency prefixes.
  Currency and locale remain metadata; table output uses them for display.
- JSON decimals, including `metadata.hours_per_day`, are strings to avoid floating-point precision loss.
  Schema version 2 changes hours from the version 1 integer to a decimal string;
  CSV hours can also contain fractional values. Library `PayInput.hours_per_day`
  now uses `Decimal` instead of `u8`.
- Rates and schedule values preserve input precision, removing trailing zeros.
  Weekly, monthly, and yearly amounts round to two decimals, with midpoint ties
  rounded to the nearest even digit. Calculations use unrounded intermediate values.
- JSON stores `schema_version` in metadata. CSV begins with `schema_version,2`,
  followed by metadata records, then the `rate,weekly,monthly,yearly` header and data.
  CSV uses commas and quotes fields containing commas, quotes, or newlines.
- This replaces the previous unversioned, localized export values. Consumers should
  check the schema version before reading results.

Multi-rate with shared hours:

```bash
cargo run -- --rate 20,25,30 --hours 8
```

Sort comparison rows:

```bash
cargo run -- --rate 25,20,30 --hours 8 --sort yearly
cargo run -- --rate 25,20,30 --hours 8 --sort rate
```

Add an optional currency label or symbol:

```bash
cargo run -- --rate 20,25 --hours 8 --currency USD
cargo run -- --rate 20,25 --hours 8 --currency $
```

Override locale-aware number formatting:

```bash
cargo run -- --rate 1234.56 --hours 8 --locale en-US
cargo run -- --rate 1234.56 --hours 8 --currency € --locale de-DE
```

Optional schedule flags:

```bash
cargo run -- --rate 20,25 --hours 8 --days-per-week 4 --weeks-per-year 48 --months-per-year 12
```

Export as CSV or JSON:

```bash
cargo run -- --rate 20,25 --hours 8 --format csv
cargo run -- --rate 20,25 --hours 8 --format json
```

Write output directly to a file:

```bash
cargo run -- --rate 20,25 --hours 8 --format csv --output report.csv
cargo run -- --rate 20,25 --hours 8 --format json --output report.json
```

Backwards-compatible positional form still works:

```bash
cargo run -- 20 8
cargo run -- 20,25 8
cargo run -- 20,25 8 4 48 12
```

You can also see the built-in help output:

```bash
cargo run -- --help
```

## Examples

Locale-aware table output:

```bash
cargo run -- --rate 1234.56 --hours 8 --currency € --locale de-DE
```

```text
+-------------+--------------+---------------+-----------------+
|        Rate |       Weekly |       Monthly |          Yearly |
+-------------+--------------+---------------+-----------------+
|   €1.234,56 |   €49.382,40 |   €213.990,40 |   €2.567.884,80 |
+-------------+--------------+---------------+-----------------+
```

Sorted table output:

```bash
cargo run -- --rate 25,20,30 --hours 8 --sort yearly
```

```text
+-------+----------+----------+-----------+
|  Rate |   Weekly |  Monthly |    Yearly |
+-------+----------+----------+-----------+
| 20.00 |   800.00 | 3,466.67 | 41,600.00 |
| 25.00 | 1,000.00 | 4,333.33 | 52,000.00 |
| 30.00 | 1,200.00 | 5,200.00 | 62,400.00 |
+-------+----------+----------+-----------+
```

CSV output with metadata:

```bash
cargo run -- --rate 25,20 --hours 8 --format csv --sort rate
```

```text
schema_version,2
format,csv
locale,en-US
hours_per_day,8
days_per_week,5
weeks_per_year,52
months_per_year,12
generated_at_unix_seconds,1712345678
sort,rate
rate,weekly,monthly,yearly
20,800.00,3466.67,41600.00
25,1000.00,4333.33,52000.00
```

JSON output with metadata:

```bash
cargo run -- --rate 25,20 --hours 8 --format json --sort yearly
```

```json
{
  "metadata": {
    "schema_version": 2,
    "format": "json",
    "locale": "en-US",
    "hours_per_day": "8",
    "generated_at_unix_seconds": 1712345678,
    "sort": "yearly"
  },
  "schedule": {
    "days_per_week": "5",
    "weeks_per_year": "52",
    "months_per_year": "12"
  },
  "results": [
    {
      "rate": "20",
      "weekly": "800.00",
      "monthly": "3466.67",
      "yearly": "41600.00"
    },
    {
      "rate": "25",
      "weekly": "1000.00",
      "monthly": "4333.33",
      "yearly": "52000.00"
    }
  ]
}
```

## Test

Run the test suite with:

```bash
cargo test
```
