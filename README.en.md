# Chivato

[Léelo en español](README.md)

Chivato is an app for Windows 10 and 11 that shows the traffic of every program in real time, marks trackers (telemetry, advertising and analytics) in red and lets you block them. Every change can be undone.

"Chivato" is Spanish for "snitch".

![Chivato home screen with demo data](docs/home.png)

## Download

**[Download the installer](https://github.com/bogdanturcu13/Chivato/releases/latest/download/Chivato-Instalador.exe)** (Windows 10 and 11, 64-bit)

1. Open `Chivato-Instalador.exe` and accept the administrator prompt. The app needs it to see the traffic of every program and to use Windows Firewall.
2. It is not signed, so Windows may warn you the first time: "More info" and "Run anyway".
3. When it finishes, the app is in the Start menu. To update it, open the new installer: it closes the old version and keeps your settings, blocks and history.

When you close the window it keeps monitoring from the icon next to the clock. To quit, right-click the icon > **Quit Chivato**.

Uninstall it from **Settings > Apps**. It asks whether you also want to remove the blocks and leave Windows as it was.

**Without installing:** [Chivato.exe](https://github.com/bogdanturcu13/Chivato/releases/latest/download/Chivato.exe) runs on its own. Keep it in its own folder, not in Downloads: Windows can load libraries that sit next to a program.

The app tells you when there is a new version. It does not download or install it, and you can turn this off in **More > Settings**.

It is in English and Spanish: it uses your Windows language, and you can change it in **More > Settings**.

To try it with made-up data and without changing anything on your PC: `Chivato.exe --demo`.

### Verify the download

GitHub builds the installer and the executable from the code in this repository. You can check it with [GitHub CLI](https://cli.github.com):

```powershell
gh attestation verify Chivato-Instalador.exe --repo bogdanturcu13/Chivato
```

Or compare the output of `Get-FileHash Chivato-Instalador.exe` with `SHA256SUMS.txt`.

## What it does

| Tab | Contents |
| --- | --- |
| **Home** | How much is sent to trackers, which companies track you most, which apps use the network and recent activity. From here you can block a company or cut an app's internet |
| **Activity** | The destinations of every program, with new ones marked; a map with zoom, where clicking a country shows its destinations; and up to 30 days of history, compared with the previous period |
| **Protection** | Recommendations based on your PC's traffic, with a button to turn them on, and the list of what is blocked. Any block can be lifted for 10 minutes; then it comes back |

Under **More** you will find the settings, the button to cut off internet and your **home network**: which devices are there and, if you have [AdGuard Home](https://github.com/AdguardTeam/AdGuardHome), what they look up.

The app tells you if a Windows update turns off any protection.

![Chivato map with demo data](docs/map.png)

## How it works

- **See:** it uses ETW, the Windows event system. It installs no drivers. It records the program, the address and the size, and does not read the contents.
- **Block:** Windows Firewall rules and the `hosts` file.
- **Undo:** it saves the previous value of each setting before changing it. "Undo all changes" restores it.
- **Footprint:** a single process, about 50 MB of memory. No embedded browser.

Windows Update, Defender, the Store and your Microsoft account are not blocked.

## Limits

- If a browser uses its own encrypted DNS, it bypasses domain blocking. Protection has an option to make it use Windows DNS.
- On Windows Home and Pro you cannot go below the "required" data level, so the service is stopped and its outbound access is cut.
- The country is where the IP is registered and may not match where the server is.

## Build

You need Go, Rust (`x86_64-pc-windows-gnu`) and MinGW-w64. `./compilar.sh` leaves the executable in `target/x86_64-pc-windows-gnu/release/`. The installer is built with [Inno Setup](https://jrsoftware.org/isinfo.php) and `instalador/Chivato.iss`.

The engine is in Go (`motor/`) and the interface in Rust with egui (`src/`). Code and comments are in Spanish. Tests run on Windows with every change: real capture, blocking of apps and domains, and that each protection is applied and undone.

The [requirements](SPEC.md) are in Spanish.

## Privacy and license

It does not collect or send your data: no accounts, analytics or crash reports. Settings and history stay in `C:\ProgramData\Chivato\app`. It makes these connections:

- **Reverse DNS:** when it does not know the name of an IP, it asks the DNS server set in Windows.
- **Home network:** if you search for devices, it looks on your local network. If you set up AdGuard Home, it connects to the address you give it.
- **Updates:** it asks GitHub which version is the latest. You can turn this off.

To report a security issue: [SECURITY.md](SECURITY.md). License: [MIT](LICENSE). Third-party components: [LICENCIAS.txt](LICENCIAS.txt).
