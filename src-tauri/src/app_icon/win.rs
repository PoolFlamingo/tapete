//! **Windows: the shortcuts in the theme color.** The window icon (`set_icon`) only reaches the
//! taskbar button while the app runs; the Start menu, the desktop and a pinned taskbar button
//! paint the icon of their `.lnk`, which by default is the one inside the `.exe`. Here each
//! shortcut that opens this app gets `IconLocation` = the color `.ico` (`app_data/app-icon/`, one
//! name per color, so that Explorer's icon cache sees a new file), and Explorer is told
//! (`SHChangeNotify`). With the factory colors they go back to the `.exe` icon.
//!
//! Only shortcuts whose target is this `.exe` and whose icon is the `.exe`'s, none, or one of ours
//! are touched: an icon the person chose is respected. A per-machine install leaves its shortcuts
//! where only an administrator writes: then saving fails and they keep the `.exe` icon.

use std::path::{Path, PathBuf};

use windows::core::{Interface, HSTRING};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED, STGM_READWRITE,
};
use windows::Win32::UI::Shell::{
    IShellLinkW, SHChangeNotify, ShellLink, SHCNE_ASSOCCHANGED, SHCNE_UPDATEITEM, SHCNF_IDLIST,
    SHCNF_PATHW,
};

/// How deep the folders are walked (the Start menu keeps the app in a subfolder at most).
const DEPTH: usize = 2;

/// The folders where Windows keeps the shortcuts of the person and of the machine.
pub fn shortcut_folders(roaming: &Path, desktop: Option<PathBuf>) -> Vec<PathBuf> {
    let mut v = vec![
        roaming.join(r"Microsoft\Windows\Start Menu\Programs"),
        roaming.join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar"),
    ];
    v.extend(desktop);
    if let Some(pd) = std::env::var_os("ProgramData") {
        v.push(PathBuf::from(pd).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    if let Some(public) = std::env::var_os("PUBLIC") {
        v.push(PathBuf::from(public).join("Desktop"));
    }
    v
}

/// Points every shortcut of this app in `folders` to `icon` (`None`: back to the `.exe` icon).
/// `ours`: the folders our `.ico` files live in (a shortcut pointing there is ours). Blocking:
/// call it from its own thread.
pub fn update_shortcuts(folders: &[PathBuf], exe: &Path, icon: Option<&Path>, ours: &[&Path]) {
    let mut links = Vec::new();
    for f in folders {
        collect_links(f, DEPTH, &mut links);
    }
    if links.is_empty() {
        return;
    }
    // SAFETY: COM is initialised for this thread only and released at the end; every interface
    // pointer is a `windows` smart pointer released on drop, before `CoUninitialize`.
    unsafe {
        let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let mut changed = false;
        for link in &links {
            match update_one(link, exe, icon, ours) {
                Ok(true) => {
                    changed = true;
                    let wide = HSTRING::from(link.as_os_str());
                    SHChangeNotify(
                        SHCNE_UPDATEITEM,
                        SHCNF_PATHW,
                        Some(wide.as_ptr().cast()),
                        None,
                    );
                }
                Ok(false) => {}
                Err(e) => tracing::warn!("could not change the shortcut icon: {e}"),
            }
        }
        if changed {
            // The Start menu and the taskbar keep their own icon cache: this makes them read again.
            SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
        }
        if init.is_ok() {
            CoUninitialize();
        }
    }
}

/// The `.lnk` files under `dir`, `depth` folders down at most.
fn collect_links(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let path = e.path();
        let Ok(kind) = e.file_type() else { continue };
        if kind.is_dir() && depth > 0 {
            collect_links(&path, depth - 1, out);
        } else if kind.is_file()
            && path
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("lnk"))
        {
            out.push(path);
        }
    }
}

/// Changes one shortcut's icon if it is ours. `Ok(true)` if it was saved.
unsafe fn update_one(
    link: &Path,
    exe: &Path,
    icon: Option<&Path>,
    ours: &[&Path],
) -> windows::core::Result<bool> {
    let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
    let file: IPersistFile = shell.cast()?;
    let wide = HSTRING::from(link.as_os_str());
    file.Load(&wide, STGM_READWRITE)?;
    let mut target = [0u16; 1024];
    shell.GetPath(&mut target, std::ptr::null_mut(), 0)?;
    let target = from_wide(&target);
    let mut current = [0u16; 1024];
    let mut index = 0i32;
    shell.GetIconLocation(&mut current, &mut index)?;
    let current = from_wide(&current);
    let wanted = icon.unwrap_or(exe);
    match super::shortcut_icon_change(&target, &current, exe, wanted, ours) {
        Some(new_icon) => {
            shell.SetIconLocation(&HSTRING::from(new_icon.as_os_str()), 0)?;
            file.Save(None, true)?;
            Ok(true)
        }
        None => Ok(false),
    }
}

/// A NUL-terminated wide string to a `String` (what is after the first NUL is left out).
fn from_wide(s: &[u16]) -> String {
    let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
    String::from_utf16_lossy(&s[..end])
}
