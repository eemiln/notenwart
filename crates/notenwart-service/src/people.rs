// SPDX-License-Identifier: AGPL-3.0-or-later
//! Who is in the library, with which role, and the links with which they choose a password.

use std::collections::{BTreeSet, HashMap};

use aktujo_server::{Account, Caller, Organisation};
use aktujo_service::{Leaving, PersonId, SpaceId, StreamId};
use kernoid_accounts::{
    Address, IdentityError,
    account::{Account as State, AccountInfo, NewAccount},
    role::Permission,
};
use notenwart_core::{Role, import::Standing};
use notenwart_store::ensembles;
use uuid::Uuid;

use crate::{Error, Here, Refusal, Result, Service, blocking, person_of, role, role_of, uuid, valid_name};

/// Someone in the library.
#[derive(Debug, Clone)]
pub struct Person {
    pub account: Uuid,
    pub name: String,
    /// What they sign in with.
    pub address: String,
    pub role: Role,
    /// Whether they can sign in.
    pub active: bool,
    /// The names of the ensembles they are in.
    pub ensembles: Vec<String>,
}

/// Someone to add.
#[derive(Debug, Clone)]
pub struct NewPerson {
    pub name: String,
    pub address: String,
    pub role: Role,
}

/// Who was added.
#[derive(Debug, Clone)]
pub struct Added {
    pub account: Uuid,
    /// For an account that was made: where its password is chosen.
    pub link: Option<Link>,
}

/// Where someone chooses their password, once. Whoever has it has the account: it goes to them only.
#[derive(Debug, Clone)]
pub struct Link {
    pub url: String,
    /// As in RFC 3339.
    pub expires_at: String,
}

/// Where accounts of new people come from: made once for many.
pub(crate) struct Making {
    instance: Uuid,
    tenant: Uuid,
    domains: BTreeSet<String>,
    creator: String,
}

impl Service {
    /// Everyone in the library by name, for those who look after it.
    pub async fn people(&self, caller: &Caller) -> Result<Vec<Person>> {
        let here = self.as_staff(caller).await?;
        let accounts = self.accounts(here.id).await?;
        let roles = self.roles(&here).await?;
        let mut names: HashMap<Uuid, Vec<String>> = HashMap::new();
        for membership in ensembles::memberships(&self.db, here.id).await? {
            names.entry(membership.account).or_default().push(membership.name);
        }
        let mut people: Vec<Person> = accounts
            .into_iter()
            .filter_map(|account| {
                Some(Person {
                    role: *roles.get(&account.id)?,
                    account: account.id,
                    name: account.display_name,
                    address: account.address,
                    active: account.active,
                    ensembles: names.remove(&account.id).unwrap_or_default(),
                })
            })
            .collect();
        people.sort_by_cached_key(|person| (person.name.to_lowercase(), person.address.clone()));
        Ok(people)
    }

    /// Adds someone to the library, and makes their account if the organisation has none with the address.
    pub async fn add_person(&self, caller: &Caller, new: NewPerson) -> Result<Added> {
        let here = self.as_admin(caller).await?;
        let display = valid_name(&new.name)?;
        let address = Address::parse(new.address.trim()).map_err(|_| Refusal::Address)?;
        let _changing = self.changing.lock().await;
        let (account, made) = match self.standing(&here, &self.roles(&here).await?, &address).await? {
            Some(Standing::Elsewhere) => return Err(Refusal::AddressInUse.into()),
            Some(Standing::Member(_)) => return Err(Refusal::AlreadyThere.into()),
            Some(Standing::Account(account)) => (account, false),
            None => {
                let making = self.making(&here).await?;
                (self.make_account(&making, &display, &address).await?, true)
            }
        };
        self.admit(&here, vec![(account, new.role)]).await?;
        let link = if made { Some(self.make_link(&here, account).await?) } else { None };
        Ok(Added { account, link })
    }

    /// Gives someone another role. A member leads nothing any more.
    pub async fn give_role(&self, caller: &Caller, account: Uuid, new: Role) -> Result<()> {
        let here = self.as_admin(caller).await?;
        let _changing = self.changing.lock().await;
        let (space, staff) = (here.space.clone(), here.staff.clone());
        blocking(caller, move |organisation, asker| {
            let person = person_of(organisation, &space, &account.to_string())?.ok_or(Refusal::UnknownPerson)?;
            if new != Role::Admin && is_last_admin(organisation, &space, &person)? {
                return Err(Refusal::LastAdmin.into());
            }
            organisation.act_as(asker)?.give_role(&space, &person, new.id())?;
            keep_staff(organisation, &space, &staff)
        })
        .await?;
        if new == Role::Member {
            ensembles::stop_leading(&self.db, here.id, account).await?;
        }
        self.share(&here).await;
        Ok(())
    }

