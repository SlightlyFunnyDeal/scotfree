//! What a state takes: its income tax and its excise on gains. The rule
//! shape lives here; each state's values come from
//! [`crate::engine::params::StateParams`].

use super::{is_age_reached, walk_brackets};
use crate::engine::params::{
    Exclusion, FederalTaxSubtraction, IncomeLoss, IncomeTest, PerStatus, Source, StateParams,
};
use crate::engine::plan::{Dollars, FilingStatus, PlanDate};

const SOURCES: usize = Source::ALL.len();
const GAINS: usize = Source::Gains as usize;

/// What a person holds from each source, as a state's rows whittle it down.
type Held = [Dollars; SOURCES];

/// The age from which a state's table adds to a person's deduction or
/// credit, as the federal standard deduction does.
const ADDITION_AGE: f64 = 65.0;

/// One person's taxable ordinary income in a year, by where it came from.
#[derive(Debug, Clone, PartialEq)]
pub struct PersonIncome {
    birth: PlanDate,
    by_source: Held,
    /// Their Social Security benefit, taxable or not.
    benefit: Dollars,
    /// What the year's state leaves out whatever its table says.
    exempt: Dollars,
}

impl PersonIncome {
    /// Someone born on `birth`, which an age a state's table names is
    /// counted from, who has received nothing yet.
    #[must_use]
    pub fn new(birth: PlanDate) -> Self {
        Self {
            birth,
            by_source: [0; SOURCES],
            benefit: 0,
            exempt: 0,
        }
    }

    /// Adds `amount` to the Social Security benefit they received, which is
    /// no part of [`PersonIncome::total`].
    pub fn receive_benefit(&mut self, amount: Dollars) {
        self.benefit += amount;
    }

    /// Adds `amount`, which may be negative, to what came from `source`.
    pub fn add(&mut self, source: Source, amount: Dollars) {
        self.by_source[source as usize] += amount;
    }

    /// Adds `amount` to their income as none of the state's: its tax leaves
    /// it out, and it fills none of what an exclusion's cap allows.
    pub fn add_exempt(&mut self, amount: Dollars) {
        self.exempt += amount;
    }

    /// The Social Security benefit they received, taxable or not.
    #[must_use]
    pub const fn benefit(&self) -> Dollars {
        self.benefit
    }

    /// The income from every source together, what the state leaves out
    /// with it.
    #[must_use]
    pub fn total(&self) -> Dollars {
        self.by_source.iter().sum::<Dollars>() + self.exempt
    }
}

/// What a year's state income tax is figured from.
#[derive(Debug)]
pub struct StateIncome<'a> {
    /// The calendar year, which the ages a state's table names are read in.
    pub year: i16,
    /// The household's people, each with their taxable ordinary income.
    pub people: &'a [PersonIncome],
    /// Realized long-term gains.
    pub gains: Dollars,
    /// The federally taxable share of Social Security.
    pub taxable_social_security: Dollars,
    /// What was paid into tax-deferred accounts and deducted: pre-tax
    /// deferrals, and the traditional IRA contributions the year's MAGI let
    /// be deducted.
    pub deferred: Dollars,
    /// Federal income tax: on ordinary income and on gains, and the
    /// additional taxes on early withdrawals.
    pub federal_tax: Dollars,
    /// Federal adjusted gross income: the figure
    /// [`Taxes::magi`](crate::engine::project::Taxes::magi) reports.
    pub agi: Dollars,
}

/// What a state takes in a year. Its income tax is on what each person's
/// ordinary income leaves once the state's exclusions are taken out of it, the
/// taxable share of Social Security with it where the state taxes that, less
/// what was deferred where the state follows that, its deduction, and the
/// federal tax it lets be subtracted; and on gains, but for the share it
/// leaves untaxed, at the same rates or their own. Its credit for each person
/// comes off that tax and is never refunded. Its excise on gains is added.
#[must_use]
pub fn state_tax(state: &StateParams, status: FilingStatus, income: &StateIncome) -> Dollars {
    let left = left_of(state, status, income);
    let own = left.ordinary + left.gains;
    let taxable = left.ordinary
        - deduction_of(state, status, income, own)
        - subtracted_of(state, status, income);
    let walked = walked_of(state, status, taxable, left.gains);
    (walked - credit_of(state, status, income, own)).max(0) + excise_of(state, income.gains)
}

