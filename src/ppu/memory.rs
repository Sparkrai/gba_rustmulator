use crate::ppu::*;

fn compute_vram_address(address: u32) -> usize {
	let clamped_address = address as usize & (VRAM_MIRRORED_SIZE - 1);
	if clamped_address >= VRAM_SIZE && clamped_address < VRAM_MIRRORED_SIZE {
		clamped_address - (VRAM_MIRRORED_SIZE - VRAM_SIZE)
	} else {
		clamped_address
	}
}

impl MemoryInterface for PPU {
	fn read_8(&mut self, address: u32) -> u8 {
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
				let end_bg_address = if let Some(video_mode) = self.get_disp_cnt().get_bg_mode() {
					if video_mode == EVideoMode::Mode3 || video_mode == EVideoMode::Mode4 || video_mode == EVideoMode::Mode5 {
						0x1_3FFF
					} else {
						0xFFFF
					}
				} else {
					0xFFFF
				};

				if clamped_address < end_bg_address {
					unsafe {
						*(self.vram.as_ptr().add(clamped_address & !0x1) as *mut u16) = (value as u16) * 0x101;
					}
				}
			}
			OAM_ADDR => {} // NOTE: No 8bit write is allowed to OAM
			_ => {}
		}
	}

	fn read_16(&mut self, address: u32) -> u16 {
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

	fn read_32(&mut self, address: u32) -> u32 {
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
