//! PPU integration tests — drive the full pipeline via `tick`.

use super::*;

const VRAM_SIZE: usize = 0x2000;
const OAM_SIZE: usize = 0xA0;

fn blank_vram() -> Vec<u8> {
    vec![0; VRAM_SIZE]
}

fn blank_oam() -> Vec<u8> {
    vec![0; OAM_SIZE]
}

fn run_dots(ppu: &mut Ppu, vram: &[u8], oam: &[u8], dots: u32) {
    for _ in 0..dots {
        ppu.tick(vram, oam);
    }
}

// -- Timing -----------------------------------------------------------

#[test]
fn dmg_cpu_oam_row_crosses_into_visible_lines_and_ends_before_mode_three() {
    let vram = blank_vram();
    let oam = blank_oam();
    let mut ppu = Ppu::new_post_bootrom_with_phase(153, 448);
    assert_eq!(ppu.dmg_oam_cpu_row(), None);
    run_dots(&mut ppu, &vram, &oam, 4);
    assert_eq!(ppu.dmg_oam_cpu_row(), Some(8));
    run_dots(&mut ppu, &vram, &oam, 4);
    assert_eq!(ppu.dmg_oam_cpu_row(), Some(16));
    run_dots(&mut ppu, &vram, &oam, 68);
    assert_eq!(ppu.dmg_oam_cpu_row(), Some(152));
    run_dots(&mut ppu, &vram, &oam, 4);
    assert_eq!(ppu.dmg_oam_cpu_row(), None);
    assert_eq!(ppu.mode(), 2);

    let mut ppu = Ppu::new_post_bootrom_with_phase(143, 452);
    assert_eq!(ppu.dmg_oam_cpu_row(), None);
    ppu.write_lcdc(0);
    assert_eq!(ppu.dmg_oam_cpu_row(), None);
    ppu.write_lcdc(0x81);
    assert_eq!(ppu.dmg_oam_cpu_row(), None);
}

#[test]
fn ly_increments_every_456_dots() {
    let mut ppu = Ppu::new();
    let vram = blank_vram();
    let oam = blank_oam();
    run_dots(&mut ppu, &vram, &oam, 456);
    assert_eq!(ppu.ly, 1);
}

#[test]
fn ly_wraps_at_154() {
    let mut ppu = Ppu::new();
    let vram = blank_vram();
    let oam = blank_oam();
    run_dots(&mut ppu, &vram, &oam, 456 * 154);
    assert_eq!(ppu.ly, 0);
}

#[test]
fn frame_ready_set_at_start_of_vblank() {
    let mut ppu = Ppu::new();
    let vram = blank_vram();
    let oam = blank_oam();
    run_dots(&mut ppu, &vram, &oam, 456 * 144 + 1);
    assert_eq!(ppu.ly, 144);
    assert!(ppu.consume_frame_ready());
    assert!(!ppu.consume_frame_ready(), "consume clears the latch");
}

#[test]
fn vblank_irq_latches_once_per_frame() {
    let mut ppu = Ppu::new();
    let vram = blank_vram();
    let oam = blank_oam();
    run_dots(&mut ppu, &vram, &oam, 456 * 144 + 1);
    assert!(ppu.consume_vblank_irq());
    assert!(!ppu.consume_vblank_irq());
    // Continue to the next VBlank.
    run_dots(&mut ppu, &vram, &oam, 456 * 154);
    assert!(ppu.consume_vblank_irq());
}

#[test]
fn mode_transitions_within_a_visible_scanline() {
    let mut ppu = Ppu::new();
    let vram = blank_vram();
    let oam = blank_oam();
    assert_eq!(ppu.mode(), 2, "starts in OAM scan");
    run_dots(&mut ppu, &vram, &oam, 80);
    assert_eq!(ppu.mode(), 3, "after OAM scan, pixel transfer");
}

#[test]
fn lcd_off_freezes_timing() {
    let mut ppu = Ppu::new();
    let vram = blank_vram();
    let oam = blank_oam();
    ppu.write_lcdc(0); // disable
    run_dots(&mut ppu, &vram, &oam, 1000);
    assert_eq!(ppu.ly, 0);
    assert_eq!(ppu.dot, 0);
}

#[test]
fn turning_lcd_back_on_resumes_from_zero() {
    let mut ppu = Ppu::new();
    let vram = blank_vram();
    let oam = blank_oam();
    run_dots(&mut ppu, &vram, &oam, 100);
    ppu.write_lcdc(0);
    run_dots(&mut ppu, &vram, &oam, 1000);
    assert_eq!(ppu.ly, 0);
    ppu.write_lcdc(0x91);
    run_dots(&mut ppu, &vram, &oam, 456);
    assert_eq!(ppu.ly, 1);
}

