use std::ops::{Add, Mul, Sub};

use bitfield::*;
use num_derive::*;
use num_traits::FromPrimitive;

use crate::arm7tdmi::sign_extend;
use crate::system::MemoryInterface;
use crate::system::{OAM_ADDR, PALETTE_RAM_ADDR, VRAM_ADDR};

pub const PPU_REGISTERS_END: u32 = 0x56;
pub const SCREEN_WIDTH: usize = 240;
pub const SCREEN_HEIGHT: usize = 160;
pub const SCREEN_TOTAL_PIXELS: usize = SCREEN_WIDTH * SCREEN_HEIGHT;
pub const SPRITE_TILES_START_ADDRESS: usize = 0x10000;
pub const SPRITE_PALETTE_START_INDEX: usize = 0x100;
pub const SCREENBLOCK_ENTRIES: usize = 0x400;

pub const PALETTE_RAM_SIZE: usize = 1024;
pub const VRAM_SIZE: usize = 0x1_8000;
pub const VRAM_MIRRORED_SIZE: usize = 0x2_0000;
pub const OAM_SIZE: usize = 1024;

// TODO: Add green swap
pub const DISP_CNT_ADDRESS: u32 = 0x0;
pub const DISP_STAT_ADDRESS: u32 = 0x4;
pub const VCOUNT_ADDRESS: u32 = 0x6;
pub const BG0_CNT_ADDRESS: u32 = 0x8;
pub const BG1_CNT_ADDRESS: u32 = 0xa;
pub const BG2_CNT_ADDRESS: u32 = 0xc;
pub const BG3_CNT_ADDRESS: u32 = 0xe;
pub const BG0_HOFS_ADDRESS: u32 = 0x10;
pub const BG0_VOFS_ADDRESS: u32 = 0x12;
pub const BG1_HOFS_ADDRESS: u32 = 0x14;
pub const BG1_VOFS_ADDRESS: u32 = 0x16;
pub const BG2_HOFS_ADDRESS: u32 = 0x18;
pub const BG2_VOFS_ADDRESS: u32 = 0x1a;
pub const BG3_HOFS_ADDRESS: u32 = 0x1c;
pub const BG3_VOFS_ADDRESS: u32 = 0x1e;
pub const BG2_PA_ADDRESS: u32 = 0x20;
pub const BG2_PB_ADDRESS: u32 = 0x22;
pub const BG2_PC_ADDRESS: u32 = 0x24;
pub const BG2_PD_ADDRESS: u32 = 0x26;
pub const BG2_X_LO_ADDRESS: u32 = 0x28;
pub const BG2_X_HI_ADDRESS: u32 = 0x2a;
pub const BG2_Y_LO_ADDRESS: u32 = 0x2c;
pub const BG2_Y_HI_ADDRESS: u32 = 0x2e;
pub const BG3_PA_ADDRESS: u32 = 0x30;
pub const BG3_PB_ADDRESS: u32 = 0x32;
pub const BG3_PC_ADDRESS: u32 = 0x34;
pub const BG3_PD_ADDRESS: u32 = 0x36;
pub const BG3_X_LO_ADDRESS: u32 = 0x38;
pub const BG3_X_HI_ADDRESS: u32 = 0x3a;
pub const BG3_Y_LO_ADDRESS: u32 = 0x3c;
pub const BG3_Y_HI_ADDRESS: u32 = 0x3e;
pub const WIN0_H_ADDRESS: u32 = 0x40;
pub const WIN1_H_ADDRESS: u32 = 0x42;
pub const WIN0_V_ADDRESS: u32 = 0x44;
pub const WIN1_V_ADDRESS: u32 = 0x46;
pub const WIN_IN_ADDRESS: u32 = 0x48;
pub const WIN_OUT_ADDRESS: u32 = 0x4a;
pub const MOSAIC_LO_ADDRESS: u32 = 0x4c;
//pub const MOSAIC_HI_ADDRESS: u32 = 0x4e;
pub const BLD_CNT_ADDRESS: u32 = 0x50;
pub const BLD_ALPHA_ADDRESS: u32 = 0x52;
pub const BLD_Y_LO_ADDRESS: u32 = 0x54;
//pub const BLD_Y_HI_ADDRESS: u32 = 0x56;

#[derive(Debug, Copy, Clone, FromPrimitive, ToPrimitive, PartialEq)]
pub enum EVideoMode {
	Mode0,
	Mode1,
	Mode2,
	Mode3,
	Mode4,
	Mode5,
}

#[derive(Debug, Copy, Clone, FromPrimitive, ToPrimitive, PartialEq)]
pub enum EBlendMode {
	None,
	AlphaBlending,
	Lighten,
	Darken,
}

#[derive(Debug, Copy, Clone, FromPrimitive, ToPrimitive, PartialEq)]
pub enum ESpriteMode {
	Normal,
	SemiTransparent,
	ObjWindow,
}

bitfield! {
	#[derive(Default, Copy, Clone, PartialEq)]
	pub struct Color(u16);
	impl Debug;
	u8;
	pub get_raw_red, _: 4, 0;
	pub get_raw_green, _: 9, 5;
	pub get_raw_blue, _: 14, 10;
}

impl Color {
	pub fn new(red: u8, green: u8, blue: u8) -> Self {
		let r = red as u16 >> 3;
		let g = green as u16 >> 3;
		let b = blue as u16 >> 3;

		Self((r & 0x1f) | ((g & 0x1f) << 5) | ((b & 0x1f) << 10))
	}

	fn new_raw(red: u8, green: u8, blue: u8) -> Self {
		Self((red as u16) | ((green as u16) << 5) | ((blue as u16) << 10))
	}

	pub fn white() -> Self {
		Self::new_raw(31, 31, 31)
	}

	pub fn zeroed() -> Self {
		Self(0)
	}

	pub fn get_red(&self) -> u8 {
		((self.get_raw_red() as f32 / 31.0) * 255.0) as u8
	}

	pub fn get_green(&self) -> u8 {
		((self.get_raw_green() as f32 / 31.0) * 255.0) as u8
	}

	pub fn get_blue(&self) -> u8 {
		((self.get_raw_blue() as f32 / 31.0) * 255.0) as u8
	}

	pub fn get_value(&self) -> u16 {
		self.0
	}

	pub fn min(&self, rhs: u8) -> Self {
		let red = self.get_raw_red().min(rhs);
		let green = self.get_raw_green().min(rhs);
		let blue = self.get_raw_blue().min(rhs);

		Self::new_raw(red, green, blue)
	}

	pub fn max(&self, rhs: u8) -> Self {
		let red = self.get_raw_red().max(rhs);
		let green = self.get_raw_green().max(rhs);
		let blue = self.get_raw_blue().max(rhs);

		Self::new_raw(red, green, blue)
	}
}

impl Add for Color {
	type Output = Self;

	fn add(self, other: Self) -> Self {
		let red = (self.get_raw_red() + other.get_raw_red()).min(31);
		let green = (self.get_raw_green() + other.get_raw_green()).min(31);
		let blue = (self.get_raw_blue() + other.get_raw_blue()).min(31);

		Self::new_raw(red, green, blue)
	}
}

impl Sub for Color {
	type Output = Self;

	fn sub(self, other: Self) -> Self {
		let red = self.get_raw_red().wrapping_sub(other.get_raw_red());
		let green = self.get_raw_green().wrapping_sub(other.get_raw_green());
		let blue = self.get_raw_blue().wrapping_sub(other.get_raw_blue());

		Self::new_raw(red, green, blue)
	}
}

impl Mul<f32> for Color {
	type Output = Self;

	fn mul(self, rhs: f32) -> Self::Output {
		let red = (self.get_raw_red() as f32 * rhs).min(31.0) as u8;
		let green = (self.get_raw_green() as f32 * rhs).min(31.0) as u8;
		let blue = (self.get_raw_blue() as f32 * rhs).min(31.0) as u8;

		Self::new_raw(red, green, blue)
	}
}

pub struct WindowDimensions {
	h: u16,
	v: u16,
}

impl WindowDimensions {
	pub fn new() -> Self {
		Self { h: 0, v: 0 }
	}

	pub fn get_x1(&self) -> u8 {
		self.h.bit_range(15, 8)
	}

	pub fn get_x2(&self) -> u8 {
		self.h.bit_range(7, 0)
	}

	pub fn get_y1(&self) -> u8 {
		self.v.bit_range(15, 8)
	}

	pub fn get_y2(&self) -> u8 {
		self.v.bit_range(7, 0)
	}
}

bitfield! {
	#[derive(Clone, Copy)]
	pub struct SpriteEntry(u64);
	impl Debug;
	u8;
	raw_y_coord, _: 7, 0;
	pub get_is_affine, _: 8;
	pub get_is_virtual_double_sized, _: 9;
	raw_sprite_mode, _: 0xb, 0xa;
	pub get_is_mosaic, _: 0xc;
	pub get_is_256_palette, _: 0xd;
	raw_shape, _: 0xf, 0xe;
	u16, raw_x_coord, _: 0x18, 0x10;
	pub u8, from into usize, get_affine_matrix_index, _: 0x1d, 0x19;
	pub get_h_flip, _: 0x1c;
	pub get_v_flip, _: 0x1d;
	raw_size, _: 0x1f, 0x1e;
	pub u16, into usize, get_tile_index, _: 0x29, 0x20;
	pub get_priority, _: 0x2b, 0x2a;
	pub get_palette_number, _: 0x2f, 0x2c;
	pub u16, into FixedPoint16Bit, get_affine_data, _: 0x3f, 0x30;
}

