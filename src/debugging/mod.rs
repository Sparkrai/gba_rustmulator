use bitfield::Bit;
use imgui::*;

use crate::arm7tdmi::EOperatingMode;
use crate::arm7tdmi::cpu::CPU;
use crate::debugging::disassembling::{disassemble_arm, disassemble_thumb};
use crate::ppu::{Color, PALETTE_RAM_SIZE, SpriteEntry};
use crate::system::{MemoryInterface, PALETTE_RAM_ADDR, SystemBus};

pub mod disassembling;

pub fn build_memory_debug_window(
	cpu: &CPU,
	bus: &mut SystemBus,
	show_memory_window: &mut bool,
	address: &mut u32,
	debug_mode: &mut bool,
	execute_step: &mut bool,
	breakpoint_set: &mut bool,
	write_flow_to_file: &mut bool,
	breakpoint_address: &mut u32,
	ui: &&mut Ui,
) {
	ui.window("Current Memory")
		.size([600.0, 500.0], Condition::FirstUseEver)
		.opened(show_memory_window)
		.position([750.0, 75.0], Condition::FirstUseEver)
		.build(|| {
			if !*debug_mode {
				if *breakpoint_set {
					if *address == cpu.get_current_pc() {
						*debug_mode = true;
					}
				} else {
					*address = cpu.get_current_pc();
				}
			}

			let pc_offset = if cpu.get_cpsr().get_t() { 4 } else { 8 };

			ui.text("Current instruction highlighted");

			if ui.button("Step") || ui.is_key_down(Key::Space) && *debug_mode {
				*execute_step = true;
				*address = cpu.get_current_pc();
			}
			ui.same_line();
			ui.checkbox("Debug", debug_mode);

			let mut new_address = if *breakpoint_set { *breakpoint_address } else { *address } as i32;
			if ui.button("Current PC") {
				*address = cpu.get_current_pc();
			}

			ui.same_line();
			if ui.input_int("Address", &mut new_address).step(4).chars_hexadecimal(true).build() && *debug_mode {
				if *breakpoint_set {
					*breakpoint_address = new_address as u32;
				} else {
					*address = new_address as u32;
				}
			}

			if ui.button("Set/Unset Breakpoint") && *debug_mode {
				*breakpoint_set = !*breakpoint_set;
				*breakpoint_address = new_address as u32;
			}

			ui.same_line();
			ui.checkbox("Write Flow", write_flow_to_file);

			ui.separator();
			if let Some(scroll_token) = ui.child_window("##ScrollingRegion").begin() {
				ui.columns(3, "system", true);
				ui.set_column_width(0, 95.0);

				const ENTRIES: i32 = 20;
				let starting_address = (if *breakpoint_set { cpu.get_current_pc() } else { *address }).saturating_sub((pc_offset / 2) * (ENTRIES / 2) as u32);
				let mut list_clipper = ListClipper::new(ENTRIES).begin(&ui);
				while list_clipper.step() {
					for row in list_clipper.display_start()..list_clipper.display_end() {
						let address = starting_address.saturating_add(row as u32 * (pc_offset / 2));
						if address <= u32::MAX - (pc_offset / 2) {
							ui.selectable_config(&*format!("{:#010X}:", address))
								.selected(address == cpu.get_current_pc())
								.span_all_columns(true)
								.build();
							ui.next_column();

							for j in 0..pc_offset / 2 {
								let value = bus.read_8(address as u32 + j);
								let color = if value == 0 { [0.5, 0.5, 0.5, 0.5] } else { [1.0, 1.0, 1.0, 1.0] };
								ui.text_colored(color, format!("{:02X}", value));
								if j != 3 {
									ui.same_line();
								}
							}

							ui.next_column();
							ui.text(if cpu.get_cpsr().get_t() {
								disassemble_thumb(bus.read_16((address & !0x1) as u32))
							} else {
								disassemble_arm(bus.read_32((address & !0x3) as u32))
							});
							ui.next_column();
							ui.separator();
						}
					}
				}
				ui.columns(1, "##", false);

				scroll_token.end();
			}
		});
}

pub fn build_tiles_debug_window(bus: &SystemBus, show_tiles_window: &mut bool, is_palette: &mut bool, texture_id: TextureId, ui: &&mut Ui) {
	ui.window("Tiles")
		.size([260.0, 800.0], Condition::FirstUseEver)
		.opened(show_tiles_window)
		.position([1500.0, 75.0], Condition::FirstUseEver)
		.build(|| {
			ui.text("Palette:");
			for (index, color) in bus.ppu.get_palettes_colors().iter().enumerate() {
				if index > 0 && index % 16 != 0 {
					ui.same_line();
				}

				ui.color_button_config(
					"##",
					[color.get_red() as f32 * 256.0, color.get_green() as f32 * 256.0, color.get_blue() as f32 * 256.0, 1.0],
				)
				.border(false)
				.size([6.0, 6.0])
				.tooltip(true)
				.build();
			}

			ui.checkbox("256 Colors", is_palette);
			if let Some(child_token) = ui.child_window("##memory").begin() {
				Image::new(texture_id, [256.0, 384.0]).build(&ui);
				child_token.end();
			}
		});
}

