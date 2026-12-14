//! Bringing the game data up to date with Path of Building's repository.
//!
//! Two separate things:
//! - `check`: asks whether PoB has moved on from the commit in use. A couple of small requests;
//!   it downloads no files and changes nothing. Runs when the app starts and on demand.
//! - `run`: the sync, only ever started by the user. Downloads the files that changed, extracts
//!   Doryani's data from them with the extractor compiled into this program, and proves the
//!   result here (it loads, PoB calculates with it, builds survive import and export) before
//!   making it the set to use. Anything failing leaves things as they were.
//!
//! Nothing but PoB's repository is contacted: GitHub's API for what the newest commit is and
//! which files it has, and raw.githubusercontent.com for the files, each checked against the
//! git id the listing gave for it.

use crate::gamedata::{Available, GameDataState, REPO, Store, Texts, id_of, version_key};
use pob_core::items::ItemData;
use pob_core::library::Stored;
use pob_core::session::{OwnedGameData, Session};
use pob_core::tree::TreeData;
use pob_engine::{Engine, PobVersion, manifest_number};
use serde::Serialize;
use serde_json::{Value, json};
use sha1::{Digest, Sha1};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// `git` in a folder, without a console window flashing up on Windows.
pub fn git(dir: &Path) -> Command {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(dir);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

/// The id git gives a file's contents.
pub fn blob_id(bytes: &[u8]) -> String {
    let mut h = Sha1::new();
    h.update(format!("blob {}\0", bytes.len()));
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// The files of PoB the engine and the extractor read: as scripts/bundle-pob.mjs stages them for
/// the installer (PoB's Lua and data, without images, fonts and the data-export tooling).
pub fn engine_file(path: &str) -> bool {
    const SKIP: &[&str] = &["png", "jpg", "jpeg", "webp", "dds", "zst", "ttf", "otf", "ico", "icns"];
    if path == "LICENSE.md" || path.starts_with("runtime/lua/") {
        return true;
    }
    let Some(rel) = path.strip_prefix("src/") else { return false };
    let ext = rel.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    !rel.starts_with("Export") && !SKIP.contains(&ext.as_str())
}

/// A path from a listing that is safe to write under a folder.
fn safe_path(path: &str) -> bool {
    !path.is_empty() && !path.starts_with('/') && !path.contains(['\\', ':']) && path.split('/').all(|part| !part.is_empty() && part != "." && part != "..")
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub path: String,
    pub blob: String,
}

pub struct Head {
    pub sha: String,
    pub date: String,
}

pub type OnFile = Arc<dyn Fn(usize) + Send + Sync>;

/// Where PoB is read from: its GitHub repository, or (to test without the network, with
/// `DORYANI_POB_SOURCE` set to a git checkout) a local repository.
pub enum Source {
    Github(reqwest::Client),
    Local(PathBuf),
}

const API: &str = "https://api.github.com/repos";
const RAW: &str = "https://raw.githubusercontent.com";

async fn get(client: &reqwest::Client, url: &str, timeout: Duration) -> Result<reqwest::Response, String> {
    let resp = client
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .timeout(timeout)
        .send()
        .await
        .map_err(|e| format!("Couldn't reach Path of Building's repository on GitHub ({}).", if e.is_timeout() { "it took too long" } else { "no connection" }))?;
    match resp.status().as_u16() {
        200 => Ok(resp),
        403 | 429 => Err("GitHub is limiting requests from this network for now. Try again in an hour.".into()),
        code => Err(format!("GitHub answered {code} for {url}")),
    }
}

async fn get_json(client: &reqwest::Client, url: &str, timeout: Duration) -> Result<Value, String> {
    let text = get(client, url, timeout).await?.text().await.map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| format!("GitHub's answer for {url} wasn't understood: {e}"))
}

/// A repository path as part of a URL.
fn url_path(path: &str) -> String {
    path.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~' | b'/') { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

async fn download(client: &reqwest::Client, sha: &str, entry: &Entry) -> Result<Vec<u8>, String> {
    let url = format!("{RAW}/{REPO}/{sha}/{}", url_path(&entry.path));
    let mut last = String::new();
    for _ in 0..3 {
        let bytes = match get(client, &url, Duration::from_secs(600)).await {
            Ok(resp) => resp.bytes().await.map_err(|e| e.to_string()),
            Err(e) => Err(e),
        };
        match bytes {
            Ok(b) if blob_id(&b) == entry.blob => return Ok(b.to_vec()),
            Ok(_) => last = format!("{} didn't arrive intact.", entry.path),
            Err(e) => last = e,
        }
    }
    Err(last)
}

fn write_under(dest: &Path, path: &str, bytes: &[u8]) -> Result<(), String> {
    if !safe_path(path) {
        return Err(format!("Unexpected file path in Path of Building's listing: {path}"));
    }
    let to = dest.join(path);
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(&to, bytes).map_err(|e| format!("Couldn't write {}: {e}", to.display()))
}

impl Source {
    pub fn from_env() -> Result<Source, String> {
        if let Some(dir) = std::env::var_os("DORYANI_POB_SOURCE") {
            return Ok(Source::Local(PathBuf::from(dir)));
        }
        let client = reqwest::Client::builder().user_agent("Doryani").connect_timeout(Duration::from_secs(10)).build().map_err(|e| e.to_string())?;
        Ok(Source::Github(client))
    }

    fn git_text(dir: &Path, args: &[&str]) -> Result<String, String> {
        let out = git(dir).args(args).output().map_err(|e| format!("git: {e}"))?;
        if !out.status.success() {
            return Err(format!("git {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()));
        }
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    }

    /// The newest commit of a branch.
    pub fn head(&self, branch: &str) -> Result<Head, String> {
        match self {
            Source::Github(client) => {
                let v = tauri::async_runtime::block_on(get_json(client, &format!("{API}/{REPO}/commits/{branch}"), Duration::from_secs(8)))?;
                let sha = v["sha"].as_str().filter(|s| s.len() == 40).ok_or("GitHub's answer had no commit.")?.to_owned();
                let date = v["commit"]["committer"]["date"].as_str().unwrap_or_default().chars().take(10).collect();
                Ok(Head { sha, date })
            }
            Source::Local(dir) => Ok(Head { sha: Self::git_text(dir, &["rev-parse", branch])?, date: Self::git_text(dir, &["log", "-1", "--format=%cs", branch])? }),
        }
    }

    /// How many commits `head` has that `base` doesn't, and the other way round.
    pub fn distance(&self, base: &str, head: &str) -> Result<(u32, u32), String> {
        match self {
            Source::Github(client) => {
                let v = tauri::async_runtime::block_on(get_json(client, &format!("{API}/{REPO}/compare/{base}...{head}?per_page=1"), Duration::from_secs(8)))?;
                let n = |k: &str| v[k].as_u64().unwrap_or(0) as u32;
                Ok((n("ahead_by"), n("behind_by")))
            }
            Source::Local(dir) => {
                let text = Self::git_text(dir, &["rev-list", "--left-right", "--count", &format!("{base}...{head}")])?;
                let mut n = text.split_whitespace().map(|x| x.parse::<u32>().unwrap_or(0));
                let (behind, ahead) = (n.next().unwrap_or(0), n.next().unwrap_or(0));
                Ok((ahead, behind))
            }
        }
    }

    /// Every file of a commit with its git id.
    pub fn listing(&self, sha: &str) -> Result<Vec<Entry>, String> {
        match self {
            Source::Github(client) => {
                let v = tauri::async_runtime::block_on(get_json(client, &format!("{API}/{REPO}/git/trees/{sha}?recursive=1"), Duration::from_secs(60)))?;
                if v["truncated"].as_bool().unwrap_or(false) {
                    return Err("GitHub's file listing for Path of Building was cut short.".into());
                }
                let files = v["tree"].as_array().ok_or("GitHub's file listing for Path of Building was empty.")?;
                Ok(files
                    .iter()
                    .filter(|f| f["type"] == "blob")
                    .filter_map(|f| Some(Entry { path: f["path"].as_str()?.to_owned(), blob: f["sha"].as_str()?.to_owned() }))
                    .collect())
            }
            Source::Local(dir) => {
                // "<mode> blob <id>\t<path>"
                let text = Self::git_text(dir, &["ls-tree", "-r", sha])?;
                Ok(text
                    .lines()
                    .filter_map(|l| l.split_once('\t'))
                    .filter_map(|(meta, path)| Some(Entry { path: path.to_owned(), blob: meta.split(' ').nth(2)?.to_owned() }))
                    .collect())
            }
        }
    }

    /// One file of a commit, checked against its git id.
    pub fn file(&self, sha: &str, entry: &Entry) -> Result<Vec<u8>, String> {
        match self {
            Source::Github(client) => tauri::async_runtime::block_on(download(client, sha, entry)),
            Source::Local(dir) => {
                let out = git(dir).args(["show", &format!("{sha}:{}", entry.path)]).output().map_err(|e| format!("git: {e}"))?;
                if !out.status.success() || blob_id(&out.stdout) != entry.blob {
                    return Err(format!("{} didn't arrive intact.", entry.path));
                }
                Ok(out.stdout)
            }
        }
    }

    /// Download files of a commit into `dest` (at their own paths), several at a time, each
    /// checked against its git id. `on_file` hears how many are done.
    pub fn fetch(&self, sha: &str, entries: Vec<Entry>, dest: &Path, on_file: OnFile) -> Result<(), String> {
        let Source::Github(client) = self else {
            for (i, entry) in entries.iter().enumerate() {
                write_under(dest, &entry.path, &self.file(sha, entry)?)?;
                on_file(i + 1);
            }
            return Ok(());
        };
        let queue = Arc::new(Mutex::new(VecDeque::from(entries)));
        let done = Arc::new(AtomicUsize::new(0));
        let failed: Arc<Mutex<Option<String>>> = Arc::default();
        let workers: Vec<_> = (0..8)
            .map(|_| {
                let (client, sha, dest) = (client.clone(), sha.to_owned(), dest.to_owned());
                let (queue, done, failed, on_file) = (queue.clone(), done.clone(), failed.clone(), on_file.clone());
                tauri::async_runtime::spawn(async move {
                    loop {
                        let next = queue.lock().unwrap_or_else(|e| e.into_inner()).pop_front();
                        let Some(entry) = next else { break };
                        let got = match download(&client, &sha, &entry).await {
                            Ok(bytes) => write_under(&dest, &entry.path, &bytes),
                            Err(e) => Err(e),
                        };
                        if let Err(e) = got {
                            // Stop everyone: nothing is used unless all of it arrived.
                            queue.lock().unwrap_or_else(|e| e.into_inner()).clear();
                            failed.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert(e);
                            break;
                        }
                        on_file(done.fetch_add(1, Ordering::SeqCst) + 1);
                    }
                })
            })
            .collect();
        tauri::async_runtime::block_on(async {
            for w in workers {
                let _ = w.await;
            }
        });
        match failed.lock().unwrap_or_else(|e| e.into_inner()).take() {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }
}

/// Is there a newer Path of Building than the one the app will next start with? Reads only.
pub fn check(gd: &GameDataState, source: &Source) -> Result<Option<Available>, String> {
    let (_, pob) = gd.next();
    let base = PobVersion::read(&pob);
    if base.commit.is_empty() {
        return Err("This copy of Path of Building doesn't say which version it is.".into());
    }
    let branch = gd.store.as_ref().map(|s| s.state().branch()).unwrap_or("dev");
    let head = source.head(branch)?;
    if head.sha.starts_with(&base.commit) {
        return Ok(None);
    }
    let (ahead, behind) = source.distance(if base.sha.is_empty() { &base.commit } else { &base.sha }, &head.sha)?;
    // Behind: the branch followed is older than what is in use (the release branch, while on a
    // development copy). Nothing to offer until it catches up.
    if ahead == 0 || behind > 0 {
        return Ok(None);
    }
    // The release number is a nicety: without it the commit and date still say what is on offer.
    let number = match source {
        Source::Github(client) => tauri::async_runtime::block_on(async {
            let resp = get(client, &format!("{RAW}/{REPO}/{}/manifest.xml", head.sha), Duration::from_secs(8)).await.ok()?;
            resp.text().await.ok()
        }),
        Source::Local(dir) => git(dir).args(["show", &format!("{}:manifest.xml", head.sha)]).output().ok().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()),
    }
    .map(|m| manifest_number(&m))
    .unwrap_or_default();
    Ok(Some(Available { sha: head.sha, number, date: head.date, ahead }))
}

/// How far a sync has got.
#[derive(Clone, Serialize)]
pub struct Progress {
    /// "list", "download", "extract", "art", "check"
    pub stage: &'static str,
    pub done: usize,
    pub total: usize,
    pub note: String,
}

pub type OnProgress = Arc<dyn Fn(Progress) + Send + Sync>;

/// Why a sync didn't go through. Nothing was changed either way.
pub struct Failure {
    pub message: String,
    /// This PoB doesn't work with this Doryani (as opposed to: the download failed, try again).
    pub incompatible: bool,
}

fn network(message: String) -> Failure {
    Failure { message, incompatible: false }
}

fn incompatible(what: &str) -> impl Fn(String) -> Failure + '_ {
    move |e| Failure { message: format!("Path of Building's latest version isn't compatible with this Doryani yet ({what}: {e}). Nothing was changed; a newer Doryani will bring it."), incompatible: true }
}

/// What a sync starts from: the set in use.
pub struct Previous {
    pub pob: PathBuf,
    /// Its files' git ids (`gamedata::index_of`): a file with the same id in the new commit is
    /// copied instead of downloaded.
    pub index: HashMap<String, String>,
    /// Its folder, when it is a synced set (none: the built-in set, whose art ships in the program).
    pub set_dir: Option<PathBuf>,
    pub texts: Texts,
}

pub struct Job<'a> {
    pub store: &'a Store,
    pub source: &'a Source,
    pub target: PobVersion,
    pub previous: Previous,
    /// The set the app is running on, which must stay on disk (and is the one to go back to).
    pub running_set: Option<String>,
    /// The user's builds: the open one has to calculate with the new data.
    pub stored: Stored,
    pub progress: OnProgress,
}

/// An extractor error with its causes.
fn text(e: impl std::fmt::Display) -> String {
    format!("{e:#}")
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let dest = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &dest)?;
        } else {
            std::fs::copy(entry.path(), dest)?;
        }
    }
    Ok(())
}

