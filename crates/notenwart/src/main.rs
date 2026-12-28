// SPDX-License-Identifier: AGPL-3.0-or-later
//! The command line of notenwart.

use std::{path::PathBuf, process::ExitCode};

use aktujo_server::First;
use kernoid_runtime::{cli, error::Result};
use notenwart::Config;

kernoid_runtime::commands! {
    /// Sheet music for choirs, orchestras and bands: a self-hosted library.
    struct Cli {
        #[arg(command)]
        command: Command,
    }
}

kernoid_runtime::commands! {
    enum Command {
        /// Runs the server; makes or updates its tables first.
        Serve {
            /// The file of settings.
            #[arg(long, env = "NOTENWART_CONFIG", default = "notenwart.toml")]
            config: PathBuf,
        },
        /// Sets up an empty server – its first organisation and an administrator – and shows the link where they choose
        /// a password. Run again, it changes nothing.
        SetUp {
            /// The file of settings.
            #[arg(long, env = "NOTENWART_CONFIG", default = "notenwart.toml")]
            config: PathBuf,
            /// The name of the organisation.
            #[arg(long)]
            organisation: String,
            /// The administrator's address; its domain becomes the organisation's.
            #[arg(long)]
            administrator: String,
            /// The administrator's name; without it, the part of the address before the @.
            #[arg(long)]
            name: Option<String>,
        },
        /// Prints the description of the API (OpenAPI).
        Openapi,
    }
}

fn main() -> ExitCode {
    // First: PDFs are read and drawn in processes of their own, which are this program started again.
    aktujo_service::work_apart();
    let cli: Cli = cli::parse("notenwart", env!("CARGO_PKG_VERSION"));
    match run(cli.command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("notenwart: {error:#}");
            ExitCode::FAILURE
        }
    }
}

#[tokio::main]
async fn run(command: Command) -> Result<()> {
    match command {
        Command::Serve { config } => notenwart::run(Config::load(&config)?).await,
        Command::SetUp { config, organisation, administrator, name } => {
            let settings = Config::load(&config)?.server;
            let made = notenwart::set_up(&settings, First { organisation, administrator, name }).await?;
            match made.link {
                Some(link) => println!("Choose the administrator's password here, once, within a day:\n{link}"),
                None => println!("The server is set up already; nothing was changed."),
            }
            Ok(())
        }
        Command::Openapi => {
            print!("{}", notenwart_api::openapi());
            Ok(())
        }
    }
}
