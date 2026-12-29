# The relay

It joins the phone and the computer when they are on different networks and Tailscale is not set up. It is a Cloudflare Worker, your own, that passes packets from one to the other.

- **It cannot read anything.** What goes through is the same QUIC with TLS 1.3 as the direct line, and the keys are only at the two ends. Whoever controls the relay can cut the line, count packets and see which IP addresses they come from. Nothing more.
- **It only opens your rooms.** `ROOMS` says which. If it is empty, it opens none. The computer proves that the room is its own.
- **It is the long way round.** The phone tries the home network and Tailscale first, and only uses the relay if they do not answer.
- It stores nothing and writes no logs.

## Set it up

1. In Bruh, open Settings › Remote access, turn on "Follow your agents from your phone" and press "Copy the room".
2. From this folder, `npx wrangler login`. If the browser does not come back in time, `npx wrangler login --device`.
3. From this folder, `npx wrangler deploy --var ROOMS:<the room>`. Separate several computers with commas. This keeps the room out of the repository. Pass it every time you deploy, because without it the relay opens no room.
4. In Bruh, under "Away from home", type the name the deploy gives, such as `bruh-relevo.your-account.workers.dev`, and press "Save".

A paired phone learns the address the next time it connects at home. A new one gets it in its pairing code.

## What it costs

While the computer is idle, the Worker sleeps with the line open. In use, the free plan gives 100,000 requests a day and counts 20 incoming messages as one ([pricing](https://developers.cloudflare.com/durable-objects/platform/pricing/)). Check the page, as these numbers can change.

## Try it without deploying

In one terminal, from the root of the repository:

```sh
cargo run -p bruh_link --example relay room /tmp/key.json          # prints the room
```

In a second one, from `services/relay`:

```sh
npx wrangler dev --local --port 8799 --var ROOMS:<the room>
```

In the first one:

```sh
cargo run -p bruh_link --example relay 127.0.0.1:8799 /tmp/key.json
```
