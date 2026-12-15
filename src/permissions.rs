//! Check the CoreGraphics privileges used by each mode. General AX trust
//! can cover just one app on macOS 27.3 and cannot predict tap creation.

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGPreflightPostEventAccess() -> bool;
    fn CGRequestPostEventAccess() -> bool;
    fn CGPreflightListenEventAccess() -> bool;
    fn CGRequestListenEventAccess() -> bool;
}

/// An active tap can modify or drop events. It uses the same privilege
/// as posting the keyboard shortcuts, even in a scroll-only configuration.
pub fn post_events(prompt: bool) -> bool {
    unsafe { CGPreflightPostEventAccess() || (prompt && CGRequestPostEventAccess()) }
}

/// A listen-only tap may start with a reduced event mask without this access.
pub fn listen(prompt: bool) -> bool {
    unsafe { CGPreflightListenEventAccess() || (prompt && CGRequestListenEventAccess()) }
}

pub const REMAP_HELP: &str = "\
System Settings -> Privacy & Security -> System & App Protection Override (macOS 27.3+),
Device Control and Data Access (27.0–27.2), or Accessibility (earlier).
Use + to select the requester. Access to individual apps may leave the global tap unavailable.";

pub const WATCH_HELP: &str = "\
For --watch, check System Settings -> Privacy & Security -> Input Monitoring
for your terminal app, then restart the terminal and try again.";

/// Preflights are advisory. In particular a foreground check cannot report
/// permissions belonging to the separately launched login agent.
pub fn report() -> String {
    format_report(post_events(false), listen(false))
}

fn format_report(post: bool, listen: bool) -> String {
    let mut report = format!(
        "Current process: post_events={post} listen_events={listen}\n\
         A terminal run may use the terminal's permissions. \
         Check ~/Library/Logs/m720ctl.log for the login agent."
    );
    if !post {
        report.push_str("\nFor remapping, check ");
        report.push_str(REMAP_HELP);
    }
    if !listen {
        report.push('\n');
        report.push_str(WATCH_HELP);
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_guidance_only_for_missing_privileges() {
        for post in [false, true] {
            for listen in [false, true] {
                let report = format_report(post, listen);
                assert_eq!(report.contains("System & App Protection Override"), !post);
                assert_eq!(report.contains("Input Monitoring"), !listen);
            }
        }
    }
}
