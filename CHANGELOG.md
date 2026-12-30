# Changelog

Changes in each version, newest first. Versions follow [Semantic Versioning](https://semver.org). While they start with 0, anything can change.

## Unreleased

- Dictation understands code. It knows the files, functions and parameters of the project in front, writes them as they are spelled and shows each one as a chip you can correct before it is written, and that stays a chip in the message field. A glow rises through the field when it is written.
- The code an agent reads and changes is seen as it happens: the file goes by line by line, stops where it changes, and the change is written there as fast as it comes. With the next step it folds into its row, with the lines that came and went. Codex and Grok show it as they write. From Antigravity, OpenCode and Devin, that hand each change over whole, and from the scripts that change files in the terminal, it is written one change after another.
- Each answer says how many tokens it took, beside its actions. Rest the pointer on it for new, cached and written ones.
- A conversation without a folder has no Environment column, and its side panel is only for results.
- A new conversation in a project starts with Environment closed, even if it was open in the one before.
- Drag a conversation from the bar to the message field, or name it with @, and the model can read it, write to it and wait for it. When the other one finishes, the one that was waiting goes on by itself with what it left done. While it waits, a card says for whom and lets you stop waiting.
- A spreadsheet is filled in inside Bruh. The model proposes the cells, with where each value comes from and what is missing, and you see them in the sheet with every total already worked out. The file changes only when you press Apply, and Undo gives it back as it was. You can also write in the cells yourself, formulas included.
- The documents of a project are all read and kept ready on your computer: PDF, spreadsheets, Word, presentations, books and texts, also scanned pages. The new Documents panel searches all of them at once, without minding accents or how the thousands are written, and opens each result at its place.
- When a conversation is compacted, by itself or because you asked, a line marks the place and says how much room it left. While it happens, the chat says so.
- Buttons, switches, tabs, fields, menus, cards, progress bars, arrows and spinners are the same components in every screen. Arrows that used to jump now turn, and the progress of a download slides instead of jumping.
- Settings moved from the bottom bar to the menu of Bruh's logo.
- The key that pairs phones is kept in the system keychain, and a new phone cannot approve until you allow it.

## 0.0.1

The first public version.

- Desktop app for Mac and Windows, with Claude, ChatGPT, Gemini, Grok, Devin and OpenCode through their own command-line programs.
- Agents with their own role, model, folder, permissions and daily token limit.
- Git worktrees, change review, undo by reply and a page for pull requests.
- Terminal, browser with a design mode, canvas, automations, documents with citations, voice and music.
- iPhone and Android apps to follow and answer from the phone.
- The interface in Spanish, English and Chinese.

[What each one does](docs/features.md).
