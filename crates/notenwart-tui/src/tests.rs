// SPDX-License-Identifier: AGPL-3.0-or-later
//! The console without a terminal and without a server. All names are made up.

use ratatui::{
    Terminal,
    backend::TestBackend,
    crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind},
};
use uuid::Uuid;

use crate::*;

fn person(n: u128, name: &str, role: Role) -> Person {
    let address = format!("{}@band.example", name.split(' ').next().unwrap().to_lowercase());
    Person { account: Uuid::from_u128(n), name: name.into(), address, role, active: true, ensembles: vec![] }
}

fn overview(role: Option<Role>) -> Outcome {
    let account = Account { id: Uuid::from_u128(1), name: "Ada Beispiel".into(), address: "ada@band.example".into() };
    let library = role.map(|role| Library { name: "Stadtkapelle Beispiel".into(), role });
    let step = |step: &str, done, optional| Step { step: step.into(), done, optional };
    let system = (role == Some(Role::Admin)).then(|| System {
        version: "0.2.0".into(),
        mail: false,
        ocr: true,
        ai: false,
        largest_upload: 200 * 1024 * 1024,
        people: 3,
        ensembles: 1,
        works: 2,
        parts: 7,
        recordings: 0,
        steps: vec![step("logo", false, true), step("ensembles", true, false), step("backups", false, false)],
    });
    let status = Status { account, set_up: true, library };
    Outcome::Overview(Box::new(Overview { server: "https://music.example.org".into(), status, system }))
}

/// A console of someone with this role, on the tab with this key.
fn console(role: Role, tab: char) -> Console {
    let (mut console, first) = Console::new(Texts::English, Theme::NoColor);
    assert_eq!(first, Request::Overview);
    assert_eq!(console.outcome(overview(Some(role))), None);
    console.people = vec![
        person(1, "Ada Beispiel", Role::Admin),
        person(2, "Bo Muster", Role::Member),
        person(3, "Cleo", Role::Leader),
    ];
    console.people[2].ensembles = vec!["Bläserklasse".into()];
    let work = |n, title: &str| WorkRow {
        id: Uuid::from_u128(n),
        title: title.into(),
        composer: Some("Anna Erfunden".into()),
        parts: 7,
        mine: (role == Role::Member).then(|| ("Bläserklasse".into(), vec!["Flöte 1".into()])),
    };
    console.works = vec![work(10, "Marsch der Muster"), work(11, "Walzer")];
    console.ensembles = vec![Ensemble { id: Uuid::from_u128(20), name: "Bläserklasse".into(), members: 1, works: 2 }];
    console.key(KeyCode::Char(tab).into());
    console
}

fn press(console: &mut Console, keys: &str) -> Option<Request> {
    keys.chars().map(|c| console.key(KeyCode::Char(c).into())).last().flatten()
}

fn screen_of(console: &mut Console, width: u16, height: u16) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|frame| draw(frame, console)).unwrap();
    let buffer = terminal.backend().buffer().clone();
    let row = |y| (0..width).map(|x| buffer[(x, y)].symbol()).collect::<String>().trim_end().to_owned();
    (0..height).map(row).collect()
}

fn screen(console: &mut Console) -> String {
    screen_of(console, 100, 30).join("\n")
}

/// Clicks on the first place that shows `text`.
fn click(console: &mut Console, text: &str) -> Option<Request> {
    let rows = screen_of(console, 100, 30);
    let (y, x) = rows
        .iter()
        .enumerate()
        .find_map(|(y, row)| row.find(text).map(|x| (y, row[..x].chars().count())))
        .unwrap_or_else(|| panic!("no {text:?} in\n{}", rows.join("\n")));
    mouse(console, MouseEventKind::Down(MouseButton::Left), x as u16, y as u16)
}

fn mouse(console: &mut Console, kind: MouseEventKind, column: u16, row: u16) -> Option<Request> {
    console.mouse(MouseEvent { kind, column, row, modifiers: KeyModifiers::NONE })
}

#[test]
fn everyone_has_what_their_role_may_do() {
    // crossterm calls it Return on a Mac and Enter elsewhere.
    let name = |code: KeyCode| if code == KeyCode::Enter { "Enter".to_owned() } else { code.to_string() };
    let keys = |role, tab| {
        let mut console = console(role, tab);
        let keys = console.actions().into_iter().map(|(code, _)| name(code)).collect::<Vec<_>>();
        (console.tabs().len(), keys.join(" "))
    };
    assert_eq!(keys(Role::Admin, '2'), (4, "/ n r l m q".into()), "nobody takes themselves out");
    assert_eq!(keys(Role::Library, '2'), (4, "/ m q".into()));
    assert_eq!(keys(Role::Leader, '2'), (3, "Enter m q".into()), "the ensembles");
    assert_eq!(keys(Role::Member, '3'), (3, "/ Enter m q".into()), "their music");
    // A key the bar does not offer does nothing.
    let mut staff = console(Role::Library, '2');
    for key in "nrldy".chars() {
        assert_eq!((press(&mut staff, &key.to_string()), &staff.input), (None, &None), "{key}");
    }
    let mut outside = Console::new(Texts::English, Theme::NoColor).0;
    outside.outcome(overview(None));
    assert_eq!(outside.tabs(), [Tab::Overview]);
    assert!(screen(&mut outside).contains("You are not in the library"));
}