/// Tax on `taxable` and on the `gains` stacked on it, which a deduction the
/// rest does not use up reaches.
fn walked_of(
    state: &StateParams,
    status: FilingStatus,
    taxable: Dollars,
    gains: Dollars,
) -> Dollars {
    let brackets = state.brackets.for_status(status);
    match &state.gains_brackets {
        Some(own) if gains > 0 => {
            let own = own.for_status(status);
            let stacked = walk_brackets(own, taxable + gains) - walk_brackets(own, taxable);
            walk_brackets(brackets, taxable) + stacked
        }
        _ => walk_brackets(brackets, taxable + gains),
    }
}

/// Each person's part of the household's taxable Social Security, by what
/// each received; the first's where no one's is recorded. Nothing where the
/// state taxes none.
fn benefits_of(state: &StateParams, income: &StateIncome) -> Vec<Dollars> {
    let mut left = if state.taxes_social_security {
        income.taxable_social_security
    } else {
        0
    };
    let mut received: Dollars = income.people.iter().map(|person| person.benefit).sum();
    let part = |person: &PersonIncome| {
        let part = (left * person.benefit).checked_div(received).unwrap_or(0);
        left -= part;
        received -= person.benefit;
        part
    };
    let mut parts: Vec<Dollars> = income.people.iter().map(part).collect();
    if let Some(first) = parts.first_mut() {
        *first += left;
    }
    parts
}

fn share_of(amount: Dollars, share: f64) -> Dollars {
    (amount as f64 * share).round() as Dollars
}

/// The share of something `test` leaves at the household's income, or at its
/// `own` income in the state: all of it where there is no test.
fn kept_of(
    test: Option<&IncomeTest>,
    status: FilingStatus,
    income: &StateIncome,
    own: Dollars,
) -> f64 {
    let Some(test) = test else {
        return 1.0;
    };
    let tested = if test.state_income {
        own
    } else if test.less_social_security {
        income.agi - income.taxable_social_security
    } else {
        income.agi
    };
    match &test.loss {
        IncomeLoss::Band(bands) => 1.0 - bands.get(status).position(tested),
        IncomeLoss::Steps(steps) => {
            let passed = steps.for_status(status).iter().rev();
            let mut passed = passed.skip_while(|step| tested <= step.over);
            passed.next().map_or(1.0, |step| step.kept)
        }
    }
}

fn deduction_of(
    state: &StateParams,
    status: FilingStatus,
    income: &StateIncome,
    own: Dollars,
) -> Dollars {
    if is_over(state.deduction_until_agi, status, income.agi) {
        return 0;
    }
    let added = added_at_65(state.deduction_at_65.get(status), income);
    let (tested, apart) = if state.deduction_at_65_kept {
        (0, added)
    } else {
        (added, 0)
    };
    let whole = state.deduction.get(status) + tested;
    let least = state.deduction_at_least.get(status).min(whole);
    let kept = kept_of(state.deduction_phase_out.as_ref(), status, income, own);
    least + share_of(whole - least, kept) + apart
}

/// What the people old enough add between them, at `each`.
fn added_at_65(each: Dollars, income: &StateIncome) -> Dollars {
    if each == 0 {
        return 0;
    }
    let people = income.people.iter();
    let aged = people.filter(|person| is_age_reached(person.birth, ADDITION_AGE, income.year));
    each * aged.count() as Dollars
}

fn is_over(until_agi: Option<PerStatus<Dollars>>, status: FilingStatus, agi: Dollars) -> bool {
    until_agi.is_some_and(|limit| agi > limit.get(status))
}

fn subtracted_of(state: &StateParams, status: FilingStatus, income: &StateIncome) -> Dollars {
    let subtraction = state.federal_tax_subtraction.as_ref();
    subtraction.map_or(0, |subtraction| {
        income
            .federal_tax
            .min(cap_at(subtraction, status, income.agi))
    })
}

/// The cap an AGI leaves, without limit where the state sets none: whole under
/// the band, and less by one part in `steps` at its foot and at each even step
/// up to its top.
fn cap_at(subtraction: &FederalTaxSubtraction, status: FilingStatus, agi: Dollars) -> Dollars {
    let Some(cap) = subtraction.cap else {
        return Dollars::MAX;
    };
    let band = subtraction.phase_out.map(|bands| bands.get(status));
    let Some(band) = band.filter(|band| agi >= band.from) else {
        return cap;
    };
    let steps = Dollars::from(subtraction.steps.get());
    let width = (band.to - band.from).max(1);
    let lost = (1 + (agi - band.from) * (steps - 1) / width).min(steps);
    cap * (steps - lost) / steps
}

