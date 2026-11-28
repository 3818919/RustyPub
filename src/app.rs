use crate::{
    gfx::Graphics,
    pubfile::{Kind, PubFile},
    schema,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tao::window::Window;

#[derive(Clone, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
struct Settings {
    gfx: PathBuf,
    pubs: PathBuf,
    export: PathBuf,
}

pub type SharedGraphics = Arc<Mutex<Graphics>>;

pub struct Editor {
    settings_path: PathBuf,
    settings: Settings,
    pubs: Option<Vec<PubFile>>,
    pub graphics: SharedGraphics,
    startup_error: Option<String>,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Action {
    Init,
    Dirty,
    Browse {
        title: String,
        current: PathBuf,
    },
    Settings {
        paths: SettingsInput,
        discard: bool,
    },
    SetText {
        tab: usize,
        id: usize,
        chant: bool,
        value: String,
    },
    SetNumber {
        tab: usize,
        id: usize,
        index: usize,
        value: u32,
    },
    Add {
        tab: usize,
        duplicate: Option<usize>,
    },
    Delete {
        tab: usize,
        id: usize,
    },
    Export {
        destination: Option<PathBuf>,
        overwrite: bool,
    },
    Website,
}

#[derive(Deserialize)]
pub struct SettingsInput {
    gfx: String,
    pubs: String,
    export: String,
}

impl From<SettingsInput> for Settings {
    fn from(paths: SettingsInput) -> Self {
        Self {
            gfx: paths.gfx.trim().into(),
            pubs: paths.pubs.trim().into(),
            export: paths.export.trim().into(),
        }
    }
}

impl Editor {
    pub fn new() -> Self {
        let settings_path = directories::ProjectDirs::from("info", "Vexx", "RustyPub")
            .map(|paths| paths.config_dir().join("settings.json"))
            .unwrap_or_else(|| PathBuf::from("rustypub-settings.json"));
        let (settings, mut startup_error) = match fs::read(&settings_path) {
            Ok(bytes) => match serde_json::from_slice::<Settings>(&bytes) {
                Ok(settings) => (settings, None),
                Err(error) => (
                    Settings::default(),
                    Some(format!("Couldn't read settings · {error}")),
                ),
            },
            Err(error) if error.kind() == io::ErrorKind::NotFound => (Settings::default(), None),
            Err(error) => (
                Settings::default(),
                Some(format!("Couldn't open settings · {error}")),
            ),
        };
        let pubs = match load_pubs(&settings.pubs) {
            Ok(pubs) => pubs,
            Err(error) => {
                startup_error = Some(error.to_string());
                None
            }
        };
        let graphics = if settings.gfx.as_os_str().is_empty() {
            Graphics::default()
        } else {
            Graphics::load(&settings.gfx, 1)
        };
        Self {
            settings_path,
            settings,
            pubs,
            graphics: Arc::new(Mutex::new(graphics)),
            startup_error,
        }
    }

    fn document(&self) -> Value {
        json!({
            "records": self.pubs.as_ref().map(|files| files.iter().map(PubFile::views).collect::<Vec<_>>()),
            "dirty": self.dirty()
        })
    }

    fn gfx_info(&self) -> Value {
        let graphics = self.graphics.lock().unwrap();
        json!({ "generation": graphics.generation, "files": graphics.files(), "resources": graphics.index(), "errors": graphics.errors })
    }

    pub fn dirty(&self) -> bool {
        self.pubs
            .as_ref()
            .is_some_and(|files| files.iter().any(PubFile::changed))
    }

    fn pub_mut(&mut self, tab: usize) -> io::Result<&mut PubFile> {
        self.pubs
            .as_mut()
            .and_then(|files| files.get_mut(tab))
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Open the PUB directory in Settings first.",
                )
            })
    }

    /**
     * Validates and persists path changes before applying them in memory.
     * Reloading PUBs requires confirmation when there are unexported edits.
     */
    fn settings(&mut self, paths: Settings, discard: bool) -> io::Result<Value> {
        let reload_pubs = self.settings.pubs != paths.pubs || self.pubs.is_none();
        if reload_pubs && self.dirty() && !discard {
            return Ok(json!({ "confirm_discard": true }));
        }
        for (label, folder) in [("GFX", &paths.gfx), ("Export", &paths.export)] {
            if !folder.as_os_str().is_empty() && !folder.is_dir() {
                return Err(io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("{label} folder could not be opened."),
                ));
            }
        }
        let pubs = if reload_pubs {
            load_pubs(&paths.pubs)?
        } else {
            None
        };
        let generation = self.graphics.lock().unwrap().generation;
        let thumbnails = if self.settings.gfx != paths.gfx || generation == 0 {
            Some(if paths.gfx.as_os_str().is_empty() {
                Graphics::empty(generation + 1)
            } else {
                Graphics::load(&paths.gfx, generation + 1)
            })
        } else {
            None
        };
        if let Some(folder) = self
            .settings_path
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
        {
            fs::create_dir_all(folder)?;
        }
        let temporary = self
            .settings_path
            .with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&temporary, serde_json::to_vec_pretty(&paths)?)?;
        if let Err(error) = fs::rename(&temporary, &self.settings_path) {
            let _ = fs::remove_file(&temporary);
            return Err(error);
        }
        self.settings = paths;
        if reload_pubs {
            self.pubs = pubs;
            self.startup_error = None;
        }
        if let Some(graphics) = thumbnails {
            *self.graphics.lock().unwrap() = graphics;
        }
        Ok(
            json!({ "settings": self.settings, "gfx": self.gfx_info(), "document": reload_pubs.then(|| self.document()) }),
        )
    }

    pub fn act(
        &mut self,
        action: Action,
        window: &Window,
    ) -> Result<Value, Box<dyn std::error::Error>> {
        let result = match action {
            Action::Init => json!({
                "settings": self.settings,
                "gfx": self.gfx_info(),
                "document": self.document(),
                "startup_error": self.startup_error,
                "version": env!("CARGO_PKG_VERSION"),
                "schema": Kind::ALL.map(|kind| schema::fields(kind)),
            }),
            Action::Dirty => json!({ "dirty": self.dirty() }),
            Action::Browse { title, current } => {
                json!({ "path": folder_dialog(window, &title, &current)? })
            }
            Action::Settings { paths, discard } => self.settings(paths.into(), discard)?,
            Action::SetText {
                tab,
                id,
                chant,
                value,
            } => {
                let record = self.pub_mut(tab)?.set_string(id, chant, &value)?;
                json!({ "record": record, "dirty": self.dirty() })
            }
            Action::SetNumber {
                tab,
                id,
                index,
                value,
            } => {
                let record = self.pub_mut(tab)?.set_number(id, index, value)?;
                json!({ "record": record, "dirty": self.dirty() })
            }
            Action::Add { tab, duplicate } => {
                let record = self.pub_mut(tab)?.add(duplicate)?;
                json!({ "record": record, "dirty": self.dirty() })
            }
            Action::Delete { tab, id } => {
                let record = self.pub_mut(tab)?.delete(id)?;
                json!({ "record": record, "dirty": self.dirty() })
            }
            Action::Export {
                destination,
                overwrite,
            } => {
                let folder = match destination {
                    Some(path) => path,
                    None if !self.settings.export.as_os_str().is_empty() => {
                        self.settings.export.clone()
                    }
                    None => match folder_dialog(window, "Export PUB files", &self.settings.pubs)? {
                        Some(path) => path,
                        None => return Ok(json!({ "cancelled": true })),
                    },
                };
                let files = self
                    .pubs
                    .as_mut()
                    .ok_or("Open the PUB directory in Settings first.")?;
                if !overwrite
                    && Kind::ALL
                        .iter()
                        .any(|kind| folder.join(kind.file()).symlink_metadata().is_ok())
                {
                    return Ok(json!({ "confirm_overwrite": folder }));
                }
                export_files(&folder, files, overwrite)?;
                for file in files {
                    file.exported();
                }
                json!({ "exported": folder, "dirty": false })
            }
            Action::Website => {
                #[cfg(target_os = "linux")]
                let command = "xdg-open";
                #[cfg(target_os = "macos")]
                let command = "open";
                #[cfg(target_os = "windows")]
                let command = "explorer.exe";
                std::process::Command::new(command)
                    .arg("https://vexx.info")
                    .spawn()?;
                json!({})
            }
        };
        Ok(result)
    }
}