/// Sync to `job.target`: build the set in the work folder, check it, make it the set to use.
/// Returns the new set's id.
pub fn run(job: &Job) -> Result<String, Failure> {
    let say = |stage: &'static str, done: usize, total: usize, note: &str| (job.progress)(Progress { stage, done, total, note: note.to_owned() });
    let sha = &job.target.sha;
    let id = id_of(sha);
    let work = job.store.work_dir();
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| network(format!("Couldn't write to the app's data folder: {e}")))?;
    let result = build_and_check(job, &work, &say);
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&work);
    }
    // File names in a message are clearer without the work folder in front of them.
    result.map_err(|mut failure| {
        let folder = work.join("pob").display().to_string();
        failure.message = failure.message.replace(&format!("{folder}\\"), "").replace(&format!("{folder}/"), "");
        failure
    })?;

    let dir = job.store.set_dir(&id).ok_or_else(|| network("Unexpected commit id.".into()))?;
    let _ = std::fs::remove_dir_all(&dir);
    let moved = std::fs::create_dir_all(dir.parent().unwrap_or(&dir)).and_then(|_| std::fs::rename(&work, &dir));
    moved.map_err(|e| network(format!("Couldn't put the new game data in place: {e}")))?;
    job.store
        .update(|s| {
            s.previous = job.running_set.clone().filter(|r| *r != id);
            s.active = Some(id.clone());
            s.bad.retain(|b| *b != id);
            s.dismissed = None;
        })
        .map_err(network)?;
    job.store.prune(job.running_set.as_deref());
    Ok(id)
}

