//! Words that name a part of the operating system: the Mac's, or Windows' where the game is built for Windows.

/// `os_str!("Show in Finder", "Show in Explorer")`: the first on macOS, the second on Windows.
#[macro_export]
macro_rules! os_str {
    ($mac:expr, $windows:expr) => { if cfg!(windows) { $windows } else { $mac } };
}
