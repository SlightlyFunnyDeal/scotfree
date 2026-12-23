//! What the year reads from the plan into its accumulator - income,
//! expenses, Medicare surcharges, cliff costs - touching no balance.

use crate::engine::params::{Source, TaxParams};
use crate::engine::plan::{Cliff, Dollars, Income, IncomeKind, Plan};
use crate::engine::tax::{self, Earnings};

use super::resolve::{self, Resolver};
use super::year::{Simulation, YearAcc};
use super::{Taxes, residence, scale};

impl Simulation<'_> {
    pub(super) fn collect_income(&mut self, year: i16, params: &TaxParams, acc: &mut YearAcc) {
        for (i, income) in self.plan.income.iter().enumerate() {
            if !self.item_active(year, income.span()) {
                continue;
            }
            let stated = income.amount;
            let amount = stated.unwrap_or_else(|| self.derived_benefit(i, year));
            let factor = self.income_factor(income, year);
            let nominal = self.social_security_paid(i, year, scale(amount, factor));
            if nominal <= 0 {
                continue;
            }
            *acc.income.entry(income.id.clone()).or_default() += nominal;
            acc.cash += nominal;
            let owner = self.person_at(&income.owner);
            let (source, taxed) = match income.kind {
                IncomeKind::SocialSecurity => {
                    acc.taxed[owner].receive_benefit(nominal);
                    continue;
                }
                IncomeKind::Windfall => continue,
                IncomeKind::Salary => {
                    let pretax = scale(income.pretax.unwrap_or(0), factor);
                    acc.cash -= pretax;
                    acc.pretax += pretax;
                    let paid = nominal - pretax;
                    acc.payroll[owner] += Earnings {
                        covered: if income.social_security { paid } else { 0 },
                        medicare: paid,
                        self_employed: 0,
                    };
                    (Source::Wages, paid)
                }
                IncomeKind::SelfEmployment => {
                    acc.payroll[owner] += Earnings {
                        self_employed: scale(nominal, params.payroll.self_employment_share),
                        ..Earnings::default()
                    };
                    (Source::Other, nominal)
                }
                IncomeKind::Pension => (Source::Pension, nominal),
                IncomeKind::Annuity | IncomeKind::Rental | IncomeKind::Other => {
                    (Source::Other, nominal)
                }
            };
            if self.is_state_exempt(income, year) {
                acc.taxed[owner].add_exempt(taxed);
            } else {
                acc.tax(owner, source, taxed);
            }
        }
    }

    /// Whether the state lived in through `year` is one `income` names as
    /// leaving it untaxed.
    fn is_state_exempt(&self, income: &Income, year: i16) -> bool {
        !income.state_exempt.is_empty()
            && residence::state_in(self.plan, &self.resolver, year)
                .is_some_and(|state| income.state_exempt.iter().any(|code| code == state))
    }

    pub(super) fn collect_expenses(&mut self, year: i16, acc: &mut YearAcc) {
        for (i, expense) in self.plan.expenses.iter().enumerate() {
            if !self.item_active(year, expense.span()) {
                continue;
            }
            let amount = resolve::phased_amount(expense.amount, &self.phases[i], year);
            let spent = (amount * self.cola_factor(expense.cola, year)).round() as Dollars;
            acc.expenses += spent;
            if spent != 0 {
                acc.spending.insert(expense.id.clone(), spent);
            }
            if expense.essential {
                acc.essential += spent;
            } else if expense.is_flexible() {
                acc.flexible += spent;
            }
            if expense.medical {
                acc.medical += spent;
            }
        }
    }

    /// IRMAA surcharges for every covered person, from the household MAGI
    /// two years back; nothing without an opted-in `[medicare]` section.
    pub(super) fn collect_medicare(&mut self, year: i16, params: &TaxParams, acc: &mut YearAcc) {
        let Some(medicare) = &self.plan.medicare else {
            return;
        };
        let covered = super::covered_count(self.plan, year);
        if covered == 0 {
            return;
        }
        let per_person = tax::irmaa_surcharge(
            params,
            self.plan.household.filing,
            self.magi_lookback[0],
            medicare.part_d,
        );
        acc.medicare += per_person * covered as Dollars;
    }

    /// The cliff costs the year's MAGI incurs, thresholds and costs
    /// escalated per item. Recomputed inside the settle iteration because
    /// paying a cliff can force withdrawals that raise MAGI further.
    pub(super) fn cliff_costs(&self, year: i16, taxes: &Taxes) -> Dollars {
        self.plan
            .cliffs
            .iter()
            .filter_map(|cliff| {
                let is_active = is_cliff_active(
                    self.plan,
                    &self.resolver,
                    self.default_cliff_end,
                    cliff,
                    year,
                );
                let factor = self.cola_factor(cliff.cola, year);
                (is_active && taxes.magi > scale(cliff.magi_over, factor))
                    .then(|| scale(cliff.cost, factor))
            })
            .sum()
    }
}

pub(super) fn seed_magi_lookback(plan: &Plan) -> [Dollars; 2] {
    let mut lookback = [0; 2];
    if let Some(medicare) = &plan.medicare {
        // Entries are oldest first, so they fill the newest slots.
        for (slot, &magi) in lookback
            .iter_mut()
            .rev()
            .zip(medicare.prior_magi.iter().rev())
        {
            *slot = magi;
        }
    }
    lookback
}

/// Whether the cliff's window is open in `year`, shared by the projection
/// and the optimizer's ceilings so the two cannot diverge.
pub(super) fn is_cliff_active(
    plan: &Plan,
    resolver: &Resolver,
    default_end: i16,
    cliff: &Cliff,
    year: i16,
) -> bool {
    if cliff.end.is_none() && year > default_end {
        return false;
    }
    resolver.is_active(plan, year, cliff.span())
}

/// A cliff with no `end` lapses when the youngest person reaches Medicare
/// age - the marketplace window closes with the last enrollee.
pub(super) fn default_cliff_end(plan: &Plan) -> i16 {
    super::latest_birthday_year(plan, tax::MEDICARE_AGE) - 1
}
