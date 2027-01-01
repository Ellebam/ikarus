//! The account service of our own relay. See `docs/account-service.md`.

mod key;
mod limits;
mod open;
mod page;
mod server;
mod store;

use clap::{Arg, ArgMatches, Command, value_parser};
use std::{
    fs,
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::{Path, PathBuf},
    process::ExitCode,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};
use store::Store;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

const OPEN_CONNECTIONS: usize = 256;
const INNER_CONNECTIONS: usize = 32;

/// Milliseconds since 1970, as Orca counts.
fn now() -> i64 {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
}

/// Refuses a link, and a file or folder that another user of this computer could read.
fn private_file(path: &Path) -> Result<()> {
    let about = fs::symlink_metadata(path)?;
    // On Linux a link is open to all by its mode. On macOS its mode follows the umask.
    if about.is_symlink()
        || about.mode() & 0o077 != 0
        || about.uid() != rustix::process::geteuid().as_raw()
    {
        return Err(format!("{} must belong to this user alone", path.display()).into());
    }
    Ok(())
}

fn open_store(data: &Path) -> Result<Store> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(data)?;
    private_file(data)?;
    Store::open(&data.join("account.db"))
}

fn serve(args: &ArgMatches, data: &Path) -> Result<()> {
    let text = |name: &str| args.get_one::<String>(name).map_or("", String::as_str);
    let (issuer, page) = (open::origin(text("issuer"))?, open::origin(text("page"))?);
    if issuer == page {
        return Err("the page needs an address of its own, apart from the open one".into());
    }
    let sockets = args
        .get_one::<PathBuf>("sockets")
        .ok_or("no folder for the sockets")?;
    let desk = server::Desk::open(open_store(data)?, OPEN_CONNECTIONS);
    let signer = key::Signer::open(&data.join("signing-key.der"), &issuer)?;
    let private = Arc::new(page::Page::new(
        desk.beside(INNER_CONNECTIONS),
        page.clone(),
    )?);
    let open = Arc::new(open::Open::new(desk, signer, &issuer, page));
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let [outside, inside, relay] = ["open", "private", "relay"].map(|n| sockets.join(n));
        let (outside, inside, relay) = (
            server::listen(&outside)?,
            server::listen(&inside)?,
            server::listen(&relay)?,
        );
        println!("ready");
        let keys = open.clone();
        tokio::join!(
            server::serve(outside, OPEN_CONNECTIONS, move |request| {
                let open = open.clone();
                async move { open.handle(request).await }
            }),
            server::serve(inside, INNER_CONNECTIONS, move |request| {
                let page = private.clone();
                async move { page.handle(request).await }
            }),
            server::serve(relay, INNER_CONNECTIONS, move |request| {
                let reply = open::relay(&request, &keys.signer);
                async move { reply }
            }),
        );
        Ok(())
    })
}

fn show(store: &Store) -> Result<()> {
    for account in store.show()? {
        println!(
            "{} {}",
            account.login,
            if account.allowed {
                "allowed"
            } else {
                "removed"
            }
        );
        for computer in account.computers {
            let label = computer.label.escape_default();
            println!(
                "  {} {label} since {}",
                computer.signin,
                computer.created / 1000
            );
        }
    }
    Ok(())
}

fn run() -> Result<()> {
    let login = || {
        Arg::new("login")
            .required(true)
            .help("Name of the person on the private network")
    };
    let url = |name: &'static str, help: &'static str| {
        Arg::new(name)
            .long(name)
            .required(true)
            .value_name("URL")
            .help(help)
    };
    let folder = |name: &'static str, help: &'static str| {
        let parser = value_parser!(PathBuf);
        Arg::new(name)
            .long(name)
            .required(true)
            .value_name("FOLDER")
            .value_parser(parser)
            .help(help)
    };
    let args = Command::new("ikarus-account")
        .about("Decides which accounts and computers may use our own relay")
        .subcommand_required(true)
        .arg(folder("data", "Folder of the database and the signing key"))
        .subcommand(
            Command::new("serve")
                .about("Answer on the three sockets")
                .arg(folder(
                    "sockets",
                    "Folder with the folders open, private and relay",
                ))
                .arg(url("issuer", "Address of the open side"))
                .arg(url("page", "Address of the private page")),
        )
        .subcommand(
            Command::new("allow")
                .about("Put a person on the list")
                .arg(login()),
        )
        .subcommand(
            Command::new("remove")
                .about("Take a person off the list and end all sign-ins of the account")
                .arg(login()),
        )
        .subcommand(Command::new("show").about("Show the list with the signed-in computers"))
        .get_matches();
    let data = args
        .get_one::<PathBuf>("data")
        .ok_or("no folder for the data")?;
    let (name, args) = args.subcommand().ok_or("no command")?;
    let login = || args.get_one::<String>("login").map_or("", String::as_str);
    match name {
        "serve" => serve(args, data),
        "allow" => open_store(data)?.allow(login(), now()),
        "remove" if open_store(data)?.remove(login())? => Ok(()),
        "remove" => Err("nobody with this name is on the list".into()),
        _ => show(&open_store(data)?),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("ikarus-account: {error}");
            ExitCode::FAILURE
        }
    }
}
