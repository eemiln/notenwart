// SPDX-License-Identifier: AGPL-3.0-or-later
//! Importing people from a table: every row is checked against what is there, and what the whole table would do is
//! planned, before anything changes.

use std::collections::{HashMap, HashSet};

use uuid::Uuid;

use crate::{NAME, Role};

/// The most rows of one import.
pub const MAX_ROWS: usize = 2000;

/// A row as it was written.
#[derive(Debug, Clone, Default)]
pub struct Row {
    pub name: String,
    pub address: String,
    /// In English or German; none means member.
    pub role: Option<String>,
    /// Made if it is not there.
    pub ensemble: Option<String>,
    /// By any of its names.
    pub instrument: Option<String>,
    /// The number of the part; none means every one.
    pub number: Option<i16>,
}

/// Where the account of an address is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// In the library.
    Member(Uuid),
    /// In the organisation, but not in the library.
    Account(Uuid),
    /// In another organisation of the server.
    Elsewhere,
}

/// What rows can refer to.
#[derive(Debug, Default)]
pub struct Known {
    /// By address, as [`plan`] is told to write it.
    pub accounts: HashMap<String, Standing>,
    /// By name in lower case.
    pub ensembles: HashMap<String, Uuid>,
    /// By each name in lower case.
    pub instruments: HashMap<String, Uuid>,
}

/// Why a row cannot be imported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    NoName,
    BadAddress,
    UnknownRole,
    /// An earlier row gives the same person another role.
    TwoRoles,
    /// The address belongs to another organisation of the server.
    Elsewhere,
    EnsembleName,
    InstrumentWithoutEnsemble,
    UnknownInstrument,
    NumberWithoutInstrument,
    BadNumber,
}

/// What a row does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// An account is made.
    New,
    /// The account is there and comes into the library.
    Added,
    /// The person is in the library, from before or an earlier row; the role stays.
    Existing,
    Problem(Problem),
}

/// Someone who comes into the library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Newcomer {
    pub address: String,
    pub name: String,
    pub role: Role,
    /// None: an account is made.
    pub account: Option<Uuid>,
}

/// Someone in an ensemble.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seat {
    pub address: String,
    /// In lower case, as in [`Known::ensembles`] and [`Plan::ensembles`].
    pub ensemble: String,
    /// The instrument and the number they play.
    pub plays: Option<(Uuid, Option<i16>)>,
}

/// What an import does. With a [`Problem`] in any row, nothing should be done.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// One for each row.
    pub outcomes: Vec<Outcome>,
    pub newcomers: Vec<Newcomer>,
    /// The ensembles to make, by their name in lower case.
    pub ensembles: Vec<(String, String)>,
    pub seats: Vec<Seat>,
}

impl Plan {
    pub fn problems(&self) -> usize {
        self.outcomes.iter().filter(|outcome| matches!(outcome, Outcome::Problem(_))).count()
    }
}

/// Checks `rows` and plans what they do. `address` writes an address as [`Known::accounts`] has it, or finds it is none.
pub fn plan(rows: &[Row], known: &Known, address: impl Fn(&str) -> Option<String>) -> Plan {
    let mut plan = Plan::default();
    let mut newcomers: HashMap<String, Role> = HashMap::new();
    let mut made: HashSet<String> = HashSet::new();
    for row in rows {
        let outcome = match check(row, known, &newcomers, &address) {
            Err(problem) => Outcome::Problem(problem),
            Ok(Checked { address, name, role, ensemble, plays }) => {
                let standing = known.accounts.get(&address).copied();
                let account = match standing {
                    Some(Standing::Account(account)) => Some(account),
                    _ => None,
                };
                let comes = !matches!(standing, Some(Standing::Member(_))) && !newcomers.contains_key(&address);
                if comes {
                    newcomers.insert(address.clone(), role);
                    plan.newcomers.push(Newcomer { address: address.clone(), name, role, account });
                }
                if let Some(name) = ensemble {
                    let key = name.to_lowercase();
                    if !known.ensembles.contains_key(&key) && made.insert(key.clone()) {
                        plan.ensembles.push((key.clone(), name));
                    }
                    plan.seats.push(Seat { address, ensemble: key, plays });
                }
                match (comes, account) {
                    (false, _) => Outcome::Existing,
                    (true, None) => Outcome::New,
                    (true, Some(_)) => Outcome::Added,
                }
            }
        };
        plan.outcomes.push(outcome);
    }
    plan
}

struct Checked {
    address: String,
    name: String,
    role: Role,
    ensemble: Option<String>,
    plays: Option<(Uuid, Option<i16>)>,
}

fn check(
    row: &Row,
    known: &Known,
    newcomers: &HashMap<String, Role>,
    address: impl Fn(&str) -> Option<String>,
) -> Result<Checked, Problem> {
    let name = name(&row.name).ok_or(Problem::NoName)?;
    let address = address(&row.address).ok_or(Problem::BadAddress)?;
    let role = Role::read(row.role.as_deref().unwrap_or_default()).ok_or(Problem::UnknownRole)?;
    if filled(&row.role).is_some() && newcomers.get(&address).is_some_and(|earlier| *earlier != role) {
        return Err(Problem::TwoRoles);
    }
    if known.accounts.get(&address) == Some(&Standing::Elsewhere) {
        return Err(Problem::Elsewhere);
    }
    let ensemble = match filled(&row.ensemble) {
        Some(text) => Some(self::name(text).ok_or(Problem::EnsembleName)?),
        None => None,
    };
    let instrument = match filled(&row.instrument) {
        Some(_) if ensemble.is_none() => return Err(Problem::InstrumentWithoutEnsemble),
        Some(text) => Some(*known.instruments.get(&text.to_lowercase()).ok_or(Problem::UnknownInstrument)?),
        None => None,
    };
    let plays = match (instrument, row.number) {
        (None, Some(_)) => return Err(Problem::NumberWithoutInstrument),
        (Some(_), Some(number)) if number < 1 => return Err(Problem::BadNumber),
        (instrument, number) => instrument.map(|instrument| (instrument, number)),
    };
    Ok(Checked { address, name, role, ensemble, plays })
}

