// The entries of the changelog, newest first: a selection of ../../../../CHANGELOG.md in fewer words. `scene` is the piece that is seen
// (components/Entry.astro), and `hue` turns the light behind it.
export const entries = [
  {
    id: 'call-with-at', date: '2026-12-31', version: 'Unreleased', scene: 'mentions', title: 'Call an agent by its name',
    says: ['Type @ and an agent becomes a pill of its own colour, with its face and its name. It looks the same in the message field, in what you send and in the answers, and one keystroke erases it.', 'The same list has your conversations and your connectors, so a request can say who does it, where the work is and where it goes.'],
    also: ['The chat of an agent has a guide at its right edge: a line for each message of yours, and a click takes you there.', 'An answer lists only the code that agent touched.', 'An agent can have a geometric body: twelve shapes, in every colour.'],
  },
  {
    id: 'automations', date: '2026-12-31', version: 'Unreleased', scene: 'automations', hue: -38, title: 'Automations that keep to themselves',
    says: ['Automations now work behind the chat of their agent. You read what they found, under the name of the automation, and a single line for all the times in a row with nothing new.', 'While one runs you see it over the message field, where you can stop it, and you can go on talking with the agent.'],
    also: ['The files of the project are in the side panel, as a tree that follows the disk and marks what is new or changed in git.', 'Bruh takes less from the computer: the icon in the Dock no longer moves while he works.'],
  },
  {
    id: 'web-apps', date: '2026-12-31', version: 'Unreleased', scene: 'browser', hue: 20, title: 'Ask for a web app and it comes working',
    says: ['Ask any model for a web app and you get it running: dependencies installed, its server on, open in the browser of Bruh and checked there, with a real picture of it in the answer.'],
    also: ['The picture a model takes of a page is right with the browser closed too.', 'The models of Perplexity can work on your computer, in a conversation with full access.', 'This website is new, with the app itself in its opening.'],
  },
  {
    id: 'groups', date: '2026-12-30', version: 'Unreleased', scene: 'group', title: 'Put your agents in a group',
    says: ['A group has a name, a cover with the faces of its members and a chat. Everyone answers, or only the one you choose, who asks the others for help. With @ you speak to one alone.'],
    also: ['Agents are alive when they rest: they look around, blink or hop when the pointer comes near.', 'No face looks sad any more, on the computer or on the phone.'],
  },
  {
    id: 'canvas', date: '2026-12-30', version: 'Unreleased', scene: 'canvas', hue: -38, title: 'A canvas in every conversation',
    says: ['Turn the canvas on beside the permissions and ask in the chat. The model researches, writes notes and draws on the same surface, with a named cursor on the part each one is doing. The first strokes come in a few seconds.', 'Then change it by hand: words, colours, space and shape of any part. Take it away as a React project, a picture or a PDF.'],
    also: ['Nineteen materials, all vectors, from meshes and auroras to halftones.', 'The canvas measures each design and says what is wrong: text cut, type too small, corners that do not follow each other.', 'Try a design on a phone, a tablet and a computer at once.'],
  },
  {
    id: 'subagents', date: '2026-12-30', version: 'Unreleased', scene: 'together', title: 'See your subagents at work',
    says: ['Bruh types at his keyboard while they work, looks at the one that is stuck and is glad when they end. One bar says how many are done, and each subagent opens its own chat, with a way back.'],
    also: ['Bruh connects to your own Perplexity, with no API key, and any model can hand it a research.', 'Results are grouped by what they are, with every version kept.', 'Cloning from GitHub is a small card beside the menu of projects.'],
  },
  {
    id: 'dictation', date: '2026-12-29', version: 'Unreleased', scene: 'voice', title: 'Dictation that understands code',
    says: ['Dictation knows the files, functions and parameters of the project in front. It writes them as they are spelled and shows each one as a chip that you can correct before it is written.'],
    also: ['The code an agent reads and changes is seen as it happens, line by line.', 'Name a conversation with @ and the model can read it, write to it and wait for it.', 'Each answer says how many tokens it took.'],
  },
  {
    id: 'spreadsheets', date: '2026-12-29', version: 'Unreleased', scene: 'budget', hue: 28, title: 'Spreadsheets, filled in',
    says: ['The model proposes the cells, with where each value comes from and what is missing, and you see them in the sheet with every total worked out. The file changes only when you press Apply, and Undo gives it back as it was.'],
    also: ['A new panel searches all the documents of a project at once, also scanned pages, and opens each result at its place.', 'The key that pairs phones is kept in the system keychain, and a new phone cannot approve until you allow it.'],
  },
  {
    id: 'v0-0-1', date: '2026-12-29', version: 'Version 0.0.1', scene: 'app', hue: -20, title: 'Bruh is public',
    says: ['The first public version: a desktop app for Mac and Windows with Claude, ChatGPT, Gemini, Grok, Devin and OpenCode, each through its own command-line program and your own account.'],
    also: ['Agents with their own role, model, folder, permissions and daily limit.', 'Git worktrees, change review, undo by reply and a page for pull requests.', 'Terminal, browser, canvas, automations, documents with citations, voice and music.', 'iPhone and Android apps to follow and answer from the phone.'],
  },
];
