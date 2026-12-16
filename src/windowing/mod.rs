use std::num::NonZeroU32;
use std::path::Path;

use glutin::{
	config::ConfigTemplateBuilder,
	context::{ContextAttributesBuilder, NotCurrentGlContext, PossiblyCurrentContext},
	display::{GetGlDisplay, GlDisplay},
	surface::{Surface, SurfaceAttributesBuilder, WindowSurface},
};
use imgui::{Context, FontConfig, FontSource};
use imgui_winit_support::winit::event_loop::ControlFlow;
use imgui_winit_support::winit::raw_window_handle::HasWindowHandle;
use imgui_winit_support::{
	winit::{
		dpi::LogicalSize,
		event_loop::EventLoop,
		window::{Window, WindowAttributes},
	},
	WinitPlatform,
};

mod clipboard;

pub struct System {
	pub event_loop: EventLoop<()>,
	pub window: Window,
	pub imgui: Context,
	pub platform: WinitPlatform,
	pub context: PossiblyCurrentContext,
	pub surface: Surface<WindowSurface>,
	pub font_size: f32,
}

pub fn init(title: &str) -> System {
	let title = match Path::new(&title).file_name() {
		Some(file_name) => file_name.to_str().unwrap(),
		None => title,
	};
	let event_loop = EventLoop::new().unwrap();
	event_loop.set_control_flow(ControlFlow::Poll);
	let window_attributes = WindowAttributes::default().with_title(title).with_inner_size(LogicalSize::new(1024, 768));
	let (window, cfg) = glutin_winit::DisplayBuilder::new()
		.with_window_attributes(Some(window_attributes))
		.build(&event_loop, ConfigTemplateBuilder::new(), |mut configs| configs.next().unwrap())
		.expect("Failed to create OpenGL window");

	let window = window.unwrap();

	let context_attribs = ContextAttributesBuilder::new().build(Some(window.window_handle().unwrap().as_raw()));
	let context = unsafe { cfg.display().create_context(&cfg, &context_attribs).expect("Failed to create OpenGL context") };

	let surface_attribs = SurfaceAttributesBuilder::<WindowSurface>::new().with_srgb(Some(true)).build(
		window.window_handle().unwrap().as_raw(),
		NonZeroU32::new(1024).unwrap(),
		NonZeroU32::new(768).unwrap(),
	);
	let surface = unsafe { cfg.display().create_window_surface(&cfg, &surface_attribs).expect("Failed to create OpenGL surface") };

	let context = context.make_current(&surface).expect("Failed to make OpenGL context current");

	let mut imgui = Context::create();
	imgui.set_ini_filename(None);

	if let Some(backend) = clipboard::init() {
		imgui.set_clipboard_backend(backend);
	} else {
		eprintln!("Failed to initialize clipboard");
	}

	let mut platform = WinitPlatform::new(&mut imgui);
	platform.attach_window(imgui.io_mut(), &window, imgui_winit_support::HiDpiMode::Rounded);

	let hidpi_factor = platform.hidpi_factor();
	let font_size = (13.0 * hidpi_factor) as f32;
	imgui.fonts().add_font(&[FontSource::DefaultFontData {
		config: Some(FontConfig {
			size_pixels: font_size,
			..FontConfig::default()
		}),
	}]);

	imgui.io_mut().font_global_scale = (1.0 / hidpi_factor) as f32;

	System {
		event_loop,
		window,
		imgui,
		platform,
		font_size,
		context,
		surface,
	}
}