fn build_and_check(job: &Job, work: &Path, say: &dyn Fn(&'static str, usize, usize, &str)) -> Result<(), Failure> {
    let sha = &job.target.sha;
    let pob = work.join("pob");
    let prev = &job.previous;

    // ---- PoB's files: copy what is unchanged, download the rest ---------------------------
    say("list", 0, 0, "Asking which files changed");
    let listing = job.source.listing(sha).map_err(network)?;
    let blobs: HashMap<&str, &str> = listing.iter().map(|e| (e.path.as_str(), e.blob.as_str())).collect();
    let unchanged = |path: &str| prev.index.get(path).is_some_and(|b| blobs.get(path) == Some(&b.as_str()));
    let mut need = vec![];
    for entry in listing.iter().filter(|e| engine_file(&e.path) && safe_path(&e.path)) {
        let to = pob.join(&entry.path);
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent).map_err(|e| network(e.to_string()))?;
        }
        if !(unchanged(&entry.path) && std::fs::copy(prev.pob.join(&entry.path), &to).is_ok()) {
            need.push(entry.clone());
        }
    }
    let total = need.len();
    say("download", 0, total, "Downloading Path of Building's changed files");
    let progress = job.progress.clone();
    let on_file: crate::sync::OnFile = Arc::new(move |done| progress(Progress { stage: "download", done, total, note: "Downloading Path of Building's changed files".into() }));
    job.source.fetch(sha, need, &pob, on_file).map_err(network)?;
    let write = |name: &str, text: String| std::fs::write(pob.join(name), text).map_err(|e| network(e.to_string()));
    write("VERSION", job.target.to_version_file())?;
    write("INDEX", listing.iter().map(|e| format!("{} {}\n", e.blob, e.path)).collect())?;

    // ---- Doryani's data from them ------------------------------------------------------------
    say("extract", 0, 0, "Reading passive trees, items and gems");
    let src = pob.join("src");
    let lua = pob_data::Lua::new();
    let upstream = pob_data::tree_versions(&src).map_err(|e| incompatible("passive trees")(text(e)))?;
    let prev_latest = prev.texts.trees.last().and_then(|(v, _)| version_key(v));
    // The versions this Doryani already offers, and any newer one PoB has added.
    let wanted: Vec<&String> = upstream.iter().filter(|v| prev.texts.tree(v).is_some() || version_key(v) > prev_latest).collect();
    let mut texts = Texts::default();
    for version in wanted {
        let in_tree = |file: &str| format!("src/TreeData/{version}/{file}");
        let keep_art = || match &prev.set_dir {
            Some(dir) if dir.join("tree").join(version).is_dir() => copy_dir(&dir.join("tree").join(version), &work.join("tree").join(version)).map_err(|e| network(e.to_string())),
            _ => Ok(()),
        };
        let before = prev.texts.tree(version);
        if let Some(json) = before.filter(|_| unchanged(&in_tree("tree.lua")) && unchanged(&in_tree("tree.json"))) {
            keep_art()?;
            texts.trees.push((version.clone(), json.to_owned()));
            continue;
        }
        let bad_tree = |e: String| incompatible(&format!("passive tree {version}"))(e);
        let mut read = pob_data::read_tree(&lua, &src, version).map_err(|e| bad_tree(text(e)))?;
        let textures = read.texture_files();
        let art_before = before.and_then(|j| serde_json::from_str::<TreeData>(j).ok()).and_then(|t| t.art);
        let same_textures = textures.iter().all(|f| unchanged(&in_tree(f)));
        if art_before.is_some_and(|art| same_textures && read.reuse_art(&art)) {
            keep_art()?;
        } else {
            // New or changed art: PoB's textures for this tree (large), converted here.
            let files: Vec<Entry> = textures.iter().filter_map(|f| Some(Entry { blob: (*blobs.get(in_tree(f).as_str())?).to_owned(), path: in_tree(f) })).collect();
            let total = files.len();
            say("art", 0, total, &format!("Downloading passive tree {} art", version.replace('_', ".")));
            let (progress, label) = (job.progress.clone(), format!("Downloading passive tree {} art", version.replace('_', ".")));
            let on_file: OnFile = Arc::new(move |done| progress(Progress { stage: "art", done, total, note: label.clone() }));
            job.source.fetch(sha, files.clone(), &pob, on_file).map_err(network)?;
            say("art", total, total, &format!("Converting passive tree {} art", version.replace('_', ".")));
            read.convert_art(&src.join("TreeData").join(version), work).map_err(|e| bad_tree(text(e)))?;
            for f in &files {
                let _ = std::fs::remove_file(pob.join(&f.path));
            }
        }
        texts.trees.push((version.clone(), serde_json::to_string(&read.tree).map_err(|e| bad_tree(e.to_string()))?));
    }
    let latest = texts.trees.last().map(|(v, _)| v.clone()).ok_or_else(|| incompatible("passive trees")("none found".into()))?;
    let mut items = pob_data::extract_items(&lua, &src, &latest).map_err(|e| incompatible("items")(text(e)))?;
    // Item pictures come from a game install, which only the installer's data has: the record of
    // the ones installed with this Doryani (not the data in use before, which may be an older
    // Doryani's, #681); an item new in this PoB has none until the next installer.
    items.art = serde_json::from_str::<ItemData>(pob_bundle::ITEMS_JSON).ok().and_then(|i| i.art);
    texts.items = serde_json::to_string(&items).map_err(|e| incompatible("items")(e.to_string()))?;
    let mut skills = pob_data::extract_skills(&src, &latest).map_err(|e| incompatible("gems")(text(e)))?;
    // The gems the game has and that Path of Building didn't, as the installer has them: kept
    // until Path of Building has them too (its own then win).
    skills.add_game_gems_json(pob_bundle::GAME_GEMS_JSON);
    texts.skills = serde_json::to_string(&skills).map_err(|e| incompatible("gems")(e.to_string()))?;
    texts.write(work).map_err(network)?;

    // ---- Prove it works before it is used ----------------------------------------------------
    say("check", 0, 3, "Checking the new data loads");
    let data = OwnedGameData::parse(texts.trees, texts.items, texts.skills).map_err(incompatible("the new data doesn't load"))?;
    say("check", 1, 3, "Checking Path of Building calculates with it");
    let engine = Engine::start(&pob).map_err(incompatible("Path of Building doesn't start"))?;
    verify(&engine, &data, &job.stored, &|done, total| say("check", 1 + done.min(1), 3, &format!("Checking builds ({done} of {total})")))?;
    say("check", 3, 3, "All checks passed");
    Ok(())
}

