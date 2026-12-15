//! Discord Rich Presence: Discord shows what is being played on the PSP.
//!
//! While PSP-Projector or PSP-Connect is open, or a game is chosen by hand in Settings, the
//! hub tells the Discord program on this PC, over Discord's local connection for programs, and
//! Discord shows it on the profile signed in there. Nothing is told otherwise, and nothing at
//! all while the setting is off. The hub itself sends nothing over the network for this.
//!
//! Which game: PSP-Projector and PSP-Connect each leave a small file in the settings folder's
//! `presence` folder while they know the game the PSP is running (its product code, and its
//! name if they have it). A code is given its name by the games PSP-Manager last saw on a
//! memory stick (`games.json` in the settings folder), which are also what Settings offers to
//! choose from when no app finds a game. With no game known, Discord shows "Playing on the PSP".

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};

use crate::desktop::Desktop;
use crate::hub::Hub;
use crate::{fsutil, paths};

/// Raven Suite's application at Discord: its name and picture are what a profile shows.
pub const CLIENT_ID: &str = "1582224788867383420";
pub const EVENT_PRESENCE_CHANGED: &str = "presence-changed";

/// The apps that mean a game is being played, by their catalog ids; each reports to
/// `presence/<id>.json`.
const PLAYING_APPS: [&str; 2] = ["project", "connect"];
/// How often the state is looked at.
const TICK: Duration = Duration::from_secs(2);
/// Discord takes few updates in a row (five in twenty seconds).
const SEND_GAP: Duration = Duration::from_secs(4);
/// What is shown is told again this often, which is also how a Discord that was restarted is
/// noticed and told anew.
const REFRESH: Duration = Duration::from_secs(60);
/// How long before looking for Discord again when it was not there.
const RETRY: Duration = Duration::from_secs(10);
/// Discord's limits for a line of text.
const LINE_MIN: usize = 2;
const LINE_MAX: usize = 128;
const GAMES_MAX: usize = 2000;

// ---- games ------------------------------------------------------------------------------------

/// A PSP game: its product code (such as ULUS10391) and its title.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Game {
    pub id: String,
    pub title: String,
}

/// A product code as the files hold it: four capital letters and five digits. A hyphen
/// between them and small letters are put right; anything else is not a code.
pub fn product_code(text: &str) -> Option<String> {
    let code: String = text.trim().chars().filter(|c| *c != '-').map(|c| c.to_ascii_uppercase()).collect();
    let ok = code.len() == 9
        && code.bytes().take(4).all(|b| b.is_ascii_uppercase())
        && code.bytes().skip(4).all(|b| b.is_ascii_digit());
    ok.then_some(code)
}

/// A title fit for a line at Discord, or `None` if there is too little of it.
fn line(text: &str) -> Option<String> {
    let text: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let text: String = text.chars().take(LINE_MAX).collect();
    (text.chars().count() >= LINE_MIN).then_some(text)
}

/// The games PSP-Manager last saw on a memory stick: `games.json`. Missing or unreadable means
/// none; entries that are not a game with a code and a title are left out.
pub fn read_games(file: &Path) -> Vec<Game> {
    #[derive(Deserialize)]
    struct File {
        #[serde(default)]
        games: Vec<Value>,
    }
    let Some(file) = std::fs::read(file).ok().and_then(|bytes| serde_json::from_slice::<File>(&bytes).ok()) else {
        return Vec::new();
    };
    let mut games: Vec<Game> = Vec::new();
    for entry in file.games.iter().take(GAMES_MAX) {
        let id = entry.get("id").and_then(Value::as_str).and_then(product_code);
        let title = entry.get("title").and_then(Value::as_str).and_then(line);
        if let (Some(id), Some(title)) = (id, title) {
            if !games.iter().any(|g| g.id == id) {
                games.push(Game { id, title });
            }
        }
    }
    games
}

/// The game an app found on the PSP.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Found {
    pub id: String,
    /// `None` when neither the app nor the memory stick's games give the code a name.
    pub title: Option<String>,
    /// The catalog id of the app that found it.
    pub app: String,
    /// When the app first saw it, in Unix seconds.
    #[serde(skip)]
    pub since: u64,
}

