# Rusty Suite Installer

Install, update and remove every program of the **Rusty Suite** from one window.

*Français plus bas.*

## Features

- Lists the programs published by `rusty-suite` on GitHub that have a ready release,
  with their version, description and available languages.
- **Install** or **update** the programs you choose; **uninstall** them just as easily.
- Each download is checked: release present, Windows binary available, size and
  SHA-256 checksum verified before the program is installed.
- The language chosen in the installer is written into the settings of each installed
  program.
- Optional shortcuts: desktop and Start menu.
- The installer updates itself (checked download, automatic rollback if the new version
  does not start).
- 7 languages, Rusty Suite interface.

## Where things go

| What | Folder |
|---|---|
| Programs | `%LOCALAPPDATA%\Programs\rusty-suite\<program>` (no administrator rights needed) |
| Program data | `<program>-data` next to each program (portable programs) |
| Installation record | `%APPDATA%\rusty-suite\<program>\install.json` (version, path, date) |

Uninstalling removes the program, its data and its shortcuts.

The installer itself creates **nothing next to its executable**:

| What | Where |
|---|---|
| Kept: language choice, update setting, log, own update backup | `%LOCALAPPDATA%\rusty-suite\suite_install\` (Linux: `$XDG_DATA_HOME` or `~/.local/share/rusty-suite/suite_install/`) |
| Temporary: downloads, certificates | `<temp>/rusty-suite-install-<pid>/`, deleted when the installer closes (leftovers of an interrupted run are removed at the next start) |

There is no installer-side list of what was installed: each program keeps its own
`install.json`. An old `suite_install-data` folder next to the executable is migrated
(settings, languages, log) and deleted at startup.

## Notes

- The program list is built in (extended by at most one optional GitHub API call).
  Latest versions and files come from the GitHub web pages (`releases/latest`,
  `releases/download`, `SHA256SUMS`), not from the API limited to 60 requests per hour.
  Each address is requested once per run. If GitHub still limits requests, a message
  asks to retry later and the programs already checked can be installed.
- No personal data is collected or sent. The only network access is GitHub
  (program list, releases, language files).

## Licence

GNU GPL v3 or later.

## For developers

```powershell
cargo run              # development build
cargo build --release  # optimised build
cargo test             # tests (network tests: cargo test -- --ignored)
```

Source layout: `src/main.rs` (window and screens), `src/github.rs` (GitHub API),
`src/screens/` (language, licence, program list, progress), `src/install/` (install and
uninstall, paths, shortcuts, certificates), `lang/` (language packs).

---

# Installeur Rusty Suite (français)

Installez, mettez à jour et désinstallez tous les programmes de la **Rusty Suite**
depuis une seule fenêtre.

- Liste des programmes publiés par `rusty-suite` qui ont une version prête.
- Installation, mise à jour, désinstallation ; téléchargements vérifiés (SHA-256).
- La langue choisie est reprise par chaque programme installé.
- Raccourcis Bureau et menu Démarrer au choix.
- Programmes installés dans `%LOCALAPPDATA%\Programs\rusty-suite`, sans droits
  administrateur ; leurs données dans `<programme>-data` à côté de chacun.
- Aucune donnée personnelle collectée ; seul accès réseau : GitHub.