impl SpriteEntry {
	pub fn get_y_coord(&self) -> i32 {
		let y = self.raw_y_coord() as i32;
		// NOTE: Check if it's wrapping!!!
		if y >= (SCREEN_HEIGHT as i32) {
			y - (1 << 8)
		} else {
			y
		}
	}

	pub fn get_sprite_mode(&self) -> ESpriteMode {
		FromPrimitive::from_u8(self.raw_sprite_mode()).unwrap()
	}

	pub fn get_size(&self) -> (u32, u32) {
		let value = self.raw_shape() << 2 | self.raw_size();

		match value {
			0b0000 => (8, 8),
			0b0001 => (16, 16),
			0b0010 => (32, 32),
			0b0011 => (64, 64),
			0b0100 => (16, 8),
			0b0101 => (32, 8),
			0b0110 => (64, 16),
			0b0111 => (64, 32),
			0b1000 => (8, 16),
			0b1001 => (8, 32),
			0b1010 => (16, 32),
			0b1011 => (32, 64),
			_ => panic!("UNRECOGNIZED!"),
		}
	}

	pub fn get_x_coord(&self) -> i32 {
		sign_extend(self.raw_x_coord(), 9) as i32
	}
}

fn compute_vram_address(address: u32) -> usize {
	let clamped_address = address as usize & (VRAM_MIRRORED_SIZE - 1);
	if (VRAM_SIZE..VRAM_MIRRORED_SIZE).contains(&clamped_address) {
		clamped_address - (VRAM_MIRRORED_SIZE - VRAM_SIZE)
	} else {
		clamped_address
	}
}

#[derive(Debug, Default)]
struct SpriteRenderState {
	sprite_color: Option<Color>,
	priority: u8,
	is_in_window_obj: bool,
	is_translucent: bool,
}

pub struct PPU {
	// Registers
	disp_cnt: DisplayControl,
	// green_swap: Gba16BitRegister, // Undocumented - Green Swap
	disp_stat: DisplayStatus,
	v_count: u8,
	bg_controls: [BackgroundControl; 4],
	bg_hofs: [u16; 4],
	bg_vofs: [u16; 4],
	bg_affine_matrices: [BackgroundAffineMatrix; 2],
	win_dimensions: [WindowDimensions; 2],
	win_in: WinIn,
	win_out: WinOut,
	mosaic: Mosaic,
	bld_cnt: BlendControl,
	bld_alpha: BlendAlpha,
	bld_y: u16,

	// Memory
	pub palette_ram: Box<[Color]>,
	vram: Box<[u8]>,
	oam: Box<[SpriteEntry]>,

	framebuffer: Box<[u8]>,
}

impl PPU {
	pub fn new() -> Self {
		Self {
			disp_cnt: DisplayControl(0),
			disp_stat: DisplayStatus(0),
			v_count: 0,
			bg_controls: [BackgroundControl(0), BackgroundControl(0), BackgroundControl(0), BackgroundControl(0)],
			bg_hofs: [0; 4],
			bg_vofs: [0; 4],
			bg_affine_matrices: [BackgroundAffineMatrix::new(), BackgroundAffineMatrix::new()],
			win_dimensions: [WindowDimensions::new(), WindowDimensions::new()],
			win_in: WinIn(0),
			win_out: WinOut(0),
			mosaic: Mosaic(0),
			bld_cnt: BlendControl(0),
			bld_alpha: BlendAlpha(0),
			bld_y: 0,

			palette_ram: vec![Color::zeroed(); PALETTE_RAM_SIZE / 2].into_boxed_slice(),
			vram: vec![0; VRAM_SIZE].into_boxed_slice(),
			oam: vec![SpriteEntry(0); OAM_SIZE / 8].into_boxed_slice(),
			framebuffer: vec![0; SCREEN_TOTAL_PIXELS * 3].into_boxed_slice(),
		}
	}

	pub fn get_disp_cnt(&mut self) -> &DisplayControl {
		&self.disp_cnt
	}

	pub fn get_disp_stat(&mut self) -> &DisplayStatus {
		&self.disp_stat
	}

	pub fn get_vcount(&self) -> u8 {
		self.v_count
	}

	pub fn set_vcount(&mut self, value: u8) {
		self.v_count = value
	}

	fn get_bg_cnt(&self, index: usize) -> &BackgroundControl {
		&self.bg_controls[index]
	}

	// FIXME: Check if 8 or 9!!!
	fn get_bg_hofs(&self, index: usize) -> u16 {
		self.bg_hofs[index] & 0x01ff
	}

	fn get_bg_vofs(&self, index: usize) -> u16 {
		self.bg_vofs[index] & 0x01ff
	}

	fn get_bg_affine_matrix(&self, index: usize) -> &BackgroundAffineMatrix {
		&self.bg_affine_matrices[index]
	}

	fn get_win_dimensions(&self, index: usize) -> &WindowDimensions {
		&self.win_dimensions[index]
	}

	fn get_win_in(&self) -> &WinIn {
		&self.win_in
	}

	fn get_win_out(&self) -> &WinOut {
		&self.win_out
	}

	fn get_mosaic(&self) -> &Mosaic {
		&self.mosaic
	}

	fn get_blend_control(&self) -> &BlendControl {
		&self.bld_cnt
	}

	fn get_blend_alpha(&self) -> &BlendAlpha {
		&self.bld_alpha
	}

	/// Brightness (Fade-In/Out) Coefficient (W)
	fn get_blend_brightness(&self) -> u8 {
		self.bld_y.bit_range(3, 0)
	}

	/// Get all the colors currently in Paletter RAM
	pub fn get_palettes_colors(&self) -> &[Color] {
		&self.palette_ram
	}

	/// Get all the sprites currently in OAM
	pub fn get_sprites(&self) -> &[SpriteEntry] {
		&self.oam
	}

	pub fn get_framebuffer(&self) -> &[u8] {
		&self.framebuffer
	}

