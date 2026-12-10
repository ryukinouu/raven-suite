//! Getting help: what a support ticket carries from this PC, and sending it to Raven, the
//! support desk (`raven-bot/` in this repository), which posts it in the Raven Suite Discord
//! server for the team.
//!
//! The window's "Get help" page (src/lib/HelpPage.svelte) asks for `SupportInfo`: this system's
//! description, the installed apps and their versions, and the apps' logs, each cut to its last
//! `LOG_CAP` bytes. The page shows the user exactly what will be sent, with their user name and
//! home folder replaced by `<user>` and `<home>` (src/lib/support.ts), and hands the ticket back
//! to `send`, which makes the same replacements again before it posts it, so that nothing it
//! sends can hold them whatever the window did. src/lib/redaction-cases.json holds the cases
//! both sides are tested with.
//!
//! Where the apps keep logs (read from their sources):
//!
//! | App | File | Written |
//! |---|---|---|
//! | Project (Windows) | `%APPDATA%\PSP-Projector\log.txt` | when started with `--log` ("Start with a log file"); replaced at each such start |
//! | Project (Windows) | `%APPDATA%\PSP-Projector\driver-setup-log.txt` | by its USB driver setup, when that ran with `--log` |
//! | Connect (Windows) | `%LOCALAPPDATA%\PSP-Connect\PSP-Connect.log` | always; started again once it passes 2 MB |
//! | Connect (Windows) | `%LOCALAPPDATA%\PSP-Connect\server\server.log` | when it hosts, or plays on this PC |
//! | Control (Windows) | `%LOCALAPPDATA%\PSP-Controller\log.txt` | always |
//!
//! The hub itself, Read (PSP-Journal), Manage (PSP-Manager) and Recalibrate (PSP-Recalibrate) keep no
//! log file on any system, and Project, Connect and Control exist only on Windows, so on macOS and
//! Linux there is nothing to add.
//! Only these files are ever read: never the hub's `licence.json` or `entitlement.json`, nor
//! Connect's `host.key` and `host.secret`, nor any app's settings.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::platform::Os;

/// The most of each log that is sent: its last 512 KB, where the trouble usually is.
pub const LOG_CAP: u64 = 512 * 1024;

/// The most logs one ticket carries (with the ticket's own file, the ten Discord allows).
pub const MAX_LOGS: usize = 9;

/// Debug builds can send tickets elsewhere with this, e.g. to `npx wrangler@4 dev` in
/// raven-bot. Release builds ignore it.
pub const SUPPORT_URL_VAR: &str = "RAVEN_SUITE_SUPPORT_URL";

/// How long sending a ticket may take. Longer than the licence service's 20 s: a ticket can
/// carry a few megabytes of logs, and Raven passes them on to Discord before it answers.
pub const SEND_TIMEOUT: Duration = Duration::from_secs(90);

fn support_url() -> String {
    #[cfg(debug_assertions)]
    if let Some(url) = std::env::var(SUPPORT_URL_VAR).ok().filter(|u| !u.trim().is_empty()) {
        return url.trim().trim_end_matches('/').to_string();
    }
    crate::pro::SUPPORT_URL.to_string()
}

// ---- what is sent -------------------------------------------------------------------------------

/// One log file of an app.
pub struct Place {
    /// The catalog's id of the app.
    pub app: &'static str,
    /// The name the ticket gives it.
    pub name: &'static str,
    /// The folder it is under: a token of `paths::known_folder`.
    pub folder: &'static str,
    /// Its path below that folder.
    pub file: &'static [&'static str],
}

/// The log files of the apps on Windows; see the table above.
pub const WINDOWS_LOGS: &[Place] = &[
    Place { app: "project", name: "PSP-Projector log.txt", folder: "AppData", file: &["PSP-Projector", "log.txt"] },
    Place {
        app: "project",
        name: "PSP-Projector driver-setup-log.txt",
        folder: "AppData",
        file: &["PSP-Projector", "driver-setup-log.txt"],
    },
    Place { app: "connect", name: "PSP-Connect.log", folder: "LocalAppData", file: &["PSP-Connect", "PSP-Connect.log"] },
    Place {
        app: "connect",
        name: "PSP-Connect server.log",
        folder: "LocalAppData",
        file: &["PSP-Connect", "server", "server.log"],
    },
    Place { app: "control", name: "PSP-Controller log.txt", folder: "LocalAppData", file: &["PSP-Controller", "log.txt"] },
];

