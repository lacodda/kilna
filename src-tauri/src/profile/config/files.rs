//! How a space keeps its works' files (v0.191): how the Files tab looks to
//! someone who has not arranged it, which names it never lists, how a file
//! from elsewhere comes in and where in a work's folder it lands, what it is
//! called there, and what is done with one the space already has.
//!
//! On the profile, as the shorts' style is: it is the space's way of
//! working, saved, logged and taken back as one document. Where the media
//! folder itself is stays a record of the machine (`media_root`).

use serde::{Deserialize, Serialize};

/// The template a file is named by when the space has not chosen its own:
/// the work, what the file is to it, and a number - `Kaleidoscope - still
/// 03.jpg` (the owner's choice, 14.12.2026).
pub const DEFAULT_TEMPLATE: &str = "{title} - {role} {n}";

/// How a space keeps its works' files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(default)]
pub struct FilesConfig {
    /// How the Files tab looks until a person arranges it on their machine.
    pub view: FilesView,
    /// Names no list shows and no reading for duplicates reads: `*` stands
    /// for any run of letters, `?` for one, letters compared without their
    /// case.
    pub hidden: Vec<String>,
    /// Whether a file from outside the media folder is copied in or moved.
    pub bring: Bringing,
    pub subfolders: Subfolders,
    pub naming: Naming,
    pub duplicates: DuplicatesRule,
    /// Where in a cloud the space keeps its files (v0.193, ADR 0113).
    pub cloud: CloudConfig,
    /// How the space keeps its pictures (v0.260, ADR 0155).
    pub pictures: PicturesConfig,
}

/// How a space keeps its pictures (v0.260, ADR 0155).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(default)]
pub struct PicturesConfig {
    /// Whether the pictures of a work out a while are written again as
    /// WebP, their originals held in kilna's trash. Off until a person has
    /// read what it would free and turned it on.
    pub webp: bool,
}

impl Default for FilesConfig {
    fn default() -> Self {
        Self {
            view: FilesView::default(),
            hidden: default_hidden(),
            bring: Bringing::default(),
            subfolders: Subfolders::default(),
            naming: Naming::default(),
            duplicates: DuplicatesRule::default(),
            cloud: CloudConfig::default(),
            pictures: PicturesConfig::default(),
        }
    }
}

/// Where in a cloud a space keeps its files (v0.193, ADR 0113): the plugin
/// that keeps them, the space's folder there, and what happens to a file on
/// the disk once it is safely up and its place is freed.
///
/// A file under the media folder goes to the same steps under the cloud
/// folder, so the cloud reads like the disk without kilna. Saved with the
/// profile: a second machine finds the same place.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(default, rename_all = "camelCase")]
pub struct CloudConfig {
    /// The storage plugin, by its executable name: `kilna-plugin-mega`.
    /// None keeps the space off any cloud.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub plugin: Option<String>,
    /// The space's folder in the cloud, from the top: `/Channels/Dusk`.
    pub folder: String,
    pub freed: Freed,
    /// What goes to the cloud to free the disk, by the works it is of
    /// (v0.201): Settings - Files says what they would free now.
    pub rules: Vec<OffloadRule>,
    /// Whether the rules free what they name by themselves, while the
    /// window is open, rather than on a press.
    pub automatic: bool,
    /// Whether every file the cloud does not hold yet goes up by itself,
    /// while the window is open (v0.261, ADR 0156): nothing is freed by it.
    pub send_new: bool,
    /// The space's own copies in the cloud (v0.222, ADR 0123): how many
    /// stay on the disk, and how long the cloud keeps the rest.
    pub copies: CopiesConfig,
}

/// How a space with a cloud keeps its copies (v0.222, ADR 0123): the
/// newest few on the disk, the rest only in the cloud, for a while.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(default, rename_all = "camelCase")]
pub struct CopiesConfig {
    /// How many of the newest copies stay on the disk: one to three. The
    /// rest leave it once the cloud has shown them whole.
    pub on_disk: u8,
    /// How many days the cloud keeps a copy; 0 keeps every one. The newest
    /// few stay whatever their age.
    pub days: u32,
}

impl Default for CopiesConfig {
    fn default() -> Self {
        Self {
            on_disk: Self::ON_DISK,
            days: Self::DAYS,
        }
    }
}

impl CopiesConfig {
    /// Two on the disk: the one a day starts from, and the one before it,
    /// should that be the one wanted - one more than the fewest the person
    /// may ask for.
    pub const ON_DISK: u8 = 2;
    /// A month: about 1.3 GB of a large space's copies, squeezed.
    pub const DAYS: u32 = 30;

    /// How many stay on the disk, as asked, within one to three.
    pub fn kept_on_disk(self) -> usize {
        usize::from(self.on_disk.clamp(1, 3))
    }
}

/// Which files of which works go to the cloud and leave the disk (v0.201):
/// "released more than 30 days ago: raw, drawn, v*". A file is freed when
/// any rule names it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(default)]
#[ts(rename = "OffloadRule")]
pub struct OffloadRule {
    /// The work's statuses, by key. None names any status.
    pub statuses: Vec<String>,
    /// How many days have passed since the work last went out - itself, or
    /// anything made from it - or, never out, since it last changed.
    pub after_days: u32,
    /// The folders inside the work's folder whose files go, by name: `raw`,
    /// `v*` - `*` any run of letters, `?` one, as for hidden names. None
    /// names every file of the folder, the ones at its top too.
    pub folders: Vec<String>,
}