    /// Takes someone out of the library and all of its ensembles. Their account stays: it is the organisation's.
    pub async fn remove_person(&self, caller: &Caller, account: Uuid) -> Result<()> {
        let here = self.as_admin(caller).await?;
        if caller.account.id == account.to_string() {
            return Err(Refusal::Oneself.into());
        }
        let _changing = self.changing.lock().await;
        // First, so that asking again after a failure finds the person still there.
        let was_in = ensembles::leave_all(&self.db, here.id, account).await?;
        let (space, staff) = (here.space.clone(), here.staff.clone());
        blocking(caller, move |organisation, asker| {
            match person_of(organisation, &space, &account.to_string())? {
                Some(person) => organisation.remove(asker, &space, &person, Leaving::ToSpace)?,
                None if was_in == 0 => return Err(Refusal::UnknownPerson.into()),
                None => {}
            }
            keep_staff(organisation, &space, &staff)
        })
        .await?;
        self.share(&here).await;
        Ok(())
    }

    /// A new link for someone in the library to choose a password; one made before does not work any more.
    pub async fn link(&self, caller: &Caller, account: Uuid) -> Result<Link> {
        let here = self.as_admin(caller).await?;
        let space = here.space.clone();
        let role = blocking(caller, move |organisation, _| role_of(organisation, &space, &account.to_string()));
        role.await?.ok_or(Refusal::UnknownPerson)?;
        self.make_link(&here, account).await
    }

    /// Whether someone has made the account theirs, with anything they sign in with.
    async fn is_in_use(&self, here: &Here, account: Uuid) -> Result<bool> {
        let instance = self.identity.tenant_instance(here.id).await?;
        let events = self.identity.events();
        let state = events.load::<State>(instance, &account.to_string()).await.map_err(IdentityError::Store)?.state;
        Ok(state.has_password || !state.passkeys.is_empty() || !state.links.is_empty())
    }

    /// A link to an account nobody has used yet is an admin's to make: they made the account, and a link ends after a
    /// day. For any other it takes kernoid's right to manage accounts, and in any case no fewer rights than it has.
    pub(crate) async fn make_link(&self, here: &Here, account: Uuid) -> Result<Link> {
        let asker = self.identity.rights(here.id, uuid(&here.caller.account.id)?).await?;
        if !asker.holds(Permission::AccountsManage) && self.is_in_use(here, account).await? {
            return Err(Refusal::NeedsAccounts.into());
        }
        // Whoever has the link has the account: it must not be more than one's own.
        if asker.missing(&self.identity.rights(here.id, account).await?).is_some() {
            return Err(Refusal::HasMoreRights.into());
        }
        let link = self.identity.make_password_link(account, &here.caller.account.id).await?;
        Ok(Link { url: link.url(&format!("{}/login", self.public_url)), expires_at: link.expires_at.to_string() })
    }

    /// The roles of the accounts in the library.
    pub(crate) async fn roles(&self, here: &Here) -> Result<HashMap<Uuid, Role>> {
        let space = here.space.clone();
        blocking(&here.caller, move |organisation, _| {
            let members = organisation.members(&space)?.into_iter();
            // Without an account is who came in by an invitation of aktujo's: nobody here.
            let members = members.filter_map(|(account, member)| Some((account?, role(&member.role))));
            members.map(|(account, role)| Ok((uuid(&account)?, role))).collect()
        })
        .await
    }

    /// The accounts people sign in to.
    pub(crate) async fn accounts(&self, tenant: Uuid) -> Result<Vec<AccountInfo>> {
        let accounts = self.identity.accounts(tenant).await?;
        Ok(accounts.into_iter().filter(is_personal).collect())
    }

