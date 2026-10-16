//! Aktualisierung aus dem Repository, aus dem die Anwendung gebaut wurde.
//!
//! Es gibt keine Releases. Die Anwendung kennt deshalb den Ordner, in dem sie
//! gebaut wurde, holt dort mit git den Stand eines Branches aus dem
//! Repository, baut neu, installiert und startet sich selbst neu. Das ist
//! genau der Weg, der von Hand in `CLAUDE.md` steht.
//!
//! Welcher Branch, waehlt der Nutzer. Ohne Wahl gilt der ausgecheckte. Bei
//! einem anderen wird vorher auf ihn gewechselt.
//!
//! Gezogen wird nur vorwaerts (`--ff-only`). Liegen im Ordner ungesicherte
//! Aenderungen oder lokale Commits, die das Repository noch nicht kennt, wird
//! nichts angefasst. Wer dort arbeitet, soll nicht von der Anwendung
//! ueberrascht werden.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use serde::Serialize;

/// Ordner der Kiste `src-tauri` zur Bauzeit. Das Repository liegt darueber.
const MANIFEST_DIR: &str = env!("CARGO_MANIFEST_DIR");

/// Hoechstens so viele Commit-Betreffe gehen an die Oberflaeche.
const MAX_LISTED_COMMITS: usize = 20;

/// Was die Suche nach einer Aktualisierung ergeben hat.
#[derive(Debug, Clone, Serialize)]
pub struct UpdateStatus {
    /// Ordner des Repositorys.
    pub source: String,
    /// Name des Repositorys bei git, meist `origin`.
    pub remote: String,
    /// Gerade ausgecheckter Branch.
    pub branch: String,
    /// Branch, von dem gezogen wird.
    pub target: String,
    /// Alle Branches im Repository.
    pub branches: Vec<String>,
    /// Commits auf dem Ziel, die der installierte Stand nicht hat.
    pub behind: usize,
    /// Commits des installierten Stands, die auf dem Ziel fehlen. Nur beim
    /// Wechsel des Branches, dann gehen sie mit dem Wechsel verloren.
    pub dropped: usize,
    /// Lokale Commits auf dem Ziel, die das Repository noch nicht hat.
    pub ahead: usize,
    /// Ungesicherte Aenderungen an verfolgten Dateien.
    pub dirty: bool,
    /// Betreffe der neuen Commits, neueste zuerst.
    pub commits: Vec<String>,
    /// Wann gesucht wurde, Sekunden seit 1970.
    pub checked_at: u64,
}

impl UpdateStatus {
    pub fn switches_branch(&self) -> bool {
        self.target != self.branch
    }

    /// Ob es etwas zu tun gibt.
    pub fn available(&self) -> bool {
        self.behind > 0 || self.switches_branch()
    }

    /// Warum nicht aktualisiert werden kann, oder `None`.
    pub fn blocker(&self) -> Option<String> {
        if self.dirty {
            return Some(format!(
                "Im Ordner {} gibt es ungesicherte Änderungen. Erst committen oder verwerfen.",
                self.source
            ));
        }
        if self.ahead > 0 {
            return Some(format!(
                "Auf {} liegen {} lokale Commits, die {}/{} noch nicht kennt. Erst pushen.",
                self.target, self.ahead, self.remote, self.target
            ));
        }
        None
    }
}

/// Ein Schritt der Aktualisierung, fuer die Fortschrittsanzeige.
#[derive(Debug, Clone, Serialize)]
pub struct UpdateProgress {
    pub step: usize,
    pub steps: usize,
    pub text: String,
}

/// Das Repository, aus dem gebaut wurde.
pub fn source_dir() -> Result<PathBuf, String> {
    let root = Path::new(MANIFEST_DIR)
        .parent()
        .ok_or_else(|| "Ordner des Repositorys unbekannt".to_string())?
        .to_path_buf();
    if !root.join(".git").exists() {
        return Err(format!("{} ist kein git-Repository mehr", root.display()));
    }
    Ok(root)
}