	/// Calculate PPU status based on provided cycle
	/// Returns (h_blank_irq, v_blank_irq)
	pub fn step(&mut self, current_cycle: u32) -> (bool, bool) {
		// One dot is 4 CPU cycles
		if current_cycle % 4 != 0 {
			return (false, false);
		}

		let v_count = (current_cycle / 1232) as u8;
		self.set_vcount(v_count);
		debug_assert!(v_count < 228);

		if v_count == self.disp_stat.get_v_count_trigger() {
			self.disp_stat.set_v_counter_flag(true);
		} else {
			self.disp_stat.set_v_counter_flag(false);
		}

		let v_irq;
		if current_cycle == (280896 - 1232) {
			// V-Blank ends at the beginning of the last line
			debug_assert!(self.disp_stat.get_v_blank());
			self.disp_stat.set_v_blank(false);
			v_irq = false;
			debug_assert_eq!(v_count, 227);
		} else if current_cycle == 197120 {
			// V-Blank
			debug_assert!(!self.disp_stat.get_v_blank());
			self.disp_stat.set_v_blank(true);
			v_irq = true;
			debug_assert_eq!(v_count, 160);
		} else {
			v_irq = false;
		}

		let h_irq;
		let scanline_cycle = current_cycle % 1232;
		if scanline_cycle == 0 {
			// H-Blank end
			debug_assert!(self.disp_stat.get_h_blank());
			self.disp_stat.set_h_blank(false);
			h_irq = false;
		} else if scanline_cycle == 960 {
			// H-Blank
			debug_assert!(!self.disp_stat.get_h_blank());
			self.disp_stat.set_h_blank(true);
			h_irq = true;
		} else {
			h_irq = false;
		}

		debug_assert!(v_count < 160 || v_count == 227 || self.disp_stat.get_v_blank());
		debug_assert!(scanline_cycle < 960 || self.disp_stat.get_h_blank());

		// Render the current pixel (if not in blanking, last line doesn't draw but isn't V Blank!)
		if !self.get_disp_cnt().get_forced_blank() && !self.disp_stat.get_h_blank() && !self.disp_stat.get_v_blank() && v_count != 227 {
			let backdrop_color = self.palette_ram[0];

			// One dot is 4 CPU cycles, and each scanline is 1232 cycles long (308 dots)
			let screen_y = v_count as usize;
			let screen_x = (current_cycle as usize % 1232) / 4;
			debug_assert!(screen_x < SCREEN_WIDTH);
			debug_assert!(screen_y < SCREEN_HEIGHT);

			if let Some(video_mode) = self.disp_cnt.get_bg_mode() {
				match video_mode {
					EVideoMode::Mode0 | EVideoMode::Mode1 | EVideoMode::Mode2 => {
						let mut bg_colors = [None, None, None, None];

						// Render Sprites
						let mut sprite_state = SpriteRenderState::default();
						if self.disp_cnt.get_screen_display_sprites() {
							let is_1d_mapping = self.get_disp_cnt().get_sprite_1d_mapping();
							// Reverse sprites for priority order (Sprite 0 = Front, Last Sprite = back)
							let sprites = self.oam.iter().rev();
							for sprite in sprites.filter(|s| s.get_is_affine() || !s.get_is_virtual_double_sized()) {
								let (width, height) = sprite.get_size();
								let sprite_center_x = (width / 2) as i32;
								let sprite_center_y = (height / 2) as i32;

								let half_width = if sprite.get_is_virtual_double_sized() { width as i32 } else { sprite_center_x };
								let half_height = if sprite.get_is_virtual_double_sized() { height as i32 } else { sprite_center_y };

								let sprite_screen_y = sprite.get_y_coord();
								let sprite_screen_x = sprite.get_x_coord();
								// NOTE: These values wrap around
								if sprite_screen_y >= screen_y as i32
									|| sprite_screen_y + (half_height * 2 as i32) < screen_y as i32
									|| sprite_screen_x >= screen_x as i32
									|| sprite_screen_x + (half_width * 2 as i32) < screen_x as i32
								{
									continue;
								}

								let tiles_per_row = if sprite.get_is_256_palette() { 16 } else { 32 };
								let tile_length = if sprite.get_is_256_palette() { 64 } else { 32 };
								let start_tile_address = (SPRITE_TILES_START_ADDRESS as u32) + sprite.get_tile_index() as u32 * 32;

								let sprite_pixel_x;
								let sprite_pixel_y;
								if sprite.get_is_affine() {
									let affine_matrix_starting_sprite = sprite.get_affine_matrix_index() * 4;
									let pa = self.oam[affine_matrix_starting_sprite].get_affine_data().get_value();
									let pb = self.oam[affine_matrix_starting_sprite + 1].get_affine_data().get_value();
									let pc = self.oam[affine_matrix_starting_sprite + 2].get_affine_data().get_value();
									let pd = self.oam[affine_matrix_starting_sprite + 3].get_affine_data().get_value();

									let ix = screen_x as i32 - sprite_screen_x - half_width;
									let iy = screen_y as i32 - sprite_screen_y - half_height;
									let px = (pa * ix + pb * iy) >> 8;
									let py = (pc * ix + pd * iy) >> 8;
									sprite_pixel_x = sprite_center_x + if sprite.get_h_flip() { -px } else { px };
									sprite_pixel_y = sprite_center_y + if sprite.get_v_flip() { -py } else { py };
								} else {
									sprite_pixel_x = screen_x as i32 - sprite_screen_x;
									sprite_pixel_y = screen_y as i32 - sprite_screen_y;
								}

								if sprite_pixel_x >= 0 && sprite_pixel_x < width as i32 && sprite_pixel_y >= 0 && sprite_pixel_y < height as i32 {
									let tx = sprite_pixel_x as u32 / 8;
									let ty = sprite_pixel_y as u32 / 8;
									let tile_address = if is_1d_mapping {
										let tile = tx + ty * (width / 8);
										start_tile_address + tile * tile_length
									} else {
										let tile = tx + ty * tiles_per_row;
										start_tile_address + tile * tile_length
									};

									let tile_pixel = ((sprite_pixel_x % 8) + (sprite_pixel_y % 8) * 8) as usize;
									if sprite.get_is_256_palette() {
										let palette_entry = self.vram[tile_address as usize + tile_pixel] as usize;

										if palette_entry != 0 {
											if sprite.get_sprite_mode() == ESpriteMode::ObjWindow {
												sprite_state.is_in_window_obj = true;
											} else {
												sprite_state.sprite_color = Some(self.palette_ram[SPRITE_PALETTE_START_INDEX + palette_entry]);
												sprite_state.priority = sprite.get_priority();
												sprite_state.is_translucent = sprite.get_sprite_mode() == ESpriteMode::SemiTransparent;
											}
										}
									} else {
										let palette_entry = self.vram[tile_address as usize + tile_pixel / 2] as usize;

										if palette_entry != 0 {
											if sprite.get_sprite_mode() == ESpriteMode::ObjWindow {
												sprite_state.is_in_window_obj = true;
											} else {
												let palette_offset = sprite.get_palette_number() as usize * 16;
												let palette_index = (palette_entry >> ((tile_pixel & 1) * 4)) & 0xf;
												let color_address = SPRITE_PALETTE_START_INDEX + palette_offset + palette_index;

												sprite_state.sprite_color = Some(self.palette_ram[color_address]);
												sprite_state.priority = sprite.get_priority();
												sprite_state.is_translucent = sprite.get_sprite_mode() == ESpriteMode::SemiTransparent;
											}
										}
									}
								}
							}
						}

						let start_index = if video_mode == EVideoMode::Mode2 { 2 } else { 0 };
						let end_index = if video_mode == EVideoMode::Mode1 { 3 } else { 4 };
						for bg_index in start_index..end_index {
							if self.disp_cnt.get_screen_display_bg(bg_index) {
								let bg_cnt = self.get_bg_cnt(bg_index);
								if bg_index >= 2 && video_mode == EVideoMode::Mode1 || video_mode == EVideoMode::Mode2 {
									let (bg_tiles, bg_size) = match bg_cnt.get_size() {
										0x0 => (16, 128),
										0x1 => (32, 256),
										0x2 => (64, 512),
										0x3 => (128, 1024),
										_ => {
											panic!("IMPOSSIBLE!")
										}
									};

									let bg_affine_matrix = self.get_bg_affine_matrix(bg_index - 2);

									let pixel_x = (bg_affine_matrix.get_x().get_value()
										+ bg_affine_matrix.get_pa().get_value() * screen_x as i32
										+ bg_affine_matrix.get_pb().get_value() * screen_y as i32)
										>> 8;
									let pixel_y = (bg_affine_matrix.get_y().get_value()
										+ bg_affine_matrix.get_pc().get_value() * screen_x as i32
										+ bg_affine_matrix.get_pd().get_value() * screen_y as i32)
										>> 8;

									if !bg_cnt.get_overflow_wraparound() && (pixel_x < 0 || pixel_x >= bg_size || pixel_y < 0 || pixel_y >= bg_size) {
										continue;
									}

									let pixel_x = pixel_x as u32 % bg_size as u32;
									let pixel_y = pixel_y as u32 % bg_size as u32;

									let tx = pixel_x / 8;
									let ty = pixel_y / 8;
									let tile = (tx + ty * bg_tiles) as usize;
									let tile_number = self.vram[bg_cnt.get_map_data_address() + tile] as usize;

									let tile_pixel = ((pixel_x % 8) + (pixel_y % 8) * 8) as usize;
									let tile_address = bg_cnt.get_tile_data_address() + (tile_number * 64);
									let palette_entry = self.vram[tile_address + tile_pixel] as usize;

									if palette_entry != 0 {
										let color = self.palette_ram[palette_entry];
										bg_colors[bg_index] = Some(color);
									}
								} else {
									let (width, height) = match bg_cnt.get_size() {
										0x0 => (256, 256),
										0x1 => (512, 256),
										0x2 => (256, 512),
										0x3 => (512, 512),
										_ => panic!("IMPOSSIBLE!"),
									};

									let bg_x = self.get_bg_hofs(bg_index);
									let bg_y = self.get_bg_vofs(bg_index);

									let pixel_x = (screen_x as u16).wrapping_sub(bg_x) % width;
									let pixel_y = (screen_y as u16).wrapping_sub(bg_y) % height;

									let tx = pixel_x as usize / 8;
									let ty = pixel_y as usize / 8;

									let pitch = width as usize / 256;
									let screenblock_index = (ty / 32) * pitch + (tx / 32);
									debug_assert!(screenblock_index < 4);
									let screenentry_index = screenblock_index * SCREENBLOCK_ENTRIES + (ty % 32) * 32 + (tx % 32);
									let bg_map = BackgroundMap(self.read_16(VRAM_ADDR + (bg_cnt.get_map_data_address() + screenentry_index * 2) as u32));
									let tile_number = bg_map.get_tile_number();
									let h_flip = bg_map.get_h_flip();
									let v_flip = bg_map.get_v_flip();
									let pixel_x = if h_flip { width - pixel_x } else { pixel_x };
									let pixel_y = if v_flip { width - pixel_y } else { pixel_y };

									let tile_pixel = ((pixel_x % 8) + (pixel_y % 8) * 8) as usize;
									if bg_cnt.get_is_256_palette() {
										let tile_address = bg_cnt.get_tile_data_address() + (tile_number * 64);
										let palette_entry = self.vram[tile_address + tile_pixel] as usize;

										if palette_entry != 0 {
											let color = self.palette_ram[palette_entry];
											bg_colors[bg_index] = Some(color);
										}
									} else {
										let tile_address = bg_cnt.get_tile_data_address() + (tile_number * 32);
										let palette_entry = self.vram[tile_address + tile_pixel / 2] as usize;

										if palette_entry != 0 {
											let palette_offset = bg_map.get_palette_number() * 16;
											let palette_index = (palette_entry >> ((tile_pixel & 1) * 4)) & 0xf;
											let color_address = palette_offset + palette_index;
											let color = self.palette_ram[color_address];

											bg_colors[bg_index] = Some(color);
										}
									}
								}
							}
						}

						// Windows
						let mut active_elements = WindowControls(0xFF);
						if self.disp_cnt.get_window0_display() || self.disp_cnt.get_window1_display() || self.disp_cnt.get_sprite_window_display() {
							let win0 = self.get_win_dimensions(0);
							let win1 = self.get_win_dimensions(1);

							if self.disp_cnt.get_window0_display()
								&& screen_x >= win0.get_x1() as usize
								&& screen_x < win0.get_x2() as usize
								&& screen_y >= win0.get_y1() as usize
								&& screen_y < win0.get_y2() as usize
							{
								active_elements.0 = self.win_in.get_win_enabled_elements(0);
							} else if self.disp_cnt.get_window1_display()
								&& screen_x >= win1.get_x1() as usize
								&& screen_x < win1.get_x2() as usize
								&& screen_y >= win1.get_y1() as usize
								&& screen_y < win1.get_y2() as usize
							{
								active_elements.0 = self.win_in.get_win_enabled_elements(1);
							} else if self.disp_cnt.get_sprite_window_display() && sprite_state.is_in_window_obj {
								active_elements.0 = self.win_out.get_win_enabled_elements(1);
							} else {
								active_elements.0 = self.win_out.get_win_enabled_elements(0);
							}
						}

						// Select a final color based on priority order (Sprites > BG0 > BG1 > BG2 > BG3 > Backdrop)
						// Where... 0 = OBJ, 1-4 = BG0-3, 5 = color0 (backdrop). These are ordered by priority first
						// Set our targets to their defaults, which is color0 (backdrop)
						let mut target_a = EBlendElement::Backdrop;
						let mut target_b = EBlendElement::Backdrop;
						// search priorities lowest to highest (0=highest) 3, 2, 1, 0
						for priority in (0..4).rev() {
							// search OBJ/BG layers lowest to highest (0=highest) 4, 3, 2, 1, 0
							for bg_layer in (0..4).rev() {
								if bg_colors[bg_layer as usize].is_some()
									&& active_elements.get_bg_enabled(bg_layer as usize)
									&& self.bg_controls[bg_layer as usize].get_bg_priority() == priority
								{
									target_b = target_a;
									target_a = EBlendElement::from_i32(bg_layer + 1).unwrap();
								}
							}

							if sprite_state.sprite_color.is_some() && active_elements.get_obj_enabled() && sprite_state.priority == priority {
								target_b = target_a;
								target_a = EBlendElement::OBJ;
							}
						}

						// Determine the two highest-priority pixels that are enabled by the current window or lack of window into target_A and target_B
						let target_a_color = match target_a {
							EBlendElement::OBJ => sprite_state.sprite_color.unwrap(),
							EBlendElement::BG0 => bg_colors[0].unwrap(),
							EBlendElement::BG1 => bg_colors[1].unwrap(),
							EBlendElement::BG2 => bg_colors[2].unwrap(),
							EBlendElement::BG3 => bg_colors[3].unwrap(),
							EBlendElement::Backdrop => backdrop_color,
						};
						let target_b_color = match target_b {
							EBlendElement::OBJ => sprite_state.sprite_color.unwrap(),
							EBlendElement::BG0 => bg_colors[0].unwrap(),
							EBlendElement::BG1 => bg_colors[1].unwrap(),
							EBlendElement::BG2 => bg_colors[2].unwrap(),
							EBlendElement::BG3 => bg_colors[3].unwrap(),
							EBlendElement::Backdrop => backdrop_color,
						};
						let mut final_color = target_a_color;
						// TODO: Check for translucent sprites
						if active_elements.get_blend_enabled() || (target_a == EBlendElement::OBJ && sprite_state.is_translucent && self.bld_cnt.get_blend_target_enabled(target_b))
						{
							let evy = self.bld_y.min(16) as f32 / 16.0;
							if ((target_a == EBlendElement::OBJ && sprite_state.is_translucent)
								|| (self.bld_cnt.get_blend_mode() == EBlendMode::AlphaBlending && self.bld_cnt.get_blend_source_enabled(target_a)))
								&& self.bld_cnt.get_blend_target_enabled(target_b)
							{
								let eva = self.bld_alpha.get_alpha_a() as f32 / 16.0;
								let evb = self.bld_alpha.get_alpha_b() as f32 / 16.0;
								final_color = (target_a_color * eva + target_b_color * evb).min(31);
							} else if self.bld_cnt.get_blend_mode() == EBlendMode::Lighten && self.bld_cnt.get_blend_source_enabled(target_a) {
								final_color = target_a_color + (Color::white() - target_a_color) * evy;
							} else if self.bld_cnt.get_blend_mode() == EBlendMode::Darken && self.bld_cnt.get_blend_source_enabled(target_a) {
								final_color = target_a_color - (target_a_color) * evy;
							}
						}

						let pixel_index = (screen_x as usize + (screen_y as usize * SCREEN_WIDTH)) * 3;
						self.framebuffer[pixel_index] = final_color.get_red();
						self.framebuffer[pixel_index + 1] = final_color.get_green();
						self.framebuffer[pixel_index + 2] = final_color.get_blue();
					}
					EVideoMode::Mode3 => {}
					EVideoMode::Mode4 => {
						let starting_address = if self.get_disp_cnt().get_display_frame_1() { 0xA000 } else { 0x0 };

						let bitmap_index = screen_x as usize + (screen_y as usize * SCREEN_WIDTH);
						let pixel_index = bitmap_index * 3;
						let palette_entry = self.vram[starting_address + bitmap_index] as usize;

						let color = self.palette_ram[palette_entry];

						self.framebuffer[pixel_index] = color.get_red();
						self.framebuffer[pixel_index + 1] = color.get_green();
						self.framebuffer[pixel_index + 2] = color.get_blue();
					}
					EVideoMode::Mode5 => {}
				}
			}
		}

		(h_irq, v_irq)
	}

