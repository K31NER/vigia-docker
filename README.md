<p align="center">
  <img src="assets/icono-vigia.png" width="112" alt="Vigía Docker logo">
</p>

<h1 align="center">Vigía Docker</h1>

<p align="center">A floating notch for Windows that watches Docker Desktop's disk and compacts it when you close Docker.</p>

<p align="center"><b>English</b> · <a href="README.es.md">Español</a></p>

<p align="center">
  <a href="https://github.com/K31NER/vigia-docker/releases/latest"><img src="https://img.shields.io/github/v/release/K31NER/vigia-docker?style=flat" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue?style=flat" alt="MIT license"></a>
  <a href="#requirements"><img src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D4?style=flat" alt="Windows 10 and 11"></a>
  <a href="#build-from-source"><img src="https://img.shields.io/badge/Rust-2024-DEA584?style=flat&logo=rust&logoColor=white" alt="Rust, 2024 edition"></a>
</p>

Manage Docker visually without opening Docker Desktop, and keep its disk from growing out of control: Docker's virtual
disk in WSL (`docker_data.vhdx`) grows but never shrinks by itself. *Vigía* is Spanish for "watchman" or "lookout".

The app's interface is in Spanish only. This page gives the Spanish name of each button in parentheses.

<p align="center">
  <img src="docs/capturas/nivel-3-tarjeta.png" width="760" alt="The open card with the summary: disk, RAM, CPU, cleanup buttons and the last compaction">
</p>

## Features

- **A notch at the top center of the screen**, like the one on a Mac, with three levels:
  1. **Pill**: just the status ("Docker encendido", Docker is on), or a red warning if you go over the limit.
  2. **Indicators**: disk usage against a limit (15 GB by default), plus WSL's RAM and CPU. It goes back to the pill when
     the mouse leaves (3 s by default, up to 60 s, or turned off).
  3. **Card** with four tabs, described below.

  With Docker off, a small pill remains. Click it for the **Turn on Docker** (*Encender Docker*) button.
