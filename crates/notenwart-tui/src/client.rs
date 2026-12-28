// SPDX-License-Identifier: AGPL-3.0-or-later
//! The server, over HTTP: signing in as anyone does (kernoid's API), and what the console asks for (notenwart's). A session
//! has the rights of its account and no others.

use std::time::Duration;

use kernoid_http::{Client as Http, Kind, Method, Response, Url, url::Host};
use kernoid_runtime::Secret;
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    clean::clean,
    console::{Outcome, Request},
    texts::Texts,
    views::{
        AddedPerson, Ensemble, EnsembleDetail, Instrument, Link, MyEnsemble, Overview, Status, System, WorkDetail,
        WorkEntry, WorkRow,
    },
};

const API: &str = "/notenwart/api/v1";
/// The most bytes of an answer: the works of a large library take a few of these MiB.
const LARGEST: usize = 64 * 1024 * 1024;

/// Why the server did not do what it was asked, in the user's language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// The session is over, or was ended elsewhere.
    SignedOut,
    /// The account may not do this (any more).
    NotAllowed(String),
    Other(String),
}

/// What else a sign-in needs after the password.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    Nothing,
    /// A code of an authenticator app, or a recovery code.
    Code,
    /// A passkey, which only a browser can ask for.
    Passkey,
    /// The organisation asks for a second factor, and the account has none yet.
    SetUp,
}

/// A server, without a session.
#[derive(Clone)]
pub struct Client {
    http: Http,
    origin: String,
    texts: Texts,
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client").field("origin", &self.origin).finish_non_exhaustive()
    }
}

/// Signed in. [`Session::sign_out`] ends it; dropping it does not.
#[derive(Debug, Clone)]
pub struct Session {
    client: Client,
    token: Secret,
}

/// The origin of the server someone names: `https://` unless they say otherwise, and no path. `None` for what is no address
/// of a server, or would send a password unencrypted over a network: plain HTTP is for this machine alone.
fn origin(server: &str) -> Option<String> {
    let server = server.trim();
    let url = if server.contains("://") { server.to_owned() } else { format!("https://{server}") };
    let url = Url::parse(&url).ok().filter(|url| url.username().is_empty() && url.password().is_none())?;
    let local = match url.host()? {
        Host::Domain(name) => name == "localhost" || name.ends_with(".localhost"),
        Host::Ipv4(address) => address.is_loopback(),
        Host::Ipv6(address) => address.is_loopback(),
    };
    (url.scheme() == "https" || url.scheme() == "http" && local).then(|| url.origin().ascii_serialization())
}

/// How kernoid and notenwart say what is wrong.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Problem {
    /// notenwart's.
    code: Option<String>,
    error: Option<String>,
    /// RFC 9457, as kernoid has it.
    r#type: Option<String>,
    detail: Option<String>,
    title: Option<String>,
}