    /// Where the account of an address is, if there is one on the server; `roles` are those of the library.
    pub(crate) async fn standing(
        &self,
        here: &Here,
        roles: &HashMap<Uuid, Role>,
        address: &Address,
    ) -> Result<Option<Standing>> {
        let instance = self.identity.tenant_instance(here.id).await?;
        let Some(id) = self.identity.contact_holder(instance, address.as_str()).await? else { return Ok(None) };
        let account = self.identity.account(id).await?;
        if account.tenant != here.id || !is_personal(&account) {
            return Ok(Some(Standing::Elsewhere));
        }
        Ok(Some(if roles.contains_key(&id) { Standing::Member(id) } else { Standing::Account(id) }))
    }

    /// What it takes to make accounts. An admin of the library may, whatever they may do with accounts that are there:
    /// a new one has no rights, and nobody else's is touched.
    pub(crate) async fn making(&self, here: &Here) -> Result<Making> {
        let domains = self.identity.tenant_domains(here.id).await?;
        let domains = domains.into_iter().filter(|domain| domain.verified).map(|domain| domain.domain).collect();
        let instance = self.identity.tenant_instance(here.id).await?;
        Ok(Making { instance, tenant: here.id, domains, creator: here.caller.account.id.clone() })
    }

    pub(crate) async fn make_account(&self, making: &Making, name: &str, address: &Address) -> Result<Uuid> {
        let mut new = NewAccount { display_name: name, ..NewAccount::default() };
        if making.domains.contains(&address.domain().to_string()) {
            new.address = Some(address);
        } else {
            // Not of the organisation: a contact address the admin vouches for, with which they sign in as well.
            new.email = Some((address, true));
        }
        let made = self.identity.create_account(making.tenant, &new, &making.creator).await;
        match made {
            Ok(account) => Ok(account),
            Err(error) => {
                // Somebody took it since it was looked for.
                let taken = self.identity.contact_holder(making.instance, address.as_str()).await?.is_some();
                Err(if taken { Refusal::AddressInUse.into() } else { error.into() })
            }
        }
    }

    /// Lets accounts into the library with a role each; whoever is in it already keeps theirs.
    pub(crate) async fn admit(&self, here: &Here, newcomers: Vec<(Uuid, Role)>) -> Result<()> {
        if newcomers.is_empty() {
            return Ok(());
        }
        let mut accounts = Vec::with_capacity(newcomers.len());
        for (id, role) in newcomers {
            let info = self.identity.account(id).await?;
            let account = Account { id: id.to_string(), name: info.display_name, address: info.address };
            accounts.push((account, role.id().to_owned()));
        }
        let (space, staff) = (here.space.clone(), here.staff.clone());
        blocking(&here.caller, move |organisation, asker| {
            // All or none: one who is there already would keep the others out.
            let there: BTreeSet<String> =
                organisation.members(&space)?.into_iter().filter_map(|(account, _)| account).collect();
            accounts.retain(|(account, _)| !there.contains(&account.id));
            if !accounts.is_empty() {
                organisation.add_all(asker, &space, &accounts)?;
            }
            keep_staff(organisation, &space, &staff)
        })
        .await
    }
}

/// Whether a person signs in to it.
fn is_personal(account: &AccountInfo) -> bool {
    !(account.removed || account.shared || account.drive || account.service)
}

pub(crate) fn is_last_admin(organisation: &Organisation, space: &SpaceId, person: &PersonId) -> Result<bool> {
    let members = organisation.lock().members(space)?;
    let mut admins = members.iter().filter(|member| role(&member.role) == Role::Admin);
    Ok(admins.next().is_some_and(|admin| admin.person == person.to_string()) && admins.next().is_none())
}

/// Brings the group of the staff in step with the roles – all of it, so that what failed before is made good.
fn keep_staff(organisation: &Organisation, space: &SpaceId, staff: &StreamId) -> Result<()> {
    let mut workspace = organisation.lock();
    let mut wanted = BTreeSet::new();
    let mut server = None;
    for member in workspace.members(space)? {
        let person: PersonId = member.person.parse().map_err(|_| Error::Broken)?;
        if member.you {
            // The server itself, which made the group.
            server = Some(person);
        } else if role(&member.role).is_staff() {
            wanted.insert(person);
        }
    }
    let there = workspace.group(space, staff)?.persons.clone();
    for person in wanted.difference(&there) {
        workspace.add_to_group(space, staff, person)?;
    }
    for person in there.difference(&wanted).filter(|person| Some(*person) != server.as_ref()) {
        workspace.remove_from_group(space, staff, person)?;
    }
    drop(workspace);
    organisation.syncer().wake();
    Ok(())
}