/// Read a set's data again from its own PoB files, with the extractor compiled into this
/// Doryani, and put it in place of what another version extracted (#495: a set synced before
/// the extractor kept a minion skill's minion types had none, for as long as it was in use).
/// Nothing downloads: each tree keeps the art it is drawn from, which has to cover what this
/// extractor reads, and the items keep their pictures. The new data has to load before it
/// replaces the old; anything failing leaves the set as it was.
pub fn reread(set_dir: &Path) -> Result<(), String> {
    let old = Texts::read(set_dir)?;
    let builtin = Texts::builtin();
    let art_of = |json: Option<&str>| json.and_then(|j| serde_json::from_str::<TreeData>(j).ok()).and_then(|t| t.art);
    let src = set_dir.join("pob").join("src");
    let lua = pob_data::Lua::new();
    let mut texts = Texts::default();
    for (version, json) in &old.trees {
        let mut read = pob_data::read_tree(&lua, &src, version).map_err(|e| format!("passive tree {version}: {}", text(e)))?;
        // Which art the tree is drawn from, and so which record goes with it (gamedata.rs,
        // with_set_art): a set's own art for the tree, with the set's record of it; else the
        // art installed with the app, with the installed record (the set's own may describe an
        // earlier installer's). A set's record from before the socket sheet (0.1.5) has none,
        // and borrows the installed sheet as it loads: borrowed here for the check too, and left
        // out of what is written, as the sync wrote it.
        let covered = if set_dir.join("tree").join(version).is_dir() {
            art_of(Some(json)).is_some_and(|art| {
                let lent = crate::gamedata::built_in_sockets(version).and_then(|s| serde_json::from_value(s).ok());
                let checked = pob_core::tree::ArtIndex { sockets: art.sockets.clone().or(lent), ..art.clone() };
                // Art from before the passives' frames is still drawn (in rims): kept, not dropped.
                let ok = read.reuse_drawable_art(&checked);
                read.tree.art = Some(art);
                ok
            })
        } else {
            art_of(builtin.tree(version)).is_some_and(|art| read.reuse_art(&art))
        };
        if !covered {
            return Err(format!("passive tree {version}: its art would have to be downloaded again"));
        }
        texts.trees.push((version.clone(), serde_json::to_string(&read.tree).map_err(text)?));
    }
    let latest = texts.trees.last().map(|(v, _)| v.clone()).ok_or("no passive tree")?;
    let mut items = pob_data::extract_items(&lua, &src, &latest).map_err(|e| format!("items: {}", text(e)))?;
    // The pictures installed with this Doryani, as the sync takes them (#681).
    items.art = serde_json::from_str::<ItemData>(pob_bundle::ITEMS_JSON).ok().and_then(|i| i.art);
    texts.items = serde_json::to_string(&items).map_err(text)?;
    let mut skills = pob_data::extract_skills(&src, &latest).map_err(|e| format!("gems: {}", text(e)))?;
    skills.add_game_gems_json(pob_bundle::GAME_GEMS_JSON);
    texts.skills = serde_json::to_string(&skills).map_err(text)?;
    OwnedGameData::parse(texts.trees.clone(), texts.items.clone(), texts.skills.clone()).map_err(|e| format!("the data doesn't load: {e}"))?;

    // Written beside the old data, then swapped in, so that a failure halfway leaves the old.
    let fresh = set_dir.join("reread");
    let data = set_dir.join("data");
    let before = set_dir.join("data.before");
    let _ = std::fs::remove_dir_all(&fresh);
    let _ = std::fs::remove_dir_all(&before);
    texts.write(&fresh)?;
    std::fs::rename(&data, &before).map_err(text)?;
    if let Err(e) = std::fs::rename(fresh.join("data"), &data) {
        let _ = std::fs::rename(&before, &data);
        return Err(text(e));
    }
    let _ = std::fs::remove_dir_all(&fresh);
    let _ = std::fs::remove_dir_all(&before);
    Ok(())
}

