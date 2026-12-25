//! Finding, downloading, verifying and installing new versions from GitHub Releases. No UI here.
//!
//! The version comes from the asset name (`Refboard-Setup-<version>.exe`, or
//! `Refboard-Mac-<version>.zip` for Macs), not from the release tag. Nothing about the user is sent: the only requests are the public release lookup and the
//! download itself.

use serde::Deserialize;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
pub const RELEASES_PAGE: &str = "https://github.com/KNOCKVISUALS/Refboard/releases/latest";
const LATEST_API: &str = "https://api.github.com/repos/KNOCKVISUALS/Refboard/releases/latest";
const ASSET_PREFIX: &str = "https://github.com/KNOCKVISUALS/Refboard/releases/download/";
const EXE_NAME: &str = "refboard-native.exe";
const MAX_JSON: u64 = 2 * 1024 * 1024;
const MAX_DOWNLOAD: u64 = 200 * 1024 * 1024;
const DAY_SECS: u64 = 24 * 60 * 60;
const STAMP: &str = "last-check";

/// How this copy was put on the computer, which decides how it can be updated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Set up by the installer (its uninstaller sits beside the program).
    Installed,
    /// `portable.txt` beside the program.
    Portable,
    /// A loose exe: we can only point at the release page.
    Loose,
    /// `Refboard.app` on a Mac.
    Mac,
}

impl Kind {
    pub fn detect() -> Self {
        if cfg!(target_os = "macos") {
            return Kind::Mac;
        }
        std::env::current_exe().ok().and_then(|e| e.parent().map(Self::of_dir)).unwrap_or(Kind::Loose)
    }

    fn of_dir(dir: &Path) -> Self {
        if dir.join("portable.txt").is_file() {
            Kind::Portable
        } else if dir.join("unins000.exe").is_file() {
            Kind::Installed
        } else {
            Kind::Loose
        }
    }
}

pub type Version = (u64, u64, u64);

/// Plain `x.y.z` only; pre-releases and anything else are ignored.
pub fn parse_version(s: &str) -> Option<Version> {
    let mut parts = s.split('.').map(|p| {
        if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) { None } else { p.parse::<u64>().ok() }
    });
    let v = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(v)
}

fn setup_version(name: &str) -> Option<Version> {
    parse_version(name.strip_prefix("Refboard-Setup-")?.strip_suffix(".exe")?)
}

fn portable_version(name: &str) -> Option<Version> {
    parse_version(name.strip_prefix("Refboard-Portable-")?.strip_suffix(".zip")?)
}

fn mac_version(name: &str) -> Option<Version> {
    parse_version(name.strip_prefix("Refboard-Mac-")?.strip_suffix(".zip")?)
}

/// Version of any file of ours that `download` may have left behind.
fn any_version(name: &str) -> Option<Version> {
    setup_version(name).or(portable_version(name)).or(mac_version(name))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Package {
    pub name: String,
    url: String,
    pub size: u64,
    sha256: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub notes: String,
    /// The file this copy can update from, or why there is none.
    pub package: Result<Package, String>,
}

#[derive(Deserialize)]
struct ApiRelease {
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    assets: Vec<ApiAsset>,
}

#[derive(Deserialize)]
struct ApiAsset {
    name: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    digest: Option<String>,
    #[serde(default)]
    browser_download_url: String,
}

#[cfg(test)]
impl Package {
    pub fn sample() -> Self {
        Self { name: "Refboard-Setup-9.0.0.exe".into(), url: String::new(), size: 10, sha256: "00".into() }
    }
}

#[derive(Debug, PartialEq)]
pub enum FetchError {
    NotFound,
    Other(String),
}

/// Opens a URL for reading. Production uses [`https_get`]; tests inject their own.
pub type Fetch<'a> = &'a dyn Fn(&str) -> Result<Box<dyn Read>, FetchError>;

fn host_allowed(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    matches!(host, "github.com" | "api.github.com")
        || host.strip_suffix(".githubusercontent.com").is_some_and(|sub| {
            !sub.is_empty() && sub.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
        })
}

/// HTTPS to GitHub only; every redirect hop is checked too.
pub fn https_get(url: &str) -> Result<Box<dyn Read>, FetchError> {
    let agent = ureq::AgentBuilder::new()
        .redirects(0)
        .https_only(true)
        .user_agent("refboard-updater")
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(30))
        .build();
    let mut url = url.to_string();
    for _ in 0..5 {
        if !host_allowed(&url) {
            return Err(FetchError::Other("the download was redirected to an unexpected address".into()));
        }
        let resp = match agent.get(&url).call() {
            Ok(r) => r,
            Err(ureq::Error::Status(404, _)) => return Err(FetchError::NotFound),
            Err(ureq::Error::Status(403 | 429, _)) => {
                return Err(FetchError::Other("GitHub is limiting requests right now, try again later".into()))
            }
            Err(ureq::Error::Status(code, _)) => return Err(FetchError::Other(format!("GitHub answered with error {code}"))),
            Err(_) => return Err(FetchError::Other("could not reach GitHub".into())),
        };
        if !(300..400).contains(&resp.status()) {
            return Ok(resp.into_reader());
        }
        url = resp.header("location").unwrap_or_default().to_string();
    }
    Err(FetchError::Other("too many redirects".into()))
}

