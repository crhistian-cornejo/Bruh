# WhatsApp bridge

Optional. A separate program, `bruh-whatsapp`, that keeps a WhatsApp line open for Bruh's inbox. It links to your phone as another device and keeps the messages in Bruh's data folder.

**Read this first.** This is an unofficial client. It is not made or approved by WhatsApp. Using it may break WhatsApp's terms and get your number banned. Use it at your own risk.

## It is not included by default

A normal build does not build it or put it in the app. To put it inside, from the root of the repository:

```sh
scripts/build.sh --whatsapp         # Mac
scripts/build.sh debug --whatsapp   # Mac, debug build
```

```powershell
.\scripts\build.ps1 -WhatsApp       # Windows
```

The installer scripts take the same option: `scripts/installer.sh --whatsapp` and `scripts\installer.ps1 -WhatsApp`.

## Publishing it apart

The program can also stay out of the app and be downloaded when somebody links WhatsApp.

1. `scripts/extra.sh <https://folder>` (or `scripts\extra.ps1`) packs it and writes a file in [publicado](publicado/README.md). It uploads nothing.
2. Upload the `.gz` to that folder.
3. Build the app. While the file for your machine exists, a release build knows the address and checksum, leaves the program out and downloads it on linking. A debug build still needs `--whatsapp` or `-Debug -WhatsApp`.

So if `publicado` has a file for your machine, release builds offer WhatsApp without any option. Delete the file to build without it.
