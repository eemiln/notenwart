// SPDX-License-Identifier: AGPL-3.0-or-later
//! Drawing the console: the tabs, a list or a page, what is being typed or happened last, and the keys.

use ratatui::{
    Frame,
    crossterm::event::KeyCode,
    layout::{Constraint, Layout, Rect},
    style::Style,
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Row, Table, Wrap},
};

use crate::{
    console::{Console, Input, Page, Tab},
    views::{Overview, Role, WorkRow},
};

impl Console {
    fn t(&self, english: &'static str) -> &'static str {
        self.texts.get(english)
    }

    fn title(&self, tab: Tab) -> &'static str {
        match tab {
            Tab::Overview => self.t("Overview"),
            Tab::People => self.t("People"),
            Tab::Ensembles => self.t("Ensembles"),
            Tab::Works if self.role() == Some(Role::Member) => self.t("My music"),
            Tab::Works => self.t("Works"),
        }
    }
}

/// Draws the console and remembers where one can click.
pub fn draw(frame: &mut Frame<'_>, console: &mut Console) {
    let [tabs, main, input, bar] =
        Layout::vertical([Constraint::Length(1), Constraint::Min(3), Constraint::Length(4), Constraint::Length(1)])
            .areas(frame.area());
    draw_tabs(frame, console, tabs);
    console.areas.list = Rect::default();
    console.areas.hidden = 0;
    match (&console.page, console.tab) {
        (Some(open), _) => {
            let (title, lines) = page_lines(console, open);
            // Without a frame at the sides a link can be selected as it is, over the ends of lines.
            let borders = if matches!(open, Page::Link { .. }) { Borders::TOP } else { Borders::ALL };
            draw_page(frame, console, main, title, lines, borders);
        }
        (None, Tab::Overview) => {
            let lines = console.overview.as_ref().map(|overview| overview_lines(console, overview));
            draw_page(frame, console, main, console.t("Overview").into(), lines.unwrap_or_default(), Borders::ALL);
        }
        (None, _) => draw_list(frame, console, main),
    }
    draw_input(frame, console, input);
    draw_bar(frame, console, bar);
}

/// Puts a piece of text at `x`, and gives where it is.
fn place(spans: &mut Vec<Span<'static>>, x: &mut u16, area: Rect, span: Span<'static>) -> Rect {
    let width = u16::try_from(span.width()).unwrap_or(u16::MAX);
    let at = Rect::new(*x, area.y, width, 1).intersection(area);
    *x = x.saturating_add(width);
    spans.push(span);
    at
}

fn draw_tabs(frame: &mut Frame<'_>, console: &mut Console, area: Rect) {
    let (mut spans, mut x, mut places) = (Vec::new(), area.x, Vec::new());
    place(&mut spans, &mut x, area, Span::styled(" notenwart ", console.theme.title()));
    if let Some(overview) = &console.overview {
        for (n, tab) in console.tabs().into_iter().enumerate() {
            let style = if tab == console.tab { console.theme.selected() } else { Style::default() };
            let text = format!(" {} {} ", n + 1, console.title(tab));
            places.push((place(&mut spans, &mut x, area, Span::styled(text, style)), tab));
            place(&mut spans, &mut x, area, " ".into());
        }
        if let Some(library) = &overview.status.library {
            place(&mut spans, &mut x, area, Span::styled(format!(" {}", library.name), console.theme.muted()));
        }
    }
    console.areas.tabs = places;
    frame.render_widget(Line::from(spans), area);
}

fn draw_page(
    frame: &mut Frame<'_>,
    console: &mut Console,
    area: Rect,
    title: String,
    lines: Vec<Line<'static>>,
    borders: Borders,
) {
    let block = Block::new().borders(borders).border_style(console.theme.muted());
    let block = block.title(Span::styled(format!(" {title} "), console.theme.title()));
    let inside = block.inner(area);
    let rows = |line: &Line<'_>| line.width().div_ceil(usize::from(inside.width.max(1))).max(1);
    // Words that do not fit move to the next line, so it may take one more than its width says.
    let rows: usize = lines.iter().map(|line| if rows(line) > 1 { rows(line) + 1 } else { 1 }).sum();
    console.areas.hidden = u16::try_from(rows).unwrap_or(u16::MAX).saturating_sub(inside.height);
    console.scroll = console.scroll.min(console.areas.hidden);
    let page = Paragraph::new(lines).wrap(Wrap { trim: false }).scroll((console.scroll, 0));
    frame.render_widget(page.block(block), area);
}

