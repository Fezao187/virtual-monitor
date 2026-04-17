mod capture;
mod encoder;
mod streamer;

use anyhow::Result;
use clap::Parser;

#[derive(Parser, Debug)]
#[command(name = "vm-host", about = "Virtual Monitor – Host (screen sender)")]
struct Args {
    /// Address to listen on (ip:port).
    #[arg(short, long, default_value = "0.0.0.0:9867")]
    listen: String,

    /// Target frames per second.
    #[arg(short, long, default_value_t = 30)]
    fps: u32,

    /// Scale factor (0.0–1.0). 1.0 = native resolution.
    #[arg(short, long, default_value_t = 1.0)]
    scale: f64,
}

#[tokio::main]
async fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let args = Args::parse();

    log::info!(
        "vm-host starting – listen={} fps={} scale={}",
        args.listen,
        args.fps,
        args.scale
    );

    streamer::run(&args.listen, args.fps, args.scale).await
}
