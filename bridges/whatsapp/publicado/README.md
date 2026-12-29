# Where the WhatsApp program is published

One file per machine (`mac-aarch64`, `mac-x86_64`, `windows-x86_64`), with three lines written by `scripts/extra.sh` or `scripts/extra.ps1`:

```
BRUH_WHATSAPP_URL=https://…
BRUH_WHATSAPP_SHA256=…
BRUH_WHATSAPP_SIZE=…
```

The build scripts read these files, so keep the name of this folder.

- Upload the `.gz` first and then build the app. Bruh only accepts the file with that checksum.
- If `bridges/whatsapp/` changes, pack and publish it again.
- Do not delete or replace a published `.gz`. Older versions of Bruh still ask for theirs.

More in the [README](../README.md).