fn heading(console: &Console, text: &str) -> Line<'static> {
    Line::styled(text.to_owned(), console.theme.title())
}

fn overview_lines(console: &Console, overview: &Overview) -> Vec<Line<'static>> {
    let texts = console.texts;
    let fact = |label: &'static str, value: &str| Line::from(format!("{:<16} {value}", texts.get(label)));
    let status = &overview.status;
    let account = &status.account;
    let mut lines = vec![fact("Signed in as", &format!("{} ({})", account.name, account.address))];
    match &status.library {
        Some(library) => {
            lines.push(fact("Library", &library.name));
            lines.push(fact("Role", texts.get(library.role.name())));
        }
        None if status.set_up => lines.push(Line::from(
            texts.get("You are not in the library of your organisation. Ask one of its admins to add you."),
        )),
        None => lines.push(Line::from(texts.get("The organisation has no library yet."))),
    }
    let Some(system) = &overview.system else {
        lines.push(fact("Server", &overview.server));
        return lines;
    };
    let yes = |yes| texts.get(if yes { "yes" } else { "no" });
    lines.push(fact("Server", &format!("{} (notenwart {})", overview.server, system.version)));
    lines.push(fact("Largest upload", &format!("{} MiB", system.largest_upload / 1024 / 1024)));
    lines.push(fact("Email", yes(system.mail)));
    lines.push(fact("Reads scans", yes(system.ocr)));
    lines.push(fact("AI", yes(system.ai)));
    lines.push(Line::default());
    let counts =
        [system.people, system.ensembles, system.works, system.parts, system.recordings].map(|n| n.to_string());
    let [people, ensembles, works, parts, recordings] = counts.each_ref().map(String::as_str);
    lines.push(Line::from(texts.fill(
        "People: {people} · Ensembles: {ensembles} · Works: {works} · Parts: {parts} · Recordings: {recordings}",
        &[("people", people), ("ensembles", ensembles), ("works", works), ("parts", parts), ("recordings", recordings)],
    )));
    lines.push(Line::default());
    lines.push(heading(console, texts.get("Setting up")));
    let needed = system.steps.iter().filter(|step| !step.optional);
    let (total, done) = (needed.clone().count(), needed.filter(|step| step.done).count());
    lines.push(Line::from(if done == total {
        texts.get("Everything is set up.").to_owned()
    } else {
        texts.fill("{done} of {total} steps done.", &[("done", &done.to_string()), ("total", &total.to_string())])
    }));
    for step in &system.steps {
        let title = match step.step.as_str() {
            "logo" => texts.get("Logo"),
            "instruments" => texts.get("Check the instruments"),
            "ensembles" => texts.get("Create the ensembles"),
            "people" => texts.get("Add people"),
            "music" => texts.get("Bring in the music"),
            "mail" => texts.get("Email"),
            "notice" => texts.get("Try a notice"),
            "backups" => texts.get("Back up regularly"),
            // Of a newer server.
            other => other,
        };
        let optional = if step.optional { format!(" ({})", texts.get("optional")) } else { String::new() };
        lines.push(Line::from(format!("  [{}] {title}{optional}", if step.done { 'x' } else { ' ' })));
    }
    lines
}

/// A moment as `2026-12-29 14:05 CET`, where this computer is.
fn moment(rfc3339: &str) -> String {
    rfc3339.parse::<jiff::Timestamp>().map_or(rfc3339.to_owned(), |at| {
        at.to_zoned_datetime(jiff::tz::TimeZone::system()).strftime("%Y-%m-%d %H:%M %Z").to_string()
    })
}