#[test]
fn a_tab_asks_for_what_it_shows() {
    let mut admin = console(Role::Admin, '1');
    assert_eq!(press(&mut admin, "2"), Some(Request::People));
    assert_eq!(press(&mut admin, "3"), Some(Request::Ensembles));
    assert_eq!(press(&mut admin, "4"), Some(Request::Works { query: String::new() }));
    assert_eq!(admin.key(KeyCode::Tab.into()), Some(Request::Overview));
    assert_eq!(admin.key(KeyCode::BackTab.into()), Some(Request::Works { query: String::new() }));
    assert_eq!(press(&mut admin, "5"), None);
    assert_eq!(press(&mut console(Role::Member, '1'), "3"), Some(Request::Music));
}

#[test]
fn someone_new_is_typed_and_kept_until_the_server_took_them() {
    let mut console = console(Role::Admin, '2');
    press(&mut console, "nMia Muster");
    assert_eq!(console.key(KeyCode::Enter.into()), None, "the address is missing");
    console.paste("mia@band.example\r\n");
    console.key(KeyCode::Tab.into());
    console.key(KeyCode::Right.into());
    let role = Role::Leader;
    let add = Request::AddPerson { name: "Mia Muster".into(), address: "mia@band.example".into(), role };
    assert_eq!(console.key(KeyCode::Enter.into()), Some(add.clone()));
    console.outcome(Outcome::Failed { text: "This address is in use".into(), rights: false });
    let shown = screen(&mut console);
    assert!(shown.contains("New person – This address is in use") && shown.contains("mia@band.example"), "{shown}");
    assert_eq!(console.key(KeyCode::Enter.into()), Some(add));
    let link = Link { url: format!("https://music.example.org/#{}", "x".repeat(150)), expires_at: "no date".into() };
    assert_eq!(console.outcome(Outcome::Link { name: "Mia Muster".into(), link: link.clone() }), Some(Request::People));
    // The whole link, and nothing beside it, so it can be selected over the end of the line.
    let rows = screen_of(&mut console, 100, 30);
    let from = rows.iter().position(|row| row.starts_with("https://")).unwrap();
    assert_eq!(rows[from..from + 2].concat(), link.url);
    console.key(KeyCode::Esc.into());
    assert!(!screen(&mut console).contains("https://music.example.org/#"));
}

#[test]
fn a_role_changes_only_when_confirmed() {
    let mut console = console(Role::Admin, '2');
    console.key(KeyCode::Down.into());
    assert_eq!(press(&mut console, "r"), None);
    for _ in 0..2 {
        assert_eq!(console.key(KeyCode::Right.into()), None);
    }
    let (account, name) = (Uuid::from_u128(2), "Bo Muster".to_owned());
    assert_eq!(console.key(KeyCode::Enter.into()), Some(Request::SetRole { account, name, role: Role::Library }));
    press(&mut console, "r");
    assert_eq!((console.key(KeyCode::Esc.into()), &console.input), (None, &None));
}

#[test]
fn nobody_is_removed_without_a_question_with_their_name() {
    let mut console = console(Role::Admin, '2');
    console.key(KeyCode::Down.into());
    assert_eq!(press(&mut console, "d"), None);
    assert!(screen(&mut console).contains("Remove Bo Muster from the library?"));
    assert_eq!((console.key(KeyCode::Enter.into()), &console.input), (None, &None), "Enter keeps them");
    press(&mut console, "d");
    assert_eq!(click(&mut console, "keep"), None);
    assert_eq!(console.input, None);
    press(&mut console, "d");
    let remove = Request::Remove { account: Uuid::from_u128(2), name: "Bo Muster".into() };
    assert_eq!(press(&mut console, "y"), Some(remove.clone()));
    press(&mut console, "d");
    assert_eq!(click(&mut console, "y remove"), Some(remove));
    // Pasted text confirms nothing.
    press(&mut console, "d");
    console.paste("y\n");
    assert!(console.input.is_some());
}

