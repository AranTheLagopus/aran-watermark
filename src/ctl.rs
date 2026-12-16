use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub enum Command {
    On,
    Off,
    Toggle,
    Reload,
    Quit,
    Status,
}

static SERVER_UP: AtomicBool = AtomicBool::new(false);

pub fn cmd_path() -> PathBuf {
    crate::config::config_root().join("ctl.cmd")
}

pub fn reply_path() -> PathBuf {
    crate::config::config_root().join("ctl.reply")
}

pub fn pid_path() -> PathBuf {
    crate::config::config_root().join("daemon.pid")
}

pub fn write_pid() -> Result<(), String> {
    let root = crate::config::config_root();
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    fs::write(pid_path(), format!("{}\n", std::process::id())).map_err(|e| e.to_string())
}

pub fn clear_pid() {
    SERVER_UP.store(false, Ordering::SeqCst);
    let _ = fs::remove_file(pid_path());
    let _ = fs::remove_file(cmd_path());
    let _ = fs::remove_file(reply_path());
}

pub fn probe() -> Result<(), String> {
    if SERVER_UP.load(Ordering::SeqCst) {
        return Ok(());
    }
    // alive if pid file exists and process is running
    let pid_txt = fs::read_to_string(pid_path()).map_err(|_| "未运行".to_string())?;
    let pid: u32 = pid_txt.trim().parse().map_err(|_| "pid 无效".to_string())?;
    if process_alive(pid) {
        Ok(())
    } else {
        let _ = fs::remove_file(pid_path());
        Err("未运行".into())
    }
}

pub fn send(cmd: Command) -> Result<String, String> {
    let payload = match cmd {
        Command::On => "on",
        Command::Off => "off",
        Command::Toggle => "toggle",
        Command::Reload => "reload",
        Command::Quit => "quit",
        Command::Status => "status",
    };
    send_raw(payload)
}

pub fn send_raw(payload: &str) -> Result<String, String> {
    probe()?;
    let root = crate::config::config_root();
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let _ = fs::remove_file(reply_path());
    fs::write(cmd_path(), format!("{payload}\n")).map_err(|e| format!("写命令失败: {e}"))?;

    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if let Ok(reply) = fs::read_to_string(reply_path()) {
            if !reply.is_empty() {
                let _ = fs::remove_file(reply_path());
                return Ok(reply);
            }
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    Err("等待水印进程响应超时".into())
}

pub fn serve_pipe(tx: std::sync::mpsc::Sender<Command>) -> Result<(), String> {
    write_pid()?;
    SERVER_UP.store(true, Ordering::SeqCst);
    let root = crate::config::config_root();
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let _ = fs::remove_file(cmd_path());
    let _ = fs::remove_file(reply_path());

    loop {
        if !SERVER_UP.load(Ordering::SeqCst) && !pid_path().exists() {
            break;
        }
        if let Ok(msg) = fs::read_to_string(cmd_path()) {
            let line = msg.trim().to_string();
            if !line.is_empty() {
                let _ = fs::remove_file(cmd_path());
                let (cmd, reply) = match line.as_str() {
                    "on" => (Some(Command::On), "ok on\n"),
                    "off" => (Some(Command::Off), "ok off\n"),
                    "toggle" => (Some(Command::Toggle), "ok toggle\n"),
                    "reload" => (Some(Command::Reload), "ok reload\n"),
                    "quit" => (Some(Command::Quit), "ok quit\n"),
                    "status" => (None, "ok running\n"),
                    _ => (None, "err unknown\n"),
                };
                if let Some(c) = cmd {
                    let _ = tx.send(c.clone());
                }
                let _ = fs::write(reply_path(), reply);
                if line == "quit" {
                    // give client a moment to read reply
                    std::thread::sleep(Duration::from_millis(80));
                    clear_pid();
                    break;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    Ok(())
}

#[cfg(windows)]
fn process_alive(pid: u32) -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    const STILL_ACTIVE: u32 = 259;
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let mut code = 0u32;
        let ok = GetExitCodeProcess(h, &mut code);
        let _ = CloseHandle(h);
        ok.is_ok() && code == STILL_ACTIVE
    }
}

#[cfg(not(windows))]
fn process_alive(_pid: u32) -> bool {
    false
}
