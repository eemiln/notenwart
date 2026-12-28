// SPDX-License-Identifier: AGPL-3.0-or-later
//! The state of the console and how keys and the mouse change it – without a terminal and without a server: a key may ask
//! for a [`Request`], which a [`Session`](crate::Session) carries out and answers with an [`Outcome`].

use ratatui::{
    crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind},
    layout::{Position, Rect},
    widgets::TableState,
};
use uuid::Uuid;

use crate::{
    texts::Texts,
    theme::Theme,
    views::{Ensemble, EnsembleView, Link, Overview, Person, Role, WorkDetail, WorkRow},
};

/// The longest text one can type: more than any name or address may have.
const LONGEST: usize = 300;

/// The parts of the console. Whoever may not see one does not have it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Overview,
    People,
    Ensembles,
    Works,
}

/// What the console asks the server for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Overview,
    People,
    AddPerson {
        name: String,
        address: String,
        role: Role,
    },
    SetRole {
        account: Uuid,
        name: String,
        role: Role,
    },
    Link {
        account: Uuid,
        name: String,
    },
    Remove {
        account: Uuid,
        name: String,
    },
    Ensembles,
    Ensemble {
        id: Uuid,
    },
    Works {
        query: String,
    },
    /// What whoever is signed in plays.
    Music,
    Work {
        id: Uuid,
    },
}

/// What came back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Overview(Box<Overview>),
    People(Vec<Person>),
    Ensembles(Vec<Ensemble>),
    Ensemble(Box<EnsembleView>),
    Works(Vec<WorkRow>),
    Work(Box<WorkDetail>),
    /// Where someone chooses their password.
    Link {
        name: String,
        link: Link,
    },
    /// A change went through; what happened.
    Done(String),
    /// It did not, and why – `rights`: because the account may not, so its role may be another one by now.
    Failed {
        text: String,
        rights: bool,
    },
}

/// What is being typed or decided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    /// Searching people and one's own music as one types, the works of the library on Enter.
    Search(String),
    /// Someone new, and which of the three fields is being filled in.
    NewPerson { name: String, address: String, role: Role, field: usize },
    /// Another role for someone; nothing happens before Enter.
    ChooseRole { account: Uuid, name: String, role: Role },
    /// Taking someone out of the library, once confirmed with `y`.
    ConfirmRemove { account: Uuid, name: String },
}

/// Something opened over the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Page {
    Ensemble(Box<EnsembleView>),
    Work(Box<WorkDetail>),
    /// The parts of a member: they do not see the rest of the work.
    Mine(WorkRow),
    Link {
        name: String,
        link: Link,
    },
}

/// Where the last frame put what one can click, and how much of a page there was no room for.
#[derive(Debug, Clone, Default)]
pub struct Areas {
    pub tabs: Vec<(Rect, Tab)>,
    /// The rows of the list, without its frame.
    pub list: Rect,
    pub actions: Vec<(Rect, KeyCode)>,
    pub(crate) hidden: u16,
}

/// The state; drawing it is [`draw`](crate::draw), changing it [`Console::key`], [`Console::mouse`], [`Console::paste`] and
/// [`Console::outcome`].
#[derive(Debug)]
pub struct Console {
    pub texts: Texts,
    pub theme: Theme,
    pub tab: Tab,
    /// `None` until the server has answered.
    pub overview: Option<Overview>,
    pub people: Vec<Person>,
    pub people_filter: String,
    pub ensembles: Vec<Ensemble>,
    pub works: Vec<WorkRow>,
    pub works_filter: String,
    pub page: Option<Page>,
    pub(crate) scroll: u16,
    /// The selected row and the first one shown, of people, ensembles and works.
    pub(crate) lists: [TableState; 3],
    pub input: Option<Input>,
    /// What happened last, and whether it is a failure.
    pub message: Option<(String, bool)>,
    /// Whether the console has the mouse.
    pub mouse: bool,
    /// Whether to end.
    pub quit: bool,
    pub areas: Areas,
}