/// `Ok(None)` = already up to date, or nothing has been published yet.
pub fn check(fetch: Fetch, current: &str, kind: Kind) -> Result<Option<Release>, String> {
    let body = match fetch(LATEST_API) {
        Ok(b) => b,
        Err(FetchError::NotFound) => return Ok(None),
        Err(FetchError::Other(e)) => return Err(e),
    };
    let mut text = Vec::new();
    body.take(MAX_JSON).read_to_end(&mut text).map_err(|_| "the connection was interrupted".to_string())?;
    let api: ApiRelease = serde_json::from_slice(&text).map_err(|_| "GitHub sent an unexpected answer".to_string())?;

    let current = parse_version(current).ok_or("this build has no valid version")?;
    // A release for the other system only is no update for this one.
    let ours = |name: &str| match kind {
        Kind::Mac => mac_version(name),
        _ => setup_version(name).or(portable_version(name)),
    };
    let newest = api.assets.iter().filter_map(|a| ours(&a.name)).max();
    let Some(v) = newest.filter(|v| *v > current) else { return Ok(None) };
    let version = format!("{}.{}.{}", v.0, v.1, v.2);

    let of_kind = |a: &&ApiAsset| match kind {
        Kind::Installed => setup_version(&a.name) == Some(v),
        Kind::Portable => portable_version(&a.name) == Some(v),
        Kind::Mac => mac_version(&a.name) == Some(v),
        Kind::Loose => false,
    };
    let package = match (api.assets.iter().find(of_kind), kind) {
        (_, Kind::Loose) => Err("This copy was not set up by the installer. Get the new version from the release page.".into()),
        (None, _) => Err("This release has no download for this kind of copy. See the release page.".into()),
        (Some(a), _) => package_of(a),
    };
    Ok(Some(Release { version, notes: excerpt(api.body.as_deref().unwrap_or("")), package }))
}

fn package_of(a: &ApiAsset) -> Result<Package, String> {
    let sha256 = a
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("This release has no checksum, so it can't be verified. See the release page.")?;
    if !a.browser_download_url.starts_with(ASSET_PREFIX) {
        return Err("This release's download address is not the expected one.".into());
    }
    if a.size == 0 || a.size > MAX_DOWNLOAD {
        return Err("This release's download has an unexpected size.".into());
    }
    Ok(Package {
        name: a.name.clone(),
        url: a.browser_download_url.clone(),
        size: a.size,
        sha256: sha256.to_ascii_lowercase(),
    })
}

fn excerpt(body: &str) -> String {
    const MAX: usize = 420;
    let clean: String = body.chars().filter(|c| *c == '\n' || !c.is_control()).collect();
    let clean = clean.trim();
    if clean.chars().count() <= MAX {
        return clean.to_string();
    }
    let cut: String = clean.chars().take(MAX).collect();
    format!("{}…", cut.trim_end())
}

/* ---------------- download ---------------- */

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn file_sha256(path: &Path) -> std::io::Result<String> {
    let mut f = fs::File::open(path)?;
    let mut ctx = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        match f.read(&mut buf)? {
            0 => return Ok(hex(ctx.finish().as_ref())),
            n => ctx.update(&buf[..n]),
        }
    }
}

