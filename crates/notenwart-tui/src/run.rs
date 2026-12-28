// SPDX-License-Identifier: AGPL-3.0-or-later
//! The console in a terminal: asks who is there, draws, reads keys and the mouse, carries out what the console asks for,
//! and signs out at the end.

use std::{
    io::{self, IsTerminal, Write, stdin, stdout},
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use kernoid_runtime::terminal::read_hidden;
use ratatui::{
    DefaultTerminal,
    crossterm::{
        event::{
            self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture, Event,
            KeyEventKind,
        },
        execute,
    },
};
use tokio::{
    runtime::Handle,
    signal::unix::{SignalKind, signal},
};

use crate::{Client, Console, Failure, Next, Request, Session, Texts, Theme, draw};

/// Why the console ended with an error.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Said(String),
    #[error("{0}")]
    Terminal(#[from] io::Error),
}

/// How often one may mistype before it ends.
const TRIES: usize = 3;
/// How long signing out may take once the program is told to stop.
const GRACE: Duration = Duration::from_secs(10);

/// Runs the console on the terminal for the server at an address (`https://host`) until it is left.
pub async fn run(server: &str) -> Result<(), Error> {
    let texts = Texts::detect();
    if !stdin().is_terminal() || !stdout().is_terminal() {
        return Err(Error::Said(texts.get("notenwart tui needs a terminal.").into()));
    }
    let client = Client::new(server, texts).map_err(|failure| said(texts, failure))?;
    let runtime = Handle::current();
    // Reading keys waits, which is nothing for the runtime's own threads.
    tokio::task::spawn_blocking(move || Terminal { client, texts, runtime }.run()).await.map_err(io::Error::other)?
}

fn said(texts: Texts, failure: Failure) -> Error {
    Error::Said(match failure {
        Failure::SignedOut => texts.get("Your session is over. Sign in again to go on.").into(),
        Failure::NotAllowed(text) | Failure::Other(text) => text,
    })
}

struct Terminal {
    client: Client,
    texts: Texts,
    runtime: Handle,
}

impl Terminal {
    fn run(&self) -> Result<(), Error> {
        println!("{}", self.texts.fill("notenwart at {server}", &[("server", self.client.origin())]));
        self.runtime.block_on(self.client.check()).map_err(|failure| said(self.texts, failure))?;
        print!("{}", self.texts.get("Email: "));
        stdout().flush()?;
        let mut address = String::new();
        stdin().read_line(&mut address)?;
        if address.trim().is_empty() {
            return Ok(());
        }
        let Some(mut session) = self.sign_in(&address)? else { return Ok(()) };
        // From here on there is something to end before the program does.
        let current = Arc::new(Mutex::new(session.clone()));
        self.sign_out_on_signal(&current);
        let (mut console, first) = Console::new(self.texts, Theme::detect());
        let mut pending = Some(first);
        loop {
            let left = self.show(&mut console, &session, pending.take());
            if !matches!(left, Ok(Left::SignedOut)) {
                if let Err(failure) = self.runtime.block_on(session.sign_out()) {
                    let Error::Said(why) = said(self.texts, failure) else { return Ok(()) };
                    eprintln!("{}", self.texts.fill(
                        "Could not sign out: {why} The session ends by itself within eight hours, or in the account settings of the web app.",
                        &[("why", &why)],
                    ));
                }
                return left.map(|_| ());
            }
            println!("{}", self.texts.get("Your session is over. Sign in again to go on."));
            let Some(again) = self.sign_in(&address)? else { return Ok(()) };
            session = again;
            *current.lock().unwrap_or_else(PoisonError::into_inner) = session.clone();
            let text = self.texts.get("Signed in again. What you did last may not have been done: do it again.");
            console.message = Some((text.into(), false));
            pending = Some(console.reload());
        }
    }

    /// Asks for the password, and a code if the account needs one. `None` when nothing is typed.
    fn sign_in(&self, address: &str) -> Result<Option<Session>, Error> {
        let mut tries = 1..=TRIES;
        let (session, next) = loop {
            tries.next();
            let password = read_hidden(self.texts.get("Password (not shown): "))?;
            if password.is_empty() {
                return Ok(None);
            }
            match self.runtime.block_on(self.client.sign_in(address, &password)) {
                Ok(signed_in) => break signed_in,
                Err(failure) if tries.is_empty() => return Err(said(self.texts, failure)),
                Err(failure) => println!("{}", said(self.texts, failure)),
            }
        };
        let passed = match next {
            Next::Nothing => return Ok(Some(session)),
            Next::Code => self.code(&session),
            Next::Passkey => Err(self.browser(
                "The second factor of this account is a passkey, and that takes a browser: use {server}/notenwart/, or add an authenticator app to your account there.",
            )),
            Next::SetUp => Err(self.browser(
                "Your organisation asks for a second factor, and this account has none yet. Set one up at {server}/notenwart/ first.",
            )),
        };
        if matches!(passed, Ok(true)) {
            return Ok(Some(session));
        }
        // Half a sign-in is not left behind.
        let _ = self.runtime.block_on(session.sign_out());
        passed.map(|_| None)
    }

    fn browser(&self, english: &'static str) -> Error {
        Error::Said(self.texts.fill(english, &[("server", self.client.origin())]))
    }

    /// Whether the second factor was passed; not when nothing is typed.
    fn code(&self, session: &Session) -> Result<bool, Error> {
        let mut tries = 1..=TRIES;
        loop {
            tries.next();
            let code = read_hidden(self.texts.get("Code of your authenticator app, or a recovery code (not shown): "))?;
            if code.trim().is_empty() {
                return Ok(false);
            }
            match self.runtime.block_on(session.code(&code)) {
                Ok(()) => return Ok(true),
                Err(failure) if tries.is_empty() => return Err(said(self.texts, failure)),
                Err(failure) => println!("{}", said(self.texts, failure)),
            }
        }
    }

    /// Signs out and ends the program when it is told to stop or its window is closed. Not left to the thread that reads keys:
    /// without a terminal it may wait for them for ever.
    fn sign_out_on_signal(&self, current: &Arc<Mutex<Session>>) {
        for kind in [SignalKind::terminate(), SignalKind::hangup(), SignalKind::interrupt()] {
            let current = current.clone();
            self.runtime.spawn(async move {
                let Ok(mut signal) = signal(kind) else { return };
                signal.recv().await;
                let session = current.lock().unwrap_or_else(PoisonError::into_inner).clone();
                let _ = tokio::time::timeout(GRACE, session.sign_out()).await;
                restore();
                std::process::exit(1);
            });
        }
    }

    /// Shows the console until it is left or the session is over; the terminal is as it was afterwards.
    fn show(&self, console: &mut Console, session: &Session, pending: Option<Request>) -> Result<Left, Error> {
        let mut terminal = ratatui::try_init()?;
        let left = execute!(stdout(), EnableBracketedPaste)
            .and_then(|()| self.shown(&mut terminal, console, session, pending));
        restore();
        Ok(left?)
    }

    fn shown(
        &self,
        terminal: &mut DefaultTerminal,
        console: &mut Console,
        session: &Session,
        mut pending: Option<Request>,
    ) -> io::Result<Left> {
        let mut mouse = false;
        while !console.quit {
            while let Some(request) = pending.take() {
                // Drawn first, so nobody wonders why nothing moves.
                let before = console.message.clone();
                console.message.get_or_insert((self.texts.get("Working …").into(), false));
                terminal.draw(|frame| draw(frame, console))?;
                console.message = before;
                match self.runtime.block_on(session.carry_out(request)) {
                    Ok(outcome) => pending = console.outcome(outcome),
                    Err(_) => return Ok(Left::SignedOut),
                }
            }
            if console.mouse != mouse {
                mouse = console.mouse;
                if mouse { execute!(stdout(), EnableMouseCapture)? } else { execute!(stdout(), DisableMouseCapture)? }
            }
            terminal.draw(|frame| draw(frame, console))?;
            pending = match event::read()? {
                Event::Key(key) if key.kind != KeyEventKind::Release => console.key(key),
                Event::Mouse(event) if console.mouse => console.mouse(event),
                Event::Paste(text) => {
                    console.paste(&text);
                    None
                }
                _ => None,
            };
        }
        Ok(Left::Quit)
    }
}

/// Leaves the terminal as it was, as far as there still is one.
fn restore() {
    let _ = execute!(stdout(), DisableMouseCapture, DisableBracketedPaste);
    let _ = ratatui::try_restore();
}

/// How the console was left.
enum Left {
    Quit,
    SignedOut,
}
