use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::Reason;

/// The protocol version kilna speaks. A plugin declaring anything else is
/// listed but refused, with the mismatch shown — silently ignoring it would
/// look like the plugin was not installed.
///
/// Still 1 after v0.101 added a command's time allowance, the `cuts` target,
/// the files a reply names and progress lines on stderr, and after v0.108 added
/// the `score` target, settings and words by language: every one of them is
/// optional on both sides, so a plugin written for the first protocol runs
/// unchanged and a new one runs on a kilna that ignores what it adds.
pub const PROTOCOL_VERSION: u32 = 1;

/// What a plugin says about itself when run with `--manifest`.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
pub struct Manifest {
    pub protocol_version: u32,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: Option<String>,
    /// The description in other languages, by language code.
    #[serde(default)]
    pub descriptions: BTreeMap<String, String>,
    /// Where the plugin is developed (v1.12): a repository on GitHub, whose
    /// releases say when a newer version of it is out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub repository: Option<String>,
    /// Actions the plugin offers. Each becomes a button where its point of
    /// extension is drawn.
    ///
    /// One whose target this kilna does not have is left out, and the rest
    /// still run (v1.40): until then a plugin that learnt a new place was no
    /// plugin at all to a kilna one version older.
    #[serde(default, deserialize_with = "known_commands")]
    pub commands: Vec<Command>,
    /// What the person can set for it (v0.108). The window draws them, keeps
    /// what was set, and hands every run the values (ADR 0075).
    #[serde(default)]
    pub settings: Vec<Setting>,
    /// The cloud the plugin keeps a space's files in (v0.193, ADR 0113). A
    /// plugin that names one answers the storage commands - `put`, `get`,
    /// `list`, `stat`, `remove`, `cancel`, and what it offers besides - and
    /// is offered in Settings - Files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub storage: Option<Storage>,
    /// The platform the plugin puts releases out on (v0.224, ADR 0124). A
    /// plugin that names one answers `publish`, and what it offers besides,
    /// such as `sign_in` and `check`; a door of the profile may name it as
    /// the plugin it goes out through.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub publish: Option<Publish>,
    /// The service the plugin works at under the person's own account
    /// (v0.240): a generator's, say. A plugin that names one answers
    /// `sign_in` and `check`; one that publishes says both of them under
    /// `publish` instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub account: Option<Account>,
}

/// What a plugin says of the service it is signed in to.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(rename = "PluginService")]
pub struct Account {
    /// The service, as the window names it: `Suno`.
    pub service: String,
}

/// What a publishing plugin says of the platform it puts releases out on.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(rename = "PublishService")]
pub struct Publish {
    /// The platform, as the window names it: `YouTube`.
    pub service: String,
    /// The commands it answers beyond `publish`: `sign_in` - a person signs
    /// in to the platform for this space - and `check` - which account the
    /// space is signed in as, and whether the platform answers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub offers: Vec<String>,
}

impl Publish {
    /// Whether it answers `command` beyond `publish`.
    pub fn offers(&self, command: &str) -> bool {
        self.offers.iter().any(|offered| offered == command)
    }
}

/// What a storage plugin says of the cloud it keeps files in.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(rename = "StorageService")]
pub struct Storage {
    /// The service, as the window names it: `MEGA`.
    pub service: String,
    /// The storage commands it answers beyond the six every storage plugin
    /// answers (v0.221): `picture`. kilna asks only for what is named here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub offers: Vec<String>,
}

impl Storage {
    /// Whether it answers `command` beyond the six.
    pub fn offers(&self, command: &str) -> bool {
        self.offers.iter().any(|offered| offered == command)
    }
}

