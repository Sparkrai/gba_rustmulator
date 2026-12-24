use crate::ppu::{PPU, PPU_REGISTERS_END};
use crate::system::io::IORegisters;

mod io;

// Sizes
pub const BIOS_SIZE: u32 = 0x4000;
pub const EWRAM_SIZE: usize = 256 * 1024;
pub const IWRAM_SIZE: usize = 32 * 1024;

pub const CARTRIDGE_ROM_SIZE: usize = 0x01FF_FFFF; // 32Mb
pub const CARTRIDGE_SRAM_SIZE: usize = 64 * 1024;

// Addresses
pub const BIOS_ADDR: u32 = 0x0000_0000;
pub const EWRAM_ADDR: u32 = 0x0200_0000;
pub const IWRAM_ADDR: u32 = 0x0300_0000;
pub const IO_ADDR: u32 = 0x0400_0000;
pub const PALETTE_RAM_ADDR: u32 = 0x0500_0000;
pub const VRAM_ADDR: u32 = 0x0600_0000;
pub const OAM_ADDR: u32 = 0x0700_0000;
pub const CARTRIDGE_WS0_LO: u32 = 0x0800_0000;
pub const CARTRIDGE_WS0_HI: u32 = 0x0900_0000;
pub const CARTRIDGE_WS1_LO: u32 = 0x0A00_0000;
pub const CARTRIDGE_WS1_HI: u32 = 0x0B00_0000;
pub const CARTRIDGE_WS2_LO: u32 = 0x0C00_0000;
pub const CARTRIDGE_WS2_HI: u32 = 0x0D00_0000;
pub const CARTRIDGE_SRAM_LO: u32 = 0x0E00_0000;
pub const CARTRIDGE_SRAM_HI: u32 = 0x0F00_0000;

/// Provides read/write access to the system
pub trait MemoryInterface {
	fn read_8(&mut self, address: u32) -> u8;
	fn write_8(&mut self, address: u32, value: u8);
	fn read_16(&mut self, address: u32) -> u16;
	fn write_16(&mut self, address: u32, value: u16);
	fn read_32(&mut self, address: u32) -> u32;
	fn write_32(&mut self, address: u32, value: u32);
}

/// The system bus
///
/// This unit emulates the memory bus by redirecting data requests to the right components (eg. PPU, IWRAM, etc...)
pub struct SystemBus {
	bios: Box<[u8]>,
	external_wram: Box<[u8]>,
	internal_wram: Box<[u8]>,
	pub io_regs: IORegisters,
	pub ppu: PPU,
	cartridge_rom: Box<[u8]>,
	cartridge_sram: Box<[u8]>,

	current_cycle: u64,

	// Wether the program counter is currently inside the BIOS region
	pub is_in_bios: bool,
	last_bios_read: u32,
}

impl SystemBus {
	pub fn new_with_cartridge(bios_data: Box<[u8]>, cartridge_data: Box<[u8]>) -> Self {
		Self {
			bios: bios_data,
			external_wram: vec![0; EWRAM_SIZE].into_boxed_slice(),
			internal_wram: vec![0; IWRAM_SIZE].into_boxed_slice(),
			io_regs: IORegisters::new(),
			ppu: PPU::new(),
			cartridge_rom: cartridge_data,
			cartridge_sram: vec![0xFF; CARTRIDGE_SRAM_SIZE].into_boxed_slice(),
			current_cycle: 0,
			is_in_bios: true,
			last_bios_read: 0,
		}
	}

	pub fn new(bios_data: Box<[u8]>) -> Self {
		Self {
			bios: bios_data,
			external_wram: vec![0; EWRAM_SIZE].into_boxed_slice(),
			internal_wram: vec![0; IWRAM_SIZE].into_boxed_slice(),
			io_regs: IORegisters::new(),
			ppu: PPU::new(),
			cartridge_rom: Vec::<u8>::new().into_boxed_slice(),
			cartridge_sram: vec![0; CARTRIDGE_SRAM_SIZE].into_boxed_slice(),
			current_cycle: 0,
			is_in_bios: true,
			last_bios_read: 0,
		}
	}

	pub fn step(&mut self) {
		self.current_cycle += 1;
	}

	pub fn get_current_cycle(&self) -> u64 {
		self.current_cycle
	}
}

fn rotate_half(data: u16, address: u32) -> u16 {
	data.rotate_right((address & 0x1) * 8)
}

fn rotate_word(data: u32, address: u32) -> u32 {
	data.rotate_right((address & 0x3) * 8)
}

fn read_half_rotate(memory: &[u8], address: u32) -> u16 {
	rotate_half(unsafe { *(memory.as_ptr().add(address as usize & !0x1) as *const u16) }, address)
}

fn read_word_rotate(memory: &[u8], address: u32) -> u32 {
	rotate_word(unsafe { *(memory.as_ptr().add(address as usize & !0x3) as *const u32) }, address)
}

