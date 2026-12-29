# README animations

They show the real app with made-up data. When a screen changes, record its animation again.

All commands run from the root of the repository. Once:

```sh
python3 -m venv ~/Library/Caches/bruh-build/grabar && ~/Library/Caches/bruh-build/grabar/bin/pip install pillow numpy
```

Then:

```sh
CARGO_TARGET_DIR=~/Library/Caches/bruh-build/native cargo build -p bruh-native --features puppet
~/Library/Caches/bruh-build/grabar/bin/python tools/recordings/record.py chat backgrounds
```

- `scenes/<name>.bruh` is the script of each one. With no names, all are recorded. [record.py](record.py) explains its own orders.
- The result goes to [docs/images/features](../../docs/images/features).
- A `--release` build is smoother and records much faster. Set `BRUH_APP` to choose which program to use.
- The window is 964 × 640 points, so the clicks of a script use those points.
- Look at the result before you keep it. The `@` list shows your installed apps as soon as you type a letter, and the terminal shows the name of your computer.
- The two pictures of the main README are made by [hero.py](hero.py).
- The phone ones are made by [phone.py](phone.py) from a video of the simulator or the emulator. It needs ffmpeg.
