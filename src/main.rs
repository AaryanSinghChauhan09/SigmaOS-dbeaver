//! sigmaos-dbeaver — SigmaOS DB connection registry CLI
#![forbid(unsafe_code)]
//! Backed by `sigmaos_dbeaver::{DbDriver, DBeaverConnection, DBeaverWorkspace}`.
//! Connections persist as JSON under `$XDG_STATE_HOME/sigmaos/dbeaver.json`.

use serde::{Deserialize, Serialize};
use sigmaos_dbeaver::{DBeaverConnection, DBeaverWorkspace, DbDriver};
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::exit;
use std::str::FromStr;

#[derive(Serialize, Deserialize, Default)]
struct State {
    connections: Vec<DBeaverConnection>,
}

fn state_path() -> PathBuf {
    let base = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let mut p = env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("/tmp"));
            p.push(".local/state");
            p
        });
    base.join("sigmaos/dbeaver.json")
}

fn load() -> State {
    fs::read_to_string(state_path())
        .ok()
        .and_then(|t| serde_json::from_str::<State>(&t).ok())
        .unwrap_or_default()
}

fn save(s: &State) -> Result<(), String> {
    let path = state_path();
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    let text = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    fs::write(&path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

fn workspace(s: &State) -> DBeaverWorkspace {
    let mut w = DBeaverWorkspace::new();
    for c in &s.connections {
        w.add_connection(c.clone()).ok();
    }
    w
}

fn parse_driver(s: &str) -> Result<DbDriver, String> {
    DbDriver::from_str(s).map_err(|e| e.to_string())
}

fn usage() -> ! {
    eprintln!("usage: sigmaos-dbeaver <command> [args]");
    eprintln!("commands:");
    eprintln!("  add <name> <driver> <host> <database> <user> [port] [readonly]");
    eprintln!("  remove <name>");
    eprintln!("  list");
    eprintln!("  get <name>");
    eprintln!("  by-driver <driver>             postgresql|mysql|sqlite|mongodb|redis");
    eprintln!("  dsn <name>                     JDBC-style DSN");
    exit(2);
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        usage();
    }
    let mut state = load();
    let result: Result<(), String> = (|| {
        match args[0].as_str() {
            "add" => {
                if args.len() < 6 {
                    return Err("usage: sigmaos-dbeaver add <name> <driver> <host> <database> <user> [port] [readonly]".into());
                }
                let mut c = DBeaverConnection::new(
                    &args[1],
                    parse_driver(&args[2])?,
                    &args[3],
                    &args[4],
                    &args[5],
                )
                .map_err(|e| e.to_string())?;
                if let Some(p) = args.get(6) {
                    c.port = p.parse().map_err(|_| "invalid port".to_string())?;
                }
                if args
                    .get(7)
                    .map(|v| v == "readonly" || v == "ro")
                    .unwrap_or(false)
                {
                    c.read_only = true;
                }
                state.connections.retain(|x| x.name != c.name);
                state.connections.push(c);
                save(&state)?;
                println!("added connection '{}'", args[1]);
            }
            "remove" => {
                if args.len() != 2 {
                    return Err("usage: sigmaos-dbeaver remove <name>".into());
                }
                let before = state.connections.len();
                state.connections.retain(|c| c.name != args[1]);
                if state.connections.len() == before {
                    return Err(format!("connection '{}' not found", args[1]));
                }
                save(&state)?;
                println!("removed '{}'", args[1]);
            }
            "list" => {
                for c in &state.connections {
                    println!(
                        "{} [{}] {}@{}:{}/{}{}",
                        c.name,
                        format!("{:?}", c.driver).to_lowercase(),
                        c.username,
                        c.host,
                        c.port,
                        c.database,
                        if c.read_only { " (ro)" } else { "" }
                    );
                }
                if state.connections.is_empty() {
                    println!("(no connections)");
                }
            }
            "get" => {
                if args.len() != 2 {
                    return Err("usage: sigmaos-dbeaver get <name>".into());
                }
                let w = workspace(&state);
                let c = w.get_connection(&args[1]).map_err(|e| e.to_string())?;
                println!("name: {}", c.name);
                println!("driver: {:?}", c.driver);
                println!("host: {}", c.host);
                println!("port: {}", c.port);
                println!("database: {}", c.database);
                println!("username: {}", c.username);
                println!("read_only: {}", c.read_only);
            }
            "by-driver" => {
                if args.len() != 2 {
                    return Err("usage: sigmaos-dbeaver by-driver <driver>".into());
                }
                let w = workspace(&state);
                for c in w.connections_by_driver(parse_driver(&args[1])?) {
                    println!(
                        "{} — {}@{}:{}/{}",
                        c.name, c.username, c.host, c.port, c.database
                    );
                }
            }
            "dsn" => {
                if args.len() != 2 {
                    return Err("usage: sigmaos-dbeaver dsn <name>".into());
                }
                let w = workspace(&state);
                let c = w.get_connection(&args[1]).map_err(|e| e.to_string())?;
                let proto = match c.driver {
                    DbDriver::PostgreSQL => "postgresql",
                    DbDriver::MySQL => "mysql",
                    DbDriver::SQLite => "sqlite",
                    DbDriver::MongoDB => "mongodb",
                    DbDriver::Redis => "redis",
                };
                println!(
                    "{proto}://{}:***@{}:{}/{}",
                    c.username, c.host, c.port, c.database
                );
            }
            other => return Err(format!("unknown command: {other}")),
        }
        Ok(())
    })();
    match result {
        Ok(()) => {}
        Err(e) => {
            eprintln!("sigmaos-dbeaver: {e}");
            if e.starts_with("unknown command") {
                usage();
            }
            exit(1);
        }
    }
}