// -- STAT register ---------------------------------------------------

#[test]
fn read_stat_reports_current_mode() {
    let mut ppu = Ppu::new();
    let vram = blank_vram();
    let oam = blank_oam();
    assert_eq!(ppu.read_stat() & 0b11, 2);
    run_dots(&mut ppu, &vram, &oam, 80);
    assert_eq!(ppu.read_stat() & 0b11, 3);
}

#[test]
fn read_stat_reports_lyc_match() {
    let mut ppu = Ppu::new();
    let vram = blank_vram();
    let oam = blank_oam();
    ppu.lyc = 5;
    run_dots(&mut ppu, &vram, &oam, 456 * 5);
    assert_eq!(ppu.ly, 5);
    assert_ne!(ppu.read_stat() & 0x04, 0, "LYC coincidence flag set");
}

#[test]
fn write_stat_only_keeps_writable_bits() {
    let mut ppu = Ppu::new();
    ppu.write_stat(0xFF);
    // Only bits 3-6 are writable; mode + LYC bits are computed.
    assert_eq!(ppu.read_stat() & stat::WRITABLE_MASK, stat::WRITABLE_MASK);
}

#[test]
fn stat_irq_fires_on_lyc_match_when_enabled() {
    let mut ppu = Ppu::new();
    let vram = blank_vram();
    let oam = blank_oam();
    ppu.lyc = 5;
    ppu.write_stat(stat::LYC_ENABLE);
    let _ = ppu.consume_stat_irq();
    run_dots(&mut ppu, &vram, &oam, 456 * 5);
    assert_eq!(ppu.ly, 5);
    assert!(ppu.consume_stat_irq(), "STAT IRQ should fire on LYC match");
    assert!(!ppu.consume_stat_irq(), "consume clears the latch");
}

#[test]
fn stat_irq_does_not_fire_when_lyc_enable_clear() {
    let mut ppu = Ppu::new();
    let vram = blank_vram();
    let oam = blank_oam();
    ppu.lyc = 5;
    let _ = ppu.consume_stat_irq();
    run_dots(&mut ppu, &vram, &oam, 456 * 6);
    assert!(!ppu.consume_stat_irq());
}

#[test]
fn stat_irq_fires_on_mode1_entry() {
    let mut ppu = Ppu::new();
    let vram = blank_vram();
    let oam = blank_oam();
    ppu.write_stat(stat::MODE1_ENABLE);
    let _ = ppu.consume_stat_irq();
    run_dots(&mut ppu, &vram, &oam, 456 * 144 + 1);
    assert!(ppu.consume_stat_irq(), "STAT mode-1 IRQ at VBlank entry");
}

// -- Pixel rendering -------------------------------------------------

#[test]
fn renders_solid_index_one_when_tile_bytes_set_low_only() {
    // Tile 0 row 0: low=0xFF, high=0x00 → every pixel = index 1.
    let mut vram = blank_vram();
    vram[0] = 0xFF;
    vram[1] = 0x00;
    // Tile map at $9800 ($1800 in VRAM offset) defaults to all zeros
    // so every cell points at tile 0.

    let mut ppu = Ppu::new();
    let oam = blank_oam();
    ppu.lcdc = 0x91;
    ppu.bgp = 0xE4; // identity palette
    ppu.scx = 0;
    ppu.scy = 0;

    run_dots(&mut ppu, &vram, &oam, 456);

    let fb = ppu.framebuffer();
    assert_eq!(fb[0], 1, "leftmost pixel of line 0");
    assert_eq!(fb[79], 1);
    assert_eq!(fb[159], 1, "rightmost pixel of line 0");
}

#[test]
fn bg_disable_forces_color_zero() {
    let mut vram = blank_vram();
    vram[0] = 0xFF;
    vram[1] = 0x00;

    let mut ppu = Ppu::new();
    let oam = blank_oam();
    ppu.lcdc = 0x90; // LCD on, BG off
    ppu.bgp = 0xE4;

    run_dots(&mut ppu, &vram, &oam, 456);

    let fb = ppu.framebuffer();
    assert_eq!(fb[0], 0, "BG disabled pixels read as palette[0]");
}