/// The title and the lines of what is open.
fn page_lines(console: &Console, page: &Page) -> (String, Vec<Line<'static>>) {
    let texts = console.texts;
    let mut lines = Vec::new();
    match page {
        Page::Link { name, link } => {
            let who = &[("name", name.as_str())];
            lines.push(Line::from(texts.fill(
                "{name} chooses a password with this link. Give it to them only: whoever has it has the account.",
                who,
            )));
            lines.push(Line::from(texts.fill("Works once, until {date}.", &[("date", &moment(&link.expires_at))])));
            lines.push(Line::default());
            lines.push(Line::from(link.url.clone()));
            (texts.get("Link to choose a password").into(), lines)
        }
        Page::Ensemble(view) => {
            lines.push(heading(console, texts.get("Members")));
            for (name, leads, plays) in &view.members {
                let leads = if *leads { format!(" ({})", texts.get("leads")) } else { String::new() };
                let plays = if plays.is_empty() { String::new() } else { format!(": {plays}") };
                lines.push(Line::from(format!("  {name}{leads}{plays}")));
            }
            lines.push(Line::default());
            lines.push(heading(console, texts.get("Works")));
            lines.extend(view.works.iter().map(|work| Line::from(format!("  {work}"))));
            (view.name.clone(), lines)
        }
        Page::Mine(work) => {
            let (ensemble, parts) = work.mine.clone().unwrap_or_default();
            lines.extend(work.composer.as_ref().map(|name| Line::from(format!("{}: {name}", texts.get("Composer")))));
            lines.push(Line::from(format!("{}: {ensemble}", texts.get("Ensemble"))));
            lines.push(Line::default());
            lines.push(heading(console, texts.get("Parts")));
            lines.extend(parts.into_iter().map(|part| Line::from(format!("  {part}"))));
            (work.title.clone(), lines)
        }
        Page::Work(view) => {
            let work = &view.work;
            let tags = Some(work.tags.join(", ")).filter(|tags| !tags.is_empty());
            for (label, value) in [
                (texts.get("Composer"), &work.composer),
                (texts.get("Arranger"), &work.arranger),
                (texts.get("Lyricist"), &work.lyricist),
                (texts.get("Publisher"), &work.publisher),
                (texts.get("Instrumentation"), &work.instrumentation),
                (texts.get("Place in the archive"), &work.archive_location),
                (texts.get("Tags"), &tags),
                (texts.get("Notes"), &work.notes),
            ] {
                lines.extend(value.as_ref().map(|value| Line::from(format!("{label}: {value}"))));
            }
            let pages = |n: i64| texts.count(n, "{n} page", "{n} pages");
            lines.push(Line::default());
            lines.push(heading(console, texts.get("Files")));
            let files = view.sources.iter().map(|file| (&file.file_name, file.pages));
            lines.extend(files.map(|(name, n)| Line::from(format!("  {name} ({})", pages(n)))));
            lines.push(Line::default());
            lines.push(heading(console, texts.get("Parts")));
            let parts =
                view.parts.iter().map(|part| (&part.label, i64::try_from(part.pages.len()).unwrap_or(i64::MAX)));
            lines.extend(parts.map(|(label, n)| Line::from(format!("  {label} ({})", pages(n)))));
            (work.title.clone(), lines)
        }
    }
}

fn draw_list(frame: &mut Frame<'_>, console: &mut Console, area: Rect) {
    let texts = console.texts;
    let (filter, rows, widths, none): (&str, Vec<Row<'static>>, Vec<Constraint>, _) = match console.tab {
        Tab::Overview | Tab::People => {
            let row = |person: &crate::views::Person| {
                let ensembles = person.ensembles.join(", ");
                let last = if person.active { ensembles } else { texts.get("deactivated").into() };
                let row = [person.name.clone(), person.address.clone(), texts.get(person.role.name()).into(), last];
                if person.active { Row::new(row) } else { Row::new(row).style(console.theme.muted()) }
            };
            let widths = vec![Constraint::Fill(3), Constraint::Fill(4), Constraint::Length(15), Constraint::Fill(3)];
            (&console.people_filter, console.shown_people().into_iter().map(row).collect(), widths, "No people yet.")
        }
        Tab::Ensembles => {
            let row = |one: &crate::views::Ensemble| {
                let members = texts.count(one.members, "{n} member", "{n} members");
                Row::new([one.name.clone(), members, texts.count(one.works, "{n} work", "{n} works")])
            };
            let widths = vec![Constraint::Fill(1), Constraint::Length(16), Constraint::Length(12)];
            let staff = console.role().is_some_and(Role::sees_people);
            let none = if staff { "No ensembles yet." } else { "You are not in an ensemble yet." };
            ("", console.ensembles.iter().map(row).collect(), widths, none)
        }
        Tab::Works => {
            let row = |work: &WorkRow| {
                let parts = match &work.mine {
                    Some((ensemble, _)) => ensemble.clone(),
                    None => texts.count(work.parts, "{n} part", "{n} parts"),
                };
                Row::new([work.title.clone(), work.composer.clone().unwrap_or_default(), parts])
            };
            let last = if console.role() == Some(Role::Member) { Constraint::Fill(2) } else { Constraint::Length(12) };
            let widths = vec![Constraint::Fill(3), Constraint::Fill(2), last];
            (&console.works_filter, console.shown_works().into_iter().map(row).collect(), widths, "No works yet.")
        }
    };
    let mut title = format!(" {} ", console.title(console.tab));
    if !filter.is_empty() {
        title += &format!("– “{filter}” ");
    }
    let empty = rows.is_empty().then_some(if filter.is_empty() { none } else { "No matches" });
    let block = Block::bordered().border_style(console.theme.muted()).title(Span::styled(title, console.theme.title()));
    let inside = block.inner(area);
    let table = Table::new(rows, widths).block(block).row_highlight_style(console.theme.selected());
    let selected = console.selected();
    console.list().select(selected);
    frame.render_stateful_widget(table, area, console.list());
    if let Some(empty) = empty {
        frame.render_widget(Line::styled(texts.get(empty), console.theme.muted()), inside);
    }
    console.areas.list = inside;
}

