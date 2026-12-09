//! Command-line flags (OPS-4). Kept to a hand-written parser: three flags do
//! not justify `clap`, and a release build has no console to print usage on.

/// What `dayflow.exe` was asked to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Launch {
    /// Open the main window.
    Normal,
    /// Open the main window minimized to the taskbar (autostart at sign-in).
    Minimized,
    /// Debug builds only: the UI kit gallery.
    Gallery,
    /// Delete the saved password and exit without a window (uninstaller).
    ForgetCredentials,
}

/// Parses the arguments after the program name. Unknown arguments are
/// returned so the caller can log them; they never stop the app from starting.
/// `--forget-credentials` wins over everything because it opens no window.
pub fn parse<I, S>(args: I) -> (Launch, Vec<String>)
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut forget = false;
    let mut gallery = false;
    let mut minimized = false;
    let mut unknown = Vec::new();
    for arg in args {
        match arg.as_ref() {
            "--forget-credentials" => forget = true,
            "--gallery" => gallery = true,
            "--minimized" => minimized = true,
            other => unknown.push(other.to_owned()),
        }
    }
    let launch = if forget {
        Launch::ForgetCredentials
    } else if gallery {
        Launch::Gallery
    } else if minimized {
        Launch::Minimized
    } else {
        Launch::Normal
    };
    (launch, unknown)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn launch(args: &[&str]) -> Launch {
        parse(args.iter().copied()).0
    }

    #[test]
    fn no_args_is_normal() {
        assert_eq!(launch(&[]), Launch::Normal);
    }

    #[test]
    fn single_flags() {
        assert_eq!(launch(&["--minimized"]), Launch::Minimized);
        assert_eq!(launch(&["--gallery"]), Launch::Gallery);
        assert_eq!(launch(&["--forget-credentials"]), Launch::ForgetCredentials);
    }

    #[test]
    fn forget_wins_over_window_flags() {
        assert_eq!(
            launch(&["--minimized", "--forget-credentials", "--gallery"]),
            Launch::ForgetCredentials
        );
    }

    #[test]
    fn unknown_args_are_reported_not_fatal() {
        let (l, unknown) = parse(["--minimized", "C:\\file.ics", "-x"]);
        assert_eq!(l, Launch::Minimized);
        assert_eq!(unknown, vec!["C:\\file.ics".to_owned(), "-x".to_owned()]);
    }
}
