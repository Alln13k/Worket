//! Detection of common editors. Windows: known install folders, PATH shims
//! (`code.cmd`) and the uninstall registry. Other OSes: PATH only (dev use).

use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};

use crate::database::new_id;
use crate::error::AppResult;

#[derive(Debug, Clone)]
pub struct Detected {
    pub kind: String,
    pub name: String,
    pub exe_path: PathBuf,
}

struct Known {
    kind: &'static str,
    name: &'static str,
    /// Relative to %LOCALAPPDATA%
    local: &'static [&'static str],
    /// Relative to %ProgramFiles%
    program_files: &'static [&'static str],
    /// Command names on PATH and the exe relative to the shim's folder.
    shims: &'static [(&'static str, &'static str)],
    #[cfg_attr(not(windows), allow(dead_code))]
    registry_name: &'static str,
    #[cfg_attr(not(windows), allow(dead_code))]
    exe_name: &'static str,
}

const KNOWN: &[Known] = &[
    Known {
        kind: "vscode",
        name: "VS Code",
        local: &["Programs/Microsoft VS Code/Code.exe"],
        program_files: &["Microsoft VS Code/Code.exe"],
        shims: &[("code.cmd", "../Code.exe")],
        registry_name: "Microsoft Visual Studio Code",
        exe_name: "Code.exe",
    },
    Known {
        kind: "cursor",
        name: "Cursor",
        local: &["Programs/cursor/Cursor.exe", "Programs/Cursor/Cursor.exe"],
        program_files: &["Cursor/Cursor.exe"],
        shims: &[("cursor.cmd", "../../../Cursor.exe")],
        registry_name: "Cursor",
        exe_name: "Cursor.exe",
    },
    Known {
        kind: "windsurf",
        name: "Windsurf",
        local: &["Programs/Windsurf/Windsurf.exe"],
        program_files: &["Windsurf/Windsurf.exe"],
        shims: &[],
        registry_name: "Windsurf",
        exe_name: "Windsurf.exe",
    },
    Known {
        kind: "sublime",
        name: "Sublime Text",
        local: &[],
        program_files: &[
            "Sublime Text/sublime_text.exe",
            "Sublime Text 3/sublime_text.exe",
        ],
        shims: &[],
        registry_name: "Sublime Text",
        exe_name: "sublime_text.exe",
    },
    Known {
        kind: "notepadpp",
        name: "Notepad++",
        local: &[],
        program_files: &["Notepad++/notepad++.exe"],
        shims: &[],
        registry_name: "Notepad++",
        exe_name: "notepad++.exe",
    },
];

fn push_unique(out: &mut Vec<Detected>, kind: &str, name: &str, p: PathBuf) {
    if p.is_file() && !out.iter().any(|d| d.kind == kind) {
        out.push(Detected {
            kind: kind.into(),
            name: name.into(),
            exe_path: p,
        });
    }
}

/// Looks in the standard install folders. Parameters are injectable for tests.
pub fn known_windows_locations(
    local_app_data: Option<&Path>,
    program_files: Option<&Path>,
    path_dirs: Option<&[PathBuf]>,
) -> Vec<Detected> {
    let mut out = vec![];
    for k in KNOWN {
        if let Some(base) = local_app_data {
            for rel in k.local {
                push_unique(&mut out, k.kind, k.name, base.join(rel));
            }
        }
        if let Some(base) = program_files {
            for rel in k.program_files {
                push_unique(&mut out, k.kind, k.name, base.join(rel));
            }
        }
        if let Some(dirs) = path_dirs {
            for (shim, exe_rel) in k.shims {
                for d in dirs {
                    if d.join(shim).is_file() {
                        let candidate = normalize(&d.join(exe_rel));
                        push_unique(&mut out, k.kind, k.name, candidate);
                    }
                }
            }
        }
    }
    out
}

fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

#[cfg(windows)]
fn registry_locations(out: &mut Vec<Detected>) {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;
    let roots = [
        (
            HKEY_CURRENT_USER,
            r"Software\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            HKEY_LOCAL_MACHINE,
            r"Software\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            HKEY_LOCAL_MACHINE,
            r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
    ];
    for (hive, path) in roots {
        let Ok(key) = RegKey::predef(hive).open_subkey(path) else {
            continue;
        };
        for sub in key.enum_keys().flatten() {
            let Ok(app) = key.open_subkey(&sub) else {
                continue;
            };
            let Ok(display): Result<String, _> = app.get_value("DisplayName") else {
                continue;
            };
            let location: Option<String> = app.get_value("InstallLocation").ok();
            for k in KNOWN {
                if display.starts_with(k.registry_name) {
                    if let Some(loc) = &location {
                        push_unique(out, k.kind, k.name, Path::new(loc).join(k.exe_name));
                    }
                }
            }
        }
    }
}

/// Every editor found on this machine.
pub fn detect_all() -> Vec<Detected> {
    let path_dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    #[allow(unused_mut)]
    let mut out = known_windows_locations(
        dirs::data_local_dir().as_deref(),
        std::env::var_os("ProgramFiles")
            .map(PathBuf::from)
            .as_deref(),
        Some(&path_dirs),
    );
    #[cfg(windows)]
    registry_locations(&mut out);
    #[cfg(not(windows))]
    for (kind, name, bin) in [
        ("vscode", "VS Code", "code"),
        ("cursor", "Cursor", "cursor"),
    ] {
        for d in &path_dirs {
            push_unique(&mut out, kind, name, d.join(bin));
        }
    }
    out
}

/// Adds newly detected editors and refreshes the path of known ones.
/// A user-removed editor comes back only when detection runs again by request.
pub fn sync(c: &Connection, found: &[Detected]) -> AppResult<()> {
    for d in found {
        let exe = d.exe_path.to_string_lossy().into_owned();
        let existing: Option<String> = c
            .query_row(
                "SELECT id FROM applications WHERE kind=?1 AND detected=1",
                [&d.kind],
                |r| r.get(0),
            )
            .optional()?;
        match existing {
            Some(id) => {
                c.execute(
                    "UPDATE applications SET exe_path=?2 WHERE id=?1",
                    params![id, exe],
                )?;
            }
            None => {
                c.execute(
                    "INSERT INTO applications(id, name, kind, exe_path, args, detected, position)
                     VALUES (?1,?2,?3,?4,'[\"{path}\"]',1,(SELECT COALESCE(MAX(position),-1)+1 FROM applications))",
                    params![new_id(), d.name, d.kind, exe],
                )?;
            }
        }
    }
    Ok(())
}
