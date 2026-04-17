mod decoder;
mod renderer;

use anyhow::Result;
use clap::Parser;

#[derive(Parser, Debug)]
#[command(name = "vm-client", about = "Virtual Monitor – Client (screen receiver)")]
struct Args {
    /// Host address to connect to (ip:port).
    #[arg(short, long, default_value = "127.0.0.1:9867")]
    connect: String,
}

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let args = Args::parse();

    log::info!("vm-client starting – connecting to {}", args.connect);
    renderer::run(&args.connect)
}