/// A name with single spaces, if it has one to [`NAME`] characters and none that controls a terminal or a page.
pub fn name(text: &str) -> Option<String> {
    let name = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let fits = (1..=NAME).contains(&name.chars().count()) && !name.chars().any(char::is_control);
    fits.then_some(name)
}

fn filled(text: &Option<String>) -> Option<&str> {
    text.as_deref().map(str::trim).filter(|text| !text.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FLUTE: Uuid = Uuid::from_u128(1);
    const BAND: Uuid = Uuid::from_u128(2);
    const ADA: Uuid = Uuid::from_u128(3);
    const BOB: Uuid = Uuid::from_u128(4);

    fn known() -> Known {
        let accounts = [
            ("ada@one.example", Standing::Member(ADA)),
            ("bob@one.example", Standing::Account(BOB)),
            ("eve@two.example", Standing::Elsewhere),
        ];
        Known {
            accounts: accounts.map(|(address, standing)| (address.to_owned(), standing)).into(),
            ensembles: [("band".to_owned(), BAND)].into(),
            instruments: [("flute".to_owned(), FLUTE), ("flöte".to_owned(), FLUTE)].into(),
        }
    }

    fn address(text: &str) -> Option<String> {
        text.contains('@').then(|| text.trim().to_lowercase())
    }

    /// Name, address, role, ensemble, instrument.
    fn row(fields: [&str; 5], number: Option<i16>) -> Row {
        let [name, address, role, ensemble, instrument] = fields.map(str::to_owned);
        Row { name, address, role: Some(role), ensemble: Some(ensemble), instrument: Some(instrument), number }
    }

    #[test]
    fn plans_people_ensembles_and_what_they_play() {
        let rows = [
            row(["Ada", "Ada@one.example ", "member", "Band", "Flöte"], Some(2)),
            row(["Bob  B.", "bob@one.example", "Leitung", "Choir", ""], None),
            row(["Cem", "cem@one.example", "", "choir", "Flute"], None),
            row(["Cem", "cem@one.example", "", "Band", ""], None),
        ];
        let plan = plan(&rows, &known(), address);
        assert_eq!(plan.outcomes, [Outcome::Existing, Outcome::Added, Outcome::New, Outcome::Existing]);
        assert_eq!(plan.ensembles, [("choir".to_owned(), "Choir".to_owned())]);
        let newcomer = |address: &str, name: &str, role, account| Newcomer {
            address: address.into(),
            name: name.into(),
            role,
            account,
        };
        let bob = newcomer("bob@one.example", "Bob B.", Role::Leader, Some(BOB));
        assert_eq!(plan.newcomers, [bob, newcomer("cem@one.example", "Cem", Role::Member, None)]);
        let plays: Vec<_> = plan.seats.iter().map(|seat| (seat.ensemble.as_str(), seat.plays)).collect();
        assert_eq!(
            plays,
            [("band", Some((FLUTE, Some(2)))), ("choir", None), ("choir", Some((FLUTE, None))), ("band", None)]
        );
    }

    #[test]
    fn says_what_is_wrong_with_a_row() {
        let long = "x".repeat(NAME + 1);
        let cases = [
            (row([" ", "x@one.example", "", "", ""], None), Problem::NoName),
            (row(["X", "nobody", "", "", ""], None), Problem::BadAddress),
            (row(["X", "x@one.example", "Dirigent", "", ""], None), Problem::UnknownRole),
            (row(["X", "eve@two.example", "", "", ""], None), Problem::Elsewhere),
            (row(["X", "x@one.example", "", &long, ""], None), Problem::EnsembleName),
            (row(["X", "x@one.example", "", "", "Flute"], None), Problem::InstrumentWithoutEnsemble),
            (row(["X", "x@one.example", "", "Band", "Kazoo"], None), Problem::UnknownInstrument),
            (row(["X", "x@one.example", "", "Band", ""], Some(1)), Problem::NumberWithoutInstrument),
            (row(["X", "x@one.example", "", "Band", "Flute"], Some(0)), Problem::BadNumber),
        ];
        for (row, problem) in cases {
            let plan = plan(&[row], &known(), address);
            assert_eq!(plan.outcomes, [Outcome::Problem(problem)]);
            assert_eq!((plan.problems(), plan.newcomers.len(), plan.ensembles.len()), (1, 0, 0));
        }
        let twice =
            [row(["X", "x@one.example", "leader", "", ""], None), row(["X", "x@one.example", "admin", "", ""], None)];
        assert_eq!(plan(&twice, &known(), address).outcomes, [Outcome::New, Outcome::Problem(Problem::TwoRoles)]);
    }
}