	pub fn render(&mut self) -> Vec<u8> {
		let mut pixels: Vec<u8>;
		if !self.get_disp_cnt().get_forced_blank() {
			let backdrop_color = self.palette_ram[0];
			pixels = [backdrop_color.get_red(), backdrop_color.get_green(), backdrop_color.get_blue()]
				.iter()
				.cloned()
				.cycle()
				.take(SCREEN_TOTAL_PIXELS * 3)
				.collect();

			for scanline_index in 0..SCREEN_HEIGHT as u32 {
				for pixel_x in 0..SCREEN_WIDTH as u32 {
					// Render Sprites
					let mut sprite_color = None;
					if self.get_disp_cnt().get_screen_display_sprites() {
						let is_1d_mapping = self.get_disp_cnt().get_sprite_1d_mapping();
						// Reverse sprites for priority order (Sprite 0 = Front, Last Sprite = back)
						let sprites = self.oam.iter().rev();
						for sprite in sprites.filter(|s| s.get_is_affine() || !s.get_is_virtual_double_sized()) {
							let (width, height) = sprite.get_size();
							let sprite_center_x = (width / 2) as i32;
							let sprite_center_y = (height / 2) as i32;

							let half_width = if sprite.get_is_virtual_double_sized() { width as i32 } else { sprite_center_x };
							let half_height = if sprite.get_is_virtual_double_sized() { height as i32 } else { sprite_center_y };

							let sprite_screen_y = sprite.get_y_coord();
							let sprite_screen_x = sprite.get_x_coord();
							// NOTE: These values wrap around
							if sprite_screen_y >= scanline_index as i32
								|| sprite_screen_y + (half_height * 2 as i32) < scanline_index as i32
								|| sprite_screen_x >= pixel_x as i32
								|| sprite_screen_x + (half_width * 2 as i32) < pixel_x as i32
							{
								continue;
							}

							let tiles_per_row = if sprite.get_is_256_palette() { 16 } else { 32 };
							let tile_length = if sprite.get_is_256_palette() { 64 } else { 32 };
							let start_tile_address = (SPRITE_TILES_START_ADDRESS as u32) + sprite.get_tile_index() as u32 * 32;

							let sprite_pixel_x;
							let sprite_pixel_y;
							if sprite.get_is_affine() {
								let affine_matrix_starting_sprite = sprite.get_affine_matrix_index() * 4;
								let pa = self.oam[affine_matrix_starting_sprite].get_affine_data().get_value();
								let pb = self.oam[affine_matrix_starting_sprite + 1].get_affine_data().get_value();
								let pc = self.oam[affine_matrix_starting_sprite + 2].get_affine_data().get_value();
								let pd = self.oam[affine_matrix_starting_sprite + 3].get_affine_data().get_value();

								let ix = pixel_x as i32 - sprite_screen_x - half_width;
								let iy = scanline_index as i32 - sprite_screen_y - half_height;
								let px = (pa * ix + pb * iy) >> 8;
								let py = (pc * ix + pd * iy) >> 8;
								sprite_pixel_x = sprite_center_x + px;
								sprite_pixel_y = sprite_center_y + py;
							} else {
								sprite_pixel_x = pixel_x as i32 - sprite_screen_x;
								sprite_pixel_y = scanline_index as i32 - sprite_screen_y;
							}

							if sprite_pixel_x >= 0 && sprite_pixel_x < width as i32 && sprite_pixel_y >= 0 && sprite_pixel_y < height as i32 {
								let tx = sprite_pixel_x as u32 / 8;
								let ty = sprite_pixel_y as u32 / 8;
								let tile_address = if is_1d_mapping {
									let tile = tx + ty * (width / 8);
									start_tile_address + tile * tile_length
								} else {
									let tile = tx + ty * tiles_per_row;
									start_tile_address + tile * tile_length
								};

								let tile_pixel = ((sprite_pixel_x % 8) + (sprite_pixel_y % 8) * 8) as usize;
								if sprite.get_is_256_palette() {
									let palette_entry = self.vram[tile_address as usize + tile_pixel] as usize;

									if palette_entry != 0 {
										sprite_color = Some(self.palette_ram[SPRITE_PALETTE_START_INDEX + palette_entry]);
									}
								} else {
									let palette_entry = self.vram[tile_address as usize + tile_pixel / 2] as usize;

									if palette_entry != 0 {
										let palette_offset = sprite.get_palette_number() as usize * 16;
										let palette_index = (palette_entry >> ((tile_pixel & 1) * 4)) & 0xf;
										let color_address = SPRITE_PALETTE_START_INDEX + palette_offset + palette_index;

										sprite_color = Some(self.palette_ram[color_address]);
									}
								}
							}
						}
					}

					let final_color = sprite_color.unwrap_or(backdrop_color);
					let pixel_index = (pixel_x as usize + (scanline_index as usize * SCREEN_WIDTH)) * 3;
					pixels[pixel_index] = final_color.get_red();
					pixels[pixel_index + 1] = final_color.get_green();
					pixels[pixel_index + 2] = final_color.get_blue();
				}
			}

			if let Some(video_mode) = self.disp_cnt.get_bg_mode() {
				match video_mode {
					EVideoMode::Mode0 | EVideoMode::Mode1 | EVideoMode::Mode2 => {
						let start_index = if video_mode == EVideoMode::Mode2 { 2 } else { 0 };
						let end_index = if video_mode == EVideoMode::Mode1 { 3 } else { 4 };
						for i in start_index..end_index {
							if self.disp_cnt.get_screen_display_bg(i) {
								let bg_cnt = self.get_bg_cnt(i);
								if i >= 2 && video_mode == EVideoMode::Mode1 || video_mode == EVideoMode::Mode2 {
									let (bg_tiles, bg_size) = match bg_cnt.get_size() {
										0x0 => (16, 128),
										0x1 => (32, 256),
										0x2 => (64, 512),
										0x3 => (128, 1024),
										_ => {
											panic!("IMPOSSIBLE!")
										}
									};

									let bg_affine_matrix = self.get_bg_affine_matrix(i - 2);

									for screen_y in 0..SCREEN_HEIGHT as i32 {
										for screen_x in 0..SCREEN_WIDTH as i32 {
											let pixel_x = (bg_affine_matrix.get_x().get_value()
												+ bg_affine_matrix.get_pa().get_value() * screen_x
												+ bg_affine_matrix.get_pb().get_value() * screen_y)
												>> 8;
											let pixel_y = (bg_affine_matrix.get_y().get_value()
												+ bg_affine_matrix.get_pc().get_value() * screen_x
												+ bg_affine_matrix.get_pd().get_value() * screen_y)
												>> 8;

											if !bg_cnt.get_overflow_wraparound() && (pixel_x < 0 || pixel_x >= bg_size || pixel_y < 0 || pixel_y >= bg_size) {
												continue;
											}

											let pixel_x = pixel_x as u32 % bg_size as u32;
											let pixel_y = pixel_y as u32 % bg_size as u32;

											let pixel_index = (screen_x as usize + (screen_y as usize * SCREEN_WIDTH)) * 3;

											let tx = pixel_x / 8;
											let ty = pixel_y / 8;
											let tile = (tx + ty * bg_tiles) as usize;
											let tile_number = self.vram[bg_cnt.get_map_data_address() + tile] as usize;

											let tile_pixel = ((pixel_x % 8) + (pixel_y % 8) * 8) as usize;
											let tile_address = bg_cnt.get_tile_data_address() + (tile_number * 64);
											let palette_entry = self.vram[tile_address + tile_pixel] as usize;

											if palette_entry != 0 {
												let color = self.palette_ram[palette_entry];

												pixels[pixel_index] = color.get_red();
												pixels[pixel_index + 1] = color.get_green();
												pixels[pixel_index + 2] = color.get_blue();
											}
										}
									}
								} else {
									let (width, height) = match bg_cnt.get_size() {
										0x0 => (256, 256),
										0x1 => (512, 256),
										0x2 => (256, 512),
										0x3 => (512, 512),
										_ => {
											panic!("IMPOSSIBLE!")
										}
									};

									let bg_x = self.get_bg_hofs(i) as i32;
									let bg_y = self.get_bg_vofs(i) as i32;

									for screen_y in 0..SCREEN_HEIGHT as i32 {
										for screen_x in 0..SCREEN_WIDTH as i32 {
											// NOTE: These values wrap around
											let pixel_x = (bg_x + screen_x) % width;
											let pixel_y = (bg_y + screen_y) % height;

											let pixel_index = (screen_x as usize + (screen_y as usize * SCREEN_WIDTH)) * 3;

											let tx = pixel_x as usize / 8;
											let ty = pixel_y as usize / 8;
											let tile = tx % 32 + ((ty % 32) * 32) + ((tx / 32 + ty / 32 * 2) * 0x400);
											let bg_map = BackgroundMap(self.read_16(VRAM_ADDR + (bg_cnt.get_map_data_address() + tile * 2) as u32));
											let tile_number = bg_map.get_tile_number();
											let h_flip = bg_map.get_h_flip();
											let v_flip = bg_map.get_v_flip();

											let tile_pixel = ((if h_flip { 7 - pixel_x } else { pixel_x } % 8) + (if v_flip { 7 - pixel_y } else { pixel_y } % 8) * 8) as usize;
											if bg_cnt.get_is_256_palette() {
												let tile_address = bg_cnt.get_tile_data_address() + (tile_number * 64);
												let palette_entry = self.vram[tile_address + tile_pixel] as usize;

												if palette_entry != 0 {
													let color = self.palette_ram[palette_entry];

													pixels[pixel_index] = color.get_red();
													pixels[pixel_index + 1] = color.get_green();
													pixels[pixel_index + 2] = color.get_blue();
												}
											} else {
												let tile_address = bg_cnt.get_tile_data_address() + (tile_number * 32);
												let palette_entry = self.vram[tile_address + tile_pixel / 2] as usize;

												if palette_entry != 0 {
													let palette_offset = bg_map.get_palette_number() * 16;
													let palette_index = (palette_entry >> ((tile_pixel & 1) * 4)) & 0xf;
													let color_address = palette_offset + palette_index;
													let color = self.palette_ram[color_address];

													pixels[pixel_index] = color.get_red();
													pixels[pixel_index + 1] = color.get_green();
													pixels[pixel_index + 2] = color.get_blue();
												}
											}
										}
									}
								}
							}
						}
					}
					EVideoMode::Mode3 => {}
					EVideoMode::Mode4 => {
						let starting_address = if self.get_disp_cnt().get_display_frame_1() { 0xA000 } else { 0x0 };

						for y in 0..SCREEN_HEIGHT {
							for x in 0..SCREEN_WIDTH {
								let bitmap_index = x as usize + (y as usize * SCREEN_WIDTH);
								let pixel_index = bitmap_index * 3;
								let palette_entry = self.vram[starting_address + bitmap_index] as usize;

								let color = self.palette_ram[palette_entry];

								pixels[pixel_index] = color.get_red();
								pixels[pixel_index + 1] = color.get_green();
								pixels[pixel_index + 2] = color.get_blue();
							}
						}
					}
					EVideoMode::Mode5 => {}
				}
			}
		} else {
			pixels = vec![31; SCREEN_TOTAL_PIXELS * 3];
		}

		pixels
	}
}