/// The log files the apps keep on a system: none on macOS and Linux.
pub fn places(os: Os) -> &'static [Place] {
    match os {
        Os::Windows => WINDOWS_LOGS,
        Os::Macos | Os::Linux => &[],
    }
}

/// One log, as the window shows it and the ticket carries it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogFile {
    /// Tells logs apart: the app and the name.
    pub id: String,
    pub app: String,
    pub name: String,
    /// Where it is on this PC.
    pub path: String,
    /// The file's size on disk, in bytes.
    pub size: u64,
    /// Its text: the last LOG_CAP bytes of it, from the start of a line, with a first line that
    /// says so when it was cut.
    pub text: String,
    /// How many bytes were left out at its start.
    pub cut: u64,
}

/// The user's name and home folder, which tickets replace with `<user>` and `<home>`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Who {
    pub user: Option<String>,
    pub home: Option<String>,
}

impl Who {
    /// This PC's user.
    pub fn current() -> Self {
        let user = ["USERNAME", "USER", "LOGNAME"]
            .iter()
            .find_map(|name| std::env::var(name).ok())
            .map(|u| u.trim().to_string())
            .filter(|u| !u.is_empty());
        let home = dirs::home_dir()
            .map(|h| h.to_string_lossy().trim_end_matches(['\\', '/']).to_string())
            .filter(|h| !h.is_empty());
        let user = user.or_else(|| {
            let home = home.as_deref()?;
            home.rsplit(['\\', '/']).next().map(str::to_string)
        });
        Self { user, home }
    }
}

/// An installed app and its version, for the ticket's system information.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppVersion {
    pub name: String,
    #[serde(default)]
    pub version: String,
}

/// What the "Get help" page needs from this PC.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupportInfo {
    /// Raven Suite's version.
    pub hub: String,
    /// The system and its version, e.g. "Windows 11 Home 24H2 (build 26100.2605), x86_64".
    pub os: String,
    pub apps: Vec<AppVersion>,
    pub logs: Vec<LogFile>,
    pub who: Who,
}

/// The logs of `places` that exist, each cut to its last `cap` bytes; `folder` finds a
/// `Place`'s folder. Files that are missing, empty or cannot be read are left out.
pub fn collect(places: &[Place], folder: impl Fn(&str) -> Option<PathBuf>, cap: u64) -> Vec<LogFile> {
    places
        .iter()
        .filter_map(|place| {
            let path = place.file.iter().fold(folder(place.folder)?, |path, part| path.join(part));
            let (text, size, cut) = read_tail(&path, cap).ok()??;
            Some(LogFile {
                id: format!("{}/{}", place.app, place.name),
                app: place.app.to_string(),
                name: place.name.to_string(),
                path: path.to_string_lossy().into_owned(),
                size,
                text,
                cut,
            })
        })
        .collect()
}

/// The end of a file, at most `cap` bytes: its text (lossy UTF-8), its size, and how many bytes
/// were left out at its start. `None` for a file that is missing or empty. The file is opened
/// so that the app writing it can go on writing (on Windows, Rust shares it for reading,
/// writing and deleting).
pub fn read_tail(path: &Path, cap: u64) -> std::io::Result<Option<(String, u64, u64)>> {
    let mut file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let meta = file.metadata()?;
    if !meta.is_file() || meta.len() == 0 {
        return Ok(None);
    }
    let size = meta.len();
    let mut from = size.saturating_sub(cap);
    file.seek(SeekFrom::Start(from))?;
    let mut bytes = Vec::with_capacity((size - from) as usize);
    file.take(cap).read_to_end(&mut bytes)?;
    if from > 0 {
        // From the start of a line, when one begins soon.
        if let Some(newline) = bytes.iter().take(4096).position(|&b| b == b'\n') {
            bytes.drain(..=newline);
            from += newline as u64 + 1;
        }
    }
    let mut text = String::from_utf8_lossy(&bytes).into_owned();
    if from > 0 {
        text.insert_str(
            0,
            &format!(
                "[Raven Suite: this log is {}; only its last {} are sent.]\n",
                size_words(size),
                size_words(size - from)
            ),
        );
    }
    Ok(Some((text, size, from)))
}

/// A size as people read it.
fn size_words(bytes: u64) -> String {
    match bytes {
        b if b < 1024 => format!("{b} bytes"),
        b if b < 1024 * 1024 => format!("{} KB", (b + 512) / 1024),
        b => format!("{:.1} MB", b as f64 / (1024.0 * 1024.0)),
    }
}

