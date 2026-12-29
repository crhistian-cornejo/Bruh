# Security

Bruh runs commands, reads files and can use the mouse and keyboard, so a flaw here matters.

## Report a vulnerability

Use **Security → Report a vulnerability** on GitHub, not a public issue. Say what you did, what happened and what someone could do with it. One person maintains the project, so an answer can take a few days.

Only the latest version gets fixes.

## What is protected, and what is not

### Permissions

- **Ask** checks with you before each change and command. **Automatic**, the default, asks only before actions it recognises as dangerous. It uses a list, and a list can miss a case. **Full access** asks only before paying.
- Automations run with full access. They do not stop to ask.
- Claude and Codex are kept inside the project folder by their own sandbox. On Windows, Claude has no sandbox.
- OpenCode has no sandbox. In Automatic it can run any command that is not on its blocked list. Use it only in folders you trust.
- Web pages, emails and files are marked as material, not orders. A model can still be fooled by what it reads. Use **Ask** with content you do not know.

### Your data

- Conversations are stored **unencrypted**, readable only by your system user. Another program running as you can read them.
- Voice service keys and saved passwords are in the system keychain. Agents never see a saved password.
- Each task gets a temporary pass to use Bruh's tools, in a file only your user can read. Another program running as you could read it while the task lasts.

### Phones

- The link is encrypted from end to end, and each side knows the other's key after pairing.
- **A newly paired phone starts with full access.** Lower it in **Settings → Remote access** if you want less.
- The computer's key for the link is kept in a file only your user can read, not in the keychain.
- While remote access is on, Bruh listens on a UDP port on all network interfaces. It is off until you turn it on.

### Builds

- Bruh is not signed or reviewed by Apple or Microsoft. Build it yourself, or download it only from this repository.
- WhatsApp support uses an unofficial client and is not included by default. See [bridges/whatsapp](bridges/whatsapp/README.md).