#[test]
fn apply_palette_decodes_each_slot() {
    // BGP = 0b11_10_01_00 → identity: index N maps to shade N.
    assert_eq!(apply_palette(0xE4, 0), 0);
    assert_eq!(apply_palette(0xE4, 1), 1);
    assert_eq!(apply_palette(0xE4, 2), 2);
    assert_eq!(apply_palette(0xE4, 3), 3);
    // Inverse palette.
    let inverted = 0b0001_1011;
    assert_eq!(apply_palette(inverted, 0), 3);
    assert_eq!(apply_palette(inverted, 3), 0);
}

// -- Sprites ---------------------------------------------------------

#[test]
fn sprite_overlays_bg_when_priority_clear() {
    let mut vram = blank_vram();
    // BG tile 0: every pixel = index 1.
    vram[0] = 0xFF;
    vram[1] = 0x00;
    // Sprite tile 1: every pixel = index 3 (low = high = 0xFF).
    vram[16] = 0xFF;
    vram[17] = 0xFF;

    let mut oam = blank_oam();
    // Sprite at screen (0, 0) = OAM (16, 8). Tile 1, attr 0 (no
    // priority, OBP0).
    oam[0] = 16;
    oam[1] = 8;
    oam[2] = 1;
    oam[3] = 0;

    let mut ppu = Ppu::new();
    ppu.lcdc = 0x93; // LCD on, BG on, sprites on
    ppu.bgp = 0xE4;
    ppu.obp0 = 0xE4;

    run_dots(&mut ppu, &vram, &oam, 456);

    let fb = ppu.framebuffer();
    // First 8 pixels: sprite covers them (index 3 → shade 3).
    assert_eq!(fb[0], 3, "sprite pixel overrides BG");
    // Pixel 8: sprite ends, back to BG.
    assert_eq!(fb[8], 1, "BG resumes past the sprite");
}

#[test]
fn sprite_priority_lets_bg_show_when_attr_bit_7_set_and_bg_nonzero() {
    let mut vram = blank_vram();
    vram[0] = 0xFF;
    vram[1] = 0x00; // BG = index 1 everywhere
    vram[16] = 0xFF;
    vram[17] = 0xFF; // sprite = index 3

    let mut oam = blank_oam();
    oam[0] = 16;
    oam[1] = 8;
    oam[2] = 1;
    oam[3] = 0x80; // BG-priority bit set

    let mut ppu = Ppu::new();
    ppu.lcdc = 0x93;
    ppu.bgp = 0xE4;
    ppu.obp0 = 0xE4;

    run_dots(&mut ppu, &vram, &oam, 456);

    let fb = ppu.framebuffer();
    assert_eq!(fb[0], 1, "BG wins because BG index != 0");
}

// -- Window ---------------------------------------------------------

#[test]
fn window_disabled_does_not_advance_window_y() {
    let mut ppu = Ppu::new();
    let vram = blank_vram();
    let oam = blank_oam();
    ppu.lcdc = 0x91; // window disabled
    run_dots(&mut ppu, &vram, &oam, 456 * 50);
    assert_eq!(ppu.m3.window_y, 0xFF, "no window line has been drawn");
}

#[test]
fn window_enable_with_wy_zero_advances_window_y() {
    let mut vram = blank_vram();
    // Tile 0 row 0: low=0xFF, high=0x00 — index 1 everywhere.
    vram[0] = 0xFF;
    vram[1] = 0x00;
    let oam = blank_oam();

    let mut ppu = Ppu::new();
    ppu.lcdc = 0xB1; // LCD on, window enable, BG enable
    ppu.bgp = 0xE4;
    ppu.wx = 7; // window starts at x = 0
    ppu.wy = 0;

    run_dots(&mut ppu, &vram, &oam, 456 * 5);
    assert!(
        ppu.m3.window_y != 0xFF && ppu.m3.window_y >= 1,
        "window_y should have advanced"
    );
}

// SameBoy DMG-B's readable LY=153 interval lasts four LCD dots, while
// the remainder of that scanline stays in mode 1. Internal LY stays 153.
#[test]
fn dmg_ly_resets_early_without_ending_the_last_vblank_line() {
    let mut ppu = Ppu::new_post_bootrom_with_phase(152, 455);
    let vram = blank_vram();
    let oam = blank_oam();
    ppu.tick(&vram, &oam);
    assert_eq!((ppu.ly, ppu.dot(), ppu.read_ly()), (153, 0, 153));
    for dot in 0..456 {
        assert_eq!((ppu.ly, ppu.dot()), (153, dot));
        assert_eq!(ppu.mode(), 1, "readable LY zero must remain VBlank");
        assert_eq!(ppu.read_ly(), if dot < 4 { 153 } else { 0 }, "dot {dot}");
        assert!(!ppu.consume_frame_ready());
        assert!(!ppu.consume_vblank_irq());
        ppu.tick(&vram, &oam);
    }
    assert_eq!((ppu.ly, ppu.dot(), ppu.read_ly(), ppu.mode()), (0, 0, 0, 2));
}

