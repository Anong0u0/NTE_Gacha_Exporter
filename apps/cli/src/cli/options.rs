use clap::{Args, CommandFactory, Parser, Subcommand};

const DEFAULT_LOCALE: &str = "zh-Hant";

#[derive(Parser)]
#[command(
    name = "nte-gacha-exporter-cli",
    about = "NTE gacha history exporter runtime"
)]
struct Cli {
    #[arg(long, global = true, action = clap::ArgAction::SetTrue)]
    version: bool,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    Replay(Deferred<ReplayArgs>),
    Capture(Deferred<CaptureArgs>),
    Doctor,
    Maps {
        #[command(subcommand)]
        command: MapsCommand,
    },
    Assets {
        #[command(subcommand)]
        command: AssetsCommand,
    },
}

#[derive(Subcommand)]
enum MapsCommand {
    List,
    Build(Deferred<MapBuildArgs>),
}

#[derive(Subcommand)]
enum AssetsCommand {
    Pack {
        #[command(subcommand)]
        command: AssetsPackCommand,
    },
}

#[derive(Subcommand)]
enum AssetsPackCommand {
    Build(Deferred<AssetsPackBuildArgs>),
}

#[derive(Args)]
struct MapBuildArgs {
    #[arg(long)]
    assets_root: Option<PathBuf>,
    #[arg(long)]
    locale: Option<String>,
    #[arg(long)]
    out_dir: Option<PathBuf>,
}

#[derive(Args)]
struct AssetsPackBuildArgs {
    #[arg(long)]
    assets_root: Option<PathBuf>,
    #[arg(long)]
    maps_dir: Option<PathBuf>,
    #[arg(long)]
    out: PathBuf,
    #[arg(long, default_value_t = DEFAULT_WEBP_QUALITY)]
    quality: u8,
}

#[derive(Args)]
struct OutputArgs {
    #[arg(long)]
    json: Option<PathBuf>,
    #[arg(long)]
    csv: Option<PathBuf>,
    #[arg(long, default_value = DEFAULT_LOCALE)]
    locale: String,
}

#[derive(Args)]
struct ReplayArgs {
    raw_jsonl: PathBuf,
    #[command(flatten)]
    output: OutputArgs,
}

#[derive(Args)]
struct CaptureArgs {
    #[command(flatten)]
    output: OutputArgs,
    #[arg(long, num_args = 0..=1, default_missing_value = "")]
    output_raw: Option<PathBuf>,
    #[arg(long)]
    pid: Option<u32>,
    #[arg(long, action = clap::ArgAction::SetTrue, help = "Use WinDivert full IP sniff capture")]
    windivert: bool,
    #[arg(long, action = clap::ArgAction::SetTrue, help = "Download and install WinDivert before --windivert capture")]
    install_windivert: bool,
    #[arg(long, action = clap::ArgAction::SetTrue)]
    auto_page: bool,
    #[arg(short, long, action = clap::ArgAction::SetTrue)]
    verbose: bool,
}