bitfield! {
	// LCD Control (Read/Write)
	pub struct DisplayControl(u16);
	impl Debug;
	u8, raw_bg_mode, _: 2, 0;
	pub get_display_frame_1, _: 4;
	pub get_h_blank_interval_free, _: 5;
	pub get_sprite_1d_mapping, _: 6;
	pub get_forced_blank, _: 7;
	pub get_screen_display_bg0, _: 8;
	pub get_screen_display_bg1, _: 9;
	pub get_screen_display_bg2, _: 10;
	pub get_screen_display_bg3, _: 11;
	pub get_screen_display_sprites, _: 12;
	pub get_window0_display, _: 13;
	pub get_window1_display, _: 14;
	pub get_sprite_window_display, _: 15;
}

impl DisplayControl {
	pub fn get_bg_mode(&self) -> Option<EVideoMode> {
		FromPrimitive::from_u8(self.raw_bg_mode())
	}

	pub fn get_screen_display_bg(&self, bg: usize) -> bool {
		self.bit(8 + bg)
	}
}

bitfield! {
	// General LCD Status (Read/Write)
	pub struct DisplayStatus(u16);
	impl Debug;
	u8;
	pub get_v_blank, set_v_blank: 0;
	pub get_h_blank, set_h_blank: 1;
	pub get_v_counter_flag, set_v_counter_flag: 2;
	pub get_v_blank_irq, _: 3;
	pub get_h_blank_irq, _: 4;
	pub get_v_counter_irq, _: 5;
	pub get_v_count_trigger, _: 15, 8;
}

bitfield! {
	// BG Control (R/W)
	pub struct BackgroundControl(u16);
	impl Debug;
	u8;
	pub get_bg_priority, _: 1, 0;
	raw_tile_data_address, _: 3, 2;
	pub get_mosaic, _: 6;
	pub get_is_256_palette, _: 7;
	raw_map_data_address, _: 12, 8;
	pub get_overflow_wraparound, _: 13;
	pub get_size, _: 15, 14;
}

impl BackgroundControl {
	pub fn get_tile_data_address(&self) -> usize {
		self.raw_tile_data_address() as usize * 0x4000
	}

	pub fn get_map_data_address(&self) -> usize {
		self.raw_map_data_address() as usize * 0x800
	}
}

bitfield! {
	pub struct BackgroundMap(u16);
	impl Debug;
	pub u16, from into usize, get_tile_number, _: 9, 0;
	pub get_h_flip, _: 10;
	pub get_v_flip, _: 11;
	pub u8, from into usize, get_palette_number, _: 15, 12;
}

pub struct BackgroundAffineMatrix {
	pa: FixedPoint16Bit,
	pb: FixedPoint16Bit,
	pc: FixedPoint16Bit,
	pd: FixedPoint16Bit,
	x: FixedPoint28Bit,
	y: FixedPoint28Bit,
}

