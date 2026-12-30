# Gray Haven

A side-scrolling horror shooter door for telnet BBSes, drawn in four grays: black, dark gray, light gray and white.
Six roads, six safe rooms, and a storm full of zombies, ghouls, werewolves, bats and one pale lady.

![Title screen](docs/title.png)
![Main Street](docs/main-street.png)
![The Alpha, by lightning](docs/alpha.png)

- Win32 (32-bit) door using `DOOR32.SYS`, built on [OpenDoors](https://github.com/SynchronetBBS/sbbs/tree/master/src/odoors)
- ANSI lightning, rain and thunder; 80x24, CP437 or UTF-8
- WAV sounds and held-key controls for callers whose SyncTERM supports them
- Survivors board and saved places; several nodes at once
- Optional InterBBS scoreboard: signed scores go straight to a web hub, no BBS mail (one command to join, see below)
- Practice window: run the program without a BBS

## InterBBS scores

Any board can share its scores on the Shadowscope hub, `https://games.shadowscope.org`, which is set up in `grayhaven.ini` already. Already joined with SS Crosswords? Copy its `ibbs.json` into this door's folder instead of joining again. One key serves every game. Otherwise, join once from the door's folder:

```
GRAYHAVEN.EXE --ibbs-join "Your BBS Name" "Your Handle"
```

That saves your board's private key as `ibbs.json`; keep it to yourself. Scores appear on the shared board once the hub's sysop approves you, so tell Captain Obvious you joined by leaving a message on bbs.shadowscope.com. Nothing is sent from a board that hasn't joined.

## More

This is a test release for a few boards. Download it from [Releases](../../releases). Setup for sysops is in [SYSOP.TXT](SYSOP.TXT). How the game plays, number by number, is in [MECHANICS.md](MECHANICS.md).

## Build

On Windows, with [Rust](https://rustup.rs) and the Visual Studio C++ build tools:

```
rustup target add i686-pc-windows-msvc
cargo win32
```

The door appears at `target/i686-pc-windows-msvc/release/grayhaven.exe`.
`cargo test` runs the quick tests, including a robot player that walks every road.

The WAV files in `sounds/` are built into the program. The ones here were made by the `make_sounds` example. The released program has recorded sounds from free sound sites instead, which are not in this repository. A build from this source plays the computer-made ones.

## Third-party code

- `vendor/odoors`: OpenDoors 6.30, unmodified, LGPL 2.1 or later ([licence](vendor/odoors/LICENSE))
- `vendor/miniquad`: miniquad 0.4.11 with small 32-bit Windows changes, MIT or Apache 2.0
- Rust libraries built into the program: [THIRD-PARTY.TXT](THIRD-PARTY.TXT)