/// Builds every installer carries, to check a new set against: PoB has to calculate each, and
/// to get the same numbers from Doryani's own export of it (the rule `npm run parity` holds
/// every release to: whatever differs is something Doryani's build model lost).
const EXAMPLES: &[(&str, &str)] = &[
    ("witch-bare", include_str!("../../parity/builds/witch-bare.xml")),
    ("warrior-defences", include_str!("../../parity/builds/warrior-defences.xml")),
    ("ranger-bow", include_str!("../../parity/builds/ranger-bow.xml")),
    ("sorceress-ice-nova", include_str!("../../parity/builds/sorceress-ice-nova.xml")),
    ("sorceress-cast-on-crit", include_str!("../../parity/builds/sorceress-cast-on-crit.xml")),
];

/// PoB's outputs that differ between two calculations of what should be the same build, as
/// `npm run parity` judges it: more than 0.1% (and 0.01) apart.
pub fn output_differences(original: &Value, round_trip: &Value) -> Vec<String> {
    let mut diffs = vec![];
    for (k, v) in original.as_object().into_iter().flatten() {
        let (Some(a), b) = (v.as_f64(), round_trip[k].as_f64().unwrap_or(0.0)) else { continue };
        if (a - b).abs() > (a.abs() * 0.001).max(0.01) {
            diffs.push(format!("{k} {a} → {b}"));
        }
    }
    diffs.sort();
    diffs
}