/// What an app reports in `presence/<app>.json`: `{ "v": 1, "id": "ULUS10391", "title": "…" or
/// null, "since": 1797200000 }`. Anything else is no report.
pub fn read_report(dir: &Path, app: &str, now: u64) -> Option<Found> {
    #[derive(Deserialize)]
    struct Report {
        v: u32,
        id: String,
        #[serde(default)]
        title: Option<String>,
        #[serde(default)]
        since: u64,
    }
    let bytes = std::fs::read(dir.join(format!("{app}.json"))).ok()?;
    let report: Report = serde_json::from_slice(&bytes).ok()?;
    if report.v != 1 {
        return None;
    }
    Some(Found {
        id: product_code(&report.id)?,
        title: report.title.as_deref().and_then(line),
        app: app.to_string(),
        // A clock that was wrong, on either side, must not show hours of play.
        since: if report.since == 0 || report.since > now { now } else { report.since },
    })
}

// ---- what Discord is told -----------------------------------------------------------------------

/// What there is to go by at one moment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Inputs {
    /// The setting.
    pub enabled: bool,
    /// PSP-Projector or PSP-Connect is open.
    pub app_open: bool,
    /// The game an open app found, with its name looked up where the app had none.
    pub found: Option<Found>,
    /// The game chosen by hand, and when.
    pub chosen: Option<(Game, u64)>,
    /// Since when something has been played, in Unix seconds: for the time without a game.
    pub playing_since: u64,
}

/// What a profile shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activity {
    pub details: String,
    pub state: String,
    /// Unix seconds: Discord counts the time from it.
    pub since: u64,
    /// Whether `details` is a game's name, which then is what "Playing …" names.
    pub game: bool,
}

/// Whether there is something to show: an app that means playing is open, or a game is chosen.
pub fn playing(inputs: &Inputs) -> bool {
    inputs.app_open || inputs.chosen.is_some()
}

/// What Discord is told now, if anything. A game an app found comes first; where none is found
/// (or its name is not known), the game chosen by hand; else that the PSP is being played.
pub fn activity(inputs: &Inputs) -> Option<Activity> {
    if !inputs.enabled || !playing(inputs) {
        return None;
    }
    let named = inputs.found.as_ref().and_then(|f| Some((f.title.clone()?, f.since)));
    let game = named.or_else(|| inputs.chosen.as_ref().map(|(game, since)| (game.title.clone(), *since)));
    Some(match game {
        Some((title, since)) => Activity { details: title, state: "On the PSP".into(), since, game: true },
        None => Activity {
            details: "Playing on the PSP".into(),
            state: "with Raven Suite".into(),
            since: inputs.playing_since,
            game: false,
        },
    })
}

/// The activity as Discord's `SET_ACTIVITY` takes it. With a game, its name is what the member
/// list says is being played (`status_display_type`: the details); without one, Raven Suite
/// is. The picture is the application's own. `plain` leaves out what a Discord from before
/// 2025 does not know and refuses.
pub fn activity_json(activity: &Activity, plain: bool) -> Value {
    let mut told = json!({
        "type": 0,
        "details": activity.details,
        "state": activity.state,
        "timestamps": { "start": activity.since.saturating_mul(1000) },
        "instance": false,
    });
    if !plain {
        told["status_display_type"] = json!(if activity.game { 2 } else { 0 });
    }
    told
}

// ---- Discord's local connection ---------------------------------------------------------------
// A pipe (Windows) or socket (macOS, Linux) that the Discord program listens on. Every message
// is a frame: an operation and a length as little-endian 32-bit numbers, then JSON text.

const OP_HANDSHAKE: u32 = 0;
const OP_FRAME: u32 = 1;
const OP_CLOSE: u32 = 2;
const OP_PING: u32 = 3;
const OP_PONG: u32 = 4;
/// Discord's answers are a few hundred bytes; more than this is not one.
const FRAME_MAX: usize = 256 * 1024;

fn write_frame(stream: &mut impl Write, op: u32, text: &str) -> io::Result<()> {
    let mut frame = Vec::with_capacity(8 + text.len());
    frame.extend_from_slice(&op.to_le_bytes());
    frame.extend_from_slice(&(text.len() as u32).to_le_bytes());
    frame.extend_from_slice(text.as_bytes());
    stream.write_all(&frame)?;
    stream.flush()
}