impl Manifest {
    /// What is wrong with a manifest that parsed: the mistakes the shape alone
    /// cannot hold. Said once, in the plugin's place on the settings screen,
    /// rather than as a form that cannot be filled in.
    pub fn fault(&self) -> Option<Reason> {
        let mut commands = BTreeSet::new();
        if let Some(command) = self
            .commands
            .iter()
            .find(|command| !commands.insert(command.key.as_str()))
        {
            return Some(
                Reason::of("plugins.why.commandTwice").param("command", command.key.as_str()),
            );
        }
        for command in &self.commands {
            let Some(Place::File { extensions }) = &command.place else {
                continue;
            };
            if let Some(ending) = extensions.iter().find(|ending| !is_ending(ending)) {
                return Some(
                    Reason::of("plugins.why.badPlace")
                        .param("command", command.key.as_str())
                        .param("ending", ending.as_str()),
                );
            }
        }
        let mut settings = BTreeSet::new();
        for setting in &self.settings {
            if !settings.insert(setting.key.as_str()) {
                return Some(
                    Reason::of("plugins.why.settingTwice").param("setting", setting.key.as_str()),
                );
            }
            if let Control::Choice { options } = &setting.control
                && options.is_empty()
            {
                return Some(
                    Reason::of("plugins.why.emptyChoice").param("setting", setting.key.as_str()),
                );
            }
            if let Control::File { extensions } = &setting.control
                && let Some(ending) = extensions.iter().find(|ending| !is_ending(ending))
            {
                return Some(
                    Reason::of("plugins.why.badEnding")
                        .param("setting", setting.key.as_str())
                        .param("ending", ending.as_str()),
                );
            }
            if let Some(default) = &setting.default
                && !setting.accepts(default)
            {
                return Some(
                    Reason::of("plugins.why.badDefault").param("setting", setting.key.as_str()),
                );
            }
        }
        None
    }

    /// What a run is told: for each setting declared, what was set in the
    /// window while it is still a value the setting takes, or else the plugin's
    /// own default. A setting with neither is left out.
    pub fn values(&self, kept: &Map<String, Value>) -> Map<String, Value> {
        self.settings
            .iter()
            .filter_map(|setting| {
                kept.get(&setting.key)
                    .filter(|value| setting.accepts(value))
                    .or(setting.default.as_ref())
                    .map(|value| (setting.key.clone(), value.clone()))
            })
            .collect()
    }

    /// What was set in the window that still means something: a key the plugin
    /// no longer declares, or a value it no longer takes, is kept but not read.
    pub fn standing(&self, kept: &Map<String, Value>) -> Map<String, Value> {
        self.settings
            .iter()
            .filter_map(|setting| {
                kept.get(&setting.key)
                    .filter(|value| setting.accepts(value))
                    .map(|value| (setting.key.clone(), value.clone()))
            })
            .collect()
    }
}

/// One thing the person can set for a plugin.
///
/// Settings are kept in the workspace, so they go into every backup and
/// export - except one marked `secret` (v0.155), which is kept in a file of
/// this machine beside the plugins and shown in the window only as set.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
pub struct Setting {
    pub key: String,
    pub label: String,
    /// The label in other languages, by language code.
    #[serde(default)]
    pub labels: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
    /// The description in other languages, by language code.
    #[serde(default)]
    pub descriptions: BTreeMap<String, String>,
    /// What the plugin does when nothing is set. The form shows it, so what is
    /// on the screen is what a run does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub default: Option<Value>,
    #[serde(flatten)]
    pub control: Control,
    /// A key, a token, a password (v0.155, FR-21 21.1): kept in a file of this
    /// machine beside the plugins, never in the space's database nor in what
    /// the space exports, and shown in the window only as set or not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub secret: bool,
}

impl Setting {
    /// Whether `value` is one this setting can hold.
    pub fn accepts(&self, value: &Value) -> bool {
        match &self.control {
            Control::Text => value.is_string(),
            Control::Boolean => value.is_boolean(),
            Control::Number { min, max, step } => value.as_f64().is_some_and(|number| {
                number.is_finite()
                    && min.is_none_or(|min| number >= min)
                    && max.is_none_or(|max| number <= max)
                    && step.is_none_or(|step| on_step(number, min.unwrap_or(0.0), step))
            }),
            Control::Choice { options } => value
                .as_str()
                .is_some_and(|chosen| options.iter().any(|option| option.value == chosen)),
            // A path as the person chose it or wrote it: whether it is there,
            // and of the ending asked for, is the plugin's to say - a path
            // refused here would be a setting that silently stops being read.
            Control::File { .. } | Control::Folder => value.is_string(),
        }
    }
}

/// Whether `ending` is one a file's name can end in, without its dot:
/// `json`, `tar.gz` - nothing empty, no step, no wildcard.
fn is_ending(ending: &str) -> bool {
    !ending.is_empty()
        && !ending.starts_with('.')
        && !ending.ends_with('.')
        && !ending
            .chars()
            .any(|c| matches!(c, '/' | '\\' | '*' | '?' | ':' | ';' | ' ') || c.is_control())
}

