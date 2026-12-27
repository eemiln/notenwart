// SPDX-License-Identifier: AGPL-3.0-or-later

use aktujo_server::ServerError;
use aktujo_service::AppError;
use kernoid_accounts::IdentityError;

pub type Result<T> = std::result::Result<T, Error>;

/// Why something was not done, for whoever asked: each has a code that programs – the web app too – go by.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("the organisation has no library yet")]
    NotSetUp,
    #[error("the organisation has a library already")]
    SetUpAlready,
    #[error("you are not in the library of the organisation")]
    NotInLibrary,
    #[error("this takes the role admin in the library")]
    NeedsAdmin,
    #[error("this takes the role admin or library in the library")]
    NeedsStaff,
    #[error("this takes an administrator of the organisation")]
    NeedsAdministrator,
    #[error("making accounts and their links takes the right to manage the organisation's accounts")]
    NeedsAccounts,
    #[error("the account has rights you do not have")]
    HasMoreRights,
    #[error("the library would be left without an admin")]
    LastAdmin,
    #[error("nobody takes themselves out of the library")]
    Oneself,
    #[error("there is no such person in the library")]
    UnknownPerson,
    #[error("they are in the library already")]
    AlreadyThere,
    #[error("this is no name: 1 to 120 characters")]
    Name,
    #[error("this is no address")]
    Address,
    #[error("the address is in use at this server by somebody else")]
    AddressInUse,
    #[error("one import has 1 to 2000 rows")]
    Rows,
    /// What the accounts say.
    #[error("{0}")]
    Accounts(String),
}

impl Refusal {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotSetUp => "not_set_up",
            Self::SetUpAlready => "set_up_already",
            Self::NotInLibrary => "not_in_library",
            Self::NeedsAdmin => "needs_admin",
            Self::NeedsStaff => "needs_staff",
            Self::NeedsAdministrator => "needs_administrator",
            Self::NeedsAccounts => "needs_accounts",
            Self::HasMoreRights => "has_more_rights",
            Self::LastAdmin => "last_admin",
            Self::Oneself => "oneself",
            Self::UnknownPerson => "unknown_person",
            Self::AlreadyThere => "already_there",
            Self::Name => "name",
            Self::Address => "address",
            Self::AddressInUse => "address_in_use",
            Self::Rows => "rows",
            Self::Accounts(_) => "accounts",
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Refused(#[from] Refusal),
    #[error(transparent)]
    Server(#[from] ServerError),
    #[error("the accounts: {0}")]
    Accounts(IdentityError),
    #[error("the database: {0}")]
    Database(#[from] notenwart_store::Error),
    #[error("an id in the tables is none")]
    Broken,
    #[error("a task of the server stopped: {0}")]
    Task(#[from] tokio::task::JoinError),
}

impl From<AppError> for Error {
    fn from(error: AppError) -> Self {
        Self::Server(error.into())
    }
}

/// What whoever asked can do something about is a refusal.
impl From<IdentityError> for Error {
    fn from(error: IdentityError) -> Self {
        match error {
            IdentityError::At { error, .. } => (*error).into(),
            IdentityError::AddressTaken(_) | IdentityError::Exists(_) => Refusal::AddressInUse.into(),
            IdentityError::Refused(_) | IdentityError::AccountDeactivated => {
                Refusal::Accounts(error.to_string()).into()
            }
            error => Self::Accounts(error),
        }
    }
}