fn read_frame(stream: &mut impl Read) -> io::Result<(u32, Value)> {
    let mut header = [0u8; 8];
    stream.read_exact(&mut header)?;
    let op = u32::from_le_bytes(header[..4].try_into().unwrap());
    let length = u32::from_le_bytes(header[4..].try_into().unwrap()) as usize;
    if length > FRAME_MAX {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "a frame too long to be Discord's"));
    }
    let mut body = vec![0u8; length];
    stream.read_exact(&mut body)?;
    Ok((op, serde_json::from_slice(&body).unwrap_or(Value::Null)))
}

/// Why Discord did not take what it was told.
#[derive(Debug)]
pub enum Refusal {
    /// The connection is gone: Discord was closed, or closed it.
    Gone(io::Error),
    /// Discord answered that it will not show this; the connection stands.
    Refused(String),
}

impl From<io::Error> for Refusal {
    fn from(error: io::Error) -> Self {
        Refusal::Gone(error)
    }
}

/// A connection to Discord, greeted and ready.
pub struct Client<S> {
    stream: S,
    sent: u64,
}

impl<S: Read + Write> Client<S> {
    /// Greets Discord as the application `client_id` and waits for its welcome.
    pub fn greet(mut stream: S, client_id: &str) -> io::Result<Self> {
        write_frame(&mut stream, OP_HANDSHAKE, &json!({ "v": 1, "client_id": client_id }).to_string())?;
        match read_frame(&mut stream)? {
            (OP_FRAME, _) => Ok(Self { stream, sent: 0 }),
            (_, answer) => Err(io::Error::new(io::ErrorKind::ConnectionRefused, answer.to_string())),
        }
    }

    /// Sets what the profile shows, or with `None` takes it away, and waits for Discord's
    /// answer: the activity as Discord took it.
    pub fn set_activity(&mut self, pid: u32, activity: Option<&Value>) -> Result<Value, Refusal> {
        self.sent += 1;
        let nonce = format!("raven-suite-{pid}-{}", self.sent);
        let command = json!({ "cmd": "SET_ACTIVITY", "args": { "pid": pid, "activity": activity }, "nonce": nonce });
        write_frame(&mut self.stream, OP_FRAME, &command.to_string())?;
        loop {
            match read_frame(&mut self.stream)? {
                (OP_FRAME, answer) if answer["nonce"] == nonce.as_str() => {
                    return if answer["evt"] == "ERROR" {
                        Err(Refusal::Refused(answer["data"]["message"].as_str().unwrap_or("no reason given").to_string()))
                    } else {
                        Ok(answer["data"].clone())
                    };
                }
                // Something else Discord had to say meanwhile.
                (OP_FRAME, _) | (OP_PONG, _) => {}
                (OP_PING, body) => write_frame(&mut self.stream, OP_PONG, &body.to_string())?,
                (OP_CLOSE, body) => {
                    return Err(Refusal::Gone(io::Error::new(io::ErrorKind::ConnectionAborted, body.to_string())))
                }
                (op, _) => {
                    return Err(Refusal::Gone(io::Error::new(io::ErrorKind::InvalidData, format!("operation {op}"))))
                }
            }
        }
    }
}

trait Stream: Read + Write + Send {}
impl<T: Read + Write + Send> Stream for T {}

/// Opens the first of Discord's ten places that answers, and greets it.
#[cfg(windows)]
fn connect() -> Option<Client<Box<dyn Stream>>> {
    (0..10).find_map(|n| {
        let pipe = std::fs::OpenOptions::new().read(true).write(true).open(format!(r"\\.\pipe\discord-ipc-{n}")).ok()?;
        Client::greet(Box::new(pipe) as Box<dyn Stream>, CLIENT_ID).ok()
    })
}