/// This system and its version, and the processor's kind.
pub fn os_description() -> String {
    let arch = std::env::consts::ARCH;
    let system = match Os::current() {
        Os::Windows => windows_version(),
        Os::Macos => macos_version(),
        Os::Linux => Some(linux_version(
            &std::fs::read_to_string("/etc/os-release").unwrap_or_default(),
            |name| std::env::var(name).ok(),
        )),
    };
    format!("{}, {arch}", system.unwrap_or_else(|| Os::current().name().to_string()))
}

#[cfg(windows)]
fn windows_version() -> Option<String> {
    crate::win::windows_version()
}

#[cfg(not(windows))]
fn windows_version() -> Option<String> {
    None
}

fn macos_version() -> Option<String> {
    let output = std::process::Command::new("sw_vers").arg("-productVersion").output().ok()?;
    let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!version.is_empty()).then(|| format!("macOS {version}"))
}

/// A Linux system, from /etc/os-release and the desktop session: "Linux, Ubuntu 24.04 LTS, GNOME
/// on Wayland".
pub fn linux_version(os_release: &str, var: impl Fn(&str) -> Option<String>) -> String {
    let field = |key: &str| {
        os_release.lines().find_map(|line| {
            let value = line.strip_prefix(key)?.strip_prefix('=')?;
            Some(value.trim().trim_matches('"').to_string()).filter(|v| !v.is_empty())
        })
    };
    let mut text = String::from("Linux");
    if let Some(name) = field("PRETTY_NAME").or_else(|| field("NAME")) {
        text.push_str(", ");
        text.push_str(&name);
    }
    let desktop = var("XDG_CURRENT_DESKTOP").filter(|d| !d.is_empty());
    let session = var("XDG_SESSION_TYPE").filter(|s| !s.is_empty());
    match (desktop, session) {
        (Some(d), Some(s)) => text.push_str(&format!(", {d} on {}", session_name(&s))),
        (Some(d), None) => text.push_str(&format!(", {d}")),
        (None, Some(s)) => text.push_str(&format!(", {}", session_name(&s))),
        (None, None) => {}
    }
    text
}

fn session_name(session: &str) -> String {
    match session {
        "wayland" => "Wayland".into(),
        "x11" => "X11".into(),
        other => other.to_string(),
    }
}

// ---- keeping the user's name out ----------------------------------------------------------------

/// What the replacements put in, which later passes leave alone.
const MARKS: [&str; 4] = ["PSPC-<join code>", "<licence key>", "<home>", "<user>"];

/// Text with the user's home folder replaced by `<home>` and their user name by `<user>`, and
/// with any licence key (`<licence key>`) and PSP-Connect join code (`PSPC-<join code>`, which
/// lets anyone into the room) taken out. Case does not matter; the home folder counts with
/// either slash and with doubled backslashes (as JSON writes it); the user name counts as a
/// whole word only, and not at all if it is a single character. Doing it twice changes nothing.
/// src/lib/support.ts does the same for the window.
pub fn redact(text: &str, who: &Who) -> String {
    // Join codes and keys first: a user name could be part of them.
    let mut out = outside_marks(text, join_codes);
    out = outside_marks(&out, licence_keys);
    if let Some(home) = who.home.as_deref().map(|h| h.trim_end_matches(['\\', '/'])).filter(|h| h.chars().count() > 1) {
        let mut forms = vec![home.to_string(), home.replace('\\', "/"), home.replace('/', "\\"), home.replace('\\', "\\\\")];
        forms.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
        forms.dedup();
        for form in forms {
            out = outside_marks(&out, |part| replace_words(part, &form, "<home>", false));
        }
    }
    if let Some(user) = who.user.as_deref().map(str::trim).filter(|u| u.chars().count() > 1) {
        out = outside_marks(&out, |part| replace_words(part, user, "<user>", true));
    }
    out
}

/// Applies `change` to the text between the marks earlier replacements made.
fn outside_marks(text: &str, change: impl Fn(&str) -> String) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    loop {
        let next = MARKS.iter().filter_map(|m| rest.find(m).map(|at| (at, *m))).min_by_key(|(at, m)| (*at, std::cmp::Reverse(m.len())));
        match next {
            Some((at, mark)) => {
                out.push_str(&change(&rest[..at]));
                out.push_str(mark);
                rest = &rest[at + mark.len()..];
            }
            None => {
                out.push_str(&change(rest));
                return out;
            }
        }
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric()
}

