//! The hub's command line, for its first start and for later starts, which the running hub
//! receives instead:
//!
//! - `--hidden`: start in the notification area without showing the window (at sign-in).
//! - `--launch <id>`: start that app (the Start-menu shortcuts), or show it if it is running.
//! - `--search`: show the window with the search box ready.

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Args {
    pub hidden: bool,
    pub launch: Option<String>,
    pub search: bool,
}

/// Parses a full command line: the first item is the program and is skipped. Unknown
/// arguments are ignored, so that newer shortcuts do not break an older hub.
pub fn parse<I, S>(args: I) -> Args
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut out = Args::default();
    let mut rest = args.into_iter().skip(1);
    while let Some(arg) = rest.next() {
        match arg.as_ref() {
            "--hidden" => out.hidden = true,
            "--search" => out.search = true,
            "--launch" => out.launch = rest.next().map(|id| id.as_ref().to_string()),
            other => {
                if let Some(id) = other.strip_prefix("--launch=") {
                    out.launch = Some(id.to_string());
                }
            }
        }
    }
    out.launch = out.launch.filter(|id| !id.is_empty());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_hubs_arguments() {
        assert_eq!(parse(["hub.exe"]), Args::default());
        assert_eq!(parse(["hub.exe", "--hidden"]), Args { hidden: true, ..Args::default() });
        assert_eq!(
            parse(["hub.exe", "--launch", "read"]),
            Args { launch: Some("read".into()), ..Args::default() }
        );
        assert_eq!(
            parse(["hub.exe", "--launch=project", "--search"]),
            Args { launch: Some("project".into()), search: true, ..Args::default() }
        );
    }

    #[test]
    fn ignores_what_it_does_not_know() {
        assert_eq!(parse(["hub.exe", "--from-the-future", "x"]), Args::default());
        assert_eq!(parse(["hub.exe", "--launch"]), Args::default());
        assert_eq!(parse(["hub.exe", "--launch="]), Args::default());
    }
}