/// Opens the first of Discord's places that answers, and greets it. The folders are those
/// Discord names, and where its Flatpak and Snap packages put the socket.
#[cfg(unix)]
fn connect() -> Option<Client<Box<dyn Stream>>> {
    use std::os::unix::net::UnixStream;
    let mut folders: Vec<PathBuf> =
        ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"].iter().filter_map(std::env::var_os).map(PathBuf::from).collect();
    folders.push(PathBuf::from("/tmp"));
    let places = folders
        .iter()
        .flat_map(|folder| [folder.clone(), folder.join("app/com.discordapp.Discord"), folder.join("snap.discord")]);
    for place in places {
        for n in 0..10 {
            let Ok(socket) = UnixStream::connect(place.join(format!("discord-ipc-{n}"))) else { continue };
            // A Discord that stopped answering must not hold the hub's thread for good.
            let _ = socket.set_read_timeout(Some(Duration::from_secs(10)));
            let _ = socket.set_write_timeout(Some(Duration::from_secs(10)));
            if let Ok(client) = Client::greet(Box::new(socket) as Box<dyn Stream>, CLIENT_ID) {
                return Some(client);
            }
        }
    }
    None
}

// ---- the hub's part -----------------------------------------------------------------------------

/// Whether Discord is there to tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Discord {
    /// Not tried: there has been nothing to tell.
    Unknown,
    Connected,
    NotFound,
}

/// What Settings shows (src/lib/types.ts `PresenceView`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresenceView {
    pub enabled: bool,
    pub discord: Discord,
    pub playing: bool,
    pub found: Option<Found>,
    pub chosen: Option<Game>,
    pub games: Vec<Game>,
}

/// The hub's state for this: the game chosen by hand (kept until the hub closes, not saved),
/// and how the connection stands.
pub struct Presence {
    chosen: Mutex<Option<(Game, u64)>>,
    discord: Mutex<Discord>,
    /// Since when something has been played, for the time shown without a game.
    playing_since: Mutex<Option<u64>>,
    wake: Mutex<Option<Sender<()>>>,
}

impl Default for Presence {
    fn default() -> Self {
        Self {
            chosen: Mutex::new(None),
            discord: Mutex::new(Discord::Unknown),
            playing_since: Mutex::new(None),
            wake: Mutex::new(None),
        }
    }
}

fn presence_dir() -> PathBuf {
    paths::roaming_dir().join("presence")
}

fn games_file() -> PathBuf {
    paths::roaming_dir().join("games.json")
}

/// The game an open app reports, the latest if both do, named from `games` where the app gave
/// no name.
fn found(dir: &Path, open: &[&str], games: &[Game], now: u64) -> Option<Found> {
    let mut found = open.iter().filter_map(|app| read_report(dir, app, now)).max_by_key(|f| f.since)?;
    if found.title.is_none() {
        found.title = games.iter().find(|g| g.id == found.id).map(|g| g.title.clone());
    }
    Some(found)
}

impl Presence {
    /// What there is to go by now, and the games there are to choose from.
    fn gather(&self, app: &AppHandle) -> (Inputs, Vec<Game>) {
        let now = fsutil::now_unix();
        let hub = app.state::<Hub>();
        let open: Vec<&str> = PLAYING_APPS.into_iter().filter(|id| hub.is_running(id)).collect();
        let games = read_games(&games_file());
        let mut inputs = Inputs {
            enabled: app.state::<Desktop>().settings().discord_presence,
            app_open: !open.is_empty(),
            found: found(&presence_dir(), &open, &games, now),
            chosen: self.chosen.lock().unwrap().clone(),
            playing_since: now,
        };
        let mut since = self.playing_since.lock().unwrap();
        *since = playing(&inputs).then(|| since.unwrap_or(now));
        inputs.playing_since = since.unwrap_or(now);
        (inputs, games)
    }

    fn view_of(&self, inputs: &Inputs, games: Vec<Game>) -> PresenceView {
        PresenceView {
            enabled: inputs.enabled,
            discord: *self.discord.lock().unwrap(),
            playing: playing(inputs),
            found: inputs.found.clone(),
            chosen: inputs.chosen.as_ref().map(|(game, _)| game.clone()),
            games,
        }
    }

    /// What Settings shows now.
    pub fn view(&self, app: &AppHandle) -> PresenceView {
        let (inputs, games) = self.gather(app);
        self.view_of(&inputs, games)
    }

    /// Chooses the game shown when no app finds one; `None` for none.
    pub fn choose(&self, app: &AppHandle, game: Option<Game>) -> Result<PresenceView, String> {
        let chosen = match game {
            None => None,
            Some(game) => {
                let id = product_code(&game.id).ok_or("That is not a PSP game's product code.")?;
                let title = line(&game.title).ok_or("That game has no title to show.")?;
                Some((Game { id, title }, fsutil::now_unix()))
            }
        };
        *self.chosen.lock().unwrap() = chosen;
        self.wake();
        Ok(self.view(app))
    }