/// The end of what is typed, where there is no room for all of it.
fn end(text: &str, width: usize) -> &str {
    let from = text.char_indices().map(|(at, _)| at).find(|at| Span::raw(&text[*at..]).width() <= width);
    &text[from.unwrap_or(text.len())..]
}

fn draw_input(frame: &mut Frame<'_>, console: &Console, area: Rect) {
    let texts = console.texts;
    let room = usize::from(area.width.saturating_sub(4));
    let (mut title, mut style) = (String::new(), Style::default());
    let lines = match &console.input {
        Some(Input::Search(text)) => {
            title = texts.get("Search").into();
            vec![Line::from(format!("{}▏", end(text, room)))]
        }
        Some(Input::ConfirmRemove { name, .. }) => {
            (title, style) = (texts.fill("Remove {name} from the library?", &[("name", name)]), console.theme.danger());
            vec![Line::from(texts.get("They leave all ensembles here. Their account stays with the organisation."))]
        }
        Some(Input::ChooseRole { name, role, .. }) => {
            title = texts.fill("Role of {name}", &[("name", name)]);
            vec![roles(console, *role)]
        }
        Some(Input::NewPerson { name, address, role, field }) => {
            title = texts.get("New person").into();
            // A failure is shown where one is looking.
            if let Some((text, true)) = &console.message {
                (title, style) = (format!("{title} – {text}"), console.theme.danger());
            }
            let mark = |one: usize| if *field == one { "▏" } else { "" };
            let half = (room / 2).saturating_sub(10);
            let text = |label, text, one| format!("{}: {}{}", texts.get(label), end(text, half), mark(one));
            let role = if *field == 2 {
                roles(console, *role)
            } else {
                Line::from(format!("{}: {}", texts.get("Role"), texts.get(role.name())))
            };
            vec![Line::from(format!("{}   {}", text("Name", name, 0), text("Email", address, 1))), role]
        }
        None => {
            let (text, failed) = console.message.clone().unwrap_or_default();
            if failed {
                style = console.theme.danger();
            }
            vec![Line::from(text)]
        }
    };
    let mut block = Block::bordered().border_style(console.theme.muted());
    if !title.is_empty() {
        let style = if style == Style::default() { console.theme.title() } else { style };
        block = block.title(Span::styled(format!(" {title} "), style));
    }
    frame.render_widget(Paragraph::new(lines).style(style).wrap(Wrap { trim: false }).block(block), area);
}

/// The roles side by side, the chosen one marked.
fn roles(console: &Console, chosen: Role) -> Line<'static> {
    let role = |role: Role| {
        let style = if role == chosen { console.theme.selected() } else { Style::default() };
        [Span::styled(format!(" {} ", console.t(role.name())), style), Span::raw(" ")]
    };
    Line::from_iter([Span::raw("← → ")].into_iter().chain(Role::ALL.into_iter().flat_map(role)))
}

fn draw_bar(frame: &mut Frame<'_>, console: &mut Console, area: Rect) {
    let (mut spans, mut x, mut places) = (Vec::new(), area.x, Vec::new());
    for (code, label) in console.actions() {
        let key = match code {
            KeyCode::Char(c) => c.to_string(),
            KeyCode::Right => "→".into(),
            KeyCode::Enter => console.t("enter").into(),
            KeyCode::Tab => console.t("tab").into(),
            _ => console.t("esc").into(),
        };
        let key = place(&mut spans, &mut x, area, Span::styled(format!(" {key} "), console.theme.title()));
        let label = place(&mut spans, &mut x, area, Span::raw(format!("{} ", console.t(label))));
        places.push((key.union(label), code));
    }
    console.areas.actions = places;
    frame.render_widget(Line::from(spans), area);
}