pub fn build_sprites_debug_window(show_sprites_window: &mut bool, texture_ids: &[TextureId], sprites: &[SpriteEntry], ui: &&mut Ui) {
	ui.window("Sprites")
		.size([600.0, 700.0], Condition::FirstUseEver)
		.opened(show_sprites_window)
		.position([1800.0, 75.0], Condition::FirstUseEver)
		.build(|| {
			ui.columns(4, "##", true);
			for (texture_id, sprite) in texture_ids.iter().zip(sprites) {
				if sprite.get_x_coord() == 0 && sprite.get_y_coord() == 0 {
					continue;
				}

				Image::new(*texture_id, [64.0, 64.0]).build(&ui);
				ui.text(format!("X={}, Y={}", sprite.get_x_coord(), sprite.get_y_coord()));
				ui.text(format!("Mode={:?}", sprite.get_sprite_mode()));
				ui.text(format!("Size={:?}", sprite.get_size()));
				ui.next_column();
			}
		});
}

pub fn build_cpu_debug_window(cpu: &CPU, ui: &&mut Ui, opened: &mut bool) {
	ui.window("CPU").size([650.0, 600.0], Condition::FirstUseEver).opened(opened).build(|| {
		ui.text(format!("Mode: {:?}", cpu.get_operating_mode()));

		if CollapsingHeader::new("GPRs").default_open(true).build(&ui) {
			ui.columns(2, "Registers", true);
			for (i, register) in cpu.get_registers().iter().enumerate() {
				ui.text(format!("r{}:", i));
				ui.next_column();
				ui.text(format!("{:#X}", register));
				ui.next_column();
				ui.separator();
			}
			ui.columns(1, "##", false);
		}

		if CollapsingHeader::new("CPSRs").default_open(true).build(&ui) {
			ui.columns(9, "cpsr", true);
			ui.next_column();
			ui.text("N");
			ui.next_column();
			ui.text("Z");
			ui.next_column();
			ui.text("C");
			ui.next_column();
			ui.text("V");
			ui.next_column();
			ui.text("I");
			ui.next_column();
			ui.text("F");
			ui.next_column();
			ui.text("T");
			ui.next_column();
			ui.text("Mode");
			ui.separator();

			let cpsr_names = ["CPSR", "SPSR_fiq", "SPSR_svc", "SPSR_abt", "SPSR_irq", "SPSR_und"];
			for (i, cpsr) in [
				cpu.get_spsr(EOperatingMode::UserMode),
				cpu.get_spsr(EOperatingMode::FiqMode),
				cpu.get_spsr(EOperatingMode::SupervisorMode),
				cpu.get_spsr(EOperatingMode::AbortMode),
				cpu.get_spsr(EOperatingMode::IrqMode),
				cpu.get_spsr(EOperatingMode::UndefinedMode),
			]
			.iter()
			.enumerate()
			{
				ui.next_column();
				ui.text(cpsr_names[i]);
				ui.next_column();
				ui.text(cpsr.get_n().to_string());
				ui.next_column();
				ui.text(cpsr.get_z().to_string());
				ui.next_column();
				ui.text(cpsr.get_c().to_string());
				ui.next_column();
				ui.text(cpsr.get_v().to_string());
				ui.next_column();
				ui.text(cpsr.get_i().to_string());
				ui.next_column();
				ui.text(cpsr.get_f().to_string());
				ui.next_column();
				ui.text(cpsr.get_t().to_string());
				ui.next_column();
				ui.text(cpsr.get_mode_bits().to_string());
				ui.separator();
			}

			ui.columns(1, "##", false);
		}
	});
}