/// True when `path` is exactly the published file. Checked again right before it is used.
pub fn verified(path: &Path, p: &Package) -> bool {
    file_sha256(path).is_ok_and(|h| h == p.sha256)
}

/// Download into `dir`. The final name only ever exists for a complete, verified file.
pub fn download(fetch: Fetch, p: &Package, dir: &Path, mut progress: impl FnMut(u64)) -> Result<PathBuf, String> {
    let io = |e: std::io::Error| format!("could not write the download: {e}");
    fs::create_dir_all(dir).map_err(io)?;
    let done = dir.join(&p.name);
    if verified(&done, p) {
        return Ok(done);
    }
    clear_downloads(dir, |_| false);

    let part = dir.join(format!("{}.part", p.name));
    let result = (|| {
        let body = fetch(&p.url).map_err(|e| match e {
            FetchError::NotFound => "the download is no longer there".to_string(),
            FetchError::Other(e) => e,
        })?;
        // One byte more than expected is enough to notice an oversized file.
        let mut body = body.take(p.size + 1);
        let mut file = fs::File::create(&part).map_err(io)?;
        let mut sum = ring::digest::Context::new(&ring::digest::SHA256);
        let mut buf = vec![0u8; 64 * 1024];
        let mut got = 0u64;
        loop {
            let n = body.read(&mut buf).map_err(|_| "the connection was interrupted".to_string())?;
            if n == 0 {
                break;
            }
            sum.update(&buf[..n]);
            file.write_all(&buf[..n]).map_err(io)?;
            got += n as u64;
            progress(got);
        }
        file.sync_all().map_err(io)?;
        drop(file);
        if got != p.size {
            return Err("the download was incomplete".to_string());
        }
        if hex(sum.finish().as_ref()) != p.sha256 {
            return Err("the download did not match its checksum and was discarded".to_string());
        }
        fs::rename(&part, &done).map_err(io)?;
        Ok(done.clone())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result
}

/// Only removes files with our own names. Ones still in use go next time.
fn clear_downloads(dir: &Path, keep: impl Fn(Version) -> bool) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let whole = name.strip_suffix(".part").unwrap_or(&name);
        if let Some(v) = any_version(whole) {
            if name != whole || !keep(v) {
                let _ = fs::remove_file(e.path());
            }
        }
    }
}

/// Startup housekeeping. Returns true when a finished newer download is waiting.
pub fn clean_up(dir: &Path, current: &str) -> bool {
    if let Ok(exe) = std::env::current_exe() {
        let _ = fs::remove_file(with_suffix(&exe, ".old"));
    }
    let Some(cur) = parse_version(current) else { return false };
    clear_downloads(dir, |v| v > cur);
    fs::read_dir(dir).into_iter().flatten().flatten().any(|e| {
        let n = e.file_name().to_string_lossy().into_owned();
        any_version(&n).is_some()
    })
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// True when the last check is over a day ago (or lies in the future after a clock change).
pub fn due(dir: &Path) -> bool {
    let last = fs::read_to_string(dir.join(STAMP)).ok().and_then(|s| s.trim().parse::<u64>().ok());
    last.is_none_or(|t| now_secs().checked_sub(t).is_none_or(|age| age >= DAY_SECS))
}

pub fn mark_checked(dir: &Path) {
    let _ = fs::create_dir_all(dir);
    let _ = fs::write(dir.join(STAMP), now_secs().to_string());
}

/* ---------------- install ---------------- */

/// Shows only a progress window, waits for the app to close, then starts the new version.
pub const INSTALLER_ARGS: [&str; 4] = ["/SILENT", "/NORESTART", "/CLOSEAPPLICATIONS", "/RELAUNCH=1"];

pub fn run_installer(setup: &Path) -> Result<(), String> {
    std::process::Command::new(setup)
        .args(INSTALLER_ARGS)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("could not start the installer: {e}"))
}

fn with_suffix(p: &Path, suffix: &str) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(suffix);
    s.into()
}