impl BackgroundAffineMatrix {
	pub fn new() -> Self {
		Self {
			pa: FixedPoint16Bit(0),
			pb: FixedPoint16Bit(0),
			pc: FixedPoint16Bit(0),
			pd: FixedPoint16Bit(0),
			x: FixedPoint28Bit(0),
			y: FixedPoint28Bit(0),
		}
	}

	pub fn get_pa(&self) -> &FixedPoint16Bit {
		&self.pa
	}

	pub fn get_pb(&self) -> &FixedPoint16Bit {
		&self.pb
	}

	pub fn get_pc(&self) -> &FixedPoint16Bit {
		&self.pc
	}

	pub fn get_pd(&self) -> &FixedPoint16Bit {
		&self.pd
	}

	pub fn get_x(&self) -> &FixedPoint28Bit {
		&self.x
	}

	pub fn get_y(&self) -> &FixedPoint28Bit {
		&self.y
	}
}

bitfield! {
	pub struct FixedPoint16Bit(u16);
	impl Debug;
	pub u8, get_fractional, _: 7, 0;
	pub i8, from into i32, get_integer, _: 0xf, 8;
	pub i16, from into i32, get_value, _: 0xf, 0;
}

impl From<u16> for FixedPoint16Bit {
	fn from(value: u16) -> Self {
		Self(value)
	}
}

bitfield! {
	pub struct FixedPoint28Bit(u32);
	impl Debug;
	pub u8, get_fractional, _: 7, 0;
	u32, raw_integer, _: 27, 8;
	u32, raw_value, set_value: 27, 0;
}

impl FixedPoint28Bit {
	pub fn get_integer(&self) -> i32 {
		sign_extend(self.raw_integer(), 20)
	}

	pub fn get_value(&self) -> i32 {
		sign_extend(self.raw_value(), 28)
	}
}

#[derive(Debug, Copy, Clone, FromPrimitive, ToPrimitive, PartialEq)]
enum EBlendElement {
	OBJ,
	BG0,
	BG1,
	BG2,
	BG3,
	Backdrop,
}

bitfield! {
	/// Control of Window(s) (R/W)
	struct WindowControls(pub u8);
	impl Debug;
	pub get_bg0_enabled, _: 0;
	pub get_bg1_enabled, _: 1;
	pub get_bg2_enabled, _: 2;
	pub get_bg3_enabled, _: 3;
	pub get_obj_enabled, _: 4;
	pub get_blend_enabled, _: 5;
}

impl WindowControls {
	pub fn get_bg_enabled(&self, bg: usize) -> bool {
		self.bit(bg)
	}
}

bitfield! {
	/// Control of Inside of Window(s) (R/W)
	pub struct WinIn(u16);
	impl Debug;
	pub get_win0_bg0_enabled, _: 0;
	pub get_win0_bg1_enabled, _: 1;
	pub get_win0_bg2_enabled, _: 2;
	pub get_win0_bg3_enabled, _: 3;
	pub get_win0_obj_enabled, _: 4;
	pub get_win0_blend_enabled, _: 5;
	pub get_win1_bg0_enabled, _: 8;
	pub get_win1_bg1_enabled, _: 9;
	pub get_win1_bg2_enabled, _: 10;
	pub get_win1_bg3_enabled, _: 11;
	pub get_win1_obj_enabled, _: 12;
	pub get_win1_blend_enabled, _: 13;
}

impl WinIn {
	pub fn get_win_bg_enabled(&self, win: usize, bg: usize) -> bool {
		self.bit(win * 8 + bg)
	}

	pub fn get_win_obj_enabled(&self, win: usize) -> bool {
		self.bit(win * 8 + 4)
	}

	pub fn get_win_blend_enabled(&self, win: usize) -> bool {
		self.bit(win * 8 + 5)
	}

	pub fn get_win_enabled_elements(&self, win: usize) -> u8 {
		self.bit_range(5 + win * 8, win * 8)
	}
}

bitfield! {
	/// Control of Outside of Windows & Inside of OBJ Window (R/W)
	pub struct WinOut(u16);
	impl Debug;
	pub get_outside_win_bg0_enabled, _: 0;
	pub get_outside_win_bg1_enabled, _: 1;
	pub get_outside_win_bg2_enabled, _: 2;
	pub get_outside_win_bg3_enabled, _: 3;
	pub get_outside_win_obj_enabled, _: 4;
	pub get_outside_win_blend_enabled, _: 5;
	pub get_obj_win_bg0_enabled, _: 8;
	pub get_obj_win_bg1_enabled, _: 9;
	pub get_obj_win_bg2_enabled, _: 10;
	pub get_obj_win_bg3_enabled, _: 11;
	pub get_obj_win_obj_enabled, _: 12;
	pub get_obj_win_blend_enabled, _: 13;
}

impl WinOut {
	pub fn get_outside_win_bg_enabled(&self, bg: usize) -> bool {
		self.bit(bg)
	}

	pub fn get_obj_win_bg_enabled(&self, bg: usize) -> bool {
		self.bit(8 + bg)
	}

	pub fn get_win_enabled_elements(&self, win: usize) -> u8 {
		self.bit_range(5 + win * 8, win * 8)
	}
}

bitfield! {
	/// Mosaic Size (W)
	pub struct Mosaic(u16);
	impl Debug;
	u8;
	pub get_bg_h_size, _: 3, 0;
	pub get_bg_v_size, _: 7, 4;
	pub get_obj_h_size, _: 3, 0;
	pub get_obj_v_size, _: 7, 4;
}

bitfield! {
	/// Color Special Effects Selection (R/W)
	pub struct BlendControl(u16);
	impl Debug;
	u8;
	pub get_blend_bg0_source, _: 0;
	pub get_blend_bg1_source, _: 1;
	pub get_blend_bg2_source, _: 2;
	pub get_blend_bg3_source, _: 3;
	pub get_blend_obj_source, _: 4;
	pub get_blend_backdrop_source, _: 5;
	raw_blend_blend_mode, _: 7, 6;
	pub get_blend_bg0_target, _: 8;
	pub get_blend_bg1_target, _: 9;
	pub get_blend_bg2_target, _: 10;
	pub get_blend_bg3_target, _: 11;
	pub get_blend_obj_target, _: 12;
	pub get_blend_backdrop_target, _: 13;
}

impl BlendControl {
	pub fn get_blend_mode(&self) -> EBlendMode {
		FromPrimitive::from_u8(self.raw_blend_blend_mode()).unwrap()
	}

	pub fn get_blend_source_enabled(&self, element: EBlendElement) -> bool {
		match element {
			EBlendElement::OBJ => self.get_blend_obj_source(),
			EBlendElement::BG0 => self.get_blend_bg0_source(),
			EBlendElement::BG1 => self.get_blend_bg1_source(),
			EBlendElement::BG2 => self.get_blend_bg2_source(),
			EBlendElement::BG3 => self.get_blend_bg3_source(),
			EBlendElement::Backdrop => self.get_blend_backdrop_source(),
		}
	}

	pub fn get_blend_target_enabled(&self, element: EBlendElement) -> bool {
		match element {
			EBlendElement::OBJ => self.get_blend_obj_target(),
			EBlendElement::BG0 => self.get_blend_bg0_target(),
			EBlendElement::BG1 => self.get_blend_bg1_target(),
			EBlendElement::BG2 => self.get_blend_bg2_target(),
			EBlendElement::BG3 => self.get_blend_bg3_target(),
			EBlendElement::Backdrop => self.get_blend_backdrop_target(),
		}
	}
}

bitfield! {
	/// Alpha Blending Coefficients (R/W)
	pub struct BlendAlpha(u16);
	impl Debug;
	u8;
	pub get_alpha_a, _: 4, 0;
	pub get_alpha_b, _: 12, 8;
}

impl MemoryInterface for PPU {
	fn read_8(&self, address: u32) -> u8 {
		match address & 0xff00_0000 {
			crate::system::IO_ADDR => {
				let addr = address & 0x00ff_ffff;
				let shift = (addr as usize & 0x1) * 8;
				match addr & !0x1 {
					DISP_CNT_ADDRESS => self.disp_cnt.bit_range(shift + 7, shift),
					DISP_STAT_ADDRESS => self.disp_stat.bit_range(shift + 7, shift),
					VCOUNT_ADDRESS => self.v_count >> shift, // 0 if addressing the upper bits
					BG0_CNT_ADDRESS => self.bg_controls[0].bit_range(shift + 7, shift),
					BG1_CNT_ADDRESS => self.bg_controls[1].bit_range(shift + 7, shift),
					BG2_CNT_ADDRESS => self.bg_controls[2].bit_range(shift + 7, shift),
					BG3_CNT_ADDRESS => self.bg_controls[3].bit_range(shift + 7, shift),
					WIN_IN_ADDRESS => self.win_in.bit_range(shift + 7, shift),
					WIN_OUT_ADDRESS => self.win_out.bit_range(shift + 7, shift),
					BLD_CNT_ADDRESS => self.bld_cnt.bit_range(shift + 7, shift),
					BLD_ALPHA_ADDRESS => self.bld_alpha.bit_range(shift + 7, shift),
					_ => 0x0,
				}
			}
			PALETTE_RAM_ADDR => {
				let addr = address as usize & 0x3ff;
				let shift = (addr & 0x1) * 8;
				(self.palette_ram[addr / 2].get_value() >> shift) as u8
			}
			VRAM_ADDR => {
				let clamped_address = compute_vram_address(address);
				self.vram[clamped_address]
			}
			OAM_ADDR => unsafe { *((self.oam.as_ptr() as *mut u8).add((address & 0x3ff) as usize)) },
			_ => 0x0, // TODO: Return proper invalid value
		}
	}