impl Client {
    pub fn new(server: &str, texts: Texts) -> Result<Self, Failure> {
        let other = |text: String| Failure::Other(text);
        let Some(origin) = origin(server) else {
            return Err(other(texts.fill(
                "“{server}” is no address of a server. It begins with https://; http:// works only for this computer (localhost).",
                &[("server", &crate::clean::safe(server))],
            )));
        };
        let http = Http::builder()
            .user_agent(concat!("notenwart-tui/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(60))
            .build()
            .map_err(|error| other(error.to_string()))?;
        Ok(Self { http, origin, texts })
    }

    /// `https://host`, without a path.
    pub fn origin(&self) -> &str {
        &self.origin
    }

    /// Whether a notenwart answers there – asked before anyone types a password.
    pub async fn check(&self) -> Result<(), Failure> {
        match self.ask::<Value>(None, Method::GET, &format!("{API}/status"), None).await {
            Ok(_) | Err(Failure::SignedOut) => Ok(()),
            Err(failure) => Err(failure),
        }
    }

    /// Signs in with a password, and says what is needed before the session can be used.
    pub async fn sign_in(&self, address: &str, password: &str) -> Result<(Session, Next), Failure> {
        #[derive(Deserialize)]
        struct Made {
            token: String,
        }
        #[derive(Deserialize)]
        struct Factors {
            totp: bool,
            passkeys: i64,
            recovery_codes_left: i64,
            needed: bool,
        }
        let body = json!({ "address": address.trim(), "password": password });
        let made: Result<Made, _> = self.ask(None, Method::POST, "/v1/sessions", Some(body)).await;
        let token = match made {
            Ok(made) => Secret::from(made.token.as_str()),
            Err(Failure::SignedOut) => {
                return Err(self.other(
                    "The address or the password is wrong. An account that has only a passkey or single sign-on signs in to the web app, or chooses a password there first.",
                ));
            }
            Err(failure) => return Err(failure),
        };
        let session = Session { client: self.clone(), token };
        match session.ask::<Factors>(Method::GET, "/v1/account/factors", None).await {
            Ok(factors) => {
                let next = match factors {
                    Factors { needed: false, .. } => Next::Nothing,
                    Factors { totp, recovery_codes_left, .. } if totp || recovery_codes_left > 0 => Next::Code,
                    Factors { passkeys: 1.., .. } => Next::Passkey,
                    _ => Next::SetUp,
                };
                Ok((session, next))
            }
            Err(failure) => {
                let _ = session.sign_out().await;
                Err(failure)
            }
        }
    }

    fn other(&self, english: &'static str) -> Failure {
        Failure::Other(self.texts.get(english).to_owned())
    }

    fn at(&self, english: &'static str) -> Failure {
        Failure::Other(self.texts.fill(english, &[("server", &self.origin)]))
    }

    async fn ask<T: DeserializeOwned>(
        &self,
        token: Option<&Secret>,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<T, Failure> {
        let mut request =
            self.http.request(method, format!("{}{path}", self.origin)).header("accept", "application/json");
        if let Some(token) = token {
            request = request.bearer_auth(token.expose());
        }
        if let Some(body) = body {
            request = request.json(&body);
        }
        let answer = request.send().await.map_err(|error| self.unreachable(error.kind()))?;
        let status = answer.status().as_u16();
        if status == 204 {
            return serde_json::from_value(Value::Null).map_err(|_| self.at(NOT_NOTENWART));
        }
        if !answer.status().is_success() {
            return Err(self.refused(status, answer).await);
        }
        let value: Value = answer.json(LARGEST).await.map_err(|error| match error.kind() {
            Kind::Decode => self.at(NOT_NOTENWART),
            kind => self.unreachable(kind),
        })?;
        serde_json::from_value(clean(value)).map_err(|_| self.at(NOT_NOTENWART))
    }

    fn unreachable(&self, kind: Kind) -> Failure {
        self.at(match kind {
            Kind::Tls => "The certificate of {server} cannot be trusted. Nothing was sent.",
            Kind::Timeout => "{server} takes too long to answer. Try again.",
            _ => "{server} does not answer. Is the address right, and does the server run?",
        })
    }

    async fn refused(&self, status: u16, answer: Response) -> Failure {
        let wait = answer.headers().get("retry-after").and_then(|wait| wait.parse::<u64>().ok());
        let said = answer.json::<Value>(1024 * 1024).await.map(clean).unwrap_or_default();
        let problem: Problem = serde_json::from_value(said).unwrap_or_default();
        if status == 429 {
            return match wait {
                Some(seconds) => Failure::Other(self.texts.fill(
                    "Too many attempts. Try again in {n} minutes.",
                    &[("n", &seconds.div_ceil(60).max(1).to_string())],
                )),
                None => self.other("Too many attempts. Try again later."),
            };
        }
        if let Some(text) = problem.code.as_deref().and_then(|code| self.texts.refusal(code)) {
            return if status == 403 { Failure::NotAllowed(text.into()) } else { Failure::Other(text.into()) };
        }
        let kind = problem.r#type.as_deref().and_then(|kind| kind.strip_prefix("urn:kernoid:problem:"));
        match (status, kind) {
            (_, Some("account-deactivated")) => self.other("This account is deactivated."),
            (_, Some("mfa-required")) => Failure::SignedOut,
            (401, _) => Failure::SignedOut,
            (502..=504, _) => self.unreachable(Kind::Connect),
            _ => match problem.error.or(problem.detail).or(problem.title) {
                Some(text) if status == 403 => Failure::NotAllowed(text),
                Some(text) => Failure::Other(text),
                None if status >= 500 => self.other("Something went wrong at the server. Its log says what."),
                None => self.at(NOT_NOTENWART),
            },
        }
    }
}

const NOT_NOTENWART: &str = "At {server} there is no notenwart, or one this program does not fit.";

impl Session {
    async fn ask<T: DeserializeOwned>(&self, method: Method, path: &str, body: Option<Value>) -> Result<T, Failure> {
        self.client.ask(Some(&self.token), method, path, body).await
    }

    async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, Failure> {
        self.ask(Method::GET, &format!("{API}{path}"), None).await
    }

    /// Passes the second factor: six digits are a code of the authenticator app, anything else is a recovery code.
    pub async fn code(&self, code: &str) -> Result<(), Failure> {
        let code: String = code.split_whitespace().collect();
        let app = code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit());
        let path = if app { "/v1/sessions/current/totp" } else { "/v1/sessions/current/recovery" };
        match self.ask::<Value>(Method::POST, path, Some(json!({ "code": code }))).await {
            Ok(_) => Ok(()),
            Err(Failure::SignedOut | Failure::NotAllowed(_)) => Err(self.client.other("This code is wrong.")),
            Err(failure) => Err(failure),
        }
    }

    /// Ends the session at the server.
    pub async fn sign_out(&self) -> Result<(), Failure> {
        match self.ask::<Value>(Method::DELETE, "/v1/sessions/current", None).await {
            // Over already.
            Ok(_) | Err(Failure::SignedOut) => Ok(()),
            Err(failure) => Err(failure),
        }
    }

    /// Does what the console asks for; `Err` when the session is over.
    pub async fn carry_out(&self, request: Request) -> Result<Outcome, Failure> {
        match self.answer(request).await {
            Err(Failure::NotAllowed(text)) => Ok(Outcome::Failed { text, rights: true }),
            Err(Failure::Other(text)) => Ok(Outcome::Failed { text, rights: false }),
            other => other,
        }
    }

    async fn answer(&self, request: Request) -> Result<Outcome, Failure> {
        let texts = &self.client.texts;
        Ok(match request {
            Request::Overview => {
                let status: Status = self.get("/status").await?;
                let system = match &status.library {
                    Some(library) if library.role.manages_people() => match self.get::<System>("/system").await {
                        Ok(system) => Some(system),
                        // Not an admin any more since a moment ago.
                        Err(Failure::NotAllowed(_)) => None,
                        Err(failure) => return Err(failure),
                    },
                    _ => None,
                };
                Outcome::Overview(Box::new(Overview { server: self.client.origin.clone(), status, system }))
            }
            Request::People => Outcome::People(self.get("/people").await?),
            Request::AddPerson { name, address, role } => {
                let new = json!({ "name": name, "address": address, "role": role });
                let added: AddedPerson = self.ask(Method::POST, &format!("{API}/people"), Some(new)).await?;
                match added.link {
                    Some(link) => Outcome::Link { name, link },
                    None => Outcome::Done(texts.get("Added. They sign in as before.").into()),
                }
            }
            Request::SetRole { account, name, role } => {
                let path = format!("{API}/people/{account}");
                let _: Value = self.ask(Method::PATCH, &path, Some(json!({ "role": role }))).await?;
                let role = texts.get(role.name());
                Outcome::Done(texts.fill("{name} has the role {role} now.", &[("name", &name), ("role", role)]))
            }
            Request::Link { account, name } => {
                let link: Link = self.ask(Method::POST, &format!("{API}/people/{account}/link"), None).await?;
                Outcome::Link { name, link }
            }
            Request::Remove { account, name } => {
                let _: Value = self.ask(Method::DELETE, &format!("{API}/people/{account}"), None).await?;
                Outcome::Done(texts.fill("{name} is not in the library any more.", &[("name", &name)]))
            }
            Request::Ensembles => Outcome::Ensembles(self.get::<Vec<Ensemble>>("/ensembles").await?),
            Request::Ensemble { id } => {
                let detail: EnsembleDetail = self.get(&format!("/ensembles/{id}")).await?;
                let instruments: Vec<Instrument> = self.get("/instruments").await?;
                let name = |id: Uuid| instruments.iter().find(|one| one.id == id).map_or("?", |one| &one.name);
                Outcome::Ensemble(Box::new(detail.named(name)))
            }
            Request::Works { query } => {
                let query = kernoid_http::url::form_urlencoded::Serializer::new(String::new())
                    .append_pair("q", query.trim())
                    .finish();
                let works: Vec<WorkEntry> = self.get(&format!("/works?{query}")).await?;
                Outcome::Works(works.into_iter().map(WorkRow::from).collect())
            }
            Request::Music => {
                let music: Vec<MyEnsemble> = self.get("/music").await?;
                Outcome::Works(music.into_iter().flat_map(MyEnsemble::rows).collect())
            }
            Request::Work { id } => Outcome::Work(Box::new(self.get::<WorkDetail>(&format!("/works/{id}")).await?)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::origin;

    #[test]
    fn a_password_goes_unencrypted_to_this_computer_only() {
        for (server, wanted) in [
            ("music.example.org", Some("https://music.example.org")),
            (" https://music.example.org/notenwart/ ", Some("https://music.example.org")),
            ("https://music.example.org:8443", Some("https://music.example.org:8443")),
            ("http://localhost:18080", Some("http://localhost:18080")),
            ("http://notenwart.localhost:18080/notenwart/", Some("http://notenwart.localhost:18080")),
            ("http://127.0.0.1:18080", Some("http://127.0.0.1:18080")),
            ("http://[::1]:18080", Some("http://[::1]:18080")),
            ("http://music.example.org", None),
            ("http://192.168.1.2:18080", None),
            ("http://localhost.example.org", None),
            ("http://localhost@music.example.org", None),
            ("https://ada:secret@music.example.org", None),
            ("ftp://localhost", None),
            ("", None),
        ] {
            assert_eq!(origin(server).as_deref(), wanted, "{server}");
        }
    }
}
