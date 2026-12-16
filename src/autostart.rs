use std::fs;
use std::path::PathBuf;

pub fn startup_dir() -> Result<PathBuf, String> {
    let base = dirs::data_dir().ok_or("无法定位 AppData")?;
    // Roaming\Microsoft\Windows\Start Menu\Programs\Startup
    // dirs::data_dir on Windows is Roaming
    Ok(base
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
        .join("Startup"))
}

pub fn shortcut_path() -> Result<PathBuf, String> {
    Ok(startup_dir()?.join("FullscreenWatermark.bat"))
}

pub fn install(dry_run: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let bat = shortcut_path()?;
    let content = format!(
        "@echo off\r\nstart \"\" /B \"{}\" run\r\n",
        exe.display()
    );
    if dry_run {
        println!("[dry-run] write {}", bat.display());
        println!("{content}");
        return Ok(());
    }
    if let Some(parent) = bat.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(&bat, content).map_err(|e| e.to_string())?;
    println!("[watermark] 已写入开机启动: {}", bat.display());
    Ok(())
}

pub fn uninstall(dry_run: bool) -> Result<(), String> {
    let bat = shortcut_path()?;
    if dry_run {
        println!("[dry-run] remove {}", bat.display());
        return Ok(());
    }
    if bat.exists() {
        fs::remove_file(&bat).map_err(|e| e.to_string())?;
        println!("[watermark] 已取消开机启动");
    } else {
        println!("[watermark] 未找到开机启动项");
    }
    Ok(())
}