/// Replace a portable program with the one in `zip`. Windows lets a running program be renamed,
/// so the old one steps aside as `*.old`; it is put back if anything goes wrong.
pub fn swap_portable(zip: &Path, exe: &Path) -> Result<(), String> {
    let bad = |_| "the update archive is damaged".to_string();
    let mut z = zip::ZipArchive::new(fs::File::open(zip).map_err(|e| e.to_string())?).map_err(bad)?;
    let inside = z
        .file_names()
        .find(|n| n.rsplit(['/', '\\']).next() == Some(EXE_NAME))
        .map(str::to_string)
        .ok_or("the update archive has no program in it")?;
    let entry = z.by_name(&inside).map_err(bad)?;
    let mut bytes = Vec::new();
    entry.take(MAX_DOWNLOAD).read_to_end(&mut bytes).map_err(|_| "the update archive is damaged".to_string())?;
    if !bytes.starts_with(b"MZ") {
        return Err("the update archive has no valid program in it".into());
    }

    let (new, old) = (with_suffix(exe, ".new"), with_suffix(exe, ".old"));
    let fail = |e: std::io::Error| format!("could not replace the program: {e}");
    let written = fs::File::create(&new).and_then(|mut f| {
        f.write_all(&bytes)?;
        f.sync_all()
    });
    if let Err(e) = written {
        let _ = fs::remove_file(&new);
        return Err(fail(e));
    }
    let _ = fs::remove_file(&old);
    if let Err(e) = fs::rename(exe, &old) {
        let _ = fs::remove_file(&new);
        return Err(fail(e));
    }
    if let Err(e) = fs::rename(&new, exe) {
        let _ = fs::rename(&old, exe);
        let _ = fs::remove_file(&new);
        return Err(fail(e));
    }
    Ok(())
}

/// The `Refboard.app` a program inside it belongs to.
pub fn bundle_of(exe: &Path) -> Result<PathBuf, String> {
    if exe.components().any(|c| c.as_os_str() == "AppTranslocation") {
        return Err("move Refboard to the Applications folder first, then open it from there".into());
    }
    exe.ancestors()
        .nth(3)
        .filter(|b| b.extension().is_some_and(|e| e == "app"))
        .map(Path::to_path_buf)
        .ok_or_else(|| "this copy is not an app, get the new version from the release page".into())
}

/// Replace `bundle` with the app in `zip`. A running program may be moved and deleted on a Mac; the
/// old app is put back if anything goes wrong. Everything happens beside it, so on the same disk.
pub fn swap_bundle(zip: &Path, bundle: &Path) -> Result<(), String> {
    let work = with_suffix(bundle, ".update");
    let _ = fs::remove_dir_all(&work);
    fs::create_dir(&work).map_err(|e| format!("could not replace the app: {e}"))?;
    let result = swap_bundle_in(&work, zip, bundle);
    let _ = fs::remove_dir_all(&work);
    result
}

fn swap_bundle_in(work: &Path, zip: &Path, bundle: &Path) -> Result<(), String> {
    let ok = |c: &mut std::process::Command| c.status().is_ok_and(|s| s.success());
    if !ok(std::process::Command::new("/usr/bin/ditto").args(["-x", "-k"]).arg(zip).arg(work)) {
        return Err("the update archive is damaged".into());
    }
    let (new, old) = (work.join("Refboard.app"), work.join("old.app"));
    let sound = new.join("Contents/MacOS/refboard-native").is_file()
        && ok(std::process::Command::new("/usr/bin/codesign").args(["--verify", "--deep", "--strict"]).arg(&new));
    if !sound {
        return Err("the update archive has no valid app in it".into());
    }
    let fail = |e: std::io::Error| format!("could not replace the app: {e}");
    fs::rename(bundle, &old).map_err(fail)?;
    fs::rename(&new, bundle).map_err(|e| {
        let _ = fs::rename(&old, bundle);
        fail(e)
    })
}