/// The on-device checks of a new set, with its own engine.
pub fn verify(engine: &Engine, data: &OwnedGameData, stored: &Stored, on_build: &dyn Fn(usize, usize)) -> Result<(), Failure> {
    let total = EXAMPLES.len() + 1;
    for (i, (name, xml)) in EXAMPLES.iter().enumerate() {
        on_build(i + 1, total);
        let fail = |what: &str, e: String| incompatible(&format!("test build {name} {what}"))(e);
        let original = engine.calculate(xml).map_err(|e| fail("doesn't calculate", e))?;
        if !original["output"]["Life"].as_f64().is_some_and(|l| l > 0.0) {
            return Err(fail("doesn't calculate", "no Life in PoB's results".into()));
        }
        let mut session = Session::new(data.data(), None);
        session.call("import_build", &json!({ "code": xml })).map_err(|e| fail("doesn't import", e))?;
        let round_trip = engine.calculate(&session.engine_xml()).map_err(|e| fail("doesn't calculate after import", e))?;
        let diffs = output_differences(&original["output"], &round_trip["output"]);
        if !diffs.is_empty() {
            return Err(fail("changes when imported", format!("{} of PoB's numbers differ, such as {}", diffs.len(), diffs[0])));
        }
    }
    // The build the user has open.
    on_build(total, total);
    let session = Session::open(data.data(), Stored { index: stored.index.clone(), builds: stored.builds.clone(), legacy: stored.legacy.clone() });
    let mine = engine.calculate(&session.engine_xml()).map_err(|e| incompatible("your open build doesn't calculate")(e))?;
    if mine["output"]["Life"].as_f64().is_none() {
        return Err(incompatible("your open build doesn't calculate")("no Life in PoB's results".into()));
    }
    Ok(())
}

#[cfg(test)]
#[path = "sync_tests.rs"]
mod tests;