impl Console {
    /// A console that first asks for the overview.
    pub fn new(texts: Texts, theme: Theme) -> (Self, Request) {
        let console = Self {
            texts,
            theme,
            tab: Tab::Overview,
            overview: None,
            people: Vec::new(),
            people_filter: String::new(),
            ensembles: Vec::new(),
            works: Vec::new(),
            works_filter: String::new(),
            page: None,
            scroll: 0,
            lists: Default::default(),
            input: None,
            message: None,
            mouse: true,
            quit: false,
            areas: Areas::default(),
        };
        (console, Request::Overview)
    }

    /// In the library; `None` for whoever is not in it.
    pub fn role(&self) -> Option<Role> {
        self.overview.as_ref()?.status.library.as_ref().map(|library| library.role)
    }

    fn may(&self, right: fn(Role) -> bool) -> bool {
        self.role().is_some_and(right)
    }

    /// The parts this account has, in the order of their keys from 1.
    pub fn tabs(&self) -> Vec<Tab> {
        match self.role() {
            None => vec![Tab::Overview],
            Some(role) if role.sees_people() => vec![Tab::Overview, Tab::People, Tab::Ensembles, Tab::Works],
            Some(_) => vec![Tab::Overview, Tab::Ensembles, Tab::Works],
        }
    }

    /// The people whose name, address or ensemble has the filter in it.
    pub fn shown_people(&self) -> Vec<&Person> {
        let has = |person: &&Person| {
            let mut texts = [&person.name, &person.address].into_iter().chain(&person.ensembles);
            texts.any(|text| contains(text, &self.people_filter))
        };
        self.people.iter().filter(has).collect()
    }

    /// The works; the server searched the library's, one's own music is searched here.
    pub fn shown_works(&self) -> Vec<&WorkRow> {
        let has = |work: &&WorkRow| {
            let Some((ensemble, _)) = &work.mine else { return true };
            let mut texts = [&work.title, ensemble].into_iter().chain(&work.composer);
            texts.any(|text| contains(text, &self.works_filter))
        };
        self.works.iter().filter(has).collect()
    }

    /// How many rows the list on the screen has; none on the overview and on a page.
    fn rows(&self) -> usize {
        match self.tab {
            _ if self.page.is_some() => 0,
            Tab::Overview => 0,
            Tab::People => self.shown_people().len(),
            Tab::Ensembles => self.ensembles.len(),
            Tab::Works => self.shown_works().len(),
        }
    }

    pub(crate) fn list(&mut self) -> &mut TableState {
        let list = match self.tab {
            Tab::Overview | Tab::People => 0,
            Tab::Ensembles => 1,
            Tab::Works => 2,
        };
        &mut self.lists[list]
    }

    /// The selected row of the list on the screen.
    pub fn selected(&mut self) -> Option<usize> {
        let last = self.rows().checked_sub(1)?;
        Some(self.list().selected().unwrap_or(0).min(last))
    }

    fn select(&mut self, row: usize) {
        self.list().select(Some(row));
    }

    fn selected_person(&mut self) -> Option<Person> {
        let row = self.selected()?;
        (self.tab == Tab::People).then(|| self.shown_people().get(row).map(|person| (*person).clone()))?
    }

    fn is_oneself(&self, person: &Person) -> bool {
        self.overview.as_ref().is_some_and(|overview| overview.status.account.id == person.account)
    }

