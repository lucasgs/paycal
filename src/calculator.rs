use rust_decimal::Decimal;

/// Input values used to calculate pay across common time periods.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PayInput {
    pub rate: Decimal,
    pub hours_per_day: Decimal,
}

/// Configurable schedule assumptions used in pay calculations.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorkSchedule {
    pub days_per_week: Decimal,
    pub weeks_per_year: Decimal,
    pub months_per_year: Decimal,
}

impl Default for WorkSchedule {
    fn default() -> Self {
        Self {
            days_per_week: Decimal::from(5),
            weeks_per_year: Decimal::from(52),
            months_per_year: Decimal::from(12),
        }
    }
}

impl PayInput {
    /// Returns an error if any calculation exceeds the supported numeric range.
    /// Calculates hourly, weekly, monthly, and yearly pay using the default
    /// schedule assumptions of 5 work days per week, 52 weeks per year,
    /// and 12 months per year.
    pub fn calculate(self) -> Result<PayBreakdown, &'static str> {
        self.calculate_with_schedule(WorkSchedule::default())
    }

    /// Calculates hourly, weekly, monthly, and yearly pay using a caller-
    /// provided work schedule. Returns an error on overflow or nonpositive months.
    pub fn calculate_with_schedule(
        self,
        schedule: WorkSchedule,
    ) -> Result<PayBreakdown, &'static str> {
        let hours_per_week = self
            .hours_per_day
            .checked_mul(schedule.days_per_week)
            .ok_or("hours per week exceed the supported numeric range")?;

        let hourly = self.rate;
        let weekly = self
            .rate
            .checked_mul(hours_per_week)
            .ok_or("weekly pay exceeds the supported numeric range")?;
        let yearly = weekly
            .checked_mul(schedule.weeks_per_year)
            .ok_or("yearly pay exceeds the supported numeric range")?;
        if schedule.months_per_year <= Decimal::ZERO {
            return Err("months per year must be greater than zero");
        }
        let monthly = yearly
            .checked_div(schedule.months_per_year)
            .ok_or("monthly pay exceeds the supported numeric range")?;

        Ok(PayBreakdown {
            hourly,
            weekly,
            monthly,
            yearly,
        })
    }
}

/// Calculated pay values across common time periods.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PayBreakdown {
    pub hourly: Decimal,
    pub weekly: Decimal,
    pub monthly: Decimal,
    pub yearly: Decimal,
}

#[cfg(test)]
mod tests {
    use rust_decimal::Decimal;
    use rust_decimal_macros::dec;

    use super::{PayInput, WorkSchedule};

    #[test]
    fn calculates_fractional_hours_without_truncation() {
        let result = PayInput {
            rate: dec!(20),
            hours_per_day: dec!(7.5),
        }
        .calculate()
        .unwrap();
        assert_eq!(result.weekly, dec!(750));
        assert_eq!(result.monthly, dec!(3250));
        assert_eq!(result.yearly, dec!(39000));
    }

    #[test]
    fn rejects_nonpositive_months_without_panicking() {
        for months_per_year in [Decimal::ZERO, dec!(-1)] {
            let result = PayInput {
                rate: dec!(20),
                hours_per_day: dec!(8),
            }
            .calculate_with_schedule(WorkSchedule {
                months_per_year,
                ..WorkSchedule::default()
            });
            assert_eq!(result, Err("months per year must be greater than zero"));
        }
    }

    #[test]
    fn accepts_maximum_representable_pay() {
        let result = PayInput {
            rate: Decimal::MAX,
            hours_per_day: dec!(1),
        }
        .calculate_with_schedule(WorkSchedule {
            days_per_week: Decimal::ONE,
            weeks_per_year: Decimal::ONE,
            months_per_year: Decimal::ONE,
        })
        .unwrap();
        assert_eq!(result.weekly, Decimal::MAX);
        assert_eq!(result.yearly, Decimal::MAX);
        assert_eq!(result.monthly, Decimal::MAX);
    }

    #[test]
    fn calculate_round_case() {
        let data = PayInput {
            rate: dec!(10.0),
            hours_per_day: dec!(8),
        };

        let res = data.calculate().unwrap();

        assert_eq!(res.hourly, dec!(10.0));
        assert_eq!(res.weekly, dec!(400.0));
        assert_eq!(res.monthly.round_dp(2), dec!(1733.33));
        assert_eq!(res.yearly, dec!(20800.0));
    }

    #[test]
    fn calculate_complex_case() {
        let data = PayInput {
            rate: dec!(39.5),
            hours_per_day: dec!(8),
        };

        let res = data.calculate().unwrap();

        assert_eq!(res.hourly, dec!(39.5));
        assert_eq!(res.weekly, dec!(1580.0));
        assert_eq!(res.monthly.round_dp(2), dec!(6846.67));
        assert_eq!(res.yearly, dec!(82160.0));
    }

    #[test]
    fn calculate_zero_rate_case() {
        let data = PayInput {
            rate: dec!(0.0),
            hours_per_day: dec!(8),
        };

        let res = data.calculate().unwrap();

        assert_eq!(res.hourly, dec!(0.0));
        assert_eq!(res.weekly, dec!(0.0));
        assert_eq!(res.monthly, dec!(0.0));
        assert_eq!(res.yearly, dec!(0.0));
    }

    #[test]
    fn calculate_zero_hours_case() {
        let data = PayInput {
            rate: dec!(10.0),
            hours_per_day: dec!(0),
        };

        let res = data.calculate().unwrap();

        assert_eq!(res.hourly, dec!(10.0));
        assert_eq!(res.weekly, dec!(0.0));
        assert_eq!(res.monthly, dec!(0.0));
        assert_eq!(res.yearly, dec!(0.0));
    }

    #[test]
    fn calculate_with_custom_schedule() {
        let data = PayInput {
            rate: dec!(20.0),
            hours_per_day: dec!(8),
        };

        let res = data
            .calculate_with_schedule(WorkSchedule {
                days_per_week: dec!(4.0),
                weeks_per_year: dec!(48.0),
                months_per_year: dec!(12.0),
            })
            .unwrap();

        assert_eq!(res.hourly, dec!(20.0));
        assert_eq!(res.weekly, dec!(640.0));
        assert_eq!(res.monthly, dec!(2560.0));
        assert_eq!(res.yearly, dec!(30720.0));
    }

    #[test]
    fn calculate_decimal_rate_case() {
        let data = PayInput {
            rate: dec!(22.75),
            hours_per_day: dec!(7),
        };

        let res = data.calculate().unwrap();

        assert_eq!(res.hourly, dec!(22.75));
        assert_eq!(res.weekly, dec!(796.25));
        assert_eq!(res.monthly.round_dp(2), dec!(3450.42));
        assert_eq!(res.yearly, dec!(41405.00));
    }

    #[test]
    fn calculate_large_input_case() {
        let data = PayInput {
            rate: dec!(9999.99),
            hours_per_day: dec!(24),
        };

        let res = data.calculate().unwrap();

        assert_eq!(res.hourly, dec!(9999.99));
        assert_eq!(res.weekly, dec!(1199998.80));
        assert_eq!(res.monthly.round_dp(2), dec!(5199994.80));
        assert_eq!(res.yearly, dec!(62399937.60));
    }
}
