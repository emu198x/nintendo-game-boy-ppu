# nintendo-game-boy-ppu

The Game Boy's picture processing unit, the DMG's and the Game Boy Color's, as
a Rust crate you can use on its own.

| Crate | Registry |
|---|---|
| [`emu198x-nintendo-game-boy-ppu`](https://github.com/emu198x/nintendo-game-boy-ppu/tree/main/crates/emu198x-nintendo-game-boy-ppu) | [crates.io](https://crates.io/crates/emu198x-nintendo-game-boy-ppu) |

Part of [Emu198x](https://emu198x.github.io/), a family of cycle-accurate
retro-computing emulators. The Game Boy and Game Boy Color machines use it.

## What it models

The crate is a pixel-FIFO renderer ticked once per dot. Mode 3 runs dot by
dot: the background and window fetcher, object fetch stalls, the SCX
fine-scroll discard and the shifter each read the registers on the dot the
hardware does. A write in the middle of a scanline therefore lands on the
right pixel.

- **Timing:** 456 dots per line, 154 lines, the STAT modes and the LYC
  match, and the VBlank and STAT interrupts as one-shot pulses the machine
  consumes and ORs into `IF`.
- **Background and window:** the fetcher, the 8-pixel FIFOs and window
  triggering.
- **Objects:** an OAM scan limited to 10 objects per line, and fetch stalls.
- **Output:** a 160 by 144 framebuffer of 2-bit shades after the palette. On
  a CGB it also gives RGB555 colours through eight background and eight
  object palettes, written through BCPS/BCPD and OCPS/OCPD.
- **CGB mode:** two 8 KiB VRAM banks, tile attributes, master priority in
  LCDC bit 0, and OAM-index ordering of objects. A CGB running a monochrome
  cartridge renders as a DMG, then looks each shade up in the CGB palettes.

The crate owns no bus. The machine hands it VRAM and OAM as slices, and
reads and writes its registers between ticks.

It models the DMG and the CGB. The source names one DMG model, DMG-B, for the
LY=153 behaviour, and the Mealybug results in the issue tracker refer to a
DMG-CPU B reference. Beyond that the source does not distinguish revisions,
and I have not checked whether others behave differently.

## Using it

```rust
use emu198x_nintendo_game_boy_ppu::Ppu;

let mut ppu = Ppu::new();
let vram = vec![0u8; 0x2000];
let oam = vec![0u8; 0xA0];

for _ in 0..456 {
    ppu.tick(&vram, &oam);
}

let shades: &[u8] = ppu.framebuffer();
```

The [API documentation](https://docs.rs/emu198x-nintendo-game-boy-ppu) is on
docs.rs.

## How it is checked

The tests in this repository are unit tests in
[`src/tests.rs`](https://github.com/emu198x/nintendo-game-boy-ppu/blob/main/crates/emu198x-nintendo-game-boy-ppu/src/tests.rs).
They cover line timing, STAT, LY, the interrupts, basic rendering, objects and
the window. Most name no source. Source comments say much of the mode-3
design follows SameBoy, Pan Docs and Gekkio's *Game Boy: Complete Technical
Reference*, but the tests here do not run those programs.

| Area | Checked against |
|---|---|
| Line timing, STAT, interrupts, rendering, objects, window | The tests name no source. |
| Readable LY on line 153 | SameBoy's DMG-B behaviour, as the test's comment says |
| Mid-line register timing (Mealybug Tearoom) | 24 images, in the machine crate rather than here. 23 match exactly, against the DMG-CPU B reference where there is one and DMG-blob otherwise ([emu198x#316](https://github.com/emu198x/emu198x/issues/316)) |

No test here compares the crate with a recording from a real Game Boy.

## Known accuracy bugs

Every Emu198x chip shares one issue tracker, in the
[emulator's repository](https://github.com/emu198x/emu198x/issues?q=is%3Aissue%20is%3Aopen%20label%3Achip%3Anintendo-game-boy-ppu),
where this chip's issues carry the `chip:nintendo-game-boy-ppu` label. This
list was last checked against it on 10 December 2026.

- **Four pixels wrong in one Mealybug test.** In `m3_lcdc_bg_en_change` the
  crate draws four dark pixels where the DMG-CPU B reference expects light
  ones, at x=0, y=19 to 22. The first pixel on the line uses the old BG_EN
  value, and the disable commits before the second. SameBoy produces the
  same four pixels.
  ([emu198x#316](https://github.com/emu198x/emu198x/issues/316))

## Uncertainties

These are places where I don't know that the crate is right.

- **Exactly when BG_EN is sampled.** The issue says neither the reference
  photos nor the agreement between emulators fixes the hardware's sampling
  edge. Settling it needs a controlled test program and measurements on
  identified DMG-CPU B hardware.
  ([emu198x#316](https://github.com/emu198x/emu198x/issues/316))
- **When a register write lands.** SameBoy and GateBoy, a gate-level DMG
  model, disagree. The crate follows GateBoy's timing for SCY and the LCDC
  bits the fetcher reads, and SameBoy's for the bits the shifter and window
  trigger read. The source says this renders seven Mealybug Tearoom ROMs as
  the DMG reference images do. It says GateBoy is one pixel out on three
  others.
- **Where mode 3 starts.** The source says SameBoy starts its pipeline five
  dots after STAT reports mode 3. The crate uses a start dot chosen so that
  Mealybug Tearoom's mid-line writes land on the pixels the DMG reference
  photos show.
- **Object fetch penalties.** They are bucketed estimates that match
  mooneye's mode-0 sprite interrupt timing cases. The source does not say
  they match hardware beyond that.

## Not modelled

- **The CGB's own mode-3 length.** The DMG object-penalty estimate is used.
- **CGB fetcher glitches.** SameBoy models `cgb_wx_glitch` and the CGB-D
  tile-select glitch. This crate does not.

## Reporting a difference from real hardware

Open an issue on
[emu198x/emu198x](https://github.com/emu198x/emu198x/issues/new/choose),
whether you use this crate on its own or inside the emulator. This
repository takes pull requests but not issues, so that every report is in
one place and nobody has to know which chip is at fault before filing.

The most useful reports name the Game Boy model and revision, include the
program or register sequence, and say what real hardware does and how you
know: a manual page, a recording, or a test from a suite such as Mealybug
Tearoom.

## Contributing

See the [contributing guide](https://github.com/emu198x/.github/blob/main/CONTRIBUTING.md).
A fix should cite the hardware source it follows and come with a test that
fails without it.

## Releases and licence

The crate is versioned on its own and bumps only when it changes; see the
[changelog](https://github.com/emu198x/nintendo-game-boy-ppu/blob/main/crates/emu198x-nintendo-game-boy-ppu/CHANGELOG.md).
Releases go through release-plz: merging its release pull request tags the
crate and publishes it.

Licensed GPL-2.0-or-later.