/// Replaces `needle` (case does not matter) where it is not followed by a letter or digit, and,
/// with `whole`, not preceded by one either.
fn replace_words(text: &str, needle: &str, with: &str, whole: bool) -> String {
    let wanted: Vec<char> = needle.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut previous: Option<char> = None;
    let mut iter = text.char_indices().peekable();
    while let Some((at, c)) = iter.next() {
        if !(whole && previous.is_some_and(is_word)) {
            if let Some(end) = match_at(text, at, &wanted) {
                let after = text[end..].chars().next();
                if !after.is_some_and(is_word) {
                    out.push_str(&text[copied..at]);
                    out.push_str(with);
                    copied = end;
                    previous = text[..end].chars().next_back();
                    while iter.peek().is_some_and(|(i, _)| *i < end) {
                        iter.next();
                    }
                    continue;
                }
            }
        }
        previous = Some(c);
    }
    out.push_str(&text[copied..]);
    out
}

/// Where `wanted` ends if it starts at byte `at` of `text`, comparing without case.
fn match_at(text: &str, at: usize, wanted: &[char]) -> Option<usize> {
    let mut chars = text[at..].char_indices();
    for &w in wanted {
        let (_, c) = chars.next()?;
        if c != w && !c.to_lowercase().eq(w.to_lowercase()) {
            return None;
        }
    }
    Some(chars.next().map_or(text.len(), |(i, _)| at + i))
}

/// Gumroad licence keys (four groups of eight hex digits, as a whole word) as `<licence key>`.
fn licence_keys(text: &str) -> String {
    const LEN: usize = 35;
    let bytes = text.as_bytes();
    let fits = |s: &[u8]| {
        s.len() == LEN && s.iter().enumerate().all(|(i, b)| if i % 9 == 8 { *b == b'-' } else { b.is_ascii_hexdigit() })
    };
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut at = 0;
    while at + LEN <= bytes.len() {
        if !text.is_char_boundary(at) || !fits(&bytes[at..at + LEN]) {
            at += 1;
            continue;
        }
        let before = text[..at].chars().next_back();
        let after = text[at + LEN..].chars().next();
        if !before.is_some_and(is_word) && !after.is_some_and(is_word) {
            out.push_str(&text[copied..at]);
            out.push_str("<licence key>");
            at += LEN;
            copied = at;
        } else {
            at += 1;
        }
    }
    out.push_str(&text[copied..]);
    out
}

/// PSP-Connect join codes (`PSPC-` and groups of letters and digits) as `PSPC-<join code>`.
fn join_codes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut at = 0;
    let bytes = text.as_bytes();
    while let Some(found) = text[at..].as_bytes().windows(5).position(|w| w.eq_ignore_ascii_case(b"PSPC-")) {
        let start = at + found;
        let mut end = start + 5;
        loop {
            let group = bytes[end..].iter().take_while(|b| b.is_ascii_alphanumeric()).count();
            if group == 0 {
                break;
            }
            end += group;
            if bytes.get(end) == Some(&b'-') && bytes.get(end + 1).is_some_and(u8::is_ascii_alphanumeric) {
                end += 1;
            } else {
                break;
            }
        }
        if end > start + 5 {
            out.push_str(&text[copied..start]);
            out.push_str("PSPC-<join code>");
            copied = end;
        }
        at = end.max(start + 1);
    }
    out.push_str(&text[copied..]);
    out
}

// ---- sending ------------------------------------------------------------------------------------

