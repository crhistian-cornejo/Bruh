# The agents' computer

An isolated Linux, with a browser and a terminal, so agents can do things on real websites. The user watches it live in the **Computer** panel and can take control. Mac only, with Apple's [`container`](https://github.com/apple/container): `brew install container`.

## Parts

- `src/machine.rs`: makes the image, turns it on and off, and deletes it. One virtual machine per computer.
- `src/keeper.rs`: whose each one is, who is using it and when it sleeps (after ten idle minutes, with three on at most).
- `src/tools.rs`: the `computer` tool, and what each order goes through before it is done.
- `src/brake.rs`: what has to be asked before pressing.
- `src/rfb.rs`: the live screen, and the user's mouse and keyboard.
- `image/`: what is inside. `hand.py` drives the browser.
- In the app, `apps/desktop/src/computer/`: the panel and the cards.

Chats share one computer. Each agent of the team has its own. Sessions and files stay in `computadoras/`, inside Bruh's data folder.

## The brake

Each press takes two orders. The first, `aim`, says what is really under the pointer, with a mark. Bruh decides from that, not from what the model says, and asks if it looks like buying, publishing, sending, deleting or accepting. The second presses only if the mark is still the same. If the page changed while the user was thinking, nothing is pressed.

- It asks whatever the permission of the chat. Automations have nobody to ask, so they do not get through.
- The model's arguments are filtered: it cannot hand in the mark or the user's yes.
- Nothing is typed in password, card or code fields. `hand_over` asks the user to do it.
- The terminal is another user inside the machine. It cannot reach the browser, its screen or its sessions, and has no internet except for a command the user allows.
- The machine cannot reach the Mac or the home network.

**What it does not cover.** It looks at words, forms and prices. A button with an innocent name that buys behind the scenes can get through, so do not leave a card saved on the websites it uses.

## Test

```sh
cargo test -p bruh_computer
```

With a real machine, in a test folder:

```sh
BRUH_COMPUTER_TEST=/tmp/machine cargo test -p bruh_computer --test real -- --ignored --nocapture
```