    /// The keys that do something now and what they do: the bar at the bottom. Nothing the server would refuse this role.
    pub fn actions(&mut self) -> Vec<(KeyCode, &'static str)> {
        let key = KeyCode::Char;
        match &self.input {
            Some(Input::ConfirmRemove { .. }) => return vec![(key('y'), "remove"), (KeyCode::Esc, "keep")],
            Some(Input::ChooseRole { .. }) => {
                return vec![(KeyCode::Right, "role"), (KeyCode::Enter, "change"), (KeyCode::Esc, "cancel")];
            }
            Some(Input::NewPerson { .. }) => {
                return vec![(KeyCode::Enter, "add"), (KeyCode::Tab, "next field"), (KeyCode::Esc, "cancel")];
            }
            Some(Input::Search(_)) => return vec![(KeyCode::Enter, "search"), (KeyCode::Esc, "cancel")],
            None => {}
        }
        let mut actions = Vec::new();
        if self.page.is_some() {
            actions.push((KeyCode::Esc, "back"));
        } else {
            if matches!(self.tab, Tab::People | Tab::Works) {
                actions.push((key('/'), "search"));
            }
            if self.tab == Tab::People && self.may(Role::manages_people) {
                actions.push((key('n'), "new"));
                if let Some(person) = self.selected_person() {
                    actions.extend([(key('r'), "role"), (key('l'), "link")]);
                    if !self.is_oneself(&person) {
                        actions.push((key('d'), "remove"));
                    }
                }
            }
            if matches!(self.tab, Tab::Ensembles | Tab::Works) && self.rows() > 0 {
                actions.push((KeyCode::Enter, "open"));
            }
        }
        actions.push((key('m'), if self.mouse { "mouse off" } else { "mouse" }));
        actions.push((key('q'), "quit"));
        actions
    }