	fn write_8(&mut self, address: u32, value: u8) {
		match address & 0xff00_0000 {
			crate::system::IO_ADDR => {
				let addr = address & 0x00ff_ffff;
				let shift16 = (addr as usize & 0x1) * 8;
				let shift32 = (addr as usize & 0x3) * 8;
				match addr & !0x1 {
					DISP_CNT_ADDRESS => self.disp_cnt.set_bit_range(shift16 + 7, shift16, value),
					DISP_STAT_ADDRESS => {
						if shift16 == 0 {
							self.disp_stat.set_bit_range(7, 3, value)
						} else {
							self.disp_stat.set_bit_range(15, 8, value)
						}
					}
					VCOUNT_ADDRESS => {}
					BG0_CNT_ADDRESS => self.bg_controls[0].set_bit_range(shift16 + 7, shift16, value),
					BG1_CNT_ADDRESS => self.bg_controls[1].set_bit_range(shift16 + 7, shift16, value),
					BG2_CNT_ADDRESS => self.bg_controls[2].set_bit_range(shift16 + 7, shift16, value),
					BG3_CNT_ADDRESS => self.bg_controls[3].set_bit_range(shift16 + 7, shift16, value),
					BG0_HOFS_ADDRESS => self.bg_hofs[0].set_bit_range(shift16 + 7, shift16, value),
					BG0_VOFS_ADDRESS => self.bg_vofs[0].set_bit_range(shift16 + 7, shift16, value),
					BG1_HOFS_ADDRESS => self.bg_hofs[1].set_bit_range(shift16 + 7, shift16, value),
					BG1_VOFS_ADDRESS => self.bg_vofs[1].set_bit_range(shift16 + 7, shift16, value),
					BG2_HOFS_ADDRESS => self.bg_hofs[2].set_bit_range(shift16 + 7, shift16, value),
					BG2_VOFS_ADDRESS => self.bg_vofs[2].set_bit_range(shift16 + 7, shift16, value),
					BG3_HOFS_ADDRESS => self.bg_hofs[3].set_bit_range(shift16 + 7, shift16, value),
					BG3_VOFS_ADDRESS => self.bg_vofs[3].set_bit_range(shift16 + 7, shift16, value),
					BG2_PA_ADDRESS => self.bg_affine_matrices[0].pa.set_bit_range(shift16 + 7, shift16, value),
					BG2_PB_ADDRESS => self.bg_affine_matrices[0].pb.set_bit_range(shift16 + 7, shift16, value),
					BG2_PC_ADDRESS => self.bg_affine_matrices[0].pc.set_bit_range(shift16 + 7, shift16, value),
					BG2_PD_ADDRESS => self.bg_affine_matrices[0].pd.set_bit_range(shift16 + 7, shift16, value),
					BG2_X_LO_ADDRESS => self.bg_affine_matrices[0].x.set_bit_range(shift32 + 7, shift32, value),
					BG2_X_HI_ADDRESS => self.bg_affine_matrices[0].x.set_bit_range(std::cmp::min(shift32 + 7, 27), shift32, value),
					BG2_Y_LO_ADDRESS => self.bg_affine_matrices[0].y.set_bit_range(shift32 + 7, shift32, value),
					BG2_Y_HI_ADDRESS => self.bg_affine_matrices[0].y.set_bit_range(std::cmp::min(shift32 + 7, 27), shift32, value),
					BG3_PA_ADDRESS => self.bg_affine_matrices[1].pa.set_bit_range(shift16 + 7, shift16, value),
					BG3_PB_ADDRESS => self.bg_affine_matrices[1].pb.set_bit_range(shift16 + 7, shift16, value),
					BG3_PC_ADDRESS => self.bg_affine_matrices[1].pc.set_bit_range(shift16 + 7, shift16, value),
					BG3_PD_ADDRESS => self.bg_affine_matrices[1].pd.set_bit_range(shift16 + 7, shift16, value),
					BG3_X_LO_ADDRESS => self.bg_affine_matrices[1].x.set_bit_range(shift32 + 7, shift32, value),
					BG3_X_HI_ADDRESS => self.bg_affine_matrices[1].x.set_bit_range(std::cmp::min(shift32 + 7, 27), shift32, value),
					BG3_Y_LO_ADDRESS => self.bg_affine_matrices[1].y.set_bit_range(shift32 + 7, shift32, value),
					BG3_Y_HI_ADDRESS => self.bg_affine_matrices[1].y.set_bit_range(std::cmp::min(shift32 + 7, 27), shift32, value),
					WIN0_H_ADDRESS => self.win_dimensions[0].h.set_bit_range(shift16 + 7, shift16, value),
					WIN1_H_ADDRESS => self.win_dimensions[1].h.set_bit_range(shift16 + 7, shift16, value),
					WIN0_V_ADDRESS => self.win_dimensions[0].v.set_bit_range(shift16 + 7, shift16, value),
					WIN1_V_ADDRESS => self.win_dimensions[1].v.set_bit_range(shift16 + 7, shift16, value),
					WIN_IN_ADDRESS => self.win_in.set_bit_range(shift16 + 7, shift16, value),
					WIN_OUT_ADDRESS => self.win_out.set_bit_range(shift16 + 7, shift16, value),
					MOSAIC_LO_ADDRESS => self.mosaic.set_bit_range(shift16 + 7, shift16, value),
					BLD_CNT_ADDRESS => self.bld_cnt.set_bit_range(shift16 + 7, shift16, value),
					BLD_ALPHA_ADDRESS => self.bld_alpha.set_bit_range(shift16 + 7, shift16, value),
					BLD_Y_LO_ADDRESS => self.bld_y.set_bit_range(shift16 + 7, shift16, value),
					_ => {}
				}
			}
			// NOTE: Writes to BG (6000000h-600FFFFh) (or 6000000h-6013FFFh in Bitmap mode) and to Palette (5000000h-50003FFh) are writing the new 8bit value to BOTH upper and lower 8bits of the addressed halfword, ie. "[addr AND NOT 1]=data*101h"
			PALETTE_RAM_ADDR => {
				let addr = address as usize & 0x3ff;
				let color = Color((value as u16) * 0x101);
				self.palette_ram[addr / 2] = color;
			}
			VRAM_ADDR => {
				let clamped_address = compute_vram_address(address);
				let end_bg_address;
				if let Some(video_mode) = self.get_disp_cnt().get_bg_mode() {
					end_bg_address = if video_mode == EVideoMode::Mode3 || video_mode == EVideoMode::Mode4 || video_mode == EVideoMode::Mode5 {
						0x0600_FFFF
					} else {
						0x0601_3FFF
					};
				} else {
					end_bg_address = 0x0600_FFFF;
				}

				if clamped_address >= 0x0600_0000 && clamped_address < end_bg_address {
					unsafe {
						*(self.vram.as_ptr().add(clamped_address & !0x1) as *mut u16) = (value as u16) * 0x101;
					}
				}
			}
			OAM_ADDR => {} // NOTE: No 8bit write is allowed to OAM
			_ => {}
		}
	}

	fn read_16(&self, address: u32) -> u16 {
		unsafe {
			match address & 0xff00_0000 {
				crate::system::IO_ADDR => {
					let addr = address & 0x00ff_ffff;
					match addr {
						DISP_CNT_ADDRESS => self.disp_cnt.0,
						DISP_STAT_ADDRESS => self.disp_stat.0,
						VCOUNT_ADDRESS => self.v_count as u16,
						BG0_CNT_ADDRESS => self.bg_controls[0].0,
						BG1_CNT_ADDRESS => self.bg_controls[1].0,
						BG2_CNT_ADDRESS => self.bg_controls[2].0,
						BG3_CNT_ADDRESS => self.bg_controls[3].0,
						WIN_IN_ADDRESS => self.win_in.0,
						WIN_OUT_ADDRESS => self.win_out.0,
						BLD_CNT_ADDRESS => self.bld_cnt.0,
						BLD_ALPHA_ADDRESS => self.bld_alpha.0,
						_ => 0x0,
					}
				}
				PALETTE_RAM_ADDR => {
					let addr = address as usize & 0x3ff;
					self.palette_ram[addr / 2].get_value()
				}
				VRAM_ADDR => {
					let clamped_address = compute_vram_address(address);
					*(self.vram.as_ptr().add(clamped_address) as *mut u16) as u16
				}
				OAM_ADDR => *((self.oam.as_ptr() as *mut u8).add((address & 0x3ff) as usize) as *mut u16) as u16,
				_ => 0x0, // TODO: Return proper invalid value
			}
		}
	}