pub fn build_io_registers_window(bus: &mut SystemBus, show_io_registers_window: &mut bool, selected_register: &mut usize, ui: &&mut Ui) {
	ui.window("I/O Registers")
		.size([400.0, 150.0], Condition::FirstUseEver)
		.opened(show_io_registers_window)
		.position([100.0, 800.0], Condition::FirstUseEver)
		.build(|| {
			let registers = [
				"0x04000000: DISPCNT",
				"0x04000004: DISPSTAT",
				"0x04000006: VCOUNT",
				"0x04000008: BG0CNT",
				"0x0400000a: BG1CNT",
				"0x0400000c: BG2CNT",
				"0x0400000e: BG3CNT",
				"0x04000010: BG0HOFS",
				"0x04000012: BG0VOFS",
				"0x04000014: BG1HOFS",
				"0x04000016: BG1VOFS",
				"0x04000018: BG2HOFS",
				"0x0400001a: BG2VOFS",
				"0x0400001c: BG3HOFS",
				"0x0400001e: BG3VOFS",
				"0x04000020: BG2PA",
				"0x04000022: BG2PB",
				"0x04000024: BG2PC",
				"0x04000026: BG2PD",
				"0x04000028: BG2X",
				"0x0400002c: BG2Y",
				"0x04000030: BG3PA",
				"0x04000032: BG3PB",
				"0x04000034: BG3PC",
				"0x04000036: BG3PD",
				"0x04000038: BG3X",
				"0x0400003c: BG3Y",
				"0x0400004: WIN0H",
				"0x04000042: WIN1H",
				"0x04000044: WIN0V",
				"0x04000046: WIN1V",
				"0x04000048: WININ",
				"0x0400004a: WINOUT",
				"0x0400004c: MOSAIC",
				"0x04000050: BLDCNT",
				"0x04000052: BLDALPHA",
				"0x04000054: BLDY",
				"0x04000200: IE",
				"0x04000202: IF",
				"0x04000208: IME",
			];

			let register_addresses = [
				0x0400_0000 + crate::ppu::DISP_CNT_ADDRESS,
				0x0400_0000 + crate::ppu::DISP_STAT_ADDRESS,
				0x0400_0000 + crate::ppu::VCOUNT_ADDRESS,
				0x0400_0000 + crate::ppu::BG0_CNT_ADDRESS,
				0x0400_0000 + crate::ppu::BG1_CNT_ADDRESS,
				0x0400_0000 + crate::ppu::BG2_CNT_ADDRESS,
				0x0400_0000 + crate::ppu::BG3_CNT_ADDRESS,
				0x0400_0000 + crate::ppu::BG0_HOFS_ADDRESS,
				0x0400_0000 + crate::ppu::BG0_VOFS_ADDRESS,
				0x0400_0000 + crate::ppu::BG1_HOFS_ADDRESS,
				0x0400_0000 + crate::ppu::BG1_VOFS_ADDRESS,
				0x0400_0000 + crate::ppu::BG2_HOFS_ADDRESS,
				0x0400_0000 + crate::ppu::BG2_VOFS_ADDRESS,
				0x0400_0000 + crate::ppu::BG3_HOFS_ADDRESS,
				0x0400_0000 + crate::ppu::BG3_VOFS_ADDRESS,
				0x0400_0000 + crate::ppu::BG2_PA_ADDRESS,
				0x0400_0000 + crate::ppu::BG2_PB_ADDRESS,
				0x0400_0000 + crate::ppu::BG2_PC_ADDRESS,
				0x0400_0000 + crate::ppu::BG2_PD_ADDRESS,
				0x0400_0000 + crate::ppu::BG2_X_LO_ADDRESS,
				0x0400_0000 + crate::ppu::BG2_Y_LO_ADDRESS,
				0x0400_0000 + crate::ppu::BG3_PA_ADDRESS,
				0x0400_0000 + crate::ppu::BG3_PB_ADDRESS,
				0x0400_0000 + crate::ppu::BG3_PC_ADDRESS,
				0x0400_0000 + crate::ppu::BG3_PD_ADDRESS,
				0x0400_0000 + crate::ppu::BG3_X_LO_ADDRESS,
				0x0400_0000 + crate::ppu::BG3_Y_LO_ADDRESS,
				0x0400_0000 + crate::ppu::WIN0_H_ADDRESS,
				0x0400_0000 + crate::ppu::WIN1_H_ADDRESS,
				0x0400_0000 + crate::ppu::WIN0_V_ADDRESS,
				0x0400_0000 + crate::ppu::WIN1_V_ADDRESS,
				0x0400_0000 + crate::ppu::WIN_IN_ADDRESS,
				0x0400_0000 + crate::ppu::WIN_OUT_ADDRESS,
				0x0400_0000 + crate::ppu::MOSAIC_LO_ADDRESS,
				0x0400_0000 + crate::ppu::BLD_CNT_ADDRESS,
				0x0400_0000 + crate::ppu::BLD_ALPHA_ADDRESS,
				0x0400_0000 + crate::ppu::BLD_Y_LO_ADDRESS,
				0x0400_0200,
				0x0400_0202,
				0x0400_0208,
			];

			ui.combo_simple_string("##", selected_register, &registers);

			let selected_register_address = register_addresses[*selected_register as usize];
			let register_value = bus.read_16(selected_register_address);
			ui.text(format!("{}", register_value));

			ui.columns(16, "Bits", true);
			for bit in 0..16 {
				let mut bit_value = register_value.bit(bit);
				ui.checkbox(&*"##", &mut bit_value);
				ui.next_column();
			}

			ui.separator();

			for i in 0..16 {
				ui.text(format!("{}", i));
				ui.next_column();
			}
		});
}