    /// Has the state looked at now rather than at the next tick: a setting or the choice changed.
    pub fn wake(&self) {
        if let Some(wake) = self.wake.lock().unwrap().as_ref() {
            let _ = wake.send(());
        }
    }
}

/// Starts telling Discord, in a thread of its own: Discord may take its time to answer.
pub fn start(app: AppHandle) {
    let (wake, woken) = mpsc::channel();
    *app.state::<Presence>().wake.lock().unwrap() = Some(wake);
    std::thread::spawn(move || {
        let pid = std::process::id();
        let mut client: Option<Client<Box<dyn Stream>>> = None;
        let mut told: Option<Activity> = None;
        let mut told_at = Instant::now();
        let mut tried_at: Option<Instant> = None;
        // This Discord refused the activity as it is told first, and takes the plain one.
        let mut plain = false;
        let mut shown: Option<PresenceView> = None;
        loop {
            let presence = app.state::<Presence>();
            let (inputs, games) = presence.gather(&app);
            match activity(&inputs) {
                None => {
                    // Nothing to show: say so, and let go of Discord.
                    if let Some(mut open) = client.take() {
                        let _ = open.set_activity(pid, None);
                    }
                    told = None;
                    tried_at = None;
                    *presence.discord.lock().unwrap() = Discord::Unknown;
                }
                Some(wanted) => {
                    if client.is_none() && tried_at.is_none_or(|at| at.elapsed() >= RETRY) {
                        tried_at = Some(Instant::now());
                        client = connect();
                        told = None;
                        plain = false;
                        *presence.discord.lock().unwrap() =
                            if client.is_some() { Discord::Connected } else { Discord::NotFound };
                    }
                    let due = match &told {
                        None => true,
                        Some(last) => (*last != wanted && told_at.elapsed() >= SEND_GAP) || told_at.elapsed() >= REFRESH,
                    };
                    if let (Some(open), true) = (client.as_mut(), due) {
                        let mut answer = open.set_activity(pid, Some(&activity_json(&wanted, plain)));
                        if matches!(answer, Err(Refusal::Refused(_))) && !plain {
                            plain = true;
                            answer = open.set_activity(pid, Some(&activity_json(&wanted, true)));
                        }
                        match answer {
                            // What Discord refuses even so is not offered again and again.
                            Ok(_) | Err(Refusal::Refused(_)) => {
                                told = Some(wanted);
                                told_at = Instant::now();
                            }
                            Err(Refusal::Gone(_)) => {
                                client = None;
                                told = None;
                                *presence.discord.lock().unwrap() = Discord::NotFound;
                            }
                        }
                    }
                }
            }
            let view = presence.view_of(&inputs, games);
            if shown.as_ref() != Some(&view) {
                let _ = app.emit(EVENT_PRESENCE_CHANGED, &view);
                shown = Some(view);
            }
            match woken.recv_timeout(TICK) {
                Ok(()) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("raven-presence-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn game(id: &str, title: &str) -> Game {
        Game { id: id.into(), title: title.into() }
    }

    #[test]
    fn product_codes_are_four_letters_and_five_digits() {
        assert_eq!(product_code("ULUS10391").as_deref(), Some("ULUS10391"));
        assert_eq!(product_code(" ules-01213 ").as_deref(), Some("ULES01213"));
        for not in ["", "ULUS1039", "ULUS103911", "UL0S10391", "ULUSA0391", "HOMEBREW1", "ÜLUS10391"] {
            assert_eq!(product_code(not), None, "{not}");
        }
    }

    #[test]
    fn the_games_file_gives_the_games_with_a_code_and_a_title() {
        let dir = scratch("games");
        let file = dir.join("games.json");
        assert!(read_games(&file).is_empty(), "no file, no games");
        std::fs::write(&file, "{ not json").unwrap();
        assert!(read_games(&file).is_empty());
        std::fs::write(
            &file,
            r#"{ "v": 1, "at": 1797200000, "games": [
                { "id": "ULUS10391", "title": "  Harbor   Lights " },
                { "id": "ULES-01213", "title": "Paper Kingdoms" },
                { "id": "ULUS10391", "title": "The same code again" },
                { "id": "nonsense", "title": "No code" },
                { "id": "NPJH50333", "title": "" },
                "not a game", { "title": "No id" }
            ] }"#,
        )
        .unwrap();
        assert_eq!(read_games(&file), [game("ULUS10391", "Harbor Lights"), game("ULES01213", "Paper Kingdoms")]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_apps_report_is_read_and_anything_else_is_none() {
        let dir = scratch("report");
        assert_eq!(read_report(&dir, "project", 2000), None);
        std::fs::write(dir.join("project.json"), r#"{ "v": 1, "id": "ULUS10391", "title": null, "since": 1500 }"#).unwrap();
        let found = read_report(&dir, "project", 2000).unwrap();
        assert_eq!((found.id.as_str(), found.title.as_deref(), found.app.as_str(), found.since), ("ULUS10391", None, "project", 1500));
        std::fs::write(dir.join("connect.json"), r#"{ "v": 1, "id": "ules-01213", "title": "Paper Kingdoms", "since": 9999 }"#).unwrap();
        let found = read_report(&dir, "connect", 2000).unwrap();
        assert_eq!(found.title.as_deref(), Some("Paper Kingdoms"));
        assert_eq!(found.since, 2000, "a time in the future is now");
        for not in [r#"{ "v": 2, "id": "ULUS10391", "since": 1 }"#, r#"{ "v": 1, "id": "what", "since": 1 }"#, "{", ""] {
            std::fs::write(dir.join("project.json"), not).unwrap();
            assert_eq!(read_report(&dir, "project", 2000), None, "{not}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_found_game_takes_its_name_from_the_memory_sticks_games() {
        let dir = scratch("found");
        let games = [game("ULUS10391", "Harbor Lights")];
        std::fs::write(dir.join("project.json"), r#"{ "v": 1, "id": "ULUS10391", "title": null, "since": 100 }"#).unwrap();
        std::fs::write(dir.join("connect.json"), r#"{ "v": 1, "id": "ULES01213", "title": "Paper Kingdoms", "since": 200 }"#).unwrap();
        // Only an open app's report counts: one left behind by an app that is closed does not.
        assert_eq!(found(&dir, &[], &games, 500), None);
        let by_project = found(&dir, &["project"], &games, 500).unwrap();
        assert_eq!((by_project.title.as_deref(), by_project.app.as_str()), (Some("Harbor Lights"), "project"));
        // Both open: the one seen last.
        assert_eq!(found(&dir, &["project", "connect"], &games, 500).unwrap().app, "connect");
        // A game the memory stick's list does not have keeps no name.
        assert_eq!(found(&dir, &["project"], &[], 500).unwrap().title, None);
        let _ = std::fs::remove_dir_all(dir);
    }

    fn inputs() -> Inputs {
        Inputs { enabled: true, app_open: true, found: None, chosen: None, playing_since: 1000 }
    }

    fn found_game(title: Option<&str>) -> Option<Found> {
        Some(Found { id: "ULUS10391".into(), title: title.map(str::to_string), app: "project".into(), since: 1200 })
    }

    #[test]
    fn nothing_is_told_while_off_or_while_nothing_is_played() {
        assert_eq!(activity(&Inputs { enabled: false, found: found_game(Some("Harbor Lights")), ..inputs() }), None);
        assert_eq!(activity(&Inputs { app_open: false, ..inputs() }), None);
        // A report without an open app is not looked at, so it cannot be here; a game chosen
        // by hand is something to show even with no app open.
        let chosen = Inputs { app_open: false, chosen: Some((game("ULES01213", "Paper Kingdoms"), 1300)), ..inputs() };
        assert_eq!(activity(&chosen).unwrap().details, "Paper Kingdoms");
        assert_eq!(activity(&Inputs { enabled: false, ..chosen }), None);
    }

    #[test]
    fn the_found_game_comes_first_then_the_chosen_one_then_the_psp() {
        let chosen = Some((game("ULES01213", "Paper Kingdoms"), 1300));
        let both = Inputs { found: found_game(Some("Harbor Lights")), chosen: chosen.clone(), ..inputs() };
        assert_eq!(
            activity(&both),
            Some(Activity { details: "Harbor Lights".into(), state: "On the PSP".into(), since: 1200, game: true })
        );
        // A game found without a name leaves the choice to the one made by hand.
        let unnamed = Inputs { found: found_game(None), chosen, ..inputs() };
        assert_eq!(
            activity(&unnamed),
            Some(Activity { details: "Paper Kingdoms".into(), state: "On the PSP".into(), since: 1300, game: true })
        );
        assert_eq!(
            activity(&Inputs { found: found_game(None), ..inputs() }),
            Some(Activity { details: "Playing on the PSP".into(), state: "with Raven Suite".into(), since: 1000, game: false })
        );
    }

    #[test]
    fn the_activity_names_the_game_as_what_is_played() {
        let with_game = Activity { details: "Harbor Lights".into(), state: "On the PSP".into(), since: 1200, game: true };
        let told = activity_json(&with_game, false);
        assert_eq!(told["details"], "Harbor Lights");
        assert_eq!(told["state"], "On the PSP");
        assert_eq!(told["timestamps"]["start"], 1_200_000u64);
        assert_eq!(told["status_display_type"], 2);
        assert_eq!(told["type"], 0);
        let without = Activity { details: "Playing on the PSP".into(), state: "with Raven Suite".into(), since: 5, game: false };
        assert_eq!(activity_json(&without, false)["status_display_type"], 0);
        // For a Discord that refuses what it does not know: the same without it.
        let plain = activity_json(&with_game, true);
        assert_eq!(plain.get("status_display_type"), None);
        assert_eq!((&plain["details"], &plain["state"]), (&told["details"], &told["state"]));
    }

    #[test]
    fn long_titles_are_cut_and_empty_ones_are_none() {
        assert_eq!(line("  A   game  ").as_deref(), Some("A game"));
        assert_eq!(line("X"), None);
        assert_eq!(line(&"é".repeat(300)).unwrap().chars().count(), LINE_MAX);
    }

    /// Discord, acted: what it will say, and what it was told.
    struct Acted {
        says: io::Cursor<Vec<u8>>,
        told: Vec<u8>,
    }

    impl Acted {
        fn saying(frames: &[(u32, Value)]) -> Self {
            let mut says = Vec::new();
            for (op, body) in frames {
                write_frame(&mut says, *op, &body.to_string()).unwrap();
            }
            Self { says: io::Cursor::new(says), told: Vec::new() }
        }

        /// The frames it was told, in order.
        fn heard(&self) -> Vec<(u32, Value)> {
            let mut told = io::Cursor::new(self.told.clone());
            std::iter::from_fn(|| read_frame(&mut told).ok()).collect()
        }
    }

    impl Read for Acted {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.says.read(buf)
        }
    }

    impl Write for Acted {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.told.write(buf)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn ready() -> (u32, Value) {
        (OP_FRAME, json!({ "cmd": "DISPATCH", "evt": "READY", "data": { "v": 1 } }))
    }

    #[test]
    fn a_frame_is_an_operation_a_length_and_text() {
        let mut bytes = Vec::new();
        write_frame(&mut bytes, OP_HANDSHAKE, r#"{"v":1,"client_id":"123456789012345678"}"#).unwrap();
        // Discord's own example of the greeting: 00 00 00 00, 28 00 00 00, then the text.
        assert_eq!(&bytes[..8], &[0, 0, 0, 0, 40, 0, 0, 0]);
        assert_eq!(read_frame(&mut io::Cursor::new(bytes)).unwrap(), (OP_HANDSHAKE, json!({ "v": 1, "client_id": "123456789012345678" })));
        let mut endless = Vec::from(OP_FRAME.to_le_bytes());
        endless.extend_from_slice(&u32::MAX.to_le_bytes());
        assert!(read_frame(&mut io::Cursor::new(endless)).is_err());
    }

    #[test]
    fn discord_is_greeted_and_told_the_activity() {
        let discord = Acted::saying(&[
            ready(),
            // Discord may have other things to say before it answers.
            (OP_PING, json!({ "n": 7 })),
            (OP_FRAME, json!({ "cmd": "DISPATCH", "evt": "SOMETHING_ELSE" })),
            (OP_FRAME, json!({ "cmd": "SET_ACTIVITY", "data": {}, "evt": null, "nonce": "raven-suite-42-1" })),
            (OP_FRAME, json!({ "cmd": "SET_ACTIVITY", "data": {}, "evt": null, "nonce": "raven-suite-42-2" })),
        ]);
        let mut client = Client::greet(discord, "123").unwrap();
        let shown = json!({ "details": "Harbor Lights" });
        // The answer is the activity as Discord took it.
        assert_eq!(client.set_activity(42, Some(&shown)).unwrap(), json!({}));
        client.set_activity(42, None).unwrap();
        let heard = client.stream.heard();
        assert_eq!(heard[0], (OP_HANDSHAKE, json!({ "v": 1, "client_id": "123" })));
        assert_eq!(heard[1].1["cmd"], "SET_ACTIVITY");
        assert_eq!(heard[1].1["args"], json!({ "pid": 42, "activity": shown }));
        assert_eq!(heard[2], (OP_PONG, json!({ "n": 7 })));
        // Taking it away is the same command with no activity.
        assert_eq!(heard[3].1["args"], json!({ "pid": 42, "activity": null }));
    }

    #[test]
    fn a_refusal_keeps_the_connection_and_a_close_ends_it() {
        let discord = Acted::saying(&[
            ready(),
            (OP_FRAME, json!({ "cmd": "SET_ACTIVITY", "evt": "ERROR", "data": { "code": 4000, "message": "bad details" }, "nonce": "raven-suite-1-1" })),
            (OP_CLOSE, json!({ "code": 1000, "message": "bye" })),
        ]);
        let mut client = Client::greet(discord, "123").unwrap();
        assert!(matches!(client.set_activity(1, Some(&json!({}))), Err(Refusal::Refused(why)) if why == "bad details"));
        assert!(matches!(client.set_activity(1, Some(&json!({}))), Err(Refusal::Gone(_))));
        // A Discord that is gone mid-answer is gone, too.
        let mut silent = Client::greet(Acted::saying(&[ready()]), "123").unwrap();
        assert!(matches!(silent.set_activity(1, None), Err(Refusal::Gone(_))));
    }

    /// By hand, with Discord running: `cargo test discord_answers -- --ignored`. It only greets
    /// Discord as Raven Suite; nothing is shown on the profile.
    #[test]
    #[ignore = "needs Discord running on this PC"]
    fn discord_answers() {
        assert!(connect().is_some(), "Discord did not welcome Raven Suite");
    }

    /// By hand, with Discord running: `cargo test discord_shows -- --ignored --nocapture`.
    /// For fifteen seconds the profile signed in to Discord says "Playing on the PSP", first
    /// with Raven Suite as what is played, then with the line itself, the way a game's name is
    /// shown. It prints the activity as Discord took it, and takes it away again.
    #[test]
    #[ignore = "shows on the Discord profile signed in on this PC"]
    fn discord_shows_what_it_is_told() {
        let mut discord = connect().expect("Discord did not welcome Raven Suite");
        let pid = std::process::id();
        let now = fsutil::now_unix();
        let base = activity(&Inputs { enabled: true, app_open: true, found: None, chosen: None, playing_since: now }).unwrap();
        let taken = discord.set_activity(pid, Some(&activity_json(&base, false))).expect("the activity was refused");
        println!("as Raven Suite: {taken}");
        assert_eq!(taken["details"], "Playing on the PSP");
        assert_eq!(taken["state"], "with Raven Suite");
        std::thread::sleep(Duration::from_secs(8));
        let named = Activity { game: true, ..base };
        let taken = discord.set_activity(pid, Some(&activity_json(&named, false))).expect("the activity was refused");
        println!("as a game's name: {taken}");
        std::thread::sleep(Duration::from_secs(7));
        discord.set_activity(pid, None).expect("the activity could not be taken away");
    }

    #[test]
    fn a_discord_that_does_not_welcome_is_not_a_connection() {
        let closed = Acted::saying(&[(OP_CLOSE, json!({ "code": 4000, "message": "Invalid Client ID" }))]);
        assert!(Client::greet(closed, "nope").is_err());
        assert!(Client::greet(Acted::saying(&[]), "123").is_err());
    }
}
