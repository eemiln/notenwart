// SPDX-License-Identifier: AGPL-3.0-or-later
//! Ensembles: who is in them, who leads, what they play. The staff looks after all of them, whoever leads one after its
//! members and works. A member sees nobody else there: pupils are often minors.

use std::collections::{BTreeSet, HashMap, HashSet};

use aktujo_server::Caller;
use notenwart_core::{Role, works::check_number, works::text};
use notenwart_store::{
    ensembles::{self, Ensemble, Played, Plays},
    instruments, is_taken,
};
use uuid::Uuid;

use crate::{Error, Here, Refusal, Result, Service, blocking, role_of, uuid, valid_name};

/// An ensemble, and whether whoever asks looks after it.
#[derive(Debug, Clone)]
pub struct EnsembleView {
    pub ensemble: Ensemble,
    pub manages: bool,
}

#[derive(Debug, Clone)]
pub struct EnsembleMember {
    pub account: Uuid,
    pub name: String,
    pub leads: bool,
    pub plays: Vec<Plays>,
}

#[derive(Debug, Clone)]
pub struct EnsembleDetail {
    pub view: EnsembleView,
    /// For whoever does not look after it, themselves alone.
    pub members: Vec<EnsembleMember>,
    pub works: Vec<Played>,
}

/// Someone who can be put into an ensemble.
#[derive(Debug, Clone)]
pub struct Candidate {
    pub account: Uuid,
    pub name: String,
}

impl Service {
    /// The ensembles: for the staff all of them, for everybody else their own.
    pub async fn ensembles(&self, caller: &Caller) -> Result<Vec<EnsembleView>> {
        let here = self.here(caller).await?;
        let all = ensembles::list(&self.db, here.id, uuid(&caller.account.id)?, None).await?;
        let shown = all.into_iter().filter(|ensemble| here.role.is_staff() || ensemble.is_in);
        Ok(shown.map(|ensemble| view(&here, ensemble)).collect())
    }

    pub async fn ensemble(&self, caller: &Caller, id: Uuid) -> Result<EnsembleDetail> {
        let here = self.here(caller).await?;
        let view = self.seen(&here, id).await?;
        let mut members = ensembles::members(&mut *self.db.acquire().await?, id).await?;
        if !view.manages {
            let me = uuid(&caller.account.id)?;
            members.retain(|(member, _)| member.account == me);
        }
        let names = self.names(&here).await?;
        let mut members: Vec<EnsembleMember> = members
            .into_iter()
            .map(|(member, plays)| EnsembleMember {
                account: member.account,
                name: names.get(&member.account).cloned().unwrap_or_default(),
                leads: member.leads,
                plays,
            })
            .collect();
        members.sort_by_cached_key(|member| (!member.leads, member.name.to_lowercase()));
        Ok(EnsembleDetail { view, members, works: ensembles::works(&self.db, id).await? })
    }

    pub async fn add_ensemble(&self, caller: &Caller, name: &str, about: Option<String>) -> Result<EnsembleView> {
        let here = self.as_staff(caller).await?;
        let (name, about) = (valid_name(name)?, text(about));
        let mut db = self.db.acquire().await?;
        let id = ensembles::insert(&mut db, here.id, &name, about.as_deref()).await.map_err(named)?;
        drop(db);
        self.seen(&here, id).await
    }

    pub async fn change_ensemble(
        &self,
        caller: &Caller,
        id: Uuid,
        name: &str,
        about: Option<String>,
    ) -> Result<EnsembleView> {
        let here = self.managing(caller, id).await?;
        ensembles::update(&self.db, id, &valid_name(name)?, text(about).as_deref()).await.map_err(named)?;
        self.seen(&here, id).await
    }

    /// Deletes an ensemble; its members and works stay in the library.
    pub async fn remove_ensemble(&self, caller: &Caller, id: Uuid) -> Result<()> {
        let here = self.as_staff(caller).await?;
        self.seen(&here, id).await?;
        ensembles::remove(&self.db, id).await?;
        Ok(())
    }

    /// Everyone in the library who is not in the ensemble yet, by name, for whoever looks after it.
    pub async fn candidates(&self, caller: &Caller, id: Uuid) -> Result<Vec<Candidate>> {
        let here = self.managing(caller, id).await?;
        let there = ensembles::members(&mut *self.db.acquire().await?, id).await?;
        let there: HashSet<Uuid> = there.into_iter().map(|(member, _)| member.account).collect();
        let roles = self.roles(&here).await?;
        let names = self.names(&here).await?.into_iter();
        let free = names.filter(|(account, _)| roles.contains_key(account) && !there.contains(account));
        let mut free: Vec<Candidate> = free.map(|(account, name)| Candidate { account, name }).collect();
        free.sort_by_cached_key(|candidate| candidate.name.to_lowercase());
        Ok(free)
    }