/// Whether `number` is a whole count of `step`s from `base`: 18.5 is no value
/// of a setting that goes by ones (wish 6815). A step of nothing or less says
/// nothing about the value.
fn on_step(number: f64, base: f64, step: f64) -> bool {
    if !(step.is_finite() && step > 0.0) {
        return true;
    }
    let steps = (number - base) / step;
    (steps - steps.round()).abs() < 1e-9 * steps.abs().max(1.0)
}

/// How a setting is answered. An unknown type is a manifest that cannot be
/// read, and the plugin is listed with the reason.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Control {
    /// A line of text.
    Text,
    /// A number, within bounds when it has any.
    Number {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        min: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        max: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        step: Option<f64>,
    },
    /// Yes or no.
    Boolean,
    /// One of a list.
    Choice { options: Vec<SettingOption> },
    /// A file on this machine (v0.257, wish 10365): its whole path, chosen
    /// in the system's dialog or written by hand. `extensions` are the
    /// endings the dialog offers, without the dot - `["json"]`; none offers
    /// every file.
    File {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<String>>", optional)]
        extensions: Vec<String>,
    },
    /// A folder on this machine (v0.257): its whole path, chosen in the
    /// system's dialog or written by hand.
    Folder,
}

/// One answer a `choice` setting offers.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
pub struct SettingOption {
    pub value: String,
    pub label: String,
    /// The label in other languages, by language code.
    #[serde(default)]
    pub labels: BTreeMap<String, String>,
}

/// One action a plugin can perform.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
pub struct Command {
    pub key: String,
    pub label: String,
    /// The label in other languages, by language code: `{"ru": "..."}`. The
    /// window takes its own language's and falls back to `label`.
    #[serde(default)]
    pub labels: BTreeMap<String, String>,
    #[serde(default)]
    pub description: Option<String>,
    /// The description in other languages, by language code.
    #[serde(default)]
    pub descriptions: BTreeMap<String, String>,
    /// Where in kilna this command belongs.
    pub target: Target,
    /// How many seconds the command may run before kilna stops it. Absent is
    /// [`DEFAULT_TIMEOUT_SECONDS`] - enough for a lookup or a rename; a
    /// command that renders a video says what it needs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub timeout: Option<u64>,
    /// The command is meant for many works at once (v0.148, FR-21 21.3): a
    /// render by a preset, with no editor opened. Said in Settings; the run
    /// over a selection of works comes with the Catalogue's batch menu.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub batch: bool,
    /// The file or the folder an `import` command reads, or an `export` one
    /// writes (v1.40, ADR 0217): the person chooses it before the run. None
    /// for a command that reads its service, and for every other target.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub place: Option<Place>,
    /// What of a work a `check` command looks at (v1.40, ADR 0218): it is run
    /// when that changes, and not otherwise. Left out, the finished file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reads: Option<Vec<Reads>>,
}

/// A part of a work a checking command looks at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
#[ts(rename = "CheckReads")]
pub enum Reads {
    /// The finished file.
    File,
    /// The cover chosen.
    Cover,
    /// The newest text of each role.
    Text,
    /// What it goes out under: the release's place, link and words.
    Release,
}

impl Reads {
    pub fn word(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Cover => "cover",
            Self::Text => "text",
            Self::Release => "release",
        }
    }
}

/// What on this machine an importing or exporting command is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(rename = "PluginPlace")]
pub enum Place {
    /// One file. `extensions` are the endings the system's dialog offers,
    /// without the dot; none offers every file.
    File {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<String>>", optional)]
        extensions: Vec<String>,
    },
    Folder,
}

/// The commands of a manifest whose target this kilna has.
fn known_commands<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Vec<Command>, D::Error> {
    Vec::<Value>::deserialize(deserializer)?
        .into_iter()
        .filter(|command| {
            // A target that is no word at all is a mistake, not a new place.
            command
                .get("target")
                .and_then(Value::as_str)
                .is_none_or(|target| Target::deserialize(Value::from(target)).is_ok())
        })
        .map(|command| Command::deserialize(command).map_err(serde::de::Error::custom))
        .collect()
}

/// What a command may take when its manifest names no allowance: two minutes,
/// generous for a word count, a lookup, a rename.
pub const DEFAULT_TIMEOUT_SECONDS: u64 = 120;

/// The longest allowance a manifest may claim: an hour. A plugin is someone
/// else's program, and one that says it needs a day has made a typo or means
/// to be left alone; it can still be stopped by hand before then.
pub const LONGEST_TIMEOUT_SECONDS: u64 = 3600;