- **The card** has four tabs:
  - **Summary** (*Resumen*): disk, RAM and CPU; delete the build cache or unused images; close Docker and compact, or just
    close it without compacting.
  - **Containers** (*Contenedores*): grouped by Compose project. Start, stop or restart a container, or start and stop the
    whole group. Published ports open in the browser with one click, and each container has its **logs** in a floating
    window (last 200 lines, refreshed automatically, with a copy button).
  - **Space** (*Espacio*): images, volumes and networks, one list at a time. Images and volumes show their size, and each
    image shows its **language logo** (Python, Node, Go, Rust, Java, .NET, PHP, Ruby, PostgreSQL, MySQL, Redis, MongoDB,
    Nginx, or the Docker whale if it isn't recognized). The language comes from the image's variables (`PYTHON_VERSION`,
    `PG_MAJOR`…), so it also works with your own images; without them, it comes from the image name. You can only delete
    what no container uses, with a second click to confirm. **Locked** volumes can never be deleted from here. The padlock
    locks a volume by its exact name; for a prefix, add an entry such as `miproyecto_*` to `protegidos` in `config.json`.
  - **Settings** (*Ajustes*): the limit, the safety margin, restart to compact, compact when Docker closes, **Notch ›**
    (pill mode, return time and showing it at startup) and hide.
- **Compacts by itself when you close Docker** if there are more than 3 GB to recover. While Docker is open it runs
  `fstrim` inside Docker, so that compacting really recovers the space.
- **Scrolling lists**: Containers shows the height of 5 groups and Space shows 7 rows. Use the mouse wheel for the rest;
  the notch doesn't grow even with 15 projects.
- **Warns you if a container crashes**: if it exits with an error or runs out of memory (not when you stop it), the pill
  turns amber and shows its name. It listens to Docker's events through its pipe instead of polling every few seconds.
- **Compaction history** in the summary: a small before-and-after chart.
- **Ctrl + Alt + D** opens and closes the notch from any window.
- **Warns you if you go over the limit**: the pill gets a red outline and a short message.
- **Safety margin** (5 GB by default): if the disk goes over limit + margin, a window with a 60 s countdown appears in the
  center of the screen. Unless you cancel, it clears the build cache, closes Docker, compacts, and opens it again with the
  containers that were running. You can turn this off in Settings.
- **Hide** (*Ocultar*) keeps it out of sight until Docker opens again. Double-clicking the `.exe` brings it back at once.
- **Stays out of the way at startup**: it starts in the background, and the notch appears when you open Docker,
  double-click the program or press Ctrl + Alt + D. You can change this in *Ajustes › Notch › Mostrar al encender el PC*.
- **Careful with your data**: it never deletes containers. The only thing it deletes by itself is the build cache, and only
  in the restart described above. Images, volumes and networks are deleted only when you ask, and only if no container uses
  them.
- **Lightweight**: a native Windows window with per-pixel transparency and no graphics engine (~12 MB of RAM; the
  background watcher, ~8 MB). The container list is only queried while it is visible.

## Screenshots

| Level 1 · idle with Docker on | Level 2 · indicators |
|---|---|
| ![Pill that says "Docker encendido"](docs/capturas/nivel-1-pastilla.png) | ![Disk, RAM and CPU](docs/capturas/nivel-2-indicadores.png) |
| **Over the limit: red outline** | **Over limit + margin: compaction warning** |
| ![Pill with a red outline](docs/capturas/aviso-tope.png) | ![Window with a countdown](docs/capturas/aviso-compactar.png) |

The screenshots use demo data (`VIGIA_DEMO`) on a generic background. The card at the top of this page was captured before
the Space tab was added.

## Install

### Requirements

- Windows 10 or 11, 64-bit.
- Docker Desktop on WSL 2, version 4.37 or later (the first with the `docker desktop start` and `stop` commands), with its
  disk in the default location: `%LOCALAPPDATA%\Docker\wsl\disk\docker_data.vhdx`.
- A Windows account with administrator rights, to install it.

### Download

1. Download `Vigia-Docker-<version>-x64.exe` from the
   [latest release](https://github.com/K31NER/vigia-docker/releases/latest). There is no separate installer: the program
   installs itself.
2. Open PowerShell and run this, with the version you downloaded. Windows will ask for administrator permission:

   ```powershell
   Start-Process "$env:USERPROFILE\Downloads\Vigia-Docker-0.1.1-x64.exe" -ArgumentList "--instalar" -Verb RunAs -Wait
   ```

3. Open the installed copy:

   ```powershell
   & "C:\Program Files\VigiaDocker\Vigia Docker.exe"
   ```

The file is not signed, so SmartScreen may warn you. If you trust the download, choose **More info → Run anyway**. To check
it first, compare the output of `Get-FileHash` with `SHA256SUMS.txt` from the same release.

`--instalar` copies the program to `C:\Program Files\VigiaDocker`, creates the scheduled task that compacts the disk (so it
doesn't ask for permission every time) and makes the watcher start with Windows from there. It shows no message when it
finishes. It must run as administrator: from a normal terminal without `-Verb RunAs`, it does nothing.

**Without installing**, double-clicking the downloaded file opens the notch and lets you manage Docker, but it can't compact
the disk or start with Windows. You can install it later from the notch, with Docker open: **Settings → Grant permission**
(*Ajustes → Dar permiso*). The copy that was already open keeps running until you sign out of Windows.

### Update and uninstall

To update, run `--instalar` again with the new version, then sign out of Windows and back in.

To uninstall, this removes the scheduled task and the startup entry:

```powershell
Start-Process "C:\Program Files\VigiaDocker\Vigia Docker.exe" -ArgumentList "--desinstalar" -Verb RunAs -Wait
```

Then sign out, sign back in and delete `C:\Program Files\VigiaDocker`. Settings are kept in `%APPDATA%\VigiaDocker`. The
compaction log is `C:\Program Files\VigiaDocker\compactar.log`.

### Build from source

You need [Rust](https://rustup.rs) 1.88 or later with the MSVC build tools:

```powershell
cargo build --release
Start-Process ".\target\release\vigia-docker.exe" -ArgumentList "--instalar" -Verb RunAs -Wait
& "C:\Program Files\VigiaDocker\Vigia Docker.exe"
```

Run the tests with `cargo test`.

## How it compacts

1. It waits 15 seconds after Docker closes, so that Docker releases the disk.
2. If another WSL distribution is open, it waits and shows a notice. Otherwise it runs `wsl --shutdown`.
3. The scheduled task runs `diskpart` as administrator: it attaches the disk as read-only, runs `compact vdisk` and detaches
   it.

This shrinks the disk file. It does not delete anything inside it.

## Security

Compaction runs as administrator without asking (scheduled task), so that part is locked down:

- The program run by the task lives in Program Files, where only an administrator can write. If launched from another
  folder, it refuses to compact.
- `diskpart`, `schtasks` and `reg` are called by their path in System32; they are not looked up in the current folder or the
  PATH.
- The disk path is requested from Windows (not from environment variables) and validated, and the script goes straight to
  diskpart with no temporary files.
- The elevated compaction does not write to user folders: it signals that it finished with a Windows event, and the watcher,
  without elevated permissions, saves the result.

Two more things worth knowing:

- During installation, also as administrator, the task definition is written to a file in `C:\Program Files\VigiaDocker`,
  where only an administrator can change it, and deleted right away. If it can't be written there, the task isn't created.
- To run `fstrim` and measure the disk, it starts a temporary **privileged** container from the `alpine` image, which Docker
  downloads if you don't have it. It does this when Docker opens, about every 10 minutes, after a cleanup and before an
  automatic restart.

## Code

| File | Contents |
|---|---|
| `src/main.rs` | Startup modes: notch, watcher, install and compact |
| `src/vigilante.rs` | Background process: opens the notch and decides when to compact |
| `src/tareas.rs` | Installation, scheduled task and compaction with `diskpart` |
| `src/sistema.rs` | Everything that touches Windows, WSL and Docker |
| `src/datos.rs`, `src/eventos.rs` | Data and commands for Docker, and crash detection |
| `src/panel.rs`, `src/vistas/` | The notch window and each of its views |
| `src/config.rs` | Settings and shared state |

## Credits

- Whale in the icon: [Kubai Icons](https://github.com/kubai087/kubai-icons) (MIT).
- Language logos: [Simple Icons](https://simpleicons.org) (CC0 1.0). Trademarks belong to their owners.
- Indicator icons: [Material Icons](https://github.com/google/material-design-icons) by Google (Apache 2.0).

This is an independent project, not affiliated with Docker, Inc.

## License

[MIT](LICENSE)