fn write_half(memory: &mut [u8], address: u32, value: u16) {
	let addr = address as usize & !0x1;
	memory[addr..addr + 2].copy_from_slice(&value.to_le_bytes());
}

fn write_word(memory: &mut [u8], address: u32, value: u32) {
	let addr = address as usize & !0x3;
	memory[addr..addr + 4].copy_from_slice(&value.to_le_bytes());
}

#[test]
fn test_read() {
	let mut mem = vec![0u8; 10];
	write_word(&mut mem, 2, 0x1234_5678u32);

	assert_eq!(0x1234_5678u32, read_word_rotate(&mem, 0));
	assert_eq!(0x1234_5678u32.rotate_right(8), read_word_rotate(&mem, 1));
	assert_eq!(0x1234_5678u32.rotate_right(16), read_word_rotate(&mem, 2));
	assert_eq!(0x1234_5678u32.rotate_right(24), read_word_rotate(&mem, 3));

	assert_eq!(0x1234u16, read_half_rotate(&mem, 2));
	assert_eq!(0x1234u16.rotate_right(8), read_half_rotate(&mem, 3));
}

impl MemoryInterface for SystemBus {
	fn read_8(&mut self, address: u32) -> u8 {
		match address & 0xff00_0000 {
			BIOS_ADDR => {
				if self.is_in_bios && address < BIOS_SIZE {
					let data = self.bios[address as usize];
					self.last_bios_read = data as u32;
					data
				} else {
					self.last_bios_read as u8
				}
			}
			EWRAM_ADDR => self.external_wram[(address & 0x3_ffff) as usize],
			IWRAM_ADDR => self.internal_wram[(address & 0x7fff) as usize],
			IO_ADDR => {
				if address & 0x00ff_ffff <= PPU_REGISTERS_END {
					self.ppu.read_8(address)
				} else {
					self.io_regs.read_8(address)
				}
			}
			PALETTE_RAM_ADDR | VRAM_ADDR | OAM_ADDR => self.ppu.read_8(address),
			CARTRIDGE_WS0_LO | CARTRIDGE_WS0_HI | CARTRIDGE_WS1_LO | CARTRIDGE_WS1_HI | CARTRIDGE_WS2_LO | CARTRIDGE_WS2_HI => {
				let addr = address as usize & 0xff_ffff;
				if self.cartridge_rom.len() > addr {
					self.cartridge_rom[addr]
				} else {
					((address / 2) & 0xffff) as u8
				}
			}
			CARTRIDGE_SRAM_LO | CARTRIDGE_SRAM_HI => self.cartridge_sram[(address & 0xffff) as usize],
			_ => 0x0, // TODO: Return proper invalid value
		}
	}

	fn write_8(&mut self, address: u32, value: u8) {
		match address & 0xff00_0000 {
			EWRAM_ADDR => self.external_wram[(address & 0x3_ffff) as usize] = value,
			IWRAM_ADDR => self.internal_wram[(address & 0x7fff) as usize] = value,
			IO_ADDR => {
				if address & 0x00ff_ffff <= PPU_REGISTERS_END {
					self.ppu.write_8(address, value);
				} else {
					self.io_regs.write_8(address, value);
				}
			}
			PALETTE_RAM_ADDR | VRAM_ADDR | OAM_ADDR => self.ppu.write_8(address, value),
			CARTRIDGE_WS0_LO | CARTRIDGE_WS0_HI | CARTRIDGE_WS1_LO | CARTRIDGE_WS1_HI | CARTRIDGE_WS2_LO | CARTRIDGE_WS2_HI => {
				let addr = address as usize & 0xff_ffff;
				if self.cartridge_rom.len() > addr {
					self.cartridge_rom[addr] = value
				}
			}
			CARTRIDGE_SRAM_LO | CARTRIDGE_SRAM_HI => self.cartridge_sram[(address & 0xffff) as usize] = value,
			_ => {}
		}
	}

	fn read_16(&mut self, address: u32) -> u16 {
		match address & 0xff00_0000 {
			BIOS_ADDR => {
				if self.is_in_bios && address < BIOS_SIZE {
					let data = read_half_rotate(&self.bios, address);
					self.last_bios_read = data as u32;
					data
				} else {
					self.last_bios_read as u16
				}
			}
			EWRAM_ADDR => read_half_rotate(&self.external_wram, address & 0x3_ffff),
			IWRAM_ADDR => read_half_rotate(&self.internal_wram, address & 0x7fff),
			IO_ADDR => {
				if address & 0x00ff_ffff <= PPU_REGISTERS_END {
					rotate_half(self.ppu.read_16(address & !0x1), address)
				} else {
					rotate_half(self.io_regs.read_16(address & !0x1), address)
				}
			}
			PALETTE_RAM_ADDR | VRAM_ADDR | OAM_ADDR => rotate_half(self.ppu.read_16(address & !0x1), address),
			CARTRIDGE_WS0_LO | CARTRIDGE_WS0_HI | CARTRIDGE_WS1_LO | CARTRIDGE_WS1_HI | CARTRIDGE_WS2_LO | CARTRIDGE_WS2_HI => {
				let addr = address & 0xff_ffff;
				if self.cartridge_rom.len() > addr as usize {
					read_half_rotate(&self.cartridge_rom, addr)
				} else {
					((address / 2) & 0xffff) as u16
				}
			}
			CARTRIDGE_SRAM_LO | CARTRIDGE_SRAM_HI => {
				let value = self.read_8(address);
				value as u16 * 0x0101
			}
			_ => 0x0, // TODO: Return proper invalid value
		}
	}

