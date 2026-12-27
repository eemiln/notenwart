// SPDX-License-Identifier: AGPL-3.0-or-later
//! What goes over the wire.

use notenwart_service as service;
use notenwart_service::core::{self, import};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

/// Why something was not done.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct Problem {
    /// To go by, e.g. `needs_admin`.
    pub(crate) code: String,
    /// In words.
    pub(crate) error: String,
}

/// What someone may do in the library; each includes what the ones after it may.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Role {
    Admin,
    Library,
    Leader,
    Member,
}

impl From<core::Role> for Role {
    fn from(role: core::Role) -> Self {
        match role {
            core::Role::Admin => Self::Admin,
            core::Role::Library => Self::Library,
            core::Role::Leader => Self::Leader,
            core::Role::Member => Self::Member,
        }
    }
}

impl From<Role> for core::Role {
    fn from(role: Role) -> Self {
        match role {
            Role::Admin => Self::Admin,
            Role::Library => Self::Library,
            Role::Leader => Self::Leader,
            Role::Member => Self::Member,
        }
    }
}

/// The language of the library: of its instruments, roles and groups.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
pub(crate) enum Language {
    #[serde(rename = "en")]
    English,
    #[serde(rename = "de")]
    German,
}

impl From<core::Language> for Language {
    fn from(language: core::Language) -> Self {
        match language {
            core::Language::English => Self::English,
            core::Language::German => Self::German,
        }
    }
}

impl From<Language> for core::Language {
    fn from(language: Language) -> Self {
        match language {
            Language::English => Self::English,
            Language::German => Self::German,
        }
    }
}

/// Where whoever asks stands.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct StatusView {
    account: AccountView,
    /// Whether the organisation has a library.
    set_up: bool,
    /// Null for someone who is not in it.
    library: Option<LibraryView>,
    /// Whether they may set the library up.
    may_set_up: bool,
    /// Whether they may make accounts and links to choose a password.
    may_make_accounts: bool,
}

#[derive(Debug, Serialize, ToSchema)]
struct AccountView {
    id: String,
    name: String,
    /// What they sign in with.
    address: String,
}

/// The library, for someone in it.
#[derive(Debug, Serialize, ToSchema)]
struct LibraryView {
    name: String,
    language: Language,
    /// The role of whoever asks.
    role: Role,
}

impl From<service::Status> for StatusView {
    fn from(status: service::Status) -> Self {
        let service::Status { account, set_up, library, may_set_up, may_make_accounts } = status;
        Self {
            account: AccountView { id: account.id, name: account.name, address: account.address },
            set_up,
            library: library.map(|library| LibraryView {
                name: library.name,
                language: library.language.into(),
                role: library.role.into(),
            }),
            may_set_up,
            may_make_accounts,
        }
    }
}

/// A library to set up.
#[derive(Debug, Deserialize, ToSchema)]
pub(crate) struct NewLibrary {
    #[schema(min_length = 1, max_length = 120)]
    pub(crate) name: String,
    pub(crate) language: Language,
}

/// Someone in the library.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct PersonView {
    account: Uuid,
    name: String,
    /// What they sign in with.
    address: String,
    role: Role,
    /// Whether they can sign in.
    active: bool,
    /// The names of their ensembles.
    ensembles: Vec<String>,
}

impl From<service::Person> for PersonView {
    fn from(person: service::Person) -> Self {
        let service::Person { account, name, address, role, active, ensembles } = person;
        Self { account, name, address, role: role.into(), active, ensembles }
    }
}

/// Someone to add.
#[derive(Debug, Deserialize, ToSchema)]
pub(crate) struct NewPerson {
    #[schema(min_length = 1, max_length = 120)]
    name: String,
    address: String,
    role: Role,
}

