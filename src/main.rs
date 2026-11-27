use clap::{Parser, Subcommand};
use sigmaos_dbeaver::{DBeaverConnection, DBeaverWorkspace, DbDriver};
use std::process;

#[derive(Parser)]
#[command(name = "sigmaos-dbeaver", about = "DBeaver connection config manager")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Print sample DBeaver connection JSON
    Sample,
}

fn main() {
    let cli = Cli::parse();
    match cli.command {
        Commands::Sample => {
            let mut ws = DBeaverWorkspace::new();
            let conn = DBeaverConnection::new("local-pg", DbDriver::PostgreSQL, "localhost", "sigmaos", "sigma")
                .unwrap_or_else(|e| {
                    eprintln!("Error: {}", e);
                    process::exit(1);
                });
            let _ = ws.add_connection(conn);
            println!("{}", serde_json::to_string_pretty(&ws).unwrap());
        }
    }
}
