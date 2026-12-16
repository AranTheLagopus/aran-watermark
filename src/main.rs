mod autostart;
mod config;
mod content;
mod ctl;
mod font;
mod mac;
mod overlay;
mod render;

use std::path::PathBuf;
use std::process::Command as ProcCommand;

use clap::{Parser, Subcommand};

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Parser, Debug)]
#[command(name = "watermark", version = VERSION, about = "全屏水印 (Windows)")]
struct Cli {
    #[command(subcommand)]
    cmd: Option<Commands>,

    /// 临时指定单文件配置（调试用）
    #[arg(long, global = true)]
    config: Option<PathBuf>,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// 前台运行水印（自启动用它）
    Run {
        #[arg(long)]
        render_mode: Option<String>,
    },
    /// 打开设置界面（当前为配置目录 + 简易提示）
    Gui,
    On,
    Off,
    Toggle,
    Status,
    Reload,
    Quit,
    /// 校验配置并试渲染
    Check,
    /// 环境自检
    Doctor,
    /// 离线渲染预览 PNG
    Preview {
        #[arg(short, long, default_value = "watermark-preview.png")]
        output: PathBuf,
        #[arg(long, default_value_t = 1920)]
        width: u32,
        #[arg(long, default_value_t = 1080)]
        height: u32,
    },
    /// 初始化方案目录
    Init {
        #[arg(long)]
        force: bool,
        #[arg(long)]
        dry_run: bool,
        /// 从运行包旁的「默认配置」拷贝
        #[arg(long)]
        from_bundle: bool,
    },
    InstallAutostart {
        #[arg(long)]
        dry_run: bool,
    },
    UninstallAutostart {
        #[arg(long)]
        dry_run: bool,
    },
    Logs {
        #[arg(long)]
        path: bool,
    },
    Profile {
        #[command(subcommand)]
        action: ProfileCmd,
    },
}

#[derive(Subcommand, Debug)]
enum ProfileCmd {
    List,
    Use { name: String },
    New { name: String },
    Save { name: String },
    Rename { old: String, new: String },
    Rm { name: String },
}

fn main() {
    if let Err(e) = real_main() {
        eprintln!("[watermark] {e}");
        std::process::exit(1);
    }
}

fn real_main() -> Result<(), String> {
    let cli = Cli::parse();
    if let Some(p) = &cli.config {
        std::env::set_var("WATERMARK_CONFIG", p);
    }

    match cli.cmd.unwrap_or(Commands::Run { render_mode: None }) {
        Commands::Run { render_mode } => {
            if let Some(m) = render_mode {
                println!("[watermark] render_mode={m}（Windows 版当前固定为 layered alpha）");
            }
            // 若已有实例，提示
            if ctl::probe().is_ok() {
                return Err("水印进程已在运行。可用 watermark status / quit".into());
            }
            overlay::run_daemon()
        }
        Commands::Gui => {
            ensure_config()?;
            // 尽量拉起后台
            if ctl::probe().is_err() {
                let exe = std::env::current_exe().map_err(|e| e.to_string())?;
                let _ = ProcCommand::new(&exe).arg("run").spawn();
                std::thread::sleep(std::time::Duration::from_millis(400));
            }
            let root = config::config_root();
            println!("全屏水印设置 v{VERSION}");
            println!("配置目录: {}", root.display());
            println!("当前方案: {}", config::active_profile_name());
            println!("编辑 profiles 下的 ini 后执行: watermark reload");
            println!("完整 GUI 将在后续版本提供；现已打开资源管理器。");
            let _ = ProcCommand::new("explorer").arg(&root).status();
            Ok(())
        }
        Commands::On => {
            println!("{}", ctl::send(ctl::Command::On)?);
            Ok(())
        }
        Commands::Off => {
            println!("{}", ctl::send(ctl::Command::Off)?);
            Ok(())
        }
        Commands::Toggle => {
            println!("{}", ctl::send(ctl::Command::Toggle)?);
            Ok(())
        }
        Commands::Reload => {
            println!("{}", ctl::send(ctl::Command::Reload)?);
            Ok(())
        }
        Commands::Quit => {
            println!("{}", ctl::send(ctl::Command::Quit)?);
            Ok(())
        }
        Commands::Status => status(),
        Commands::Check => check(),
        Commands::Doctor => doctor(),
        Commands::Preview {
            output,
            width,
            height,
        } => preview(output, width, height),
        Commands::Init {
            force,
            dry_run,
            from_bundle,
        } => {
            if from_bundle {
                let here = std::env::current_exe()
                    .ok()
                    .and_then(|p| p.parent().map(|d| d.to_path_buf()))
                    .unwrap_or_else(|| PathBuf::from("."));
                // also try cwd
                let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
                if cwd.join("默认配置").exists() {
                    config::seed_from_bundle(&cwd)
                } else if here.join("默认配置").exists() {
                    config::seed_from_bundle(&here)
                } else {
                    Err("找不到 默认配置/，请在运行包目录执行，或用 watermark init".into())
                }
            } else {
                config::init_config(force, dry_run)
            }
        }
        Commands::InstallAutostart { dry_run } => autostart::install(dry_run),
        Commands::UninstallAutostart { dry_run } => autostart::uninstall(dry_run),
        Commands::Logs { path } => {
            let dir = log_dir();
            if path {
                println!("{}", dir.display());
            } else {
                println!("watermark {VERSION}");
                println!("logs: {}", dir.display());
                println!("（Windows 版目前主要输出到控制台；目录已预留）");
            }
            Ok(())
        }
        Commands::Profile { action } => profile_cmd(action),
    }
}

