//! The account service of our own relay. See `docs/account-service.md`.

mod key;
mod limits;
mod open;
mod page;
mod project;
mod server;
mod store;

use clap::{Arg, ArgMatches, Command, value_parser};
use rustix::fs::OFlags;
use std::{
    fs::{self, File, OpenOptions, TryLockError},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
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

fn private_folder(data: &Path) -> Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(data)?;
    private_file(data)
}

fn open_store(data: &Path) -> Result<Store> {
    private_folder(data)?;
    Store::open(&data.join("account.db"))
}

/// Lets one service at a time run in `data`. The system gives the lock back when the process ends, however it ends.
fn only_service(data: &Path) -> Result<File> {
    private_folder(data)?;
    let path = data.join("service.lock");
    let say = |e: std::io::Error| format!("{}: {e}", path.display());
    let file = OpenOptions::new()
        .append(true)
        .create(true)
        .mode(0o600)
        .custom_flags(OFlags::NOFOLLOW.bits() as i32)
        .open(&path)
        .map_err(say)?;
    private_file(&path)?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(format!(
            "another service already runs in this folder, {}",
            data.display()
        )
        .into()),
        Err(TryLockError::Error(e)) => Err(say(e).into()),
    }
}

fn serve(args: &ArgMatches, data: &Path) -> Result<()> {
    let text = |name: &str| args.get_one::<String>(name).map_or("", String::as_str);
    let (issuer, page) = (open::origin(text("issuer"))?, open::origin(text("page"))?);
    if issuer == page {
        return Err("the page needs an address of its own, apart from the open one".into());
    }
    let project = match args.get_one::<String>("project") {
        None => None,
        Some(address) => {
            let address = open::origin(address)?;
            if address == issuer || address == page {
                return Err("the project has an address of its own".into());
            }
            let ca = args.get_one::<PathBuf>("project-ca");
            let project =
                project::Project::new(&address, text("project-key"), ca.map(PathBuf::as_path))?;
            Some(Arc::new(project))
        }
    };
    let sockets = args
        .get_one::<PathBuf>("sockets")
        .ok_or("no folder for the sockets")?;
    // Held until the end, and taken before anything of a running service is touched.
    let _lock = only_service(data)?;
    let desk = server::Desk::open(open_store(data)?, OPEN_CONNECTIONS);
    let signer = key::Signer::open(&data.join("signing-key.der"), &issuer)?;
    let private = Arc::new(page::Page::new(
        desk.beside(INNER_CONNECTIONS),
        page.clone(),
        project,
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
        let state = if account.allowed {
            "allowed"
        } else {
            "not allowed"
        };
        println!("{} {state}, since {}", account.id, account.since);
        for (issuer, name) in account.names {
            if issuer.is_empty() {
                println!("  name {name}");
            } else {
                println!("  sign-in {name} at {issuer}");
            }
        }
        for computer in account.computers {
            let label = computer.label.escape_default();
            println!(
                "  computer {} {label}, since {}",
                computer.signin, computer.since
            );
        }
    }
    Ok(())
}

fn run() -> Result<()> {
    let account = || {
        Arg::new("account")
            .value_name("ACCOUNT")
            .help("Number of the account, or a name on the private network that leads to it")
    };
    let name = || {
        Arg::new("name")
            .required(true)
            .help("Name on the private network, or the number of a person at the issuer")
    };
    let issuer = || {
        Arg::new("issuer")
            .long("issuer")
            .value_name("URL")
            .help("Sign-in service that gave the number")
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
                .arg(url("page", "Address of the private page"))
                .arg(
                    url(
                        "project",
                        "Address of the project at Supabase, the second proof",
                    )
                    .required(false)
                    .requires("project-key"),
                )
                .arg(
                    Arg::new("project-key")
                        .long("project-key")
                        .value_name("KEY")
                        .requires("project")
                        .help("Public key of the project, sb_publishable_..."),
                )
                .arg(
                    Arg::new("project-ca")
                        .long("project-ca")
                        .value_name("FILE")
                        .value_parser(value_parser!(PathBuf))
                        .requires("project")
                        .help("Trust only the certificates in this file for the project"),
                ),
        )
        .subcommand(
            Command::new("connect")
                .about("Let a name lead to an account, without --account to a new one")
                .arg(name())
                .arg(issuer())
                .arg(account().long("account")),
        )
        .subcommand(
            Command::new("disconnect")
                .about("Take a name away from its account")
                .arg(name())
                .arg(issuer()),
        )
        .subcommand(
            Command::new("allow")
                .about("Let an account use the relay")
                .arg(account().required(true)),
        )
        .subcommand(
            Command::new("remove")
                .about("Switch an account off and end all its sign-ins")
                .arg(account().required(true)),
        )
        .subcommand(Command::new("show").about("Show the accounts with their names and computers"))
        .get_matches();
    let data = args
        .get_one::<PathBuf>("data")
        .ok_or("no folder for the data")?;
    let (name, args) = args.subcommand().ok_or("no command")?;
    let text = |name: &str| args.get_one::<String>(name).map(String::as_str);
    let named = || store::Name::typed(text("issuer"), text("name").unwrap_or_default());
    let account = || text("account").unwrap_or_default();
    match name {
        "serve" => serve(args, data),
        "connect" => {
            let name = named()?;
            println!(
                "{}",
                open_store(data)?.connect(&name, text("account"), now())?
            );
            Ok(())
        }
        "disconnect" => open_store(data)?.disconnect(&named()?),
        "allow" => open_store(data)?.allow(account()),
        "remove" => open_store(data)?.remove(account()),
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
