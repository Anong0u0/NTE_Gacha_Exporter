// Only construct the options for the selected leaf command.
struct Deferred<T>(T);

impl<T: Args> Args for Deferred<T> {
    fn augment_args(cmd: clap::Command) -> clap::Command {
        cmd.defer(T::augment_args)
    }

    fn augment_args_for_update(cmd: clap::Command) -> clap::Command {
        cmd.defer(T::augment_args_for_update)
    }
}

impl<T: Args> clap::FromArgMatches for Deferred<T> {
    fn from_arg_matches(matches: &clap::ArgMatches) -> Result<Self, clap::Error> {
        T::from_arg_matches(matches).map(Self)
    }

    fn from_arg_matches_mut(matches: &mut clap::ArgMatches) -> Result<Self, clap::Error> {
        T::from_arg_matches_mut(matches).map(Self)
    }

    fn update_from_arg_matches(&mut self, matches: &clap::ArgMatches) -> Result<(), clap::Error> {
        self.0.update_from_arg_matches(matches)
    }
}

fn with_help(mut cmd: clap::Command, automatic: bool) -> clap::Command {
    fn install(
        cmd: &mut clap::Command,
        pages: &mut std::str::Split<'_, char>,
        name: &str,
        automatic: bool,
    ) {
        let page = pages
            .next()
            .expect("missing CLI help page")
            .replace("{exe}", name);
        *cmd = std::mem::take(cmd).override_help(page);
        if cmd.has_subcommands() {
            if automatic {
                let _ = cmd.render_help();
            }
            for child in cmd.get_subcommands_mut() {
                install(child, pages, name, automatic);
            }
            // Unvisited branches haven't added clap's trailing help subcommand.
            if cmd.find_subcommand("help").is_none() {
                pages.next();
            }
        }
    }

    let name = cmd
        .get_bin_name()
        .unwrap_or_else(|| cmd.get_name())
        .to_owned();
    let mut pages = include_str!(concat!(env!("OUT_DIR"), "/help.txt")).split('\0');
    install(&mut cmd, &mut pages, &name, automatic);
    cmd
}

fn parse_cli() -> Cli {
    use clap::{FromArgMatches, error::ErrorKind};

    // A nonempty marker enables -h/--help without formatting every page at startup.
    // Only clap's generated "help help" page has no marker.
    fn enable_help(cmd: clap::Command) -> clap::Command {
        cmd.override_help("help").mut_subcommands(enable_help)
    }

    let mut cmd = enable_help(Cli::command());
    let mut matches = match cmd.try_get_matches_from_mut(std::env::args_os()) {
        Ok(matches) => matches,
        Err(err)
            if matches!(
                err.kind(),
                ErrorKind::DisplayHelp | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
            ) =>
        {
            with_help(cmd, err.to_string().trim().is_empty()).get_matches()
        }
        Err(err) => err.exit(),
    };
    Cli::from_arg_matches_mut(&mut matches).unwrap_or_else(|err| err.exit())
}
