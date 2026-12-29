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
- A newly paired phone can read and write: see conversations, send messages, start tasks and stop them. **It cannot approve permissions or change settings until you allow it** on the computer, with one click when it pairs or later in **Settings → Remote access**. Phones paired before this change keep the access they had.
- Writing is already a lot: a task sent from a phone works with the permissions you have chosen on the computer.
- The computer's private key for the link is in the system keychain. The key of earlier versions is moved there without changing it, so paired phones keep working, and is taken out of its file only after reading it back.
- If the keychain fails, the key stays in a file only your user can read, and Bruh tells you. It also stays in that file when you run Bruh with a data folder of your own (`BRUH_NATIVE_HOME`).
- Backups of the data folder made before the move still contain the key. Delete them if you no longer need them.
- While remote access is on, Bruh listens on a UDP port on all network interfaces. It is off until you turn it on.

### Builds

- Bruh is not signed or reviewed by Apple or Microsoft. Build it yourself, or download it only from this repository.
- WhatsApp support uses an unofficial client and is not included by default. See [bridges/whatsapp](bridges/whatsapp/README.md).