/// A ticket as the window sends it, and as Raven takes it (raven-bot/README.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ticket {
    pub app: String,
    pub kind: String,
    pub summary: String,
    #[serde(default)]
    pub details: String,
    #[serde(default)]
    pub contact: String,
    pub system: System,
    #[serde(default)]
    pub logs: Vec<Log>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct System {
    pub hub: String,
    pub os: String,
    #[serde(default)]
    pub apps: Vec<AppVersion>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Log {
    pub name: String,
    pub text: String,
}

impl Ticket {
    /// The ticket with the user's name and home folder taken out of its logs and system
    /// information, and its logs kept to MAX_LOGS of at most LOG_CAP bytes each (plus the line
    /// that says one was cut).
    pub fn redacted(mut self, who: &Who) -> Self {
        self.system.os = redact(&self.system.os, who);
        for app in &mut self.system.apps {
            app.name = redact(&app.name, who);
            app.version = redact(&app.version, who);
        }
        self.logs.truncate(MAX_LOGS);
        for log in &mut self.logs {
            log.name = redact(&log.name, who);
            let mut text = redact(&log.text, who);
            let most = LOG_CAP as usize + 1024;
            if text.len() > most {
                let mut from = text.len() - most;
                while !text.is_char_boundary(from) {
                    from += 1;
                }
                text = text.split_off(from);
            }
            log.text = text;
        }
        self
    }
}

/// Why a ticket could not be sent, in words for the user.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SupportError {
    #[error("Could not reach Raven Suite's help desk. Check the internet connection and try again.")]
    NoConnection,
    #[error("You sent a ticket a moment ago. Wait a minute, then send this one.")]
    TooMany,
    #[error("The ticket is too big to send. Untick a log or two and try again.")]
    TooLarge,
    #[error("The help desk did not accept part of the ticket ({0}). Check it and try again.")]
    Refused(String),
    #[error("The help desk is not taking tickets right now, so this one was not sent. Try again later.")]
    NotSetUp,
    #[error("Discord is busy right now, so the ticket was not sent. Try again in a minute.")]
    DiscordBusy,
    #[error("The help desk could not reach Discord, so the ticket was not sent. Try again in a few minutes.")]
    DiscordUnreachable,
    #[error("The help desk is not working right now, so the ticket was not sent. Try again later.")]
    Service,
}

/// Sends a ticket to Raven at `url` and returns its number, e.g. "RS-7KQ2MX". The hub's HTTP
/// client brings its user agent and connection timeout; the ticket gets SEND_TIMEOUT.
pub async fn send_to(http: &reqwest::Client, url: &str, ticket: &Ticket) -> Result<String, SupportError> {
    let response = http
        .post(format!("{}/v1/tickets", url.trim_end_matches('/')))
        .timeout(SEND_TIMEOUT)
        .json(ticket)
        .send()
        .await
        .map_err(|_| SupportError::NoConnection)?;
    let status = response.status().as_u16();
    let body: Value = response.json().await.unwrap_or(Value::Null);
    if status == 200 {
        return body
            .get("ticket")
            .and_then(Value::as_str)
            .filter(|id| is_ticket_number(id))
            .map(str::to_string)
            .ok_or(SupportError::Service);
    }
    Err(match (status, body.get("error").and_then(Value::as_str)) {
        (429, _) => SupportError::TooMany,
        (413, _) => SupportError::TooLarge,
        (400, Some("bad-request")) => {
            SupportError::Refused(body.get("field").and_then(Value::as_str).unwrap_or("the form").to_string())
        }
        (_, Some("not-set-up")) => SupportError::NotSetUp,
        (_, Some("discord-busy")) => SupportError::DiscordBusy,
        (_, Some("discord-unreachable")) => SupportError::DiscordUnreachable,
        _ => SupportError::Service,
    })
}

/// Sends a ticket from this PC: redacted again (see the top of this file), to Raven.
pub async fn send(http: &reqwest::Client, ticket: Ticket) -> Result<String, SupportError> {
    send_to(http, &support_url(), &ticket.redacted(&Who::current())).await
}