    /// Handles a key; what to ask the server for, if anything.
    pub fn key(&mut self, key: KeyEvent) -> Option<Request> {
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            self.quit |= key.code == KeyCode::Char('c');
            return None;
        }
        if self.input.is_some() {
            return self.typing(key.code);
        }
        match key.code {
            KeyCode::Char('q') => self.quit = true,
            KeyCode::Char('m') => self.mouse = !self.mouse,
            KeyCode::Down => self.go(1),
            KeyCode::Up => self.go(-1),
            KeyCode::PageDown => self.go(10),
            KeyCode::PageUp => self.go(-10),
            KeyCode::Home => self.go(isize::MIN),
            KeyCode::End => self.go(isize::MAX),
            KeyCode::Char(c @ '1'..='9') => {
                let tab = self.tabs().get(c as usize - '1' as usize).copied()?;
                return Some(self.open(tab));
            }
            KeyCode::Tab => return Some(self.next_tab(1)),
            KeyCode::BackTab => return Some(self.next_tab(self.tabs().len() - 1)),
            KeyCode::Esc | KeyCode::Backspace if self.page.is_some() => self.page = None,
            // Only what the bar offers, so a key never asks for what this role may not do.
            code if self.actions().iter().any(|(offered, _)| *offered == code) => return self.act(code),
            _ => {}
        }
        None
    }

    fn go(&mut self, by: isize) {
        if self.page.is_some() || self.tab == Tab::Overview {
            let scroll = isize::try_from(self.scroll).unwrap_or(0).saturating_add(by).max(0);
            self.scroll = u16::try_from(scroll).unwrap_or(u16::MAX).min(self.areas.hidden);
        } else if let (Some(row), Some(last)) = (self.selected(), self.rows().checked_sub(1)) {
            self.select(row.saturating_add_signed(by).min(last));
        }
    }

    fn next_tab(&mut self, by: usize) -> Request {
        let tabs = self.tabs();
        let at = tabs.iter().position(|tab| *tab == self.tab).unwrap_or_default();
        self.open(tabs[(at + by) % tabs.len()])
    }

    fn open(&mut self, tab: Tab) -> Request {
        self.tab = tab;
        self.page = None;
        self.scroll = 0;
        self.message = None;
        self.reload()
    }

    /// What to ask for to show the tab as it is now.
    pub(crate) fn reload(&self) -> Request {
        match self.tab {
            Tab::Overview => Request::Overview,
            Tab::People => Request::People,
            Tab::Ensembles => Request::Ensembles,
            Tab::Works if self.may(Role::sees_works) => Request::Works { query: self.works_filter.clone() },
            Tab::Works => Request::Music,
        }
    }

    fn act(&mut self, code: KeyCode) -> Option<Request> {
        self.message = None;
        match code {
            KeyCode::Char('/') => {
                let filter = if self.tab == Tab::People { &self.people_filter } else { &self.works_filter };
                self.input = Some(Input::Search(filter.clone()));
            }
            KeyCode::Char('n') => {
                self.input = Some(Input::NewPerson {
                    name: String::new(),
                    address: String::new(),
                    role: Role::Member,
                    field: 0,
                });
            }
            KeyCode::Char('r') => {
                let Person { account, name, role, .. } = self.selected_person()?;
                self.input = Some(Input::ChooseRole { account, name, role });
            }
            KeyCode::Char('l') => {
                let Person { account, name, .. } = self.selected_person()?;
                return Some(Request::Link { account, name });
            }
            KeyCode::Char('d') => {
                let Person { account, name, .. } = self.selected_person()?;
                self.input = Some(Input::ConfirmRemove { account, name });
            }
            KeyCode::Enter => {
                let row = self.selected()?;
                if self.tab == Tab::Ensembles {
                    return Some(Request::Ensemble { id: self.ensembles.get(row)?.id });
                }
                let work = (*self.shown_works().get(row)?).clone();
                if work.mine.is_none() {
                    return Some(Request::Work { id: work.id });
                }
                self.show(Page::Mine(work));
            }
            _ => {}
        }
        None
    }

    fn show(&mut self, page: Page) {
        self.page = Some(page);
        self.scroll = 0;
    }

    fn typing(&mut self, code: KeyCode) -> Option<Request> {
        if code == KeyCode::Esc {
            // A search that is left shows everything again.
            if matches!(self.input.take(), Some(Input::Search(_))) {
                return self.search(String::new());
            }
            return None;
        }
        match self.input.as_mut()? {
            Input::ConfirmRemove { account, name } => {
                // Any other key keeps them; only `y` does not.
                let request = Request::Remove { account: *account, name: name.clone() };
                self.input = None;
                (code == KeyCode::Char('y')).then_some(request)
            }
            Input::ChooseRole { account, name, role } => match code {
                KeyCode::Enter => {
                    let request = Request::SetRole { account: *account, name: name.clone(), role: *role };
                    self.input = None;
                    Some(request)
                }
                code => {
                    turn(role, code);
                    None
                }
            },
            Input::Search(text) => {
                match code {
                    KeyCode::Enter => {
                        let text = text.clone();
                        self.input = None;
                        return self.search(text);
                    }
                    KeyCode::Backspace => _ = text.pop(),
                    KeyCode::Char(c) => push(text, c),
                    _ => return None,
                }
                self.search_here();
                None
            }
            Input::NewPerson { name, address, role, field } => {
                match (code, *field) {
                    (KeyCode::Enter, _) if name.trim().is_empty() => *field = 0,
                    (KeyCode::Enter, _) if address.trim().is_empty() => *field = 1,
                    // What was typed stays until the server has taken it.
                    (KeyCode::Enter, _) => {
                        let (name, address) = (name.trim().to_owned(), address.trim().to_owned());
                        return Some(Request::AddPerson { name, address, role: *role });
                    }
                    (KeyCode::Tab | KeyCode::Down, _) => *field = (*field + 1) % 3,
                    (KeyCode::BackTab | KeyCode::Up, _) => *field = (*field + 2) % 3,
                    (code, 2) => turn(role, code),
                    (KeyCode::Backspace, 0) => _ = name.pop(),
                    (KeyCode::Backspace, _) => _ = address.pop(),
                    (KeyCode::Char(c), 0) => push(name, c),
                    (KeyCode::Char(c), _) => push(address, c),
                    _ => {}
                }
                None
            }
        }
    }

    /// Takes pasted text into what is being typed – as text only: no line end in it confirms anything.
    pub fn paste(&mut self, pasted: &str) {
        let text = match &mut self.input {
            Some(Input::Search(text)) => text,
            Some(Input::NewPerson { name, field: 0, .. }) => name,
            Some(Input::NewPerson { address, field: 1, .. }) => address,
            _ => return,
        };
        pasted.trim().chars().for_each(|c| push(text, c));
        self.search_here();
    }

    /// Shows what fits what is typed so far, where that takes no server.
    fn search_here(&mut self) {
        let Some(Input::Search(text)) = &self.input else { return };
        let text = text.clone();
        match self.tab {
            Tab::People => self.people_filter = text,
            Tab::Works if !self.may(Role::sees_works) => self.works_filter = text,
            _ => return,
        }
        self.select(0);
    }

    fn search(&mut self, text: String) -> Option<Request> {
        self.select(0);
        if self.tab == Tab::People {
            self.people_filter = text;
            return None;
        }
        self.works_filter = text;
        self.may(Role::sees_works).then(|| self.reload())
    }

    /// Handles the mouse: a click does what the key or the row under it does, the wheel what the arrow keys do.
    pub fn mouse(&mut self, event: MouseEvent) -> Option<Request> {
        let at = Position::new(event.column, event.row);
        match event.kind {
            MouseEventKind::ScrollDown if self.input.is_none() => self.go(1),
            MouseEventKind::ScrollUp if self.input.is_none() => self.go(-1),
            MouseEventKind::Down(MouseButton::Left) => {
                if let Some((_, code)) = self.areas.actions.iter().find(|(area, _)| area.contains(at)) {
                    return self.key((*code).into());
                }
                if self.input.is_some() {
                    return None;
                }
                if let Some((_, tab)) = self.areas.tabs.iter().find(|(area, _)| area.contains(at)) {
                    return Some(self.open(*tab));
                }
                let list = self.areas.list;
                if list.contains(at) {
                    let row = self.list().offset() + usize::from(at.y - list.y);
                    if self.selected() == Some(row) {
                        return self.key(KeyCode::Enter.into());
                    }
                    if row < self.rows() {
                        self.select(row);
                    }
                }
            }
            _ => {}
        }
        None
    }

    /// Takes what the server answered; what to ask for next, if anything.
    pub fn outcome(&mut self, outcome: Outcome) -> Option<Request> {
        match outcome {
            Outcome::Overview(overview) => {
                self.overview = Some(*overview);
                if !self.tabs().contains(&self.tab) {
                    self.tab = Tab::Overview;
                    self.page = None;
                    self.input = None;
                }
            }
            Outcome::People(people) => self.people = people,
            Outcome::Ensembles(ensembles) => self.ensembles = ensembles,
            Outcome::Works(works) => self.works = works,
            Outcome::Ensemble(view) => self.show(Page::Ensemble(view)),
            Outcome::Work(view) => self.show(Page::Work(view)),
            Outcome::Link { name, link } => {
                self.input = None;
                self.show(Page::Link { name, link });
                return Some(self.reload());
            }
            Outcome::Done(text) => {
                self.input = None;
                self.message = Some((text, false));
                return Some(self.reload());
            }
            Outcome::Failed { text, rights } => {
                self.message = Some((text, true));
                return rights.then_some(Request::Overview);
            }
        }
        None
    }
}

fn contains(text: &str, filter: &str) -> bool {
    text.to_lowercase().contains(&filter.trim().to_lowercase())
}

fn push(text: &mut String, c: char) {
    if !c.is_control() && text.chars().count() < LONGEST {
        text.push(c);
    }
}

/// The next role with → or the space bar, the one before with ←.
fn turn(role: &mut Role, code: KeyCode) {
    let at = Role::ALL.iter().position(|one| one == role).unwrap_or_default();
    let by = match code {
        KeyCode::Right | KeyCode::Char(' ') => 1,
        KeyCode::Left => Role::ALL.len() - 1,
        _ => 0,
    };
    *role = Role::ALL[(at + by) % Role::ALL.len()];
}