#[test]
fn a_click_does_what_the_key_does() {
    let mut console = console(Role::Admin, '1');
    assert_eq!(click(&mut console, "2 People"), Some(Request::People));
    assert_eq!(click(&mut console, "Cleo"), None);
    assert_eq!(console.selected(), Some(2));
    assert_eq!(click(&mut console, "l link"), Some(Request::Link { account: Uuid::from_u128(3), name: "Cleo".into() }));
    mouse(&mut console, MouseEventKind::ScrollUp, 5, 5);
    assert_eq!(console.selected(), Some(1));
    click(&mut console, "r role");
    assert_eq!(click(&mut console, "→ role"), None);
    assert!(matches!(&console.input, Some(Input::ChooseRole { role: Role::Leader, .. })));
    click(&mut console, "esc cancel");
    click(&mut console, "4 Works");
    assert_eq!(click(&mut console, "Walzer"), None);
    assert_eq!(click(&mut console, "Walzer"), Some(Request::Work { id: Uuid::from_u128(11) }), "a second click opens");
    assert_eq!(click(&mut console, "enter open"), Some(Request::Work { id: Uuid::from_u128(11) }));
    click(&mut console, "m mouse off");
    assert!(!console.mouse);
    press(&mut console, "m");
    assert!(console.mouse);
    click(&mut console, "q quit");
    assert!(console.quit);
}

#[test]
fn searching() {
    let mut admin = console(Role::Admin, '2');
    press(&mut admin, "/bläser");
    let names = admin.shown_people().iter().map(|person| person.name.clone()).collect::<Vec<_>>();
    assert_eq!(names, ["Cleo"], "by ensemble, as one types");
    press(&mut admin, "q");
    assert!(!admin.quit && screen(&mut admin).contains("No matches"));
    admin.key(KeyCode::Esc.into());
    assert_eq!(admin.shown_people().len(), 3);
    press(&mut admin, "4");
    press(&mut admin, "/walz");
    assert_eq!(admin.key(KeyCode::Enter.into()), Some(Request::Works { query: "walz".into() }));
    let mut member = console(Role::Member, '3');
    press(&mut member, "/WALZ");
    assert_eq!((member.key(KeyCode::Enter.into()), member.shown_works().len()), (None, 1), "without the server");
    assert_eq!(member.key(KeyCode::Enter.into()), None);
    assert!(screen(&mut member).contains("Flöte 1"));
}

#[test]
fn whoever_loses_a_role_loses_its_tabs() {
    let mut console = console(Role::Admin, '2');
    let refused = Outcome::Failed { text: "Only admins may do this.".into(), rights: true };
    assert_eq!(console.outcome(refused), Some(Request::Overview));
    console.outcome(overview(Some(Role::Member)));
    assert_eq!((console.tab, console.tabs().len()), (Tab::Overview, 3));
    assert!(screen(&mut console).contains("Only admins may do this."), "and still reads why");
}

#[test]
fn the_overview_says_what_is_left_to_do() {
    let mut console = console(Role::Admin, '1');
    let shown = screen(&mut console);
    for text in ["Stadtkapelle Beispiel", "1 of 2 steps done.", "[ ] Logo (optional)", "[x] Create the ensembles"] {
        assert!(shown.contains(text), "{text} in\n{shown}");
    }
    console.texts = Texts::German;
    let shown = screen(&mut console);
    assert!(shown.contains("1 Übersicht") && shown.contains("[ ] Regelmäßig sichern"), "{shown}");
}

#[test]
fn a_long_page_scrolls_to_its_end_and_no_further() {
    let mut console = console(Role::Admin, '3');
    let works = (1..=60).map(|n| format!("Work {n}.")).collect();
    let view = EnsembleView { name: "Band".into(), members: vec![("Bo".into(), true, "Flöte 1".into())], works };
    console.outcome(Outcome::Ensemble(Box::new(view)));
    let shown = screen(&mut console);
    assert!(shown.contains("Bo (leads): Flöte 1") && !shown.contains("Work 60."));
    console.key(KeyCode::End.into());
    let shown = screen(&mut console);
    assert!(shown.contains("Work 60.") && shown.contains("Work 50."), "{shown}");
    console.key(KeyCode::Up.into());
    assert!(!screen(&mut console).contains("Work 60."));
    console.key(KeyCode::Esc.into());
    assert!(screen(&mut console).contains("1 member"));
}

#[test]
fn a_small_terminal_and_a_long_list() {
    let mut console = console(Role::Admin, '2');
    console.people =
        (0..200).map(|n| person(n + 1, &format!("Person{n} 名前名前名前名前名前名前名前"), Role::Member)).collect();
    for (width, height) in [(1, 1), (5, 3), (20, 8), (80, 24)] {
        screen_of(&mut console, width, height);
    }
    console.key(KeyCode::End.into());
    assert!(screen(&mut console).contains("person199@band.example"));
    // The rows moved: a click is on the one that is shown there.
    click(&mut console, "person190@");
    assert_eq!(console.selected(), Some(190));
    press(&mut console, "n");
    press(&mut console, &"long ".repeat(200));
    assert!(screen_of(&mut console, 80, 24).join("\n").contains("long ▏"));
}

#[test]
fn control_c_ends_it_anywhere() {
    let mut console = console(Role::Admin, '2');
    press(&mut console, "n");
    console.key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
    assert!(console.quit);
}
