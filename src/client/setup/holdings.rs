//! What the household holds, saves, is paid and spends, written as plan
//! TOML: its residency, accounts, workplace saving and match, pensions and
//! expenses.

use std::fmt::Write as _;

use crate::engine::plan::{AccountKind, Dollars, IncomeKind, Payer};

use super::generate::{LIVING_ID, Member, living};
use super::{CASH_ID, LifeStage, SetupAnswers, is};

/// What a new invested account holds: a balanced mix, so the market tools
/// have something to vary from the first run.
const STARTING_MIX: &str = "{ stocks = 0.6, bonds = 0.4 }";

/// The state the household lives in from the plan's start, where it named
/// one.
pub(super) fn write_residency(toml: &mut String, state: Option<&str>) {
    let Some(state) = state.filter(|state| !state.is_empty()) else {
        return;
    };
    let _ = write!(
        toml,
        "\n[[residency]]\ncountry = \"us\"\nstate = {}\n",
        toml::Value::String(state.to_owned())
    );
}

fn write_account(toml: &mut String, id: &str, kind: AccountKind, owner: &str, balance: Dollars) {
    let _ = write!(
        toml,
        "\n[[accounts]]\nid = \"{id}\"\nkind = \"{}\"\nowner = \"{owner}\"\nbalance = {}\n",
        kind.as_str(),
        balance.max(0)
    );
    if kind != AccountKind::Cash {
        let _ = writeln!(toml, "allocation = {STARTING_MIX}");
    }
}

/// The cash account surplus sweeps into, each person's accounts of the
/// kinds the household holds, and the household's own.
pub(super) fn write_accounts(toml: &mut String, answers: &SetupAnswers, members: &[Member]) {
    let Some(first) = members.first() else {
        return;
    };
    let held = |flag, balance: Option<Dollars>| is(flag).then(|| balance.unwrap_or_default());
    let cash = held(answers.has_cash, answers.cash).unwrap_or_default();
    write_account(toml, CASH_ID, AccountKind::Cash, &first.id, cash);
    for member in members {
        let held = &member.held;
        if let Some(balance) = held.workplace {
            write_account(
                toml,
                &member.deferred_account(),
                AccountKind::K401k,
                &member.id,
                balance,
            );
        }
        if let Some(balance) = held.ira {
            write_account(
                toml,
                &format!("{}-ira", member.id),
                AccountKind::Ira,
                &member.id,
                balance,
            );
        }
        if let Some(balance) = held.roth {
            let id = format!("{}-roth", member.id);
            write_account(toml, &id, AccountKind::Ira, &member.id, balance);
            let _ = writeln!(toml, "roth = true");
        }
    }
    if let Some(balance) = held(answers.has_hsa, answers.hsa) {
        write_account(toml, "hsa", AccountKind::Hsa, &first.id, balance);
    }
    if let Some(balance) = held(answers.has_brokerage, answers.brokerage) {
        write_account(
            toml,
            "brokerage",
            AccountKind::Brokerage,
            &first.id,
            balance,
        );
    }
}

/// What each working person puts into their workplace plan as a share of
/// their salary, and their employer's match on it, both ending with the
/// salary.
pub(super) fn write_contributions(toml: &mut String, members: &[Member]) {
    for member in members.iter().filter(|member| member.salary > 0) {
        let held = &member.held;
        if held.workplace.is_none() {
            continue;
        }
        let ending = format!(
            "of = \"{}\"\nend = {{ event = \"{}\", offset = -1 }}\n",
            member.salary_id(),
            member.retire_event()
        );
        let to = member.deferred_account();
        if let Some(rate) = held.saving.filter(|rate| *rate > 0.0) {
            let _ = write!(
                toml,
                "\n[[contributions]]\nid = \"{to}-saving\"\nto = \"{to}\"\nrate = {rate}\n{ending}"
            );
        }
        if let Some((rate, up_to)) = held.matched {
            let _ = write!(
                toml,
                "\n[[contributions]]\nid = \"{to}-match\"\nto = \"{to}\"\nby = \"{}\"\nmatch = {{ rate = {rate}, up_to = {up_to} }}\n{ending}",
                Payer::Employer.as_str()
            );
        }
    }
}

/// Each pension a person expects, from the age they gave or from the
/// plan's first year where they are past it.
pub(super) fn write_pensions(toml: &mut String, members: &[Member], start_year: i16) {
    for member in members {
        let Some((amount, age)) = member.held.pension.filter(|(amount, _)| *amount > 0) else {
            continue;
        };
        let _ = write!(
            toml,
            "\n[[income]]\nid = \"pension-{}\"\nkind = \"{}\"\nowner = \"{}\"\namount = {amount}\n",
            member.id,
            IncomeKind::Pension.as_str(),
            member.id
        );
        let _ = if start_year - member.birth.year() >= i16::from(age) {
            writeln!(toml, "start = {{ date = {start_year:04}-01-01 }}")
        } else {
            writeln!(toml, "start = {{ age = {age}, owner = \"{}\" }}", member.id)
        };
    }
}

/// The household's spending: an expense for each category above nothing
/// where it was given by category, otherwise the one living expense.
pub(super) fn write_expenses(
    toml: &mut String,
    answers: &SetupAnswers,
    members: &[Member],
    stage: LifeStage,
) {
    let categories = [
        ("home", "Home", answers.spending_home),
        ("food", "Food", answers.spending_food),
        ("health", "Health", answers.spending_health),
        ("transport", "Transport", answers.spending_transport),
        ("other", "Everything else", answers.spending_other),
    ];
    let by_category = is(answers.spending_by_category);
    let given: Vec<_> = (categories.iter())
        .filter_map(|(id, name, amount)| Some((id, name, amount.filter(|amount| *amount > 0)?)))
        .collect();
    if by_category && !given.is_empty() {
        for (id, name, amount) in given {
            let _ = write!(
                toml,
                "\n[[expenses]]\nid = \"{id}\"\nname = \"{name}\"\namount = {amount}\n"
            );
        }
        return;
    }
    let total = (answers.spending)
        .filter(|amount| *amount > 0 && !by_category)
        .unwrap_or_else(|| living(members, stage));
    let _ = write!(
        toml,
        "\n[[expenses]]\nid = \"{LIVING_ID}\"\namount = {total}\n"
    );
}
