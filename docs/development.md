# 开发与构建

[返回项目说明](../README.md) · [使用指南](usage.md) · [变量与模板](variables.md) | [English](development.en.md)

本文说明 MRenamer 的本地开发环境准备、常用开发与验证命令、启动耗时排查，以及各平台安装包的构建与发布流程。

## 环境要求

- **Git**
- **Node.js 24**
- **pnpm 12**（参见 `package.json#packageManager`）
- **Rust 稳定版**
- **[Tauri 平台依赖](https://v2.tauri.app/start/prerequisites/)**

## 快速启动

```bash
pnpm install --frozen-lockfile
pnpm tauri dev
```

- 仅预览前端界面可运行 `pnpm dev`，但文件扫描、重命名与撤销功能需要桌面版。
- 仅编译桌面程序而不生成安装包，可运行 `pnpm tauri build --no-bundle`。

## 常用命令

| 命令                           | 说明                                          |
| ------------------------------ | --------------------------------------------- |
| `pnpm tauri dev`               | 启动桌面开发版                                |
| `pnpm dev`                     | 启动浏览器界面预览（不含文件操作）            |
| `pnpm build`                   | 运行 TypeScript 检查并构建前端产物到 `dist/`  |
| `pnpm tauri build --no-bundle` | 编译桌面程序，不打包安装程序                  |
| `pnpm typecheck`               | 运行前端 TypeScript 类型检查                  |
| `pnpm test`                    | 运行 Vitest 单元测试与版本解析测试            |
| `pnpm format:check`            | 使用 Prettier 检查代码与文档格式              |
| `pnpm check:rust`              | 运行 Rust 后端测试（`--no-default-features`） |
| `pnpm test:e2e`                | 运行 Playwright 浏览器端到端测试              |

## 启动性能排查

排查桌面开发版启动延迟时，在 WebView 开发者工具的控制台查看 `[MRenamer startup]`，可对照 Vite 首次响应、页面加载和 React 挂载的耗时。

## 打包安装程序与发布

### GitHub Actions 自动发布

推送新建的 `vMAJOR.MINOR.PATCH` Tag 会触发 GitHub Actions 的 Release 工作流。该工作流先对 Tag 指向的提交运行完整 CI，全部检查通过后开始打包。以下四个安装包均上传并通过校验后，GitHub Release 自动公开：

- `macOS arm64`（`.dmg`）
- `Linux x86_64`（`.deb`、`.rpm`）
- `Windows x64`（`*-setup.exe`）

也可在 GitHub Actions 中手动运行 Release 工作流直接试打包，从该次运行页面下载构建产物。

### 本地打包

在对应系统的项目根目录先运行 `pnpm install --frozen-lockfile`，再执行该平台的打包命令。应用版本由 Git Tag 生成，安装包默认位于项目根目录的 `target/release/bundle/` 下。

#### Windows

```bash
pnpm tauri build --bundles nsis
```

安装程序 `*-setup.exe` 位于 `target/release/bundle/nsis/`。

#### macOS

```bash
pnpm tauri build --bundles dmg
```

安装包 `.dmg` 位于 `target/release/bundle/dmg/`。

#### Linux（Debian / Ubuntu）

```bash
pnpm tauri build --bundles deb
```

安装包 `.deb` 位于 `target/release/bundle/deb/`。

#### Linux（Fedora）

```bash
sudo dnf install gcc pkgconf-pkg-config webkit2gtk4.1-devel
pnpm tauri build --bundles rpm \
  --config '{"bundle":{"linux":{"rpm":{"depends":["webkit2gtk4.1","gtk3"]}}}}'
```

安装包 `.rpm` 位于 `target/release/bundle/rpm/`。在该目录运行 `sudo dnf install ./实际文件名.rpm` 即可安装或升级，DNF 会补齐缺少的运行依赖。