/// RS- and six characters of Crockford's base32.
pub fn is_ticket_number(text: &str) -> bool {
    text.len() == 9
        && text.starts_with("RS-")
        && text[3..].bytes().all(|b| b.is_ascii_digit() || (b.is_ascii_uppercase() && !matches!(b, b'I' | b'L' | b'O' | b'U')))
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};

    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("raven-support-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn who() -> Who {
        Who { user: Some("Alex".into()), home: Some(r"C:\Users\Alex".into()) }
    }

    #[test]
    fn the_cases_the_window_is_tested_with_too() {
        let cases: Value = serde_json::from_str(include_str!("../../src/lib/redaction-cases.json")).unwrap();
        let cases = cases.as_array().unwrap();
        assert!(cases.len() >= 10);
        for case in cases {
            let who: Who = serde_json::from_value(case["who"].clone()).unwrap();
            let text = case["text"].as_str().unwrap();
            let expected = case["redacted"].as_str().unwrap();
            assert_eq!(redact(text, &who), expected, "{text:?}");
            assert_eq!(redact(expected, &who), expected, "twice changes nothing: {expected:?}");
        }
    }

    #[test]
    fn logs_are_found_where_the_apps_write_them_and_missing_ones_are_left_out() {
        let dir = scratch("places");
        let roaming = dir.join("Roaming");
        let local = dir.join("Local");
        let folder = |token: &str| match token {
            "AppData" => Some(roaming.clone()),
            "LocalAppData" => Some(local.clone()),
            _ => None,
        };
        assert!(collect(places(Os::Windows), folder, LOG_CAP).is_empty(), "nothing there yet");

        std::fs::create_dir_all(roaming.join("PSP-Projector")).unwrap();
        std::fs::write(roaming.join("PSP-Projector").join("log.txt"), "12:00:01 started\n").unwrap();
        std::fs::write(roaming.join("PSP-Projector").join("settings.ini"), "secret=no").unwrap();
        std::fs::create_dir_all(local.join("PSP-Connect").join("server")).unwrap();
        std::fs::write(local.join("PSP-Connect").join("PSP-Connect.log"), "==== run ====\n").unwrap();
        std::fs::write(local.join("PSP-Connect").join("server").join("server.log"), "").unwrap();
        std::fs::write(local.join("PSP-Connect").join("host.key"), "PRIVATE").unwrap();
        std::fs::write(local.join("PSP-Connect").join("host.secret"), "0123456789").unwrap();

        let logs = collect(places(Os::Windows), folder, LOG_CAP);
        assert_eq!(
            logs.iter().map(|l| (l.id.as_str(), l.text.as_str(), l.size, l.cut)).collect::<Vec<_>>(),
            [
                ("project/PSP-Projector log.txt", "12:00:01 started\n", 17, 0),
                ("connect/PSP-Connect.log", "==== run ====\n", 14, 0),
            ],
            "the empty server.log, the settings and the keys are not taken"
        );
        assert_eq!(logs[0].app, "project");
        assert_eq!(PathBuf::from(&logs[1].path), local.join("PSP-Connect").join("PSP-Connect.log"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn only_log_files_are_ever_read() {
        assert!(places(Os::Macos).is_empty() && places(Os::Linux).is_empty(), "no app keeps a log there");
        for place in WINDOWS_LOGS {
            let file = place.file.last().unwrap();
            assert!(file.ends_with(".log") || file.ends_with("log.txt"), "{file}");
            assert!(!place.file.iter().any(|p| p.contains("Raven Suite")), "nothing of the hub's own: no licence or entitlement");
            assert!(!file.contains("key") && !file.contains("secret") && !file.contains("settings"));
            assert!(["project", "connect", "control"].contains(&place.app));
        }
        assert!(WINDOWS_LOGS.len() <= MAX_LOGS);
    }

    #[test]
    fn a_long_log_keeps_its_last_512_kb_from_the_start_of_a_line() {
        let dir = scratch("tail");
        let path = dir.join("log.txt");
        let line = |i: usize| format!("{i:06} STATS fps=30 drop=0 usb=ok é\n");
        let whole: String = (0..30_000).map(line).collect();
        assert!(whole.len() as u64 > LOG_CAP);
        std::fs::write(&path, &whole).unwrap();

        let (text, size, cut) = read_tail(&path, LOG_CAP).unwrap().unwrap();
        assert_eq!(size, whole.len() as u64);
        let (note, kept) = text.split_once('\n').unwrap();
        assert!(note.starts_with("[Raven Suite: this log is 1.") && note.ends_with(" KB are sent.]"), "{note}");
        assert!(whole.ends_with(kept), "its end, as it is");
        assert_eq!(kept.len() as u64, size - cut);
        assert!(kept.len() as u64 <= LOG_CAP);
        assert!(kept.len() as u64 > LOG_CAP - 100, "no more is left out than to reach a line");
        assert!(kept.starts_with(&line(kept[..6].parse().unwrap())), "from the start of a line");

        // Exactly the cap: whole, with no note.
        let exactly = "a\n".repeat(LOG_CAP as usize / 2);
        std::fs::write(&path, &exactly).unwrap();
        let (text, _, cut) = read_tail(&path, LOG_CAP).unwrap().unwrap();
        assert_eq!((text.as_str(), cut), (exactly.as_str(), 0));

        // Bytes that are not UTF-8 do not stop it.
        std::fs::write(&path, b"ok \xff\xfe bytes\n").unwrap();
        assert_eq!(read_tail(&path, LOG_CAP).unwrap().unwrap().0, "ok \u{fffd}\u{fffd} bytes\n");

        // Missing and empty files are nothing to send.
        assert_eq!(read_tail(&dir.join("none.txt"), LOG_CAP).unwrap(), None);
        std::fs::write(&path, "").unwrap();
        assert_eq!(read_tail(&path, LOG_CAP).unwrap(), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_log_can_be_read_while_its_app_writes_it() {
        let dir = scratch("open");
        let path = dir.join("PSP-Connect.log");
        let mut writer = std::fs::OpenOptions::new().create(true).append(true).open(&path).unwrap();
        writer.write_all(b"first\n").unwrap();
        writer.flush().unwrap();
        assert_eq!(read_tail(&path, LOG_CAP).unwrap().unwrap().0, "first\n");
        writer.write_all(b"second\n").unwrap();
        drop(writer);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_collected_log_with_the_users_folder_is_sent_without_it() {
        let dir = scratch("redact");
        std::fs::create_dir_all(dir.join("PSP-Connect")).unwrap();
        std::fs::write(
            dir.join("PSP-Connect").join("PSP-Connect.log"),
            "Log: C:\\Users\\Alex\\AppData\\Local\\PSP-Connect\\PSP-Connect.log\nJoin code: PSPC-ABCDE-FGHJK\nalex joined\n",
        )
        .unwrap();
        let logs = collect(places(Os::Windows), |_| Some(dir.clone()), LOG_CAP);
        let ticket = Ticket {
            app: "connect".into(),
            kind: "problem".into(),
            summary: "Alex here: it does not connect".into(),
            details: String::new(),
            contact: String::new(),
            system: System {
                hub: "0.4.0".into(),
                os: "Windows 11 Home, x86_64".into(),
                apps: vec![AppVersion { name: "PSP-Connect".into(), version: "v0.1.0".into() }],
            },
            logs: logs.into_iter().map(|l| Log { name: l.name, text: l.text }).collect(),
        }
        .redacted(&who());
        assert_eq!(
            ticket.logs[0].text,
            "Log: <home>\\AppData\\Local\\PSP-Connect\\PSP-Connect.log\nJoin code: PSPC-<join code>\n<user> joined\n"
        );
        assert_eq!(ticket.summary, "Alex here: it does not connect", "what the user typed is theirs");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_ticket_keeps_to_nine_logs_of_512_kb() {
        let log = |n: usize| Log { name: format!("log {n}"), text: "x".repeat(LOG_CAP as usize * 2) };
        let ticket = Ticket {
            app: "hub".into(),
            kind: "question".into(),
            summary: "s".into(),
            details: String::new(),
            contact: String::new(),
            system: System { hub: "0.4.0".into(), os: "Windows".into(), apps: vec![] },
            logs: (0..12).map(log).collect(),
        }
        .redacted(&Who::default());
        assert_eq!(ticket.logs.len(), MAX_LOGS);
        assert!(ticket.logs.iter().all(|l| l.text.len() <= LOG_CAP as usize + 1024));
    }

    #[test]
    fn this_pc_is_described() {
        let os = os_description();
        assert!(os.ends_with(std::env::consts::ARCH), "{os}");
        if cfg!(windows) {
            assert!(os.starts_with("Windows "), "{os}"); // Windows 10 or 11, or Windows Server on GitHub
            assert!(os.contains("(build "), "{os}");
        }
        let who = Who::current();
        assert!(who.home.is_some() && who.user.is_some());
    }

    #[test]
    fn linux_is_described_by_its_release_and_desktop() {
        let release = "NAME=\"Ubuntu\"\nVERSION_ID=\"24.04\"\nPRETTY_NAME=\"Ubuntu 24.04.1 LTS\"\n";
        let vars = |name: &str| match name {
            "XDG_CURRENT_DESKTOP" => Some("ubuntu:GNOME".to_string()),
            "XDG_SESSION_TYPE" => Some("wayland".to_string()),
            _ => None,
        };
        assert_eq!(linux_version(release, vars), "Linux, Ubuntu 24.04.1 LTS, ubuntu:GNOME on Wayland");
        assert_eq!(linux_version("NAME=Fedora\n", |_| None), "Linux, Fedora");
        assert_eq!(linux_version("", |_| None), "Linux");
    }

    #[test]
    fn ticket_numbers() {
        assert!(is_ticket_number("RS-0123YZ"));
        assert!(!is_ticket_number("RS-0123IZ") && !is_ticket_number("RS-0123yz") && !is_ticket_number("RS-0123Y"));
        assert!(!is_ticket_number("XX-0123YZ") && !is_ticket_number("RS-0123YZ0"));
    }

    /// Answers one request with this status and body on a local port, and hands back what was
    /// asked: the request line, the headers and the body.
    fn answer_once(status: u16, body: &str) -> (String, std::sync::mpsc::Receiver<(String, String)>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let body = body.to_string();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut head = String::new();
            let mut length = 0;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line == "\r\n" {
                    break;
                }
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap();
                }
                head.push_str(&line);
            }
            let mut sent = vec![0; length];
            reader.read_exact(&mut sent).unwrap();
            let _ = tx.send((head, String::from_utf8(sent).unwrap()));
            let reply = format!(
                "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(reply.as_bytes());
        });
        (url, rx)
    }

    fn sample() -> Ticket {
        Ticket {
            app: "project".into(),
            kind: "problem".into(),
            summary: "The picture freezes".into(),
            details: "After a minute.".into(),
            contact: String::new(),
            system: System { hub: "0.4.0".into(), os: "Windows 11 Home, x86_64".into(), apps: vec![] },
            logs: vec![Log { name: "PSP-Projector log.txt".into(), text: "started\n".into() }],
        }
    }

    #[tokio::test]
    async fn a_ticket_is_posted_to_raven_and_its_number_comes_back() {
        let (url, asked) = answer_once(200, r#"{"ticket":"RS-7KQ2MX"}"#);
        let http = reqwest::Client::builder().user_agent("RavenSuite/test").build().unwrap();
        assert_eq!(send_to(&http, &url, &sample()).await, Ok("RS-7KQ2MX".to_string()));
        let (head, body) = asked.recv().unwrap();
        assert!(head.starts_with("POST /v1/tickets HTTP/1.1\r\n"), "{head}");
        assert!(head.to_ascii_lowercase().contains("content-type: application/json"));
        assert!(head.contains("RavenSuite/test"), "the hub's user agent");
        let sent: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(sent, serde_json::to_value(sample()).unwrap());
        assert_eq!(sent["logs"][0], serde_json::json!({ "name": "PSP-Projector log.txt", "text": "started\n" }));
    }

    #[tokio::test]
    async fn ravens_answers_become_plain_words() {
        let cases: Vec<(u16, &str, SupportError)> = vec![
            (429, r#"{"error":"too-many-requests"}"#, SupportError::TooMany),
            (413, r#"{"error":"too-large"}"#, SupportError::TooLarge),
            (400, r#"{"error":"bad-request","field":"summary"}"#, SupportError::Refused("summary".into())),
            (400, r#"{"error":"bad-request"}"#, SupportError::Refused("the form".into())),
            (503, r#"{"error":"not-set-up"}"#, SupportError::NotSetUp),
            (503, r#"{"error":"discord-busy"}"#, SupportError::DiscordBusy),
            (502, r#"{"error":"discord-unreachable"}"#, SupportError::DiscordUnreachable),
            (502, r#"{"error":"discord-refused"}"#, SupportError::Service),
            (500, r#"{"error":"internal-error"}"#, SupportError::Service),
            (404, "<html>not here</html>", SupportError::Service),
            (200, r#"{"ticket":"not a number"}"#, SupportError::Service),
            (200, "{}", SupportError::Service),
        ];
        let http = reqwest::Client::new();
        for (status, body, expected) in cases {
            let (url, _asked) = answer_once(status, body);
            assert_eq!(send_to(&http, &url, &sample()).await, Err(expected), "HTTP {status} {body}");
        }
        // Nobody listening.
        assert_eq!(send_to(&http, "http://127.0.0.1:9", &sample()).await, Err(SupportError::NoConnection));
        assert_eq!(
            SupportError::TooMany.to_string(),
            "You sent a ticket a moment ago. Wait a minute, then send this one."
        );
    }

    #[test]
    fn raven_is_reached_over_https_at_its_workers_address() {
        assert_eq!(crate::pro::SUPPORT_URL, "https://raven-suite-support.raven-suite.workers.dev");
        // The Worker's name in raven-bot/wrangler.toml is the address's first part.
        let toml = include_str!("../../raven-bot/wrangler.toml");
        assert!(toml.lines().any(|l| l == r#"name = "raven-suite-support""#));
    }
}