impl From<NewPerson> for service::NewPerson {
    fn from(new: NewPerson) -> Self {
        Self { name: new.name, address: new.address, role: new.role.into() }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct AddedPerson {
    account: Uuid,
    /// Null if they have an account already.
    link: Option<PasswordLink>,
}

impl From<service::Added> for AddedPerson {
    fn from(added: service::Added) -> Self {
        Self { account: added.account, link: added.link.map(Into::into) }
    }
}

/// Where someone chooses their password, once. Whoever has the link has the account.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct PasswordLink {
    url: String,
    #[schema(format = "date-time")]
    expires_at: String,
}

impl From<service::Link> for PasswordLink {
    fn from(link: service::Link) -> Self {
        Self { url: link.url, expires_at: link.expires_at }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub(crate) struct NewRole {
    pub(crate) role: Role,
}

/// People to import.
#[derive(Debug, Deserialize, ToSchema)]
pub(crate) struct ImportedTable {
    #[schema(min_items = 1, max_items = 2000)]
    pub(crate) rows: Vec<TableRow>,
    /// Only say what would be done.
    #[serde(default)]
    pub(crate) trial: bool,
}

/// One person, or one more ensemble or instrument of theirs.
#[derive(Debug, Deserialize, ToSchema)]
pub(crate) struct TableRow {
    name: String,
    address: String,
    /// `member`, `leader`, `library` or `admin`, also in German; member if it is missing.
    role: Option<String>,
    /// Made if it is not there.
    ensemble: Option<String>,
    /// By any of its names.
    instrument: Option<String>,
    /// The number of the part; every one if it is missing.
    #[schema(minimum = 1)]
    number: Option<i16>,
}

impl From<TableRow> for import::Row {
    fn from(row: TableRow) -> Self {
        let TableRow { name, address, role, ensemble, instrument, number } = row;
        Self { name, address, role, ensemble, instrument, number }
    }
}

/// What an import did, or would do.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ImportResult {
    done: bool,
    /// One for each row.
    rows: Vec<RowResult>,
    /// How many ensembles are new.
    new_ensembles: usize,
}

#[derive(Debug, Serialize, ToSchema)]
struct RowResult {
    outcome: RowOutcome,
    /// What is wrong with it.
    problem: Option<RowProblem>,
    /// For an account that was made.
    link: Option<PasswordLink>,
}

/// What a row does.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
enum RowOutcome {
    /// An account is made.
    New,
    /// Someone of the organisation comes into the library.
    Added,
    /// They are in it; their role stays.
    Existing,
    Problem,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
enum RowProblem {
    NoName,
    BadAddress,
    UnknownRole,
    TwoRoles,
    AddressInUse,
    EnsembleName,
    InstrumentWithoutEnsemble,
    UnknownInstrument,
    NumberWithoutInstrument,
    BadNumber,
}

impl From<import::Problem> for RowProblem {
    fn from(problem: import::Problem) -> Self {
        match problem {
            import::Problem::NoName => Self::NoName,
            import::Problem::BadAddress => Self::BadAddress,
            import::Problem::UnknownRole => Self::UnknownRole,
            import::Problem::TwoRoles => Self::TwoRoles,
            import::Problem::Elsewhere => Self::AddressInUse,
            import::Problem::EnsembleName => Self::EnsembleName,
            import::Problem::InstrumentWithoutEnsemble => Self::InstrumentWithoutEnsemble,
            import::Problem::UnknownInstrument => Self::UnknownInstrument,
            import::Problem::NumberWithoutInstrument => Self::NumberWithoutInstrument,
            import::Problem::BadNumber => Self::BadNumber,
        }
    }
}

impl From<service::Imported> for ImportResult {
    fn from(imported: service::Imported) -> Self {
        let service::Imported { done, outcomes, ensembles, mut links } = imported;
        let rows = outcomes.into_iter().enumerate().map(|(row, outcome)| {
            let (outcome, problem) = match outcome {
                import::Outcome::New => (RowOutcome::New, None),
                import::Outcome::Added => (RowOutcome::Added, None),
                import::Outcome::Existing => (RowOutcome::Existing, None),
                import::Outcome::Problem(problem) => (RowOutcome::Problem, Some(problem.into())),
            };
            RowResult { outcome, problem, link: links.remove(&row).map(Into::into) }
        });
        Self { done, rows: rows.collect(), new_ensembles: ensembles }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct InstrumentView {
    id: Uuid,
    name: String,
    family: String,
    /// The key it sounds in, if not C.
    transposition: Option<String>,
    /// Other names it is found by.
    aliases: Vec<String>,
}

impl From<service::Instrument> for InstrumentView {
    fn from(instrument: service::Instrument) -> Self {
        let service::Instrument { id, name, family, transposition, aliases } = instrument;
        Self { id, name, family, transposition, aliases }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct EnsembleView {
    id: Uuid,
    name: String,
    /// How many are in it.
    members: i64,
}

impl From<service::Ensemble> for EnsembleView {
    fn from(ensemble: service::Ensemble) -> Self {
        let service::Ensemble { id, name, members } = ensemble;
        Self { id, name, members }
    }
}
