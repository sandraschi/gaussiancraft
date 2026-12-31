//! gaussiancraft-app: L3 desktop host (eframe/egui) plus headless `--smoke`.
//!
//! The GUI calls `gaussiancraft_core::dispatch` in-process. No ports, no network.
#![forbid(unsafe_code)]
// A desktop program: no console window beside it. Output still reaches a pipe or a file.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![deny(clippy::unimplemented)]
#![deny(clippy::todo)]

mod app;
mod chat;
mod help;
mod panels;
mod settings;

/// The app icon, drawn by `crates/splat-view/examples/make_icon.rs`.
fn icon() -> eframe::egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/icon.png"))
        .unwrap_or_default()
}

fn open_arg(args: &[String]) -> Option<String> {
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--open" {
            return it.next().filter(|p| !p.is_empty()).cloned();
        }
        if let Some(rest) = a.strip_prefix("--open=") {
            if !rest.is_empty() {
                return Some(rest.to_string());
            }
        }
    }
    None
}

fn value_arg(args: &[String], name: &str) -> Option<String> {
    let eq = format!("{name}=");
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == name {
            return it.next().filter(|p| !p.is_empty()).cloned();
        }
        if let Some(rest) = a.strip_prefix(&eq) {
            if !rest.is_empty() {
                return Some(rest.to_string());
            }
        }
    }
    None
}

/// `--screenshot PATH [--skin dark|light] [--view YAW,PITCH]`.
fn shot_arg(args: &[String]) -> Result<Option<app::Shot>, String> {
    let Some(path) = value_arg(args, "--screenshot") else {
        return Ok(None);
    };
    let light = match value_arg(args, "--skin").as_deref() {
        None => None,
        Some("light") => Some(true),
        Some("dark") => Some(false),
        Some(other) => return Err(format!("--skin must be dark or light, not '{other}'")),
    };
    let view = match value_arg(args, "--view") {
        None => None,
        Some(v) => {
            let parts: Vec<f32> = v
                .split(',')
                .map(|p| p.trim().parse::<f32>())
                .collect::<Result<_, _>>()
                .map_err(|_| format!("--view wants YAW,PITCH in degrees, got '{v}'"))?;
            match parts[..] {
                [yaw, pitch] => Some((yaw, pitch)),
                _ => return Err(format!("--view wants YAW,PITCH in degrees, got '{v}'")),
            }
        }
    };
    Ok(Some(app::Shot::new(path.into(), light, view)))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("gaussiancraft {}", gaussiancraft_core::VERSION);
        return;
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        eprintln!("usage: gaussiancraft [--smoke] [--open PATH | --sample] [--welcome] [--chat] [--screenshot PNG [--skin dark|light] [--view YAW,PITCH]]");
        eprintln!("  --smoke           headless checks, exit 0 on success");
        eprintln!("  --open PATH       open a .ply, .spz or .splat file");
        eprintln!("  --sample          open the sample scene");
        eprintln!("  --welcome         show the welcome screen, even when it is switched off");
        eprintln!("  --version         print the version");
        eprintln!("  --chat            start with the chat dock open");
        eprintln!(
            "  --screenshot PNG  open the window, save it as PNG once the scene is drawn, exit"
        );
        eprintln!("  --skin dark|light skin for this run only (not saved)");
        eprintln!("  --view YAW,PITCH  camera in degrees for this run");
        return;
    }
    let has = |name: &str| args.iter().any(|a| a == name);
    let shot = match shot_arg(&args) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("[gaussiancraft] {e}");
            std::process::exit(2);
        }
    };
    let shot_done = shot.as_ref().map(app::Shot::outcome);
    if args.iter().any(|a| a == "--smoke") {
        match app::run_smoke_checks() {
            Ok(lines) => {
                for l in lines {
                    println!("{l}");
                }
                println!("smoke: PASS");
            }
            Err(e) => {
                eprintln!("[gaussiancraft] smoke FAILED: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    gaussiancraft_core::datadir::keep_window_settings();
    let start = app::Start {
        open: open_arg(&args),
        sample: has("--sample"),
        shot,
        chat: has("--chat"),
        welcome: has("--welcome"),
    };
    let mut options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        // Solid things among the splats need one; 32 bits is splat_view::DEPTH_FORMAT.
        depth_buffer: 32,
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("GaussianCraft")
            .with_icon(icon())
            .with_inner_size([1400.0, 900.0])
            .with_min_inner_size([820.0, 560.0]),
        ..Default::default()
    };
    // The splat viewer needs the adapter's real limits (large storage buffers),
    // not wgpu's conservative defaults.
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(c) = &mut options.wgpu_options.wgpu_setup {
        c.device_descriptor = std::sync::Arc::new(|adapter| eframe::wgpu::DeviceDescriptor {
            label: Some("gaussiancraft device"),
            required_limits: adapter.limits(),
            ..Default::default()
        });
    }
    let run = eframe::run_native(
        "gaussiancraft",
        options,
        Box::new(
            move |cc| -> Result<Box<dyn eframe::App>, Box<dyn std::error::Error + Send + Sync>> {
                Ok(Box::new(app::SplatApp::new(cc, start)))
            },
        ),
    );
    if let Err(e) = run {
        eprintln!("[gaussiancraft] failed to start: {e}");
        std::process::exit(1);
    }
    if let Some(done) = shot_done {
        match done.lock().ok().and_then(|g| g.clone()) {
            Some(Ok(msg)) => println!("{msg}"),
            Some(Err(e)) => {
                eprintln!("[gaussiancraft] screenshot failed: {e}");
                std::process::exit(1);
            }
            None => {
                eprintln!("[gaussiancraft] screenshot failed: the window closed first");
                std::process::exit(1);
            }
        }
    }
}