fn load_pubs(folder: &Path) -> io::Result<Option<Vec<PubFile>>> {
    if folder.as_os_str().is_empty() {
        return Ok(None);
    }
    Kind::ALL
        .into_iter()
        .map(|kind| PubFile::load(kind, folder))
        .collect::<io::Result<_>>()
        .map(Some)
}

/**
 * Stages the four PUBs and backs up existing files before publishing any of them.
 * The staging directory also prevents concurrent exports to the same destination.
 * On a write failure, restores files already replaced and removes new files.
 */
fn export_files(folder: &Path, files: &[PubFile], overwrite: bool) -> io::Result<()> {
    use std::io::Write;
    let staging = folder.join(".rustypub-export");
    fs::create_dir(&staging).map_err(|error| {
        if error.kind() == io::ErrorKind::AlreadyExists {
            io::Error::new(
                error.kind(),
                format!(
                "An export is active or was interrupted. Check {} for staged files and backups.",
                staging.display()
            ),
            )
        } else {
            error
        }
    })?;
    let mut originals = Vec::new();
    let mut committed = 0;
    let result = (|| -> io::Result<()> {
        for (kind, file) in Kind::ALL.into_iter().zip(files) {
            let name = kind.file();
            let target = folder.join(name);
            let previous = match target.symlink_metadata() {
                Ok(metadata) if metadata.is_file() && overwrite => {
                    fs::copy(&target, staging.join(format!("{name}.backup")))?;
                    true
                }
                Ok(_) => {
                    return Err(io::Error::new(
                        io::ErrorKind::AlreadyExists,
                        format!("Can't replace {}.", target.display()),
                    ))
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => false,
                Err(error) => return Err(error),
            };
            originals.push(previous);
            let mut staged = fs::File::create(staging.join(name))?;
            staged.write_all(&file.encode())?;
            staged.sync_all()?;
        }
        for (kind, previous) in Kind::ALL.into_iter().zip(&originals) {
            let name = kind.file();
            if *previous {
                fs::rename(staging.join(name), folder.join(name))?;
            } else {
                install_new_file(&staging.join(name), &folder.join(name))?;
            }
            committed += 1;
        }
        Ok(())
    })();
    if let Err(error) = result {
        for (kind, previous) in Kind::ALL.into_iter().zip(originals).take(committed).rev() {
            let name = kind.file();
            let target = folder.join(name);
            let restored = if previous {
                fs::rename(staging.join(format!("{name}.backup")), &target)
            } else {
                fs::remove_file(&target)
            };
            if let Err(restore_error) = restored {
                return Err(io::Error::other(format!(
                    "{error}. Rollback failed ({restore_error}). Backups are in {}.",
                    staging.display()
                )));
            }
        }
        let _ = fs::remove_dir_all(&staging);
        return Err(error);
    }
    let _ = fs::remove_dir_all(staging);
    Ok(())
}

/**
 * Installs a staged file only if its destination is still free. Falls back to
 * an exclusive copy for filesystems that do not support hard links.
 */
fn install_new_file(staged: &Path, target: &Path) -> io::Result<()> {
    match fs::hard_link(staged, target) {
        Ok(()) => return Ok(()),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => return Err(error),
        Err(_) => {}
    }
    let mut source = fs::File::open(staged)?;
    let mut destination = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(target)?;
    let result = io::copy(&mut source, &mut destination).and_then(|_| destination.sync_all());
    drop(destination);
    if result.is_err() {
        fs::remove_file(target)?;
    }
    result
}

#[cfg(target_os = "linux")]
fn folder_dialog(window: &Window, title: &str, current: &Path) -> io::Result<Option<PathBuf>> {
    use gtk::prelude::*;
    use tao::platform::unix::WindowExtUnix;
    let dialog = gtk::FileChooserNative::new(
        Some(title),
        Some(window.gtk_window()),
        gtk::FileChooserAction::SelectFolder,
        Some("Select"),
        Some("Cancel"),
    );
    if current.is_dir() {
        dialog.set_current_folder(current);
    }
    let selection = (dialog.run() == gtk::ResponseType::Accept)
        .then(|| dialog.filename())
        .flatten();
    dialog.destroy();
    Ok(selection)
}

#[cfg(target_os = "windows")]
fn folder_dialog(_: &Window, title: &str, current: &Path) -> io::Result<Option<PathBuf>> {
    use std::os::windows::process::CommandExt;
    let output = std::process::Command::new("powershell.exe")
        .creation_flags(0x0800_0000)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-STA",
            "-Command",
            r#"
            [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
            Add-Type -AssemblyName System.Windows.Forms
            $dialog = New-Object System.Windows.Forms.FolderBrowserDialog
            $dialog.Description = $env:RUSTYPUB_DIALOG_TITLE
            $dialog.SelectedPath = $env:RUSTYPUB_DIALOG_FOLDER
            if ($dialog.ShowDialog() -eq 'OK') { [Console]::Write($dialog.SelectedPath) }
        "#,
        ])
        .env("RUSTYPUB_DIALOG_TITLE", title)
        .env("RUSTYPUB_DIALOG_FOLDER", current)
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ));
    }
    let path = String::from_utf8(output.stdout).map_err(io::Error::other)?;
    Ok((!path.is_empty()).then(|| path.into()))
}

#[cfg(target_os = "macos")]
fn folder_dialog(_: &Window, title: &str, current: &Path) -> io::Result<Option<PathBuf>> {
    let script = r#"
on run arguments
    set heading to item 1 of arguments
    try
        if item 2 of arguments is "" then
            set chosen to choose folder with prompt heading
        else
            set chosen to choose folder with prompt heading default location (POSIX file (item 2 of arguments))
        end if
        return POSIX path of chosen
    on error number -128
        return ""
    end try
end run
    "#;
    let initial = if current.is_dir() {
        current
    } else {
        Path::new("")
    };
    let output = std::process::Command::new("osascript")
        .args(["-e", script, title])
        .arg(initial)
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ));
    }
    let path = String::from_utf8(output.stdout).map_err(io::Error::other)?;
    let path = path.strip_suffix('\n').unwrap_or(&path);
    Ok((!path.is_empty()).then(|| path.into()))
}