#[test]
fn final_line_ly_read_keeps_cgb_modes_outside_the_dmg_fix() {
    for colour_game in [false, true] {
        let mut ppu = Ppu::new_post_bootrom_with_phase(153, 4);
        ppu.set_cgb(colour_game);
        assert_eq!(ppu.read_ly(), 153);
    }
}

#[test]
fn lcd_disable_clears_internal_and_readable_final_line_ly() {
    let mut ppu = Ppu::new_post_bootrom_with_phase(153, 424);
    assert_eq!((ppu.ly, ppu.read_ly(), ppu.mode()), (153, 0, 1));
    ppu.write_lcdc(ppu.lcdc & !lcdc::ENABLE);
    run_dots(&mut ppu, &blank_vram(), &blank_oam(), 456);
    assert_eq!((ppu.ly, ppu.dot(), ppu.read_ly(), ppu.mode()), (0, 0, 0, 0));
}

/// The quick answer to "has mode 3 ended?" must match the full calculation
/// for every sprite arrangement, scroll and dot.
#[test]
fn mode_three_end_shortcut_matches_the_full_calculation() {
    let mut seed = 0x1234_5678_u32;
    let mut random = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    let mut longest = 0;
    let mut ppu = Ppu::new();
    ppu.ly = 40;
    for case in 0..20_000 {
        let mut oam = blank_oam();
        // Zero to ten sprites on the line. Some cases crowd them into few
        // positions, or off the left edge, to reach the longest penalties.
        let sprites = random() as usize % 11;
        for sprite in oam.as_chunks_mut::<4>().0.iter_mut().take(sprites) {
            sprite[0] = 56;
            sprite[1] = match case % 4 {
                0 => (random() % 176) as u8,
                1 => (random() % 24) as u8,
                2 => (random() % 20 * 8 + 2 + (random() & 2)) as u8,
                _ => (random() % 2 * (random() % 168)) as u8,
            };
        }
        ppu.lcdc = lcdc::ENABLE | (random() as u8 & lcdc::SPRITES_ENABLE);
        ppu.scx = random() as u8;
        ppu.scan_oam(&oam);
        assert_eq!(usize::from(ppu.m3.n_scanned), sprites);
        let end = ppu.mode3_end_dot();
        longest = longest.max(end);
        for dot in 0..DOTS_PER_LINE {
            ppu.dot = dot;
            assert_eq!(ppu.before_mode3_end(), dot < end, "dot {dot}, end {end}");
        }
    }
    assert!(longest > MODE3_SHORTEST_END + 60, "longest was {longest}");
}

// -- Running a stretch at once -------------------------------------------

fn random(state: &mut u32) -> u32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    *state >> 3
}

