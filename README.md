<div align="center">
  <img src="src-tauri/icons/128x128@2x.png" alt="MRenamer" width="96" height="96" />
  <h1>MRenamer</h1>
  <p><strong>多平台批量重命名工具，支持文件与文件夹、多规则组合、变量模板、实时预览与安全撤销。</strong></p>

  <p>
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0--only-00C387?style=flat-square" alt="License: GPL-3.0-only" /></a>
    <a href="https://github.com/gouou7/MRenamer/releases"><img src="https://img.shields.io/github/v/release/gouou7/MRenamer?style=flat-square&label=Release&color=3478F7" alt="GitHub Release" /></a>
    <a href="https://v2.tauri.app/"><img src="https://img.shields.io/badge/Tauri-2-24C8DB?style=flat-square&logo=tauri&logoColor=white" alt="Tauri 2" /></a>
    <img src="https://img.shields.io/badge/Platform-macOS%20%7C%20Windows%20%7C%20Linux-555555?style=flat-square" alt="macOS | Windows | Linux" />
  </p>

  <p>
    <strong>简体中文</strong> · <a href="README.en.md">English</a>
  </p>

  <p>
    <a href="#核心特性">核心特性</a> ·
    <a href="#下载与安装">下载与安装</a> ·
    <a href="#快速开始">快速开始</a> ·
    <a href="#文档导航">文档导航</a> ·
    <a href="https://github.com/gouou7/MRenamer/issues">反馈问题</a>
  </p>
</div>

MRenamer 基于 Tauri 2 与 Rust 构建，兼顾大批量文件预览流畅度与文件名修改安全性。

## 核心特性

- **六类规则自由组合**：支持添加与补齐、替换、删除与保留、自动编号、移动、字母大小写，可按顺序串联执行并保存为规则预设重复使用。
- **变量模板与媒体元数据**：添加与替换内容支持 `<变量:参数>` 写法、自定义日期格式、实时补全与语法高亮，并可读取照片 EXIF、视频容器与音频标签，详见[变量与模板](docs/variables.md)。
- **实时预览与灵活排序**：实时计算目标名称并提前检测冲突，支持鼠标拖拽与键盘调整规则和项目顺序，自动编号支持数字及大小写字母连续递增。
- **安全改名与撤销恢复**：单项改名直接写入目标名称，失败项保留原名且不影响其他独立项；支持会话内撤销、中断恢复及可配置保留期限的 `renamed.log`。
- **原生桌面体验**：支持简体中文与英文，外观与语言默认跟随系统；macOS 和 Windows 支持跟随系统强调色。

## 下载与安装

在 [Releases](https://github.com/gouou7/MRenamer/releases) 下载对应平台的安装包：

- **macOS（Apple Silicon）**：下载 `.dmg` 安装包。应用使用临时签名，首次打开时可能需要在「隐私与安全性」中确认。
- **Windows（x64）**：下载 `*-setup.exe` 安装程序。未签名，首次运行可能出现 SmartScreen 提示。
- **Linux（x86_64）**：Debian / Ubuntu 下载 `.deb`，Fedora 下载 `.rpm`，分别运行 `sudo apt install ./文件名.deb` 或 `sudo dnf install ./文件名.rpm` 安装。

## 快速开始

1. 通过「文件」菜单或直接拖放，添加需要重命名的文件、文件夹或文件夹内项目。
2. 从左侧选择重命名操作并配置参数；常用规则序列可保存为预设。
3. 拖动操作卡片调整规则执行顺序，或在预览列表中调整项目顺序以控制自动编号。
4. 核对实时预览名称与冲突提示后，点击顶部「执行命名」应用变更。
5. 如需回退，点击「操作记录」撤销本次会话中的成功项。

完整操作说明与配置目录位置见[使用指南](docs/usage.md)，变量与日期占位符速查见[变量与模板](docs/variables.md)，从源码开发与打包见[开发与构建](docs/development.md)。

## 技术栈

- **桌面框架**：Tauri 2
- **前端界面**：React、TypeScript、Vite、shadcn/ui（Base UI）、Tailwind CSS、Lucide
- **核心引擎**：Rust（规则计算、冲突检查、安全文件操作、元数据提取）
- **支持平台**：macOS（Apple Silicon）、Windows（x64）、Linux（x86_64）

## 文档导航

- [使用指南](docs/usage.md)：对象管理、规则编排与预设、执行撤销、重命名日志、设置与目录路径
- [变量与模板](docs/variables.md)：`<变量:参数>` 语法、可用变量清单、日期格式占位符与时区规则
- [开发与构建](docs/development.md)：本地开发环境、常用命令、启动耗时排查与各平台打包发布
- [变更日志](CHANGELOG.md)：各版本的新增功能、更改与修复记录

## 常见问题

<details>
<summary>macOS 提示无法验证开发者或 Windows 弹出 SmartScreen 怎么办？</summary>

macOS 安装包目前使用临时签名，Windows 安装程序暂未代码签名。请确认安装包来自官方 GitHub Releases，然后按系统提示在 macOS「隐私与安全性」中确认打开，或在 Windows SmartScreen 中选择「仍要运行」。

</details>

<details>
<summary>重命名过程中部分失败或应用意外退出怎么办？</summary>

因占用、权限或执行期冲突失败的项目会保留原名，其余独立项会继续完成；操作记录和撤销仅作用于实际成功的项目。若执行意外中断，重启应用后可在操作记录中恢复未完成的操作。

</details>

<details>
<summary>配置文件、规则预设与重命名日志保存在哪里？</summary>

桌面版将 `settings.json`、`ui-state.json`、`window-state.json` 与 `presets/` 保存在配置目录，将 `renamed.log` 保存在数据目录。各平台默认路径见[配置与数据目录](docs/usage.md#配置与数据目录)。

</details>

<details>
<summary>为什么部分 MP4 视频的拍摄时间与预期有几小时偏差？</summary>

MP4 的 `mvhd` 创建时间默认按 UTC 换算为本地时间，部分相机或手机会直接写入本地时间。可在「设置 → 媒体」中开启「视频时间按本地时间解释」，详见[时区、回退与错误处理](docs/variables.md#时区回退与错误处理)。

</details>

## 开源许可与致谢

本项目采用 [GNU 通用公共许可证第 3 版（GPL-3.0-only）](LICENSE)。第三方依赖保留其原有许可证。

本软件的设计灵感部分来自 [FFRenamer](http://www.ffhome.com/works/ffrenamepro/1.html)，特此致谢。
