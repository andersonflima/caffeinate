//! macOS: IOKit (lid, power source), libproc (controlling terminal) and
//! bundle metadata (Info.plist).

use crate::apps::AppCandidate;
use caffeinate_core::ResolvedApp;
use core_foundation::base::{CFType, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::string::{CFString, CFStringRef};
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::Path;

type IoObject = u32;

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOServiceMatching(name: *const std::ffi::c_char) -> *mut c_void;
    fn IOServiceGetMatchingService(main_port: u32, matching: *mut c_void) -> IoObject;
    fn IORegistryEntryCreateCFProperty(
        entry: IoObject,
        key: CFStringRef,
        allocator: *const c_void,
        options: u32,
    ) -> *const c_void;
    fn IOObjectRelease(object: IoObject) -> i32;
    fn IOPSCopyPowerSourcesInfo() -> *const c_void;
    fn IOPSGetProvidingPowerSourceType(snapshot: *const c_void) -> CFStringRef;
}

/// `AppleClamshellState` on IOPMrootDomain.
pub fn lid_closed() -> bool {
    // SAFETY: IOServiceMatching returns a retained dictionary that
    // IOServiceGetMatchingService consumes; the service and the property are
    // released below (the property through CFType's Drop).
    unsafe {
        let matching = IOServiceMatching(c"IOPMrootDomain".as_ptr());
        if matching.is_null() {
            return false;
        }
        let root = IOServiceGetMatchingService(0, matching);
        if root == 0 {
            return false;
        }
        let key = CFString::from_static_string("AppleClamshellState");
        let value =
            IORegistryEntryCreateCFProperty(root, key.as_concrete_TypeRef(), std::ptr::null(), 0);
        IOObjectRelease(root);
        if value.is_null() {
            return false;
        }
        let value = CFType::wrap_under_create_rule(value as _);
        value.downcast::<CFBoolean>().is_some_and(bool::from)
    }
}

/// True unless the providing power source is the battery.
pub fn on_ac_power() -> bool {
    // SAFETY: the snapshot is a retained CFTypeRef released by CFType's Drop;
    // the providing type is borrowed from it (get rule) while it is alive.
    unsafe {
        let info = IOPSCopyPowerSourcesInfo();
        if info.is_null() {
            return true;
        }
        let info = CFType::wrap_under_create_rule(info as _);
        let kind = IOPSGetProvidingPowerSourceType(info.as_CFTypeRef());
        if kind.is_null() {
            return true;
        }
        CFString::wrap_under_get_rule(kind).to_string() != "Battery Power"
    }
}

/// Whether `pid` has a controlling terminal (libproc `e_tdev != NODEV`).
pub fn has_terminal(pid: u32) -> bool {
    let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as i32;
    // SAFETY: `info` is a properly sized, writable proc_bsdinfo.
    let written = unsafe {
        libc::proc_pidinfo(
            pid as i32,
            libc::PROC_PIDTBSDINFO,
            0,
            (&mut info as *mut libc::proc_bsdinfo).cast(),
            size,
        )
    };
    written == size && info.e_tdev != u32::MAX
}

/// Outer `.app` bundle of an executable path, if any.
pub fn bundle_of(exe: &str) -> Option<&str> {
    exe.find(".app/").map(|i| &exe[..i + 4])
}

fn info_plist(bundle: &Path) -> Option<plist::Dictionary> {
    plist::Value::from_file(bundle.join("Contents/Info.plist"))
        .ok()?
        .into_dictionary()
}

fn plist_string(dict: &plist::Dictionary, key: &str) -> Option<String> {
    dict.get(key)
        .and_then(plist::Value::as_string)
        .map(str::to_owned)
}

/// Caches bundle identifiers by bundle path.
#[derive(Default)]
pub struct BundleIdCache(HashMap<String, Option<String>>);

impl BundleIdCache {
    pub fn bundle_id_for_exe(&mut self, exe: &str) -> Option<String> {
        let bundle = bundle_of(exe)?;
        self.0
            .entry(bundle.to_owned())
            .or_insert_with(|| {
                info_plist(Path::new(bundle)).and_then(|d| plist_string(&d, "CFBundleIdentifier"))
            })
            .clone()
    }
}

fn candidate(bundle: &Path, running: bool) -> Option<AppCandidate> {
    let dict = info_plist(bundle)?;
    let name = plist_string(&dict, "CFBundleDisplayName")
        .or_else(|| plist_string(&dict, "CFBundleName"))
        .unwrap_or_else(|| caffeinate_core::rule::file_stem(&bundle.to_string_lossy()));
    // Skip background-only agents and helpers.
    let agent = dict
        .get("LSUIElement")
        .and_then(plist::Value::as_boolean)
        .unwrap_or(false)
        || dict
            .get("LSBackgroundOnly")
            .and_then(plist::Value::as_boolean)
            .unwrap_or(false);
    if agent && !running {
        return None;
    }
    Some(AppCandidate {
        name,
        bundle_id: plist_string(&dict, "CFBundleIdentifier"),
        path: bundle.to_string_lossy().into_owned(),
        running,
    })
}

fn app_dirs() -> Vec<std::path::PathBuf> {
    let mut dirs: Vec<std::path::PathBuf> = [
        "/Applications",
        "/Applications/Utilities",
        "/System/Applications",
        "/System/Applications/Utilities",
    ]
    .iter()
    .map(Into::into)
    .collect();
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(Path::new(&home).join("Applications"));
    }
    dirs
}

pub fn installed_apps() -> Vec<AppCandidate> {
    app_dirs()
        .iter()
        .filter_map(|dir| std::fs::read_dir(dir).ok())
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == "app"))
        .filter_map(|path| candidate(&path, false))
        .collect()
}

pub fn running_apps() -> Vec<AppCandidate> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let Ok(mut system) = System::new() else {
        return Vec::new();
    };
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
    );
    let mut seen = std::collections::HashSet::new();
    system
        .processes()
        .values()
        .filter_map(|p| p.exe().map(|e| e.to_string_lossy().into_owned()))
        .filter_map(|exe| {
            // Only the main executable of a bundle, not nested helpers.
            let bundle = bundle_of(&exe)?.to_owned();
            exe.strip_prefix(&format!("{bundle}/Contents/MacOS/"))?;
            seen.insert(bundle.clone()).then_some(bundle)
        })
        .filter(|bundle| {
            !bundle.starts_with("/System/Library/") && !bundle.starts_with("/Library/Apple/")
        })
        .filter_map(|bundle| candidate(Path::new(&bundle), true))
        .collect()
}

pub fn resolve_executable(wanted: &str) -> Option<ResolvedApp> {
    let bundles = running_apps().into_iter().chain(installed_apps());
    bundles
        .filter_map(|app| {
            let dict = info_plist(Path::new(&app.path))?;
            let exe = plist_string(&dict, "CFBundleExecutable")?;
            (exe.to_lowercase() == wanted).then_some(app)
        })
        .map(|app| ResolvedApp {
            name: app.name,
            bundle_id: app.bundle_id,
            path: Some(app.path),
        })
        .next()
}
