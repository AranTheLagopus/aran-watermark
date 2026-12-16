# 全屏水印 0.2.0 · Windows 版

Rust 重写，面向 **Windows x64**。配置格式与 Linux 0.1.1 运行包兼容（`active` + `profiles/*.ini`）。

## 构建

```powershell
cargo build --release
# 产物：target\release\watermark.exe
```

## 首次配置

把包内 `默认配置` 拷到用户配置目录，或直接：

```powershell
.\target\release\watermark.exe init --from-bundle
# 配置目录默认：%APPDATA%\fullscreen-watermark\
```

调试可用环境变量：

```powershell
$env:WATERMARK_CONFIG_DIR = "D:\path\to\config"
```

## 常用命令

| 命令 | 作用 |
| --- | --- |
| `watermark run` | 前台/常驻运行水印 |
| `watermark gui` | 打开配置目录（完整设置界面后续补） |
| `watermark on / off / toggle` | 开 / 关 / 切换 |
| `watermark status` | 状态与当前内容 |
| `watermark reload` | 重载配置 |
| `watermark quit` | 退出 |
| `watermark check` | 试渲染 |
| `watermark doctor` | 环境自检 |
| `watermark preview -o out.png` | 导出预览图 |
| `watermark install-autostart` | 写入开机启动（Startup 下 bat） |
| `watermark profile list / use <名>` | 方案管理 |

## 与 Linux 版差异

- 叠加层：Win32 Layered Window（穿透点击 + 置顶），不再依赖 X11
- 自启：`%APPDATA%\Microsoft\Windows\Start Menu\Programs\Startup\FullscreenWatermark.bat`
- `gui`：暂打开资源管理器编辑 ini，保存后 `watermark reload`
- `render_mode` / shape：Windows 版固定 alpha 分层；shape 阈值暂未使用

## 原 Linux 包

`linux-aarch64/` 目录保存了原来的 aarch64 静态包，供对照，不能在 Windows 上直接运行。