/// Holt den Stand des Repositorys und vergleicht ihn mit dem Ordner.
///
/// `target` ist der gewaehlte Branch, ohne Wahl der ausgecheckte. Ein Name,
/// den das Repository nicht kennt, wird abgelehnt.
pub fn check(target: Option<&str>) -> Result<UpdateStatus, String> {
    let root = source_dir()?;
    let git = |args: &[&str]| run_capture(&root, "git", args);

    let branch = git(&["rev-parse", "--abbrev-ref", "HEAD"])?;
    let remote = git(&["config", &format!("branch.{branch}.remote")]).unwrap_or_else(|_| "origin".into());
    git(&["fetch", "--quiet", "--prune", &remote])?;

    let prefix = format!("refs/remotes/{remote}");
    let branches: Vec<String> = git(&["for-each-ref", "--format=%(refname:lstrip=3)", &prefix])?
        .lines()
        .filter(|name| *name != "HEAD")
        .map(str::to_string)
        .collect();

    let target = target.unwrap_or(&branch).to_string();
    if !branches.contains(&target) {
        return Err(format!("Branch {target} gibt es in {remote} nicht"));
    }
    let tracked = format!("{remote}/{target}");

    let behind = count(&git(&["rev-list", "--count", &format!("HEAD..{tracked}")])?);
    let dropped = if target == branch {
        0
    } else {
        count(&git(&["rev-list", "--count", &format!("{tracked}..HEAD")])?)
    };
    // Lokale Commits auf dem Ziel, die nicht im Repository sind. Beim
    // ausgecheckten Branch ist das HEAD, sonst der lokale Branch, falls es ihn gibt.
    let local = if target == branch { "HEAD".to_string() } else { target.clone() };
    let ahead = git(&["rev-list", "--count", &format!("{tracked}..{local}")])
        .map(|text| count(&text))
        .unwrap_or(0);
    let dirty = !git(&["status", "--porcelain", "--untracked-files=no"])?.is_empty();
    let commits = git(&["log", "--format=%s", &format!("HEAD..{tracked}")])?
        .lines()
        .take(MAX_LISTED_COMMITS)
        .map(str::to_string)
        .collect();

    Ok(UpdateStatus {
        source: root.display().to_string(),
        remote,
        branch,
        target,
        branches,
        behind,
        dropped,
        ahead,
        dirty,
        commits,
        checked_at: now(),
    })
}

/// Wechselt bei Bedarf den Branch, zieht, baut und installiert. `report`
/// erfaehrt jeden Schritt.
///
/// Laeuft mehrere Minuten und gehoert deshalb in einen eigenen Faden. Die
/// Ausgabe aller Schritte landet in `update.log` im Ordner der Einstellungen,
/// bei einem Fehler steht dort, was schiefging.
pub fn install(target: Option<&str>, log_path: &Path, report: impl Fn(UpdateProgress)) -> Result<(), String> {
    let status = check(target)?;
    if let Some(blocker) = status.blocker() {
        return Err(blocker);
    }
    if !status.available() {
        return Err(format!("Auf {} gibt es nichts Neues", status.target));
    }

    let root = source_dir()?;
    // Leeren und danach nur anhaengen: die Werkzeuge schreiben ueber eigene
    // Dateizeiger in dieselbe Datei
    std::fs::File::create(log_path).map_err(|err| format!("{}: {err}", log_path.display()))?;
    let mut log = std::fs::OpenOptions::new()
        .append(true)
        .open(log_path)
        .map_err(|err| format!("{}: {err}", log_path.display()))?;
    let _ = writeln!(
        log,
        "Aktualisierung in {} von {}/{}, {} neue Commits",
        root.display(),
        status.remote,
        status.target,
        status.behind
    );

    let before = run_capture(&root, "git", &["rev-parse", "HEAD"])?;
    let steps = 5;
    let mut step = 0;
    let mut announce = |text: &str| {
        step += 1;
        let _ = writeln!(log, "\n== {step}/{steps} {text}");
        report(UpdateProgress { step, steps, text: text.to_string() });
    };

    announce("Neuen Stand holen");
    if status.switches_branch() {
        // Gibt es den Branch lokal nicht, legt `switch` ihn an und laesst ihn
        // dem gleichnamigen im Repository folgen
        run_logged(&root, "git", &["switch", &status.target], log_path)?;
    }
    run_logged(&root, "git", &["pull", "--ff-only", "--quiet"], log_path)?;

    // Neue Pakete fuer die Oberflaeche nur, wenn sich ihre Liste geaendert hat.
    // Sonst bliebe nach jedem Lauf eine veraenderte Sperrdatei zurueck.
    announce("Oberfläche bauen");
    let changed = run_capture(&root, "git", &["diff", "--name-only", &before, "HEAD"])?;
    if changed.lines().any(|file| file == "ui/package.json" || file == "ui/package-lock.json") {
        run_logged(&root, "npm", &["--prefix", "ui", "ci", "--no-audit", "--no-fund"], log_path)?;
    }
    run_logged(&root, "npm", &["--prefix", "ui", "run", "build"], log_path)?;

    // Sonst bettet Tauri die neue Oberflaeche nicht ein, siehe CLAUDE.md
    announce("Anwendung bauen");
    run_logged(&root, "touch", &["src-tauri/src/lib.rs", "src-tauri/build.rs"], log_path)?;
    run_logged(&root, "cargo", &["build", "--release", "-p", "urblightning"], log_path)?;

    announce("Installieren");
    run_logged(&root, "packaging/desktop/install.sh", &[], log_path)?;

    announce("Neu starten");
    Ok(())
}