impl Command {
    /// How long this command may run.
    pub fn allowance(&self) -> std::time::Duration {
        let seconds = self
            .timeout
            .filter(|seconds| *seconds > 0)
            .unwrap_or(DEFAULT_TIMEOUT_SECONDS)
            .min(LONGEST_TIMEOUT_SECONDS);
        std::time::Duration::from_secs(seconds)
    }
}

/// The points a plugin may extend.
///
/// Deliberately few: every target is a place the core promises to keep calling,
/// so each one added is a commitment. More can be added; none can be quietly
/// removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    /// Offered on a release. Returns metadata merged into `release.meta`.
    Release,
    /// Offered on a work. Returns metadata merged into `work.meta`.
    Work,
    /// Offered on a work's Cuts tab, beside the stretches it is spliced from
    /// (v0.101): a cutter. Handed what a work is handed - the shot list, the
    /// folders, the finished files - and may name the files it made.
    Cuts,
    /// Offered on a work's Score tab (v0.108): a judge. Handed what a work is
    /// handed and the axes to judge along; what it returns as `score` is a
    /// proposal, which the person keeps or does not.
    Score,
    /// Offered on a work's Cover tab (v0.158, FR-21 21.1 p.3): a picture
    /// generator, `kilna-plugin-image-*`. Handed what a work is handed and
    /// `picture` - the prompt, the negative, the lettering and the
    /// `aspect_ratio` the cover is written for; every picture it returns, its
    /// candidates' too, is set beside the cover to choose from.
    Cover,
    /// Offered on a trial of an experiment's board (v0.231, ADR 0130): a
    /// generator that makes what the trial is heard by - its text sent to
    /// Suno. Handed the experiment as a work is handed, the `trial` itself
    /// and the `source` it reworks; the takes it offers wait on the trial,
    /// each with the link it is heard at.
    Trial,
    /// Offered in Settings - Data (v1.40, ADR 0217): reads a file, a folder
    /// or its service, and says what it `found`. It writes nothing: kilna
    /// shows whose each row is, and brings in what the person ticks.
    Import,
    /// Offered in Settings - Data (v1.40, ADR 0217): handed the works of the
    /// space, writes them where the person said.
    Export,
    /// Run on a work before it goes out (v1.40, ADR 0218): handed what a
    /// work's command is handed, and its `release`; answers with `checks`,
    /// lines that stand on the checklist of the release.
    Check,
}

impl Target {
    /// Whether the command acts on a work, whichever tab offers it.
    pub fn is_work(self) -> bool {
        matches!(self, Self::Work | Self::Cuts | Self::Score | Self::Cover)
    }
}

/// A plugin found on this machine, whether or not it can be used.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct Plugin {
    /// Executable name, e.g. `kilna-plugin-youtube`.
    pub executable: String,
    pub path: String,
    /// `None` when the manifest could not be read; `reason` says why.
    pub manifest: Option<Manifest>,
    pub usable: bool,
    /// Why it cannot run, as a key the window says in its own language
    /// (v0.112): until then the sentence was built here, in English.
    pub reason: Option<Reason>,
    /// Whether the person left it on: one turned off offers nothing and cannot
    /// be run, and stays listed so it can be turned back on.
    pub enabled: bool,
    /// What was set for it in the window that still means something. A setting
    /// not named here reads the manifest's default.
    pub settings: Map<String, Value>,
}