fn credit_of(
    state: &StateParams,
    status: FilingStatus,
    income: &StateIncome,
    own: Dollars,
) -> Dollars {
    let Some(credit) = &state.exemption_credit else {
        return 0;
    };
    if is_over(credit.until_agi, status, income.agi) {
        return 0;
    }
    let whole =
        credit.per_person * income.people.len() as Dollars + added_at_65(credit.at_65, income);
    share_of(
        whole,
        kept_of(credit.phase_out.as_ref(), status, income, own),
    )
}

fn excise_of(state: &StateParams, gains: Dollars) -> Dollars {
    let excise = state.gains_excise.as_ref();
    excise.map_or(0, |excise| {
        walk_brackets(&excise.brackets, gains - excise.deduction)
    })
}

/// What the state's rows leave to tax, before its deduction.
struct Left {
    /// The people's ordinary income and their taxable Social Security, less
    /// what was deferred where the state follows that.
    ordinary: Dollars,
    gains: Dollars,
}

/// What the state's rows leave of the people's ordinary income, their taxable
/// Social Security and the gains. Each row takes from what the ones before it
/// left, and no more than a source holds, so one that reduces income is left
/// as it is.
fn left_of(state: &StateParams, status: FilingStatus, income: &StateIncome) -> Left {
    let deferred = if state.taxes_deferrals {
        0
    } else {
        income.deferred
    };
    let mut held = held_of(state, income);
    for row in &state.exclusions {
        if row.from_year.is_some_and(|year| income.year < year) {
            continue;
        }
        let own = held.iter().flatten().sum::<Dollars>() - deferred;
        let kept = kept_of(row.phase_out.as_ref(), status, income, own);
        leave_untaxed(row, status, income, kept, &mut held);
    }
    let gains: Dollars = held.iter().map(|held| held[GAINS]).sum();
    Left {
        ordinary: held.iter().flatten().sum::<Dollars>() - gains - deferred,
        gains,
    }
}

/// What each person holds before any row: their own income, their part of the
/// benefits the state taxes, and an even part of the gains it does.
fn held_of(state: &StateParams, income: &StateIncome) -> Vec<Held> {
    let mut gains = income.gains - share_of(income.gains.max(0), state.gains_untaxed);
    let mut sharing = income.people.len() as Dollars;
    let people = income.people.iter().zip(benefits_of(state, income));
    people
        .map(|(person, benefits)| {
            let mut held = person.by_source;
            held[Source::SocialSecurity as usize] += benefits;
            held[GAINS] = gains / sharing;
            gains -= held[GAINS];
            sharing -= 1;
            held
        })
        .collect()
}

/// Takes what `row` leaves untaxed out of what each person old enough holds,
/// `kept` of it: up to a cap of their own, or, pooled, up to what the ones
/// before them left of all their caps together.
fn leave_untaxed(
    row: &Exclusion,
    status: FilingStatus,
    income: &StateIncome,
    kept: f64,
    held: &mut [Held],
) {
    let is_old_enough = |person: &PersonIncome| {
        row.from_age
            .is_none_or(|age| is_age_reached(person.birth, age, income.year))
    };
    let cap_of = |person: &PersonIncome| {
        let benefit = if row.less_social_security {
            person.benefit
        } else {
            0
        };
        let less = |cap: PerStatus<Dollars>| (cap.get(status) - benefit).max(0);
        row.cap.map_or(Dollars::MAX, less)
    };
    let aged = income.people.iter().filter(|person| is_old_enough(person));
    let mut pool = aged.map(cap_of).fold(0, Dollars::saturating_add);
    for (person, held) in income.people.iter().zip(held) {
        if !is_old_enough(person) {
            continue;
        }
        let reached = || row.sources.iter().flat_map(|&source| held_as(source));
        let all: Dollars = reached().map(|at| held[at].max(0)).sum();
        let whole = row.share.map_or(all, |share| share_of(all, share));
        let whole = whole.min(if row.pooled { pool } else { cap_of(person) });
        pool -= whole;
        let mut untaxed = share_of(whole, kept);
        for at in reached() {
            let taken = held[at].clamp(0, untaxed);
            held[at] -= taken;
            untaxed -= taken;
        }
    }
}

/// Where income an exclusion's `source` names is recorded: a distribution is
/// one from any account, a workplace plan's too.
fn held_as(source: Source) -> impl Iterator<Item = usize> {
    let workplace = (source == Source::Distribution).then_some(Source::WorkplaceDistribution);
    std::iter::once(source)
        .chain(workplace)
        .map(|each| each as usize)
}