fn ensure_config() -> Result<(), String> {
    if config::profile_path(&config::active_profile_name()).exists() {
        return Ok(());
    }
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    if cwd.join("默认配置").exists() {
        config::seed_from_bundle(&cwd)
    } else {
        config::init_config(false, false)
    }
}

fn status() -> Result<(), String> {
    let running = ctl::probe().is_ok();
    let name = config::active_profile_name();
    let cfg = config::load_active().ok();
    println!("watermark {VERSION}");
    println!("running={}", running);
    println!("profile={}", name);
    if let Some(cfg) = cfg {
        let pieces = content::build_pieces(&cfg);
        let preview = content::join_preview(&pieces, cfg.layout.field_gap);
        println!("enabled={}", cfg.enabled);
        println!("content={preview}");
        println!("config={}", cfg.path.display());
    }
    if running {
        let _ = ctl::send(ctl::Command::Status)?;
    }
    Ok(())
}

fn check() -> Result<(), String> {
    ensure_config()?;
    let cfg = config::load_active()?;
    let font = font::load_font(&cfg.font.default)?;
    let t0 = std::time::Instant::now();
    let img = render::render_preview(&cfg, &font, 1280, 720);
    let ms = t0.elapsed().as_millis();
    let pieces = content::build_pieces(&cfg);
    println!("ok profile={}", cfg.profile_name);
    println!("font={}", font.family);
    println!("content={}", content::join_preview(&pieces, cfg.layout.field_gap));
    println!("size={}x{} elapsed={}ms", img.width, img.height, ms);
    Ok(())
}

fn doctor() -> Result<(), String> {
    println!("=== watermark doctor v{VERSION} ===");
    println!("  OS                 = Windows");
    println!("  config_root        = {}", config::config_root().display());
    println!("  active             = {}", config::active_profile_name());
    match config::load_active() {
        Ok(cfg) => {
            println!("  config             = {}", cfg.path.display());
            println!("  enabled            = {}", cfg.enabled);
            match font::load_font(&cfg.font.default) {
                Ok(f) => println!("  font               = {} (ok)", f.family),
                Err(e) => println!("  font               = ERR {e}"),
            }
            match mac::format_mac(&cfg.mac) {
                Some(m) => println!("  mac                = {m}"),
                None => println!("  mac                = (none)"),
            }
        }
        Err(e) => println!("  config             = ERR {e}"),
    }
    println!(
        "  daemon             = {}",
        if ctl::probe().is_ok() {
            "running"
        } else {
            "not running"
        }
    );
    let bat = autostart::shortcut_path().unwrap_or_default();
    println!(
        "  autostart          = {}",
        if bat.exists() {
            format!("yes ({})", bat.display())
        } else {
            "no".into()
        }
    );
    Ok(())
}

fn preview(output: PathBuf, width: u32, height: u32) -> Result<(), String> {
    ensure_config()?;
    let cfg = config::load_active()?;
    let font = font::load_font(&cfg.font.default)?;
    let t0 = std::time::Instant::now();
    let img = render::render_preview(&cfg, &font, width, height);
    let png = render::to_png_rgba(&img)?;
    std::fs::write(&output, png).map_err(|e| e.to_string())?;
    println!(
        "[watermark] wrote {} ({}x{}, {}ms)",
        output.display(),
        width,
        height,
        t0.elapsed().as_millis()
    );
    Ok(())
}

fn profile_cmd(action: ProfileCmd) -> Result<(), String> {
    match action {
        ProfileCmd::List => {
            let active = config::active_profile_name();
            for name in config::list_profiles()? {
                if name == active {
                    println!("* {name}");
                } else {
                    println!("  {name}");
                }
            }
            Ok(())
        }
        ProfileCmd::Use { name } => {
            config::use_profile(&name)?;
            let _ = ctl::send(ctl::Command::Reload);
            println!("[watermark] active = {name}");
            Ok(())
        }
        ProfileCmd::New { name } => {
            let path = config::profile_path(&name);
            if path.exists() {
                return Err(format!("方案已存在: {name}"));
            }
            let cfg = config::Config::default();
            config::save_file(&cfg, &path)?;
            println!("[watermark] created {name}");
            Ok(())
        }
        ProfileCmd::Save { name } => {
            let cfg = config::load_active()?;
            config::save_file(&cfg, &config::profile_path(&name))?;
            println!("[watermark] saved as {name}");
            Ok(())
        }
        ProfileCmd::Rename { old, new } => {
            let from = config::profile_path(&old);
            let to = config::profile_path(&new);
            if !from.exists() {
                return Err(format!("方案不存在: {old}"));
            }
            if to.exists() {
                return Err(format!("目标已存在: {new}"));
            }
            std::fs::rename(&from, &to).map_err(|e| e.to_string())?;
            if config::active_profile_name() == old {
                config::use_profile(&new)?;
            }
            println!("[watermark] renamed {old} -> {new}");
            Ok(())
        }
        ProfileCmd::Rm { name } => {
            let names = config::list_profiles()?;
            if names.len() <= 1 {
                return Err("不能删除最后一个方案".into());
            }
            let path = config::profile_path(&name);
            if !path.exists() {
                return Err(format!("方案不存在: {name}"));
            }
            std::fs::remove_file(&path).map_err(|e| e.to_string())?;
            if config::active_profile_name() == name {
                if let Some(other) = names.into_iter().find(|n| n != &name) {
                    config::use_profile(&other)?;
                }
            }
            println!("[watermark] removed {name}");
            Ok(())
        }
    }
}

fn log_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("fullscreen-watermark")
        .join("logs")
}
