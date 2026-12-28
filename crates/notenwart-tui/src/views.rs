// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the console shows, as notenwart's API has it (`api/openapi.json`), and nothing more of it than is shown.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Admin,
    Library,
    Leader,
    Member,
}

impl Role {
    pub const ALL: [Role; 4] = [Role::Member, Role::Leader, Role::Library, Role::Admin];

    /// In English, for [`Texts::get`](crate::Texts::get).
    pub fn name(self) -> &'static str {
        match self {
            Role::Admin => "Admin",
            Role::Library => "Library staff",
            Role::Leader => "Leader",
            Role::Member => "Member",
        }
    }

    pub fn manages_people(self) -> bool {
        self == Role::Admin
    }

    pub fn sees_people(self) -> bool {
        matches!(self, Role::Admin | Role::Library)
    }

    /// Whether the works of the library are open to them, for leaders those of their ensembles. Others see the music they play.
    pub fn sees_works(self) -> bool {
        self != Role::Member
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Status {
    pub account: Account,
    /// Whether the organisation has a library.
    pub set_up: bool,
    /// The library, for whoever is in it.
    pub library: Option<Library>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Account {
    pub id: Uuid,
    pub name: String,
    pub address: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Library {
    pub name: String,
    pub role: Role,
}

/// The server at a glance, for an admin.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct System {
    pub version: String,
    pub mail: bool,
    pub ocr: bool,
    pub ai: bool,
    pub largest_upload: u64,
    pub people: i64,
    pub ensembles: i64,
    pub works: i64,
    pub parts: i64,
    pub recordings: i64,
    pub steps: Vec<Step>,
}

/// A step of setting the library up.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Step {
    pub step: String,
    pub done: bool,
    pub optional: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Overview {
    pub server: String,
    pub status: Status,
    pub system: Option<System>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Person {
    pub account: Uuid,
    pub name: String,
    pub address: String,
    pub role: Role,
    pub active: bool,
    pub ensembles: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct AddedPerson {
    pub(crate) link: Option<Link>,
}

/// Where someone chooses their password, once.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Link {
    pub url: String,
    pub expires_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Ensemble {
    pub id: Uuid,
    pub name: String,
    pub members: i64,
    pub works: i64,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Instrument {
    pub(crate) id: Uuid,
    pub(crate) name: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct EnsembleDetail {
    ensemble: Ensemble,
    members: Vec<Member>,
    works: Vec<Played>,
}

#[derive(Debug, Deserialize)]
struct Member {
    name: String,
    leads: bool,
    plays: Vec<Plays>,
}

#[derive(Debug, Deserialize)]
struct Plays {
    instrument: Uuid,
    number: Option<i16>,
}

#[derive(Debug, Deserialize)]
struct Played {
    title: String,
    composer: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnsembleView {
    pub name: String,
    /// Name, whether they lead, what they play.
    pub members: Vec<(String, bool, String)>,
    /// With their composers.
    pub works: Vec<String>,
}

fn with_composer(title: String, composer: Option<String>) -> String {
    composer.map_or(title.clone(), |composer| format!("{title} – {composer}"))
}

impl EnsembleDetail {
    pub(crate) fn named<'a>(self, instrument: impl Fn(Uuid) -> &'a str) -> EnsembleView {
        let plays = |plays: Vec<Plays>| {
            let one = |plays: Plays| {
                let name = instrument(plays.instrument);
                plays.number.map_or(name.to_owned(), |number| format!("{name} {number}"))
            };
            plays.into_iter().map(one).collect::<Vec<_>>().join(", ")
        };
        EnsembleView {
            name: self.ensemble.name,
            members: self.members.into_iter().map(|one| (one.name, one.leads, plays(one.plays))).collect(),
            works: self.works.into_iter().map(|work| with_composer(work.title, work.composer)).collect(),
        }
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct WorkEntry {
    id: Uuid,
    title: String,
    composer: Option<String>,
    parts: i64,
}

/// A row of the list of works.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkRow {
    pub id: Uuid,
    pub title: String,
    pub composer: Option<String>,
    pub parts: i64,
    /// The music of a member: the ensemble that plays it, and their parts. Only the library's works have a page of their own.
    pub mine: Option<(String, Vec<String>)>,
}

impl From<WorkEntry> for WorkRow {
    fn from(work: WorkEntry) -> Self {
        let WorkEntry { id, title, composer, parts } = work;
        Self { id, title, composer, parts, mine: None }
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct MyEnsemble {
    ensemble: Named,
    works: Vec<MyWork>,
}

#[derive(Debug, Deserialize)]
struct Named {
    name: String,
}

#[derive(Debug, Deserialize)]
struct MyWork {
    id: Uuid,
    title: String,
    composer: Option<String>,
    parts: Vec<MyPart>,
}

#[derive(Debug, Deserialize)]
struct MyPart {
    label: String,
}

impl MyEnsemble {
    pub(crate) fn rows(self) -> impl Iterator<Item = WorkRow> {
        let ensemble = self.ensemble.name;
        self.works.into_iter().map(move |work| WorkRow {
            id: work.id,
            title: work.title,
            composer: work.composer,
            parts: work.parts.len().try_into().unwrap_or(i64::MAX),
            mine: Some((ensemble.clone(), work.parts.into_iter().map(|part| part.label).collect())),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct WorkDetail {
    pub work: Work,
    pub sources: Vec<Source>,
    pub parts: Vec<Part>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Work {
    pub title: String,
    pub composer: Option<String>,
    pub arranger: Option<String>,
    pub lyricist: Option<String>,
    pub publisher: Option<String>,
    pub instrumentation: Option<String>,
    pub archive_location: Option<String>,
    pub tags: Vec<String>,
    pub notes: Option<String>,
}

/// An uploaded file.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Source {
    pub file_name: String,
    pub pages: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Part {
    pub label: String,
    /// Which pages of its file.
    pub pages: Vec<i64>,
}