	fn write_16(&mut self, address: u32, value: u16) {
		unsafe {
			match address & 0xff00_0000 {
				crate::system::IO_ADDR => {
					let addr = address & 0x00ff_ffff;
					match addr {
						DISP_CNT_ADDRESS => self.disp_cnt.0 = value,
						DISP_STAT_ADDRESS => {
							let bits: u16 = value.bit_range(15, 3);
							self.disp_stat.set_bit_range(15, 3, bits)
						}
						VCOUNT_ADDRESS => {}
						BG0_CNT_ADDRESS => self.bg_controls[0].0 = value,
						BG1_CNT_ADDRESS => self.bg_controls[1].0 = value,
						BG2_CNT_ADDRESS => self.bg_controls[2].0 = value,
						BG3_CNT_ADDRESS => self.bg_controls[3].0 = value,
						BG0_HOFS_ADDRESS => self.bg_hofs[0] = value,
						BG0_VOFS_ADDRESS => self.bg_vofs[0] = value,
						BG1_HOFS_ADDRESS => self.bg_hofs[1] = value,
						BG1_VOFS_ADDRESS => self.bg_vofs[1] = value,
						BG2_HOFS_ADDRESS => self.bg_hofs[2] = value,
						BG2_VOFS_ADDRESS => self.bg_vofs[2] = value,
						BG3_HOFS_ADDRESS => self.bg_hofs[3] = value,
						BG3_VOFS_ADDRESS => self.bg_vofs[3] = value,
						BG2_PA_ADDRESS => self.bg_affine_matrices[0].pa.0 = value,
						BG2_PB_ADDRESS => self.bg_affine_matrices[0].pb.0 = value,
						BG2_PC_ADDRESS => self.bg_affine_matrices[0].pc.0 = value,
						BG2_PD_ADDRESS => self.bg_affine_matrices[0].pd.0 = value,
						BG2_X_LO_ADDRESS => self.bg_affine_matrices[0].x.set_bit_range(15, 0, value),
						BG2_X_HI_ADDRESS => self.bg_affine_matrices[0].x.set_bit_range(27, 16, value),
						BG2_Y_LO_ADDRESS => self.bg_affine_matrices[0].y.set_bit_range(15, 0, value),
						BG2_Y_HI_ADDRESS => self.bg_affine_matrices[0].y.set_bit_range(27, 16, value),
						BG3_PA_ADDRESS => self.bg_affine_matrices[1].pa.0 = value,
						BG3_PB_ADDRESS => self.bg_affine_matrices[1].pb.0 = value,
						BG3_PC_ADDRESS => self.bg_affine_matrices[1].pc.0 = value,
						BG3_PD_ADDRESS => self.bg_affine_matrices[1].pd.0 = value,
						BG3_X_LO_ADDRESS => self.bg_affine_matrices[1].x.set_bit_range(15, 0, value),
						BG3_X_HI_ADDRESS => self.bg_affine_matrices[1].x.set_bit_range(27, 16, value),
						BG3_Y_LO_ADDRESS => self.bg_affine_matrices[1].y.set_bit_range(15, 0, value),
						BG3_Y_HI_ADDRESS => self.bg_affine_matrices[1].y.set_bit_range(27, 16, value),
						WIN0_H_ADDRESS => self.win_dimensions[0].h = value,
						WIN1_H_ADDRESS => self.win_dimensions[1].h = value,
						WIN0_V_ADDRESS => self.win_dimensions[0].v = value,
						WIN1_V_ADDRESS => self.win_dimensions[1].v = value,
						WIN_IN_ADDRESS => self.win_in.0 = value,
						WIN_OUT_ADDRESS => self.win_out.0 = value,
						MOSAIC_LO_ADDRESS => self.mosaic.0 = value,
						BLD_CNT_ADDRESS => self.bld_cnt.0 = value,
						BLD_ALPHA_ADDRESS => self.bld_alpha.0 = value,
						BLD_Y_LO_ADDRESS => self.bld_y = value,
						_ => {}
					}
				}
				PALETTE_RAM_ADDR => {
					let addr = address as usize & 0x3ff;
					let color = Color(value);
					self.palette_ram[addr / 2] = color;
				}
				VRAM_ADDR => {
					let clamped_address = compute_vram_address(address);
					*(self.vram.as_ptr().add(clamped_address) as *mut u16) = value
				}
				OAM_ADDR => *((self.oam.as_ptr() as *mut u8).add((address & 0x3ff) as usize) as *mut u16) = value,
				_ => {}
			}
		}
	}

	fn read_32(&self, address: u32) -> u32 {
		unsafe {
			match address & 0xff00_0000 {
				crate::system::IO_ADDR => {
					let addr = address & 0x00ff_ffff;
					// NOTE: Memory accesses are always aligned!!!
					match addr {
						DISP_CNT_ADDRESS => self.disp_cnt.0 as u32,
						DISP_STAT_ADDRESS => self.disp_stat.0 as u32 | ((self.v_count as u32) << 16),
						BG0_CNT_ADDRESS => self.bg_controls[0].0 as u32 | ((self.bg_controls[1].0 as u32) << 16),
						BG2_CNT_ADDRESS => self.bg_controls[2].0 as u32 | ((self.bg_controls[3].0 as u32) << 16),
						WIN_IN_ADDRESS => self.win_in.0 as u32 | ((self.win_out.0 as u32) << 16),
						BLD_CNT_ADDRESS => self.bld_cnt.0 as u32 | ((self.bld_alpha.0 as u32) << 16),
						_ => 0x0,
					}
				}
				PALETTE_RAM_ADDR => {
					let addr = (address as usize & 0x3ff) / 2;
					self.palette_ram[addr].get_value() as u32 | (self.palette_ram[addr + 1].get_value() as u32) << 16
				}
				VRAM_ADDR => {
					let clamped_address = compute_vram_address(address);
					*(self.vram.as_ptr().add(clamped_address) as *mut u32) as u32
				}
				OAM_ADDR => *((self.oam.as_ptr() as *mut u8).add((address & 0x3ff) as usize) as *mut u32) as u32,
				_ => 0x0, // TODO: Return proper invalid value
			}
		}
	}

	fn write_32(&mut self, address: u32, value: u32) {
		unsafe {
			match address & 0xff00_0000 {
				crate::system::IO_ADDR => {
					let addr = address & 0x00ff_ffff;
					match addr {
						DISP_CNT_ADDRESS => self.disp_cnt.0 = value as u16,
						DISP_STAT_ADDRESS => {
							let bits: u16 = value.bit_range(15, 3);
							self.disp_stat.set_bit_range(15, 3, bits)
						}
						BG0_CNT_ADDRESS => {
							self.bg_controls[0].0 = value as u16;
							self.bg_controls[1].0 = (value >> 16) as u16;
						}
						BG2_CNT_ADDRESS => {
							self.bg_controls[2].0 = value as u16;
							self.bg_controls[3].0 = (value >> 16) as u16;
						}
						BG0_HOFS_ADDRESS => {
							self.bg_hofs[0] = value as u16;
							self.bg_vofs[0] = (value >> 16) as u16;
						}
						BG1_HOFS_ADDRESS => {
							self.bg_hofs[1] = value as u16;
							self.bg_vofs[1] = (value >> 16) as u16;
						}
						BG2_HOFS_ADDRESS => {
							self.bg_hofs[2] = value as u16;
							self.bg_vofs[2] = (value >> 16) as u16;
						}
						BG3_HOFS_ADDRESS => {
							self.bg_hofs[3] = value as u16;
							self.bg_vofs[3] = (value >> 16) as u16;
						}
						BG2_PA_ADDRESS => {
							self.bg_affine_matrices[0].pa.0 = value as u16;
							self.bg_affine_matrices[0].pb.0 = (value >> 16) as u16;
						}
						BG2_PC_ADDRESS => {
							self.bg_affine_matrices[0].pc.0 = value as u16;
							self.bg_affine_matrices[0].pd.0 = (value >> 16) as u16;
						}
						BG2_X_LO_ADDRESS => {
							self.bg_affine_matrices[0].x.set_value(value);
						}
						BG2_Y_LO_ADDRESS => {
							self.bg_affine_matrices[0].y.set_value(value);
						}
						BG3_PA_ADDRESS => {
							self.bg_affine_matrices[1].pa.0 = value as u16;
							self.bg_affine_matrices[1].pb.0 = (value >> 16) as u16;
						}
						BG3_PC_ADDRESS => {
							self.bg_affine_matrices[1].pc.0 = value as u16;
							self.bg_affine_matrices[1].pd.0 = (value >> 16) as u16;
						}
						BG3_X_LO_ADDRESS => {
							self.bg_affine_matrices[1].x.set_value(value);
						}
						BG3_Y_LO_ADDRESS => {
							self.bg_affine_matrices[1].y.set_value(value);
						}
						WIN0_H_ADDRESS => {
							self.win_dimensions[0].h = value as u16;
							self.win_dimensions[1].h = (value >> 16) as u16;
						}
						WIN0_V_ADDRESS => {
							self.win_dimensions[0].v = value as u16;
							self.win_dimensions[1].v = (value >> 16) as u16;
						}
						WIN_IN_ADDRESS => {
							self.win_in.0 = value as u16;
							self.win_out.0 = (value >> 16) as u16;
						}
						MOSAIC_LO_ADDRESS => self.mosaic.0 = value as u16,
						BLD_CNT_ADDRESS => {
							self.bld_cnt.0 = value as u16;
							self.bld_alpha.0 = (value >> 16) as u16;
						}
						BLD_Y_LO_ADDRESS => self.bld_y = value as u16,
						_ => {}
					}
				}
				PALETTE_RAM_ADDR => {
					let addr = (address as usize & 0x3ff) / 2;
					let color_lo = Color(value.bit_range(15, 0));
					let color_hi = Color(value.bit_range(31, 16));
					self.palette_ram[addr] = color_lo;
					self.palette_ram[addr + 1] = color_hi;
				}
				VRAM_ADDR => {
					let clamped_address = compute_vram_address(address);
					*(self.vram.as_ptr().add(clamped_address) as *mut u32) = value
				}
				OAM_ADDR => *((self.oam.as_ptr() as *mut u8).add((address & 0x3ff) as usize) as *mut u32) = value,
				_ => {}
			}
		}
	}
}