impl OffloadRule {
    /// Whether the rule names a work of `status` that went out, or last
    /// changed, `days` ago.
    pub fn names(&self, status: &str, days: i64) -> bool {
        (self.statuses.is_empty() || self.statuses.iter().any(|one| one == status))
            && days >= i64::from(self.after_days)
    }

    /// Whether the rule takes the file at `relative` inside its work's
    /// folder, `/` between the steps: by the folder it lies in at the top of
    /// the work's, or any file when the rule names no folder.
    pub fn takes(&self, relative: &str) -> bool {
        let masks: Vec<String> = self
            .folders
            .iter()
            .map(|mask| mask.trim().trim_end_matches(['/', '\\']).to_owned())
            .filter(|mask| !mask.is_empty())
            .collect();
        if masks.is_empty() {
            return true;
        }
        match relative.split_once('/') {
            Some((first, _)) => is_hidden(first, &masks),
            None => false,
        }
    }
}

impl CloudConfig {
    /// The plugin and the folder, when the space has both: a cloud to send
    /// to. A folder that is only `/` is none - a space's files are never
    /// strewn across the top of an account.
    pub fn place(&self) -> Option<(&str, String)> {
        let plugin = self
            .plugin
            .as_deref()
            .filter(|name| !name.trim().is_empty())?;
        let folder = crate::plugin::storage::remote_path(&self.folder);
        (folder != "/").then_some((plugin, folder))
    }
}

/// What happens to a file on the disk once it is safely in the cloud and its
/// place is freed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum Freed {
    /// Into the system's recycle bin: the place comes back when the bin is
    /// emptied, and a slip of the hand can still be undone there.
    #[default]
    RecycleBin,
    /// Deleted outright: the place comes back at once.
    Delete,
}

/// What no list shows unless the space says otherwise: what a generator of
/// timed words leaves beside a song, and a copy or a download not finished
/// yet. What the system keeps in a folder - `desktop.ini`, `Thumbs.db`, a
/// name starting with a dot - is never shown, and needs no mask.
pub fn default_hidden() -> Vec<String> {
    ["*.alignment.json", "*.part", "*.crdownload", "*.tmp"]
        .map(str::to_owned)
        .to_vec()
}

impl FilesConfig {
    /// Whether a file of this name is one no list shows.
    pub fn hides(&self, name: &str) -> bool {
        is_hidden(name, &self.hidden)
    }
}

/// Whether a name matches one of the masks: `*` any run of letters, `?`
/// one, letters compared without their case. A blank mask hides nothing.
pub fn is_hidden(name: &str, masks: &[String]) -> bool {
    masks
        .iter()
        .map(|mask| mask.trim())
        .filter(|mask| !mask.is_empty())
        .any(|mask| crate::folder::step_matches(mask, name))
}

/// The arrangement of the Files tab.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum FilesView {
    Large,
    #[default]
    Tiles,
    List,
    Table,
}

/// How a file from outside the media folder comes in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum Bringing {
    /// A copy comes in; the file stays where it was.
    #[default]
    Copy,
    /// The file itself comes in: what lies in Downloads is gone from there.
    Move,
}

/// The folder inside a work's folder a file lands in, by what it is to the
/// work. A step or several, `/` between them; empty lands it at the top.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(default)]
pub struct Subfolders {
    pub cover: String,
    pub candidate: String,
    /// A clip of the work that plays no role yet.
    pub video: String,
    /// A sound of the work that plays no role yet.
    pub audio: String,
    /// Anything else: a still, a text, an archive.
    pub raw: String,
}

impl Default for Subfolders {
    /// Where files landed before the space could say (FR-04 4.2).
    fn default() -> Self {
        Self {
            cover: "images".into(),
            candidate: "candidates".into(),
            video: "raw".into(),
            audio: "raw".into(),
            raw: "raw".into(),
        }
    }
}

/// What a file is called in a work's folder once it comes in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(default)]
pub struct Naming {
    /// Whether a file is named by the template, or keeps the name it came
    /// with. The name it came with is kept on its record either way.
    pub by_template: bool,
    /// The template: the words of it as they are, a variable in braces -
    /// `{title}`, `{kind}`, `{role}`, `{n}`, `{date}`, `{original}`, or
    /// their Russian names.
    pub template: String,
    /// The language the template says what a file is in: `en` names a
    /// still `still`, `ru` names it `кадр`. Absent, the window's language.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub language: Option<String>,
    /// Whether what a generator adds to a name - a hash, a span of time, the
    /// name of an upscaler - is taken off the name a file came with.
    pub strip_tails: bool,
}

impl Default for Naming {
    fn default() -> Self {
        Self {
            by_template: true,
            template: DEFAULT_TEMPLATE.into(),
            language: None,
            strip_tails: true,
        }
    }
}

/// What is done with a file the space already has, brought in again.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(default)]
pub struct DuplicatesRule {
    pub scope: DuplicatesScope,
    pub action: DuplicatesAction,
}

/// Where a file brought in is looked for before it is copied.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum DuplicatesScope {
    /// Among the work's own files.
    #[default]
    Work,
    /// Anywhere the space keeps a file: a backdrop every work shares is
    /// one file, linked into each.
    Space,
}

/// What a file the space already has becomes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum DuplicatesAction {
    /// Nothing comes in, and the window says where the file lies.
    #[default]
    Skip,
    /// The window asks: skip it, or bring it in all the same.
    Ask,
    /// A hard link of the file that is there comes in: a name of its own in
    /// the work's folder, and no more bytes on the disk.
    Link,
}