/// Start the program or app that took this one's place.
pub fn relaunch(path: &Path) {
    let _ = if path.is_dir() {
        std::process::Command::new("/usr/bin/open").arg("-n").arg(path).spawn()
    } else {
        std::process::Command::new(path).spawn()
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    const FILE: &[u8] = b"MZ pretend installer";

    fn sha(b: &[u8]) -> String {
        hex(ring::digest::digest(&ring::digest::SHA256, b).as_ref())
    }

    fn dir() -> PathBuf {
        let d = std::env::temp_dir().join(crate::model::uid("refboard-upd-test"));
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn asset(name: &str, digest: Option<String>) -> serde_json::Value {
        serde_json::json!({
            "name": name, "size": FILE.len(), "digest": digest,
            "browser_download_url": format!("{ASSET_PREFIX}v9/{name}")
        })
    }

    fn check_with(assets: Vec<serde_json::Value>, kind: Kind) -> Result<Option<Release>, String> {
        let json = serde_json::json!({ "tag_name": "v1.0.0", "body": "Notes\r\nhere", "assets": assets }).to_string();
        check(&move |u| {
            assert_eq!(u, LATEST_API);
            Ok(Box::new(Cursor::new(json.clone().into_bytes())))
        }, "3.1.0", kind)
    }

    fn setup(v: &str) -> serde_json::Value {
        asset(&format!("Refboard-Setup-{v}.exe"), Some(format!("sha256:{}", sha(FILE))))
    }

    fn body(b: &'static [u8]) -> impl Fn(&str) -> Result<Box<dyn Read>, FetchError> {
        move |_| Ok(Box::new(Cursor::new(b)))
    }

    #[test]
    fn versions_compare_by_number() {
        assert!(parse_version("3.10.0") > parse_version("3.9.9"));
        for bad in ["3.1", "3.1.0.1", "3.1.0-beta", "v3.1.0", "3..0", "+3.1.0", ""] {
            assert_eq!(parse_version(bad), None, "{bad}");
        }
    }

    #[test]
    fn only_strictly_newer_assets_count_whatever_the_tag_says() {
        for old in ["3.0.0", "3.1.0", "2.99.99"] {
            assert_eq!(check_with(vec![setup(old)], Kind::Installed), Ok(None));
        }
        let r = check_with(vec![setup("3.0.0"), setup("3.10.0"), setup("3.9.0")], Kind::Installed).unwrap().unwrap();
        assert_eq!((r.version.as_str(), r.notes.as_str()), ("3.10.0", "Notes\nhere"));
        assert_eq!(r.package.unwrap().name, "Refboard-Setup-3.10.0.exe");
        assert_eq!(check_with(vec![asset("evil.exe", None), setup("9.9.9-rc1")], Kind::Installed), Ok(None));
    }

    #[test]
    fn each_system_only_sees_its_own_files() {
        let mac = |v: &str| asset(&format!("Refboard-Mac-{v}.zip"), Some(format!("sha256:{}", sha(FILE))));
        assert_eq!(check_with(vec![mac("9.0.0")], Kind::Installed), Ok(None));
        assert_eq!(check_with(vec![setup("9.0.0")], Kind::Mac), Ok(None));
        let r = check_with(vec![setup("9.0.0"), mac("8.0.0")], Kind::Mac).unwrap().unwrap();
        assert_eq!((r.version.as_str(), r.package.unwrap().name.as_str()), ("8.0.0", "Refboard-Mac-8.0.0.zip"));
        assert_eq!(bundle_of(Path::new("/Applications/Refboard.app/Contents/MacOS/refboard-native")), Ok("/Applications/Refboard.app".into()));
        assert!(bundle_of(Path::new("/code/target/release/refboard-native")).is_err());
        assert!(bundle_of(Path::new("/private/var/x/AppTranslocation/1/d/Refboard.app/Contents/MacOS/refboard-native")).is_err());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn an_app_is_swapped_whole_or_not_at_all() {
        let run = |c: &str, a: &[&std::ffi::OsStr]| assert!(std::process::Command::new(c).args(a).status().unwrap().success());
        let make = |at: &Path, mark: &str| {
            fs::create_dir_all(at.join("Contents/MacOS")).unwrap();
            fs::copy("/bin/ls", at.join("Contents/MacOS/refboard-native")).unwrap();
            let plist = format!(
                "<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>CFBundleExecutable</key><string>refboard-native</string>\
                 <key>CFBundleIdentifier</key><string>test.{mark}</string></dict></plist>"
            );
            fs::write(at.join("Contents/Info.plist"), plist).unwrap();
            run("/usr/bin/codesign", &["--force".as_ref(), "--sign".as_ref(), "-".as_ref(), at.as_os_str()]);
        };
        let d = dir();
        let (app, new, z) = (d.join("Refboard.app"), d.join("new/Refboard.app"), d.join("u.zip"));
        make(&app, "old");
        make(&new, "new");
        let mark = |m: &str| fs::read_to_string(app.join("Contents/Info.plist")).unwrap().contains(m);
        fs::write(&z, "not a zip").unwrap();
        assert!(swap_bundle(&z, &app).is_err() && mark("test.old"));
        run("/usr/bin/ditto", &["-c".as_ref(), "-k".as_ref(), "--keepParent".as_ref(), new.as_os_str(), z.as_os_str()]);
        swap_bundle(&z, &app).unwrap();
        assert!(mark("test.new") && !with_suffix(&app, ".update").exists());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn unusable_releases_are_explained_not_installed() {
        let pkg = |a, k| check_with(a, k).unwrap().unwrap().package;
        assert!(pkg(vec![setup("4.0.0")], Kind::Portable).is_err(), "missing portable asset");
        assert!(pkg(vec![setup("4.0.0")], Kind::Loose).is_err());
        assert!(pkg(vec![asset("Refboard-Setup-4.0.0.exe", None)], Kind::Installed).unwrap_err().contains("checksum"));
        assert!(pkg(vec![asset("Refboard-Setup-4.0.0.exe", Some("sha256:12".into()))], Kind::Installed).is_err());
        for (key, val) in [("browser_download_url", "https://example.com/a.exe".into()), ("size", serde_json::json!(MAX_DOWNLOAD + 1))] {
            let mut a = setup("4.0.0");
            a[key] = val;
            assert!(pkg(vec![a], Kind::Installed).is_err(), "{key}");
        }
    }

    #[test]
    fn no_releases_offline_and_garbage() {
        assert_eq!(check(&|_| Err(FetchError::NotFound), "3.1.0", Kind::Installed), Ok(None));
        assert!(check(&|_| Err(FetchError::Other("offline".into())), "3.1.0", Kind::Installed).is_err());
        assert!(check(&body(b"<html>"), "3.1.0", Kind::Installed).is_err());
    }

    #[test]
    fn only_github_over_https_is_contacted() {
        for ok in [LATEST_API, ASSET_PREFIX, "https://release-assets.githubusercontent.com/x?y=1"] {
            assert!(host_allowed(ok), "{ok}");
        }
        for bad in [
            "http://github.com/x", "https://github.com.evil.net/x", "https://github.com@evil.net/",
            "https://evilgithubusercontent.com/", "https://evil.net/#.githubusercontent.com",
            "https://evil.net\\.githubusercontent.com/", "https://github.com:444/", "",
        ] {
            assert!(!host_allowed(bad), "{bad}");
            assert!(https_get(bad).is_err());
        }
    }

    #[test]
    fn downloads_are_kept_only_when_complete_and_genuine() {
        let d = dir();
        let p = check_with(vec![setup("4.0.0")], Kind::Installed).unwrap().unwrap().package.unwrap();
        for wrong in [&FILE[..8], b"MZ pretend installeR", b"MZ pretend installer and more"] {
            assert!(download(&body(wrong), &p, &d, |_| {}).is_err());
            assert_eq!(fs::read_dir(&d).unwrap().count(), 0, "nothing is left behind");
        }
        fs::write(d.join("Refboard-Setup-3.5.0.exe"), "stale").unwrap();
        fs::write(d.join("unrelated.txt"), "mine").unwrap();
        let mut seen = 0;
        let f = download(&body(FILE), &p, &d, |n| seen = n).unwrap();
        assert_eq!((seen, fs::read(&f).unwrap()), (FILE.len() as u64, FILE.to_vec()));
        assert!(!d.join("Refboard-Setup-3.5.0.exe").exists() && d.join("unrelated.txt").exists());
        // A verified file is reused; a tampered one is not.
        assert!(download(&|_| panic!("no request expected"), &p, &d, |_| {}).is_ok());
        fs::write(&f, "MZ tampered").unwrap();
        assert!(!verified(&f, &p));

        assert!(clean_up(&d, "3.1.0"), "4.0.0 is still waiting");
        assert!(!clean_up(&d, "4.0.0"));
        assert!(!f.exists() && d.join("unrelated.txt").exists());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn checks_are_at_most_daily() {
        let d = dir();
        assert!(due(&d));
        mark_checked(&d);
        assert!(!due(&d));
        fs::write(d.join(STAMP), (now_secs() - DAY_SECS - 1).to_string()).unwrap();
        assert!(due(&d));
        fs::write(d.join(STAMP), (now_secs() + 99999).to_string()).unwrap();
        assert!(due(&d));
        fs::remove_dir_all(d).unwrap();
    }

    fn zip_with(path: &Path, name: &str, data: &[u8]) {
        let mut z = zip::ZipWriter::new(fs::File::create(path).unwrap());
        z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(data).unwrap();
        z.finish().unwrap();
    }

    #[test]
    fn portable_swap_replaces_or_rolls_back() {
        let d = dir();
        let (exe, z) = (d.join("app.exe"), d.join("u.zip"));
        fs::write(&exe, "old").unwrap();
        for (name, data) in [("readme.txt", &b"MZ"[..]), ("Refboard-Portable/refboard-native.exe", b"not a program")] {
            zip_with(&z, name, data);
            assert!(swap_portable(&z, &exe).is_err());
            assert_eq!(fs::read(&exe).unwrap(), b"old");
        }
        fs::write(&z, "garbage").unwrap();
        assert!(swap_portable(&z, &exe).is_err());

        zip_with(&z, "Refboard-Portable/refboard-native.exe", b"MZ new");
        // `app.exe.old` can't be cleared, so the old program can't step aside: nothing may change.
        let blocker = d.join("app.exe.old");
        fs::create_dir(&blocker).unwrap();
        fs::write(blocker.join("x"), "").unwrap();
        assert!(swap_portable(&z, &exe).is_err());
        assert_eq!(fs::read(&exe).unwrap(), b"old");
        assert!(!d.join("app.exe.new").exists());
        fs::remove_dir_all(&blocker).unwrap();

        swap_portable(&z, &exe).unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"MZ new");
        assert_eq!(fs::read(d.join("app.exe.old")).unwrap(), b"old");
        fs::remove_dir_all(d).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn a_running_program_can_be_swapped() {
        let d = dir();
        let (exe, z) = (d.join("app.exe"), d.join("u.zip"));
        let ping = PathBuf::from(std::env::var("SystemRoot").unwrap()).join("System32/ping.exe");
        fs::copy(ping, &exe).unwrap();
        let mut run = std::process::Command::new(&exe)
            .args(["-n", "20", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        zip_with(&z, "refboard-native.exe", b"MZ new");
        let swapped = swap_portable(&z, &exe);
        let running = run.try_wait().unwrap().is_none();
        run.kill().unwrap();
        run.wait().unwrap();
        swapped.unwrap();
        assert!(running && fs::read(&exe).unwrap() == b"MZ new");
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn kind_follows_the_files_beside_the_program() {
        let d = dir();
        assert_eq!(Kind::of_dir(&d), Kind::Loose);
        fs::write(d.join("unins000.exe"), "").unwrap();
        assert_eq!(Kind::of_dir(&d), Kind::Installed);
        fs::write(d.join("portable.txt"), "").unwrap();
        assert_eq!(Kind::of_dir(&d), Kind::Portable);
        fs::remove_dir_all(d).unwrap();
    }

    /// End-to-end aid: starts the setup named by `TWIN_SETUP` exactly as the app would.
    #[test]
    #[ignore]
    fn run_twin_setup() {
        run_installer(Path::new(&std::env::var("TWIN_SETUP").unwrap())).unwrap();
    }

    /// Talks to GitHub: `cargo test live_release -- --ignored`
    #[test]
    #[ignore]
    fn live_release() {
        let r = check(&https_get, "0.0.1", Kind::Installed).unwrap().expect("a published release");
        let d = dir();
        let p = r.package.unwrap();
        let f = download(&https_get, &p, &d, |_| {}).unwrap();
        assert!(verified(&f, &p) && fs::metadata(&f).unwrap().len() == p.size);
        fs::remove_dir_all(d).unwrap();
    }
}