/// Name a plugin executable must have to be discovered.
pub const PREFIX: &str = "kilna-plugin-";

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_publishing_plugin_names_its_platform_and_what_it_offers() {
        let raw = r#"{"protocol_version":1,"name":"demo","version":"0.1.0",
            "publish":{"service":"Demo","offers":["sign_in"]}}"#;
        let manifest: Manifest = serde_json::from_str(raw).unwrap();
        let publish = manifest.publish.expect("it publishes");

        assert_eq!(publish.service, "Demo");
        assert!(publish.offers("sign_in"));
        assert!(!publish.offers("check"));
        let plain: Manifest =
            serde_json::from_str(r#"{"protocol_version":1,"name":"demo","version":"0.1.0"}"#)
                .unwrap();
        assert!(plain.publish.is_none());
    }

    /// A target of a later kilna is no reason to lose the plugin whole; a
    /// command that names none is still a mistake.
    #[test]
    fn a_command_of_a_place_unknown_here_is_left_out_alone() {
        let raw = r#"{"protocol_version":1,"name":"demo","version":"0.1.0","commands":[
            {"key":"bring","label":"Bring","target":"import","place":{"type":"file","extensions":["csv"]}},
            {"key":"later","label":"Later","target":"hologram"}]}"#;
        let manifest: Manifest = serde_json::from_str(raw).unwrap();
        assert_eq!(manifest.commands.len(), 1);
        assert_eq!(manifest.commands[0].target, Target::Import);
        assert_eq!(
            manifest.commands[0].place,
            Some(Place::File {
                extensions: vec!["csv".into()]
            })
        );
        assert!(manifest.fault().is_none());

        let nameless = r#"{"protocol_version":1,"name":"demo","version":"0.1.0",
            "commands":[{"key":"bring","label":"Bring"}]}"#;
        assert!(serde_json::from_str::<Manifest>(nameless).is_err());
        let dotted = raw.replace("csv", ".csv");
        let manifest: Manifest = serde_json::from_str(&dotted).unwrap();
        assert_eq!(manifest.fault().unwrap().key, "plugins.why.badPlace");
    }

    #[test]
    fn a_plugin_names_the_service_it_is_signed_in_to() {
        let raw = r#"{"protocol_version":1,"name":"demo","version":"0.1.0",
            "account":{"service":"Demo"}}"#;
        let manifest: Manifest = serde_json::from_str(raw).unwrap();
        assert_eq!(manifest.account.expect("it has an account").service, "Demo");
        assert!(manifest.publish.is_none(), "and puts nothing out");
    }

    #[test]
    fn a_manifest_parses_with_only_its_required_fields() {
        let raw = r#"{"protocol_version":1,"name":"demo","version":"0.1.0"}"#;

        let manifest: Manifest = serde_json::from_str(raw).unwrap();

        assert_eq!(manifest.protocol_version, 1);
        assert!(manifest.commands.is_empty());
    }

    /// A storage plugin is asked beyond the six commands only what it
    /// offers: one written before v0.221 offers nothing more.
    #[test]
    fn a_storage_plugin_names_what_it_offers_beyond_the_six() {
        let offering: Manifest = serde_json::from_str(
            r#"{"protocol_version":1,"name":"MEGA","version":"0.3.0",
                "storage":{"service":"MEGA","offers":["picture"]}}"#,
        )
        .unwrap();
        let older: Manifest = serde_json::from_str(
            r#"{"protocol_version":1,"name":"MEGA","version":"0.2.0",
                "storage":{"service":"MEGA"}}"#,
        )
        .unwrap();

        assert!(offering.storage.as_ref().unwrap().offers("picture"));
        assert!(!offering.storage.as_ref().unwrap().offers("move"));
        assert!(!older.storage.as_ref().unwrap().offers("picture"));
    }

    #[test]
    fn commands_carry_their_target() {
        let raw = r#"{
            "protocol_version": 1, "name": "demo", "version": "0.1.0",
            "commands": [{"key": "fetch", "label": "Fetch stats", "target": "release"}]
        }"#;

        let manifest: Manifest = serde_json::from_str(raw).unwrap();

        assert_eq!(manifest.commands[0].target, Target::Release);
    }

    /// A cutter names the Cuts tab and the time it needs; a command that
    /// names none has the default, and one that claims a day has an hour.
    #[test]
    fn a_command_carries_its_allowance() {
        let raw = r#"{
            "protocol_version": 1, "name": "cut", "version": "0.1.0",
            "commands": [
                {"key": "cut", "label": "Cut", "target": "cuts", "timeout": 900},
                {"key": "count", "label": "Count", "target": "work"},
                {"key": "slow", "label": "Slow", "target": "work", "timeout": 86400}
            ]
        }"#;

        let manifest: Manifest = serde_json::from_str(raw).unwrap();

        assert_eq!(manifest.commands[0].target, Target::Cuts);
        assert_eq!(manifest.commands[0].allowance().as_secs(), 900);
        assert_eq!(
            manifest.commands[1].allowance().as_secs(),
            DEFAULT_TIMEOUT_SECONDS
        );
        assert_eq!(
            manifest.commands[2].allowance().as_secs(),
            LONGEST_TIMEOUT_SECONDS
        );
    }

    /// Every kind of setting, each in the fewest words it can be written in.
    fn a_manifest_with_settings() -> Manifest {
        serde_json::from_str(
            r#"{
                "protocol_version": 1, "name": "cut", "version": "0.3.0",
                "settings": [
                    {"key": "channel", "label": "Channel", "type": "text", "default": "Tide",
                     "labels": {"ru": "Канал"}},
                    {"key": "crf", "label": "Quality", "type": "number", "min": 0, "max": 51, "default": 20},
                    {"key": "frames", "label": "Frames", "type": "number", "min": 1, "step": 1},
                    {"key": "gain", "label": "Gain", "type": "number", "min": -3, "step": 0.5},
                    {"key": "hand", "label": "Hand", "type": "boolean", "default": true},
                    {"key": "preset", "label": "Preset", "type": "choice",
                     "options": [{"value": "fast", "label": "Fast"}, {"value": "slow", "label": "Slow"}]},
                    {"key": "client", "label": "Client", "type": "file", "extensions": ["json"]},
                    {"key": "any", "label": "Any file", "type": "file"},
                    {"key": "tools", "label": "Tools", "type": "folder", "default": ""}
                ]
            }"#,
        )
        .unwrap()
    }

    /// A value is held to its setting: the wrong type, a number past its bound
    /// and an answer not on the list are not values it can hold.
    #[test]
    fn a_setting_takes_only_what_it_says_it_takes() {
        let manifest = a_manifest_with_settings();
        let setting = |key: &str| manifest.settings.iter().find(|s| s.key == key).unwrap();

        assert!(setting("channel").accepts(&json!("Sea")));
        assert!(!setting("channel").accepts(&json!(3)));
        assert!(setting("crf").accepts(&json!(0)));
        assert!(setting("crf").accepts(&json!(51)));
        assert!(!setting("crf").accepts(&json!(52)));
        assert!(!setting("crf").accepts(&json!(-1)));
        assert!(!setting("crf").accepts(&json!("20")));
        assert!(setting("crf").accepts(&json!(18.5)), "no step: any number");
        assert!(setting("frames").accepts(&json!(18)));
        assert!(!setting("frames").accepts(&json!(18.5)), "off its step");
        assert!(setting("gain").accepts(&json!(-1.5)));
        assert!(setting("gain").accepts(&json!(2)));
        assert!(!setting("gain").accepts(&json!(0.25)));
        assert!(setting("hand").accepts(&json!(false)));
        assert!(!setting("hand").accepts(&json!("yes")));
        assert!(setting("preset").accepts(&json!("slow")));
        assert!(!setting("preset").accepts(&json!("medium")));
        assert!(setting("client").accepts(&json!("C:\\keys\\client.json")));
        assert!(
            setting("client").accepts(&json!("C:\\keys\\client.txt")),
            "the ending is the dialog's offer, not a rule: the plugin says what it reads"
        );
        assert!(!setting("client").accepts(&json!(true)));
        assert!(setting("tools").accepts(&json!("")));
        assert!(!setting("tools").accepts(&json!(["C:\\tools"])));
    }

    /// A file and a folder say themselves as they were written, and the
    /// endings a file offers go with it to the window (v0.257).
    #[test]
    fn a_file_names_its_endings_and_a_folder_nothing_more() {
        let manifest = a_manifest_with_settings();
        let said = serde_json::to_value(&manifest.settings).unwrap();
        let of = |key: &str| {
            said.as_array()
                .unwrap()
                .iter()
                .find(|setting| setting["key"] == key)
                .unwrap()
                .clone()
        };

        assert_eq!(of("client")["type"], "file");
        assert_eq!(of("client")["extensions"], json!(["json"]));
        assert_eq!(of("any")["type"], "file");
        assert!(of("any").get("extensions").is_none(), "none: every file");
        assert_eq!(of("tools")["type"], "folder");
    }

    /// A run reads what was set, or the plugin's default; a key no longer
    /// declared and a value no longer taken are not handed over.
    #[test]
    fn a_run_is_told_what_was_set_and_the_defaults_of_the_rest() {
        let manifest = a_manifest_with_settings();
        let kept: Map<String, Value> = serde_json::from_value(json!({
            "channel": "Sea",
            "crf": 99,
            "gone": "a setting of an older version",
        }))
        .unwrap();

        let values = manifest.values(&kept);

        assert_eq!(values.get("channel"), Some(&json!("Sea")), "what was set");
        assert_eq!(
            values.get("crf"),
            Some(&json!(20)),
            "out of bounds now: the default"
        );
        assert_eq!(values.get("hand"), Some(&json!(true)), "the default");
        assert_eq!(values.get("preset"), None, "no value and no default");
        assert_eq!(values.get("gone"), None, "no longer declared");

        let standing = manifest.standing(&kept);
        assert_eq!(standing.len(), 1, "{standing:?}");
        assert_eq!(standing.get("channel"), Some(&json!("Sea")));
    }

    /// The mistakes only the author can make are said in words.
    #[test]
    fn a_manifest_at_odds_with_itself_says_where() {
        assert_eq!(a_manifest_with_settings().fault(), None);

        let fault = |raw: &str| {
            serde_json::from_str::<Manifest>(raw)
                .unwrap()
                .fault()
                .expect("a fault to name")
                .english()
        };
        assert!(
            fault(
                r#"{"protocol_version":1,"name":"x","version":"1","commands":[
                {"key":"a","label":"A","target":"work"},
                {"key":"a","label":"B","target":"work"}]}"#
            )
            .contains("“a” twice")
        );
        assert!(
            fault(
                r#"{"protocol_version":1,"name":"x","version":"1","settings":[
                {"key":"a","label":"A","type":"text"},
                {"key":"a","label":"B","type":"boolean"}]}"#
            )
            .contains("“a” twice")
        );
        assert!(
            fault(
                r#"{"protocol_version":1,"name":"x","version":"1","settings":[
                {"key":"a","label":"A","type":"choice","options":[]}]}"#
            )
            .contains("nothing to choose")
        );
        assert!(
            fault(
                r#"{"protocol_version":1,"name":"x","version":"1","settings":[
                {"key":"a","label":"A","type":"number","max":5,"default":9}]}"#
            )
            .contains("default")
        );
        for ending in ["", ".json", "*.json", "a/b", "json "] {
            let raw = format!(
                r#"{{"protocol_version":1,"name":"x","version":"1","settings":[
                {{"key":"a","label":"A","type":"file","extensions":["png",{}]}}]}}"#,
                serde_json::to_string(ending).unwrap()
            );
            assert!(
                fault(&raw).contains("ending"),
                "{ending:?} is no ending a file's name can have"
            );
        }
        assert_eq!(
            serde_json::from_str::<Manifest>(
                r#"{"protocol_version":1,"name":"x","version":"1","settings":[
                {"key":"a","label":"A","type":"file","extensions":["json","tar.gz"]}]}"#
            )
            .unwrap()
            .fault(),
            None
        );
    }

    #[test]
    fn a_setting_of_an_unknown_type_is_refused_rather_than_guessed() {
        let raw = r#"{
            "protocol_version": 1, "name": "demo", "version": "0.1.0",
            "settings": [{"key": "x", "label": "X", "type": "colour"}]
        }"#;

        assert!(serde_json::from_str::<Manifest>(raw).is_err());
    }

    /// A command for many works at once says so, and one that does not is
    /// one for a single work (v0.148).
    #[test]
    fn a_command_can_say_it_is_for_many_works_at_once() {
        let raw = r#"{
            "protocol_version": 1, "name": "simple-video", "version": "0.1.0",
            "commands": [
                {"key": "render", "label": "Render", "target": "work"},
                {"key": "render_headless", "label": "Render by the preset", "target": "work", "batch": true}
            ]
        }"#;

        let manifest: Manifest = serde_json::from_str(raw).unwrap();

        assert!(!manifest.commands[0].batch);
        assert!(manifest.commands[1].batch);
        let said = serde_json::to_value(&manifest.commands[0]).unwrap();
        assert!(
            said.get("batch").is_none(),
            "a single work's command says nothing of it"
        );
    }

    /// A judge names the Score tab, and acts on a work like any other command.
    #[test]
    fn a_command_can_stand_on_the_score_tab() {
        let raw = r#"{
            "protocol_version": 1, "name": "judge", "version": "0.1.0",
            "commands": [{"key": "judge", "label": "Judge", "target": "score",
                          "labels": {"ru": "Оценить"}}]
        }"#;

        let manifest: Manifest = serde_json::from_str(raw).unwrap();

        assert_eq!(manifest.commands[0].target, Target::Score);
        assert!(manifest.commands[0].target.is_work());
        assert_eq!(manifest.commands[0].labels["ru"], "Оценить");
    }
}