    /// Puts someone of the library into an ensemble, or changes what they play there. Who leads is the staff's to say.
    pub async fn put_member(
        &self,
        caller: &Caller,
        id: Uuid,
        account: Uuid,
        leads: bool,
        plays: Vec<Plays>,
    ) -> Result<EnsembleMember> {
        let here = self.managing(caller, id).await?;
        // Nobody takes them out of the library, or their role, meanwhile.
        let _changing = self.changing.lock().await;
        let space = here.space.clone();
        let role = blocking(caller, move |organisation, _| role_of(organisation, &space, &account.to_string()));
        let role = role.await?.ok_or(Refusal::UnknownPerson)?;
        let led = ensembles::leads(&self.db, id, account).await?.unwrap_or(false);
        if leads != led && !here.role.is_staff() {
            return Err(Refusal::NeedsStaff.into());
        }
        if leads && role == Role::Member {
            return Err(Refusal::MembersDoNotLead.into());
        }
        for plays in &plays {
            check_number(plays.number)?;
        }
        if plays.iter().collect::<HashSet<_>>().len() != plays.len() {
            return Err(Refusal::PlaysTwice.into());
        }
        let named: BTreeSet<Uuid> = plays.iter().map(|plays| plays.instrument).collect();
        let named: Vec<Uuid> = named.into_iter().collect();
        if instruments::count_of(&self.db, here.id, &named).await? != named.len() as i64 {
            return Err(Refusal::NoSuchInstrument.into());
        }
        let mut tx = self.db.begin().await?;
        ensembles::put_member(&mut tx, id, account, leads).await?;
        for plays in &plays {
            ensembles::add_plays(&mut tx, id, account, plays.instrument, plays.number).await?;
        }
        tx.commit().await?;
        let name = self.names(&here).await?.remove(&account).unwrap_or_default();
        Ok(EnsembleMember { account, name, leads, plays })
    }

    /// Takes someone out of an ensemble; whoever leads it, only the staff.
    pub async fn remove_member(&self, caller: &Caller, id: Uuid, account: Uuid) -> Result<()> {
        let here = self.managing(caller, id).await?;
        let leads = ensembles::leads(&self.db, id, account).await?.ok_or(Refusal::UnknownPerson)?;
        if leads && !here.role.is_staff() {
            return Err(Refusal::NeedsStaff.into());
        }
        ensembles::remove_member(&self.db, id, account).await?;
        Ok(())
    }

    /// Gives works to an ensemble, all or none; those it has stay.
    pub async fn give_works(&self, caller: &Caller, id: Uuid, works: &[Uuid]) -> Result<()> {
        let here = self.managing(caller, id).await?;
        let wanted: BTreeSet<Uuid> = works.iter().copied().collect();
        let mut tx = self.db.begin().await?;
        if ensembles::add_works(&mut tx, here.id, id, works).await? != wanted.len() as i64 {
            return Err(Refusal::UnknownWork.into());
        }
        tx.commit().await?;
        Ok(())
    }

    /// Takes a work from an ensemble; it stays in the library.
    pub async fn take_work(&self, caller: &Caller, id: Uuid, work: Uuid) -> Result<()> {
        self.managing(caller, id).await?;
        let mut tx = self.db.begin().await?;
        if !ensembles::remove_work(&mut tx, id, work).await? {
            return Err(Refusal::UnknownWork.into());
        }
        tx.commit().await?;
        Ok(())
    }

    /// An ensemble, if whoever asks may know of it.
    async fn seen(&self, here: &Here, id: Uuid) -> Result<EnsembleView> {
        let asker = uuid(&here.caller.account.id)?;
        let found = ensembles::list(&self.db, here.id, asker, Some(id)).await?.pop();
        let found = found.filter(|ensemble| here.role.is_staff() || ensemble.is_in);
        Ok(view(here, found.ok_or(Refusal::UnknownEnsemble)?))
    }

    /// The library, for whoever looks after an ensemble.
    async fn managing(&self, caller: &Caller, id: Uuid) -> Result<Here> {
        let here = self.here(caller).await?;
        if self.seen(&here, id).await?.manages { Ok(here) } else { Err(Refusal::NeedsLeading.into()) }
    }

    /// The names of the organisation's accounts.
    async fn names(&self, here: &Here) -> Result<HashMap<Uuid, String>> {
        let accounts = self.accounts(here.id).await?;
        Ok(accounts.into_iter().map(|account| (account.id, account.display_name)).collect())
    }
}

/// Whoever leads needs a role that can: one given through aktujo counts too.
fn view(here: &Here, ensemble: Ensemble) -> EnsembleView {
    let manages = here.role.is_staff() || (here.role == Role::Leader && ensemble.leads);
    EnsembleView { ensemble, manages }
}

fn named(error: notenwart_store::Error) -> Error {
    if is_taken(&error) { Refusal::NameTaken.into() } else { error.into() }
}