/// Startet die installierte Fassung, sobald dieser Prozess beendet ist.
///
/// Sofort gestartet, wuerde sie die laufende Instanz finden und sich gleich
/// wieder beenden. Ein kleiner Wartevorgang uebernimmt das Warten.
pub fn relaunch_after_exit() -> Result<(), String> {
    let program = installed_program();
    let script = format!(
        "while kill -0 {pid} 2>/dev/null; do sleep 0.2; done; exec \"$0\"",
        pid = std::process::id()
    );
    Command::new("sh")
        .args(["-c", &script])
        .arg(&program)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|err| format!("Neustart nicht moeglich: {err}"))?;
    Ok(())
}

fn installed_program() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    home.join(".local/bin/urblightning")
}

/// Suchpfad fuer die Werkzeuge. Ueber den Autostart fehlen darin oft
/// `~/.cargo/bin` und `~/.local/bin`.
fn tool_path() -> std::ffi::OsString {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let mut paths: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).collect())
        .unwrap_or_default();
    for extra in [home.join(".cargo/bin"), home.join(".local/bin")] {
        if !paths.contains(&extra) {
            paths.push(extra);
        }
    }
    std::env::join_paths(paths).unwrap_or_default()
}

fn command(root: &Path, program: &str, args: &[&str]) -> Command {
    let mut command = Command::new(program);
    command
        .args(args)
        .current_dir(root)
        .env("PATH", tool_path())
        // git soll nie nach Zugangsdaten fragen, es gibt kein Terminal dafuer
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null());
    command
}

/// Fuehrt ein Werkzeug aus und liefert seine Ausgabe ohne Zeilenende.
fn run_capture(root: &Path, program: &str, args: &[&str]) -> Result<String, String> {
    let output = command(root, program, args)
        .output()
        .map_err(|err| format!("{program} nicht ausführbar: {err}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("{program} {}: {}", args.join(" "), stderr.trim()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// Fuehrt ein Werkzeug aus und haengt seine Ausgabe an das Protokoll an.
fn run_logged(root: &Path, program: &str, args: &[&str], log_path: &Path) -> Result<(), String> {
    let open_log = || {
        std::fs::OpenOptions::new()
            .append(true)
            .open(log_path)
            .map_err(|err| format!("{}: {err}", log_path.display()))
    };
    let status = command(root, program, args)
        .stdout(open_log()?)
        .stderr(open_log()?)
        .status()
        .map_err(|err| format!("{program} nicht ausführbar: {err}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "{program} {} ist fehlgeschlagen. Einzelheiten in {}",
            args.join(" "),
            log_path.display()
        ))
    }
}

fn count(text: &str) -> usize {
    text.trim().parse().unwrap_or(0)
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

/// Abstand zwischen zwei selbsttaetigen Suchen.
pub const CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);

/// Wartezeit nach dem Start bis zur ersten Suche. Gleich beim Anmelden ist das
/// Netz oft noch nicht da.
pub const FIRST_CHECK_DELAY: Duration = Duration::from_secs(60);

#[cfg(test)]
mod tests {
    use super::*;

    fn status(dirty: bool, ahead: usize) -> UpdateStatus {
        UpdateStatus {
            source: "/repo".into(),
            remote: "origin".into(),
            branch: "arbeit".into(),
            target: "arbeit".into(),
            branches: vec!["arbeit".into(), "main".into()],
            behind: 2,
            dropped: 0,
            ahead,
            dirty,
            commits: Vec::new(),
            checked_at: 0,
        }
    }

    #[test]
    fn local_work_blocks_the_update() {
        assert!(status(false, 0).blocker().is_none());
        assert!(status(true, 0).blocker().unwrap().contains("ungesicherte"));
        assert!(status(false, 3).blocker().unwrap().contains("3 lokale Commits"));
    }

    #[test]
    fn another_branch_is_always_something_to_do() {
        let mut same = status(false, 0);
        same.behind = 0;
        assert!(!same.available());

        let mut other = same.clone();
        other.target = "main".into();
        assert!(other.switches_branch());
        assert!(other.available());
    }

    #[test]
    fn the_repository_is_found_next_to_the_crate() {
        let root = source_dir().unwrap();
        assert!(root.join("src-tauri").is_dir());
    }

    #[test]
    fn tool_path_contains_cargo() {
        let path = tool_path();
        assert!(std::env::split_paths(&path).any(|entry| entry.ends_with(".cargo/bin")));
    }
}