	fn write_16(&mut self, address: u32, value: u16) {
		match address & 0xff00_0000 {
			EWRAM_ADDR => write_half(&mut self.external_wram, address & 0x3_ffff, value),
			IWRAM_ADDR => write_half(&mut self.internal_wram, address & 0x7fff, value),
			IO_ADDR => {
				if address & 0x00ff_ffff <= PPU_REGISTERS_END {
					self.ppu.write_16(address & !0x1, value);
				} else {
					self.io_regs.write_16(address & !0x1, value);
				}
			}
			PALETTE_RAM_ADDR | VRAM_ADDR | OAM_ADDR => self.ppu.write_16(address & !0x1, value),
			CARTRIDGE_WS0_LO | CARTRIDGE_WS0_HI | CARTRIDGE_WS1_LO | CARTRIDGE_WS1_HI | CARTRIDGE_WS2_LO | CARTRIDGE_WS2_HI => {
				let addr = address & 0xff_ffff;
				if self.cartridge_rom.len() > addr as usize {
					write_half(&mut self.cartridge_rom, addr, value)
				}
			}
			CARTRIDGE_SRAM_LO | CARTRIDGE_SRAM_HI => {
				self.cartridge_sram[(address & 0xffff) as usize] = value.rotate_right((address & 0x1) * 8) as u8;
			}
			_ => {}
		}
	}

	fn read_32(&mut self, address: u32) -> u32 {
		match address & 0xff00_0000 {
			BIOS_ADDR => {
				if self.is_in_bios && address < BIOS_SIZE {
					let data = read_word_rotate(&self.bios, address);
					self.last_bios_read = data;
					data
				} else {
					self.last_bios_read
				}
			}
			EWRAM_ADDR => read_word_rotate(&self.external_wram, address & 0x3_ffff),
			IWRAM_ADDR => read_word_rotate(&self.internal_wram, address & 0x7fff),
			IO_ADDR => {
				if address & 0x00ff_ffff <= PPU_REGISTERS_END {
					rotate_word(self.ppu.read_32(address & !0x3), address)
				} else {
					rotate_word(self.io_regs.read_32(address & !0x3), address)
				}
			}
			PALETTE_RAM_ADDR | VRAM_ADDR | OAM_ADDR => rotate_word(self.ppu.read_32(address & !0x3), address),
			CARTRIDGE_WS0_LO | CARTRIDGE_WS0_HI | CARTRIDGE_WS1_LO | CARTRIDGE_WS1_HI | CARTRIDGE_WS2_LO | CARTRIDGE_WS2_HI => {
				let addr = address & 0xff_ffff;
				if self.cartridge_rom.len() > addr as usize {
					read_word_rotate(&self.cartridge_rom, addr)
				} else {
					(address / 2) & 0xffff
				}
			}
			CARTRIDGE_SRAM_LO | CARTRIDGE_SRAM_HI => {
				let value = self.read_8(address);
				value as u32 * 0x0101_0101
			}
			_ => 0x0, // TODO: Return proper invalid value
		}
	}

	fn write_32(&mut self, address: u32, value: u32) {
		match address & 0xff00_0000 {
			EWRAM_ADDR => write_word(&mut self.external_wram, address & 0x3_ffff, value),
			IWRAM_ADDR => write_word(&mut self.internal_wram, address & 0x7fff, value),
			IO_ADDR => {
				if address & 0x00ff_ffff <= PPU_REGISTERS_END {
					self.ppu.write_32(address & !0x3, value);
				} else {
					self.io_regs.write_32(address & !0x3, value);
				}
			}
			PALETTE_RAM_ADDR | VRAM_ADDR | OAM_ADDR => self.ppu.write_32(address & !0x3, value),
			CARTRIDGE_WS0_LO | CARTRIDGE_WS0_HI | CARTRIDGE_WS1_LO | CARTRIDGE_WS1_HI | CARTRIDGE_WS2_LO | CARTRIDGE_WS2_HI => {
				let addr = address & 0xff_ffff;
				if self.cartridge_rom.len() > addr as usize {
					write_word(&mut self.cartridge_rom, addr, value);
				}
			}
			CARTRIDGE_SRAM_LO | CARTRIDGE_SRAM_HI => {
				self.cartridge_sram[(address & 0xffff) as usize] = value.rotate_right((address & 0x3) * 8) as u8;
			}
			_ => {}
		}
	}
}