/// `run` against `tick`, with register writes and memory changes at random
/// moments. Nothing may latch, and mode 3 may not end, in the dots that
/// `quiet_dots` promises.
#[test]
fn running_a_stretch_matches_ticking_through_it() {
    let (mut stretches, mut interrupts, mut hblanks) = (0, 0, 0);
    for seed in 1..=12_u32 {
        let mut state = seed.wrapping_mul(0x9E37_79B9);
        let mut run = Ppu::new();
        if seed % 2 == 0 {
            run.set_cgb(seed % 4 == 0);
        }
        let mut ticked = run.clone();
        let mut vram: Vec<u8> = (0..0x4000).map(|_| random(&mut state) as u8).collect();
        let mut oam: Vec<u8> = (0..OAM_SIZE).map(|_| random(&mut state) as u8).collect();
        // Crowd the sprites together, so they lengthen mode 3.
        for sprite in oam.chunks_mut(4) {
            sprite[0] = 16 + sprite[0] % 48;
        }
        for step in 0..1_500 {
            let watch_hblank = random(&mut state) % 2 == 0;
            let quiet = run.quiet_dots(watch_hblank);
            let dots = match random(&mut state) % 4 {
                0 => random(&mut state) % 700,
                1 => random(&mut state) % 12,
                // Around the end of mode 3, where a write can move it.
                2 if run.dot < 250 => u32::from(250 - run.dot) + random(&mut state) % 60,
                _ => quiet.min(5_000), // Right up to the edge.
            };
            let start = (run.ly, run.dot);
            run.run(dots, &vram, &oam);
            for dot in 0..dots {
                let drawing = ticked.mode() == 3;
                ticked.tick(&vram, &oam);
                let hblank = drawing && ticked.mode() == 0;
                hblanks += u32::from(hblank);
                let changed = ticked.frame_ready
                    || ticked.vblank_irq_latched
                    || ticked.stat_irq_latched
                    || (watch_hblank && hblank);
                assert!(
                    !changed || dot >= quiet,
                    "seed {seed}, from {start:?}: dot {dot} of {quiet}"
                );
            }
            stretches += u32::from(dots > 20 && dots == quiet);
            let brief = |ppu: &Ppu| (ppu.ly, ppu.dot, ppu.mode(), ppu.lcd_x, ppu.stat_line_prev);
            assert_eq!(brief(&run), brief(&ticked), "seed {seed}, from {start:?}");
            // The rest includes the picture, so it takes far longer.
            assert!(
                step % 16 != 0 || postcard::to_allocvec(&run) == postcard::to_allocvec(&ticked),
                "seed {seed}, from {start:?}: {dots} dots"
            );

            let value = random(&mut state) as u8;
            let what = random(&mut state) % 24;
            let place = random(&mut state) as usize;
            let mut staged = [false; 2];
            for (ppu, staged) in [&mut run, &mut ticked].into_iter().zip(&mut staged) {
                // The machine collects these after every M-cycle.
                if place % 8 != 0 {
                    ppu.consume_frame_ready();
                    interrupts += u32::from(ppu.consume_vblank_irq());
                    interrupts += u32::from(ppu.consume_stat_irq());
                }
                match what {
                    0 => ppu.write_stat(value),
                    1 => ppu.write_lyc(value % 154),
                    12 | 13 => ppu.write_lyc((ppu.ly + 1) % 154),
                    14 => ppu.write_lcdc(0x81 | (value & 2)),
                    2 => ppu.write_lcdc(value | 0x80),
                    3 => ppu.write_lcdc(if value < 32 { value } else { value | 0x80 }),
                    4 => ppu.write_wy(value % 160),
                    5 => ppu.write_wx(value % 170),
                    6 => *staged = ppu.stage_cpu_write(REG_SCX, value),
                    7 => *staged = ppu.stage_cpu_write(REG_BGP, value),
                    8 => *staged = ppu.stage_cpu_write(REG_LCDC, value | 0x80),
                    9 => ppu.write_palette_data(value & 1 != 0, value),
                    _ => {}
                }
            }
            assert_eq!(staged[0], staged[1]);
            match what {
                10 => vram[place % 0x4000] = value,
                11 => oam[place % OAM_SIZE] = value,
                _ => {}
            }
        }
    }
    assert!(stretches > 1_000, "only {stretches} quiet stretches");
    assert!(interrupts > 1_000, "only {interrupts} interrupts");
    assert!(hblanks > 1_000, "only {hblanks} HBlanks");
}

/// A scroll write lands part-way through an M-cycle. If it brings mode 3's end
/// forward past the present dot, the next dot is the one that notices.
#[test]
fn a_scroll_write_that_ends_mode_three_early_is_noticed_on_the_next_dot() {
    let (vram, oam) = (blank_vram(), blank_oam());
    let mut noticed_late = 0;
    for write_at in 240..270 {
        let mut ppu = Ppu::new();
        ppu.write_lcdc(0x91);
        ppu.write_stat(stat::MODE0_ENABLE);
        run_dots(&mut ppu, &vram, &oam, 7);
        ppu.stage_cpu_write(REG_SCX, 7);
        run_dots(&mut ppu, &vram, &oam, 2 * u32::from(DOTS_PER_LINE));
        while ppu.dot != write_at {
            ppu.tick(&vram, &oam);
        }
        ppu.consume_stat_irq();
        ppu.stage_cpu_write(REG_SCX, 0);
        for before in 0..6 {
            let mut start = ppu.clone();
            run_dots(&mut start, &vram, &oam, before);
            start.consume_stat_irq();
            for dots in 1..20 {
                let (mut run, mut ticked) = (start.clone(), start.clone());
                run.run(dots, &vram, &oam);
                run_dots(&mut ticked, &vram, &oam, dots);
                assert_eq!(
                    (run.stat_irq_latched, run.stat_line_prev, run.dot),
                    (ticked.stat_irq_latched, ticked.stat_line_prev, ticked.dot),
                    "written at {write_at}, {before} dots before running {dots}"
                );
                assert!(!ticked.stat_irq_latched || start.quiet_dots(false) < dots);
                noticed_late +=
                    u32::from(dots == 1 && ticked.stat_irq_latched && start.staged_write.is_none());
            }
        }
    }
    assert!(noticed_late > 0);
}
