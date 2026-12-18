use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::num::NonZeroU32;
use std::time::{Duration, Instant};

use glutin::display::{GetGlDisplay, GlDisplay};
use glutin::surface::GlSurface;
use imgui::*;

use gba_rustmulator::system::*;
use gba_rustmulator::{
	arm7tdmi::{cpu::*, EExceptionType},
	windowing,
};

use gba_rustmulator::debugging::disassembling::disassemble_instruction;
use gba_rustmulator::debugging::{build_cpu_debug_window, build_io_registers_window, build_memory_debug_window, build_sprites_debug_window, build_tiles_debug_window};
use gba_rustmulator::ppu::{EVideoMode, SPRITE_PALETTE_START_INDEX, SPRITE_TILES_START_ADDRESS, VRAM_SIZE};
use gba_rustmulator::windowing::System;
use imgui_glow_renderer::glow::HasContext;
use imgui_winit_support::winit::event::{ElementState, Event, WindowEvent};
use imgui_winit_support::winit::keyboard::{KeyCode, PhysicalKey};

fn main() {
	let system = windowing::init("GBA Rustmulator");

	let mut cpu = CPU::new();
	// Start in System mode
	cpu.get_mut_cpsr().set_mode_bits(0x1f);

	let mut bios_data = Vec::<u8>::new();
	File::open("data/bios.gba").expect("Bios couldn't be opened!").read_to_end(&mut bios_data).unwrap();

	let mut cartridge_data = Vec::<u8>::new();
	if File::open("data/demos/tte_demo.gba")
		.expect("Cartridge couldn't be opened!")
		.read_to_end(&mut cartridge_data)
		.is_ok()
	{
		if cartridge_data.len() < CARTRIDGE_ROM_SIZE {
			cartridge_data.resize(CARTRIDGE_ROM_SIZE - cartridge_data.len(), 0);
		}
		let mut bus = SystemBus::new_with_cartridge(bios_data.into_boxed_slice(), cartridge_data.into_boxed_slice());
		//		let mut bus = SystemBus::new(bios_data.into_boxed_slice());

		let mut show_cpu_debug_window = true;
		let mut show_memory_debug_window = true;
		let mut show_io_registers_window = true;
		let mut show_tiles_window = true;
		let mut show_sprites_window = true;
		let mut show_demo_window = false;

		let mut debug_mode = false;
		let mut execute_step = false;
		let mut breakpoint_set = false;
		let mut write_flow_to_file = false;
		let mut tiles_is_palette = false;
		let mut breakpoint_address = 0x0u32;
		let mut current_inspected_address = 0;
		let mut selected_io_register = 0;

		let System {
			event_loop,
			window,
			mut imgui,
			mut platform,
			context,
			surface,
			..
		} = system;
		let mut last_frame = Instant::now();
		let target_frame_duration: Duration = Duration::from_secs_f32(1.0 / 60.0);

		let mut flow = Vec::<u8>::with_capacity(10000);
		let mut current_cycle = 0u32;

		// OpenGL context from glow
		let gl = unsafe { imgui_glow_renderer::glow::Context::from_loader_function_cstr(|s| context.display().get_proc_address(s).cast()) };

		// OpenGL renderer from this crate
		// let mut ig_renderer = imgui_glow_renderer::AutoRenderer::new(gl, &mut imgui).expect("failed to create renderer");
		let mut textures = imgui::Textures::<imgui_glow_renderer::glow::Texture>::default();
		let mut ig_renderer = imgui_glow_renderer::Renderer::new(&gl, &mut imgui, &mut textures, true).expect("failed to create renderer");

		// Add needed textures only once
		let render_gl_texture = unsafe { gl.create_texture() }.expect("unable to create GL texture");
		let render_gl_texture_id = textures.insert(render_gl_texture);

		let tiles_gl_texture = unsafe { gl.create_texture() }.expect("unable to create GL texture");
		let tiles_gl_texture_id = textures.insert(tiles_gl_texture);

		let sprites_textures_starting_id = tiles_gl_texture_id.id() + 1;

		#[allow(deprecated)]
		event_loop
			.run(move |event, window_target| {
				platform.handle_event(imgui.io_mut(), &window, &event);

				match event {
					Event::NewEvents(_) => {
						// Lock FPS
						let elapsed_time = last_frame.elapsed();
						if elapsed_time < target_frame_duration {
							spin_sleep::sleep(target_frame_duration - elapsed_time);
						}
						let duration_elapsed_for_frame = last_frame.elapsed();

						let ms_per_frame = duration_elapsed_for_frame.as_micros() as f32 / 1000.0;
						let fps = 1000.0 / ms_per_frame;
						println!("Time: {:.2} ms | {:.0} FPS", ms_per_frame, fps);

						imgui.io_mut().update_delta_time(duration_elapsed_for_frame);
						last_frame = Instant::now();
					}
					Event::AboutToWait => {
						// NOTE: Advance GBA by one frame
						const CYCLES_PER_FRAME: u32 = 280_896;
						if !debug_mode || execute_step {
							if execute_step {
								execute_step = false;
								current_cycle = (current_cycle + 1) % CYCLES_PER_FRAME;
								bus.ppu.step(current_cycle);

								cpu.step(&mut bus);
							} else {
								for _ in 0..=CYCLES_PER_FRAME {
									current_cycle = (current_cycle + 1) % CYCLES_PER_FRAME;
									let (h_blank_irq, v_blank_irq) = bus.ppu.step(current_cycle);

									// Check interrupts
									if bus.ppu.get_disp_stat().get_v_counter_flag()
										&& bus.io_regs.get_ime()
										&& bus.io_regs.get_ie().get_v_counter_match()
										&& bus.ppu.get_disp_stat().get_v_counter_irq()
									{
										bus.io_regs.get_mut_if().set_v_counter_match(true);
										cpu.exception(EExceptionType::Irq);
										bus.io_regs.halted = false;
									}

									if h_blank_irq && bus.io_regs.get_ime() && bus.io_regs.get_ie().get_h_blank() && bus.ppu.get_disp_stat().get_h_blank_irq() {
										// H-Blank
										bus.io_regs.get_mut_if().set_h_blank(true);
										cpu.exception(EExceptionType::Irq);
										bus.io_regs.halted = false;
									} else if v_blank_irq && bus.io_regs.get_ime() && bus.io_regs.get_ie().get_v_blank() && bus.ppu.get_disp_stat().get_v_blank_irq() {
										// V-Blank
										bus.io_regs.get_mut_if().set_v_blank(true);
										cpu.exception(EExceptionType::Irq);
										bus.io_regs.halted = false;
									}

									if !bus.io_regs.halted {
										if write_flow_to_file {
											writeln!(&mut flow, "{:#X}: {}", cpu.get_current_pc(), disassemble_instruction(&cpu, &bus)).unwrap();
										}

										cpu.step(&mut bus);

										// NOTE: Breakpoint
										if breakpoint_set && cpu.get_current_pc() == breakpoint_address {
											debug_mode = true;

											// Write flow to file
											if write_flow_to_file {
												let mut flow_file = OpenOptions::new()
													.append(true)
													.create(true)
													.open("C:\\Users\\gbAgostPa\\Downloads\\Tests\\BIOS_Flow.txt")
													.unwrap();
												flow_file.write_all(&flow).unwrap();
												flow.clear();
											}

											break;
										}
									}
								}
							}
						}

						platform.prepare_frame(imgui.io_mut(), &window).expect("Failed to prepare frame");
						window.request_redraw();
					}
					Event::WindowEvent {
						event: WindowEvent::RedrawRequested,
						..
					} => {
						// The renderer assumes you'll be clearing the buffer yourself
						unsafe { gl.clear(imgui_glow_renderer::glow::COLOR_BUFFER_BIT) };

						let mut ui = imgui.new_frame();

						// NOTE: UI BEGIN!!!
						let run = true;
						ui.main_menu_bar(|| {
							ui.menu("Debug", || {
								if MenuItem::new("CPU", &ui).build() {
									show_cpu_debug_window = true;
								}
								if MenuItem::new("Memory", &ui).build() {
									show_memory_debug_window = true;
								}
								if MenuItem::new("I/O Registers", &ui).build() {
									show_io_registers_window = true;
								}
								if MenuItem::new("Tiles", &ui).build() {
									show_tiles_window = true;
								}
								if MenuItem::new("Sprites", &ui).build() {
									show_sprites_window = true;
								}
							});
							ui.menu("Help", || {
								if MenuItem::new("Demo", &ui).build() {
									show_demo_window = true;
								}
							});
						});

						// NOTE: Render window!!!
						ui.window("Render").resizable(true).position([800.0, 600.0], Condition::FirstUseEver).build(|| {
							let frame_texture = bus.ppu.get_framebuffer();
							// TODO: Gamma correction!!!
							const LCD_GAMMA: f32 = 4.0;
							const OUT_GAMMA: f32 = 2.2;
							let frame_bytes = frame_texture
								.iter()
								.map(|c| {
									let lc = f32::powf(*c as f32 / 31.0, LCD_GAMMA);
									let color = f32::powf(lc, 1.0 / OUT_GAMMA) * (255.0 / 280.0);
									(color * 256.0) as u8
									// let green = f32::powf((30.0 / 255.0) * lb + (230.0 / 255.0) * lg + (10.0 / 255.0) * lr, 1.0 / OUT_GAMMA) * (255.0 / 280.0);
									// let blue = f32::powf((220.0 / 255.0) * lb + (10.0 / 255.0) * lg + (50.0 / 255.0) * lr, 1.0 / OUT_GAMMA) * (255.0 / 280.0);
								})
								.collect::<Vec<u8>>()
								.into_boxed_slice();

							// let frame_bytes = frame_texture.iter().map(|channel| (*channel * 256.0) as u8).collect::<Vec<u8>>().into_boxed_slice();

							unsafe {
								// bind texture, all upcoming GL_TEXTURE_2D operations now have effect on this texture object
								gl.bind_texture(imgui_glow_renderer::glow::TEXTURE_2D, Some(render_gl_texture));

								// set the texture wrapping & repeat parameters
								gl.tex_parameter_i32(
									imgui_glow_renderer::glow::TEXTURE_2D,
									imgui_glow_renderer::glow::TEXTURE_WRAP_S,
									imgui_glow_renderer::glow::CLAMP_TO_BORDER as i32,
								);
								gl.tex_parameter_i32(
									imgui_glow_renderer::glow::TEXTURE_2D,
									imgui_glow_renderer::glow::TEXTURE_WRAP_T,
									imgui_glow_renderer::glow::CLAMP_TO_BORDER as i32,
								);

								// set texture filtering parameters
								gl.tex_parameter_i32(
									imgui_glow_renderer::glow::TEXTURE_2D,
									imgui_glow_renderer::glow::TEXTURE_MAG_FILTER,
									imgui_glow_renderer::glow::LINEAR as i32,
								);
								gl.tex_parameter_i32(
									imgui_glow_renderer::glow::TEXTURE_2D,
									imgui_glow_renderer::glow::TEXTURE_MIN_FILTER,
									imgui_glow_renderer::glow::LINEAR as i32,
								);

								// Give the image to OpenGL
								gl.tex_image_2d(
									imgui_glow_renderer::glow::TEXTURE_2D,
									0,
									imgui_glow_renderer::glow::RGB as i32,
									240,
									160,
									0,
									imgui_glow_renderer::glow::RGB,
									imgui_glow_renderer::glow::UNSIGNED_BYTE,
									Some(&frame_texture),
								);
							}

							Image::new(render_gl_texture_id, [480.0, 320.0]).build(&ui);
						});

						if show_cpu_debug_window {
							build_cpu_debug_window(&cpu, &&mut ui, &mut show_cpu_debug_window);
						}

						if show_memory_debug_window {
							build_memory_debug_window(
								&cpu,
								&bus,
								&mut show_memory_debug_window,
								&mut current_inspected_address,
								&mut debug_mode,
								&mut execute_step,
								&mut breakpoint_set,
								&mut write_flow_to_file,
								&mut breakpoint_address,
								&&mut ui,
							);
						}

						if show_io_registers_window {
							build_io_registers_window(&bus, &mut show_io_registers_window, &mut selected_io_register, &&mut ui);
						}

						if show_tiles_window {
							if let Some(video_mode) = bus.ppu.get_disp_cnt().get_bg_mode() {
								let obj_tiles_start = match video_mode {
									EVideoMode::Mode0 | EVideoMode::Mode1 | EVideoMode::Mode2 => 0x10000,
									EVideoMode::Mode3 | EVideoMode::Mode4 | EVideoMode::Mode5 => 0x14000,
								};

								let mut pixels = vec![0u8; VRAM_SIZE * 3];
								for i in 0..VRAM_SIZE as u32 {
									let palette_color_index = if i >= obj_tiles_start {
										bus.ppu.read_8(VRAM_ADDR + i) as usize + 256
									} else {
										bus.ppu.read_8(VRAM_ADDR + i) as usize
									};
									// One color every 2 bytes
									let color = bus.ppu.palette_ram[palette_color_index];

									const TILES_PER_ROW: u32 = 32;
									let tile_offset = ((i / 64) % TILES_PER_ROW) * 8;
									let row_offset = ((i % 64) / 8) * TILES_PER_ROW * 8;
									let tiles_row_offset = ((i / 64) / TILES_PER_ROW) * 64 * TILES_PER_ROW;
									let pixel_index = ((i % 8) + tile_offset + tiles_row_offset + row_offset) * 3;

									pixels[pixel_index as usize] = color.get_red();
									pixels[pixel_index as usize + 1] = color.get_green();
									pixels[pixel_index as usize + 2] = color.get_blue();
								}

								unsafe {
									// bind texture, all upcoming GL_TEXTURE_2D operations now have effect on this texture object
									gl.bind_texture(imgui_glow_renderer::glow::TEXTURE_2D, Some(tiles_gl_texture));

									// set the texture wrapping & repeat parameters
									gl.tex_parameter_i32(
										imgui_glow_renderer::glow::TEXTURE_2D,
										imgui_glow_renderer::glow::TEXTURE_WRAP_S,
										imgui_glow_renderer::glow::CLAMP_TO_BORDER as i32,
									);
									gl.tex_parameter_i32(
										imgui_glow_renderer::glow::TEXTURE_2D,
										imgui_glow_renderer::glow::TEXTURE_WRAP_T,
										imgui_glow_renderer::glow::CLAMP_TO_BORDER as i32,
									);

									// set texture filtering parameters
									gl.tex_parameter_i32(
										imgui_glow_renderer::glow::TEXTURE_2D,
										imgui_glow_renderer::glow::TEXTURE_MAG_FILTER,
										imgui_glow_renderer::glow::LINEAR as i32,
									);
									gl.tex_parameter_i32(
										imgui_glow_renderer::glow::TEXTURE_2D,
										imgui_glow_renderer::glow::TEXTURE_MIN_FILTER,
										imgui_glow_renderer::glow::LINEAR as i32,
									);

									// Give the image to OpenGL

									gl.tex_image_2d(
										imgui_glow_renderer::glow::TEXTURE_2D,
										0,
										imgui_glow_renderer::glow::RGB as i32,
										256,
										384,
										0,
										imgui_glow_renderer::glow::RGB,
										imgui_glow_renderer::glow::UNSIGNED_BYTE,
										Some(&pixels),
									);
								}

								build_tiles_debug_window(&bus, &mut show_tiles_window, &mut tiles_is_palette, tiles_gl_texture_id, &&mut ui);
							}
						}

						if show_sprites_window {
							if let Some(video_mode) = bus.ppu.get_disp_cnt().get_bg_mode() {
								let sprite_tiles_start = match video_mode {
									EVideoMode::Mode0 | EVideoMode::Mode1 | EVideoMode::Mode2 => SPRITE_TILES_START_ADDRESS,
									EVideoMode::Mode3 | EVideoMode::Mode4 | EVideoMode::Mode5 => 0x14000,
								};

								let is_1d_mapping = bus.ppu.get_disp_cnt().get_sprite_1d_mapping();
								let mut texture_ids = Vec::<TextureId>::with_capacity(128);
								for (i, sprite) in bus.ppu.get_sprites().iter().enumerate() {
									let (width, height) = sprite.get_size();
									let tiles_per_row = if sprite.get_is_256_palette() { 16 } else { 32 };
									let tile_length = if sprite.get_is_256_palette() { 64 } else { 32 };
									let start_tile_address = sprite_tiles_start + sprite.get_tile_index() * 32;

									let mut pixels = vec![0u8; (width * height * 3) as usize];
									let tiles_x = width / 8;
									for tx in 0..tiles_x {
										for ty in 0..height / 8 {
											let tile_address = if is_1d_mapping {
												let tile = tx + ty * tiles_x;
												start_tile_address as u32 + tile * tile_length
											} else {
												let tile = tx + ty * tiles_per_row;
												start_tile_address as u32 + tile * tile_length
											};

											for x in 0..8 {
												for y in 0..8 {
													let tile_pixel = x + y * 8;
													let pixel_index = (tx * 8 + ty * 64 * tiles_x + (x + y * width as u32)) as usize * 3;

													let color;
													if sprite.get_is_256_palette() {
														let palette_entry = bus.ppu.read_8(VRAM_ADDR + tile_address as u32 + tile_pixel) as usize;

														color = bus.ppu.palette_ram[SPRITE_PALETTE_START_INDEX + palette_entry];
													} else {
														let palette_entry = bus.ppu.read_8(VRAM_ADDR + tile_address as u32 + tile_pixel / 2) as usize;

														let palette_offset = sprite.get_palette_number() as usize * 16;
														let palette_index = (palette_entry >> ((tile_pixel & 1) * 4)) & 0xf;
														let color_address = SPRITE_PALETTE_START_INDEX + palette_offset + palette_index;

														color = bus.ppu.palette_ram[color_address];
													}

													pixels[pixel_index] = color.get_red();
													pixels[pixel_index + 1] = color.get_green();
													pixels[pixel_index + 2] = color.get_blue();
												}
											}
										}
									}

									let sprite_texture_id = TextureId::new(sprites_textures_starting_id + i);
									let sprite_gl_texture = if let Some(gl_texture) = textures.get(sprite_texture_id) {
										*gl_texture
									} else {
										let gl_texture = unsafe { gl.create_texture() }.expect("unable to create GL texture");
										let id = textures.insert(gl_texture);
										std::assert_eq!(sprite_texture_id, id);

										gl_texture
									};
									unsafe {
										// bind texture, all upcoming GL_TEXTURE_2D operations now have effect on this texture object
										gl.bind_texture(imgui_glow_renderer::glow::TEXTURE_2D, Some(sprite_gl_texture));

										// set the texture wrapping & repeat parameters
										gl.tex_parameter_i32(
											imgui_glow_renderer::glow::TEXTURE_2D,
											imgui_glow_renderer::glow::TEXTURE_WRAP_S,
											imgui_glow_renderer::glow::CLAMP_TO_BORDER as i32,
										);
										gl.tex_parameter_i32(
											imgui_glow_renderer::glow::TEXTURE_2D,
											imgui_glow_renderer::glow::TEXTURE_WRAP_T,
											imgui_glow_renderer::glow::CLAMP_TO_BORDER as i32,
										);

										// set texture filtering parameters
										gl.tex_parameter_i32(
											imgui_glow_renderer::glow::TEXTURE_2D,
											imgui_glow_renderer::glow::TEXTURE_MAG_FILTER,
											imgui_glow_renderer::glow::LINEAR as i32,
										);
										gl.tex_parameter_i32(
											imgui_glow_renderer::glow::TEXTURE_2D,
											imgui_glow_renderer::glow::TEXTURE_MIN_FILTER,
											imgui_glow_renderer::glow::LINEAR as i32,
										);

										// Give the image to OpenGL

										gl.tex_image_2d(
											imgui_glow_renderer::glow::TEXTURE_2D,
											0,
											imgui_glow_renderer::glow::RGB as i32,
											width as i32,
											height as i32,
											0,
											imgui_glow_renderer::glow::RGB,
											imgui_glow_renderer::glow::UNSIGNED_BYTE,
											Some(&pixels),
										);
									}

									texture_ids.push(sprite_texture_id);
								}

								build_sprites_debug_window(&mut show_sprites_window, &texture_ids, &&mut ui);
							}
						}

						if show_demo_window {
							ui.show_demo_window(&mut show_demo_window);
						}
						// NOTE: UI END!!!

						if !run {
							window_target.exit();
						}

						platform.prepare_render(&ui, &window);
						let draw_data = imgui.render();
						ig_renderer.render(&gl, &textures, draw_data).expect("Rendering failed");
						surface.swap_buffers(&context).expect("Failed to swap buffers");
					}
					Event::WindowEvent {
						event: WindowEvent::CloseRequested,
						..
					} => {
						ig_renderer.destroy(&gl);
						window_target.exit();
					}
					Event::WindowEvent {
						event: WindowEvent::Resized(new_size),
						..
					} => {
						if new_size.width > 0 && new_size.height > 0 {
							surface.resize(&context, NonZeroU32::new(new_size.width).unwrap(), NonZeroU32::new(new_size.height).unwrap());
						}
						platform.handle_event(imgui.io_mut(), &window, &event);
					}
					Event::WindowEvent {
						event: WindowEvent::KeyboardInput { event, .. },
						..
					} => {
						if !imgui.io().want_capture_keyboard {
							let released = event.state == ElementState::Released;
							match event.physical_key {
								PhysicalKey::Code(KeyCode::KeyA) => bus.io_regs.get_mut_key_input().set_button_a(released),
								PhysicalKey::Code(KeyCode::KeyS) => bus.io_regs.get_mut_key_input().set_button_b(released),
								PhysicalKey::Code(KeyCode::KeyZ) => bus.io_regs.get_mut_key_input().set_select(released),
								PhysicalKey::Code(KeyCode::KeyX) => bus.io_regs.get_mut_key_input().set_start(released),
								PhysicalKey::Code(KeyCode::ArrowRight) => bus.io_regs.get_mut_key_input().set_right(released),
								PhysicalKey::Code(KeyCode::ArrowLeft) => bus.io_regs.get_mut_key_input().set_left(released),
								PhysicalKey::Code(KeyCode::ArrowUp) => bus.io_regs.get_mut_key_input().set_up(released),
								PhysicalKey::Code(KeyCode::ArrowDown) => bus.io_regs.get_mut_key_input().set_down(released),
								PhysicalKey::Code(KeyCode::ShiftLeft) => bus.io_regs.get_mut_key_input().set_button_l(released),
								PhysicalKey::Code(KeyCode::AltLeft) => bus.io_regs.get_mut_key_input().set_button_r(released),
								_ => {}
							}
						}
					}
					event => {
						platform.handle_event(imgui.io_mut(), &window, &event);
					}
				}
			})
			.unwrap();
	} else {
		println!("Cartridge couldn't be read!");
	}
}
