# MRenamer

批量重命名工具，支持文件和文件夹，重命名预览。

## 功能

- 六类重命名操作：添加与补齐、替换、删除与保留、自动编号、移动、字母大小写。
- 重命名操作可以自由组合。
- 自动编号支持数字、大写字母和小写字母，字母按A…Z、AA…AZ或a…z、aa…az连续编号，可直接输入字母起始值。
- 实时预览重命名。
- 名称冲突检查、操作记录、撤销和中断恢复
- macOS和Windows支持跟随系统强调色，未读取到时使用`#3478F7`。

## 使用

使用示例：

1. 添加或拖入要命名的文件和文件夹。
2. 选择重命名操作，目标命名可实时预览。
3. 多个重命名操作按从上到下的顺序执行，可按住操作卡片直接拖动排序，也可用上下移按钮或聚焦卡片后按空格键和方向键调整顺序。
4. 确认目标命名后 `执行命名` 应用命名。
5. 可从操作记录中撤销命名。

执行时，成功项使用预览名称，失败项保留原名称，其他独立项继续处理。撤销只作用于成功项。名称互换需要文件系统支持原子交换。

预览栏支持按住项目行直接拖动排序，行间插入线显示放入位置；也可聚焦项目行后按空格键开始、上下方向键移动、空格键确认或 Escape 取消。调整后的顺序用于自动编号；点击列标题可重新按列排序。

文件菜单可分别添加要重命名的文件、文件夹本身或文件夹内项目。添加文件夹内项目时，默认包含文件和文件夹，不递归子文件夹；可在设置的“添加偏好”中调整。

文件列表中有项目时，标题行右侧提供“移除所选”和“清空”。这两个操作只影响当前列表。

可以通过软链接目录添加文件或文件夹，预览和撤销使用实际路径。“添加文件夹内项目”也接受显式选中的软链接目录。递归扫描会跳过途中发现的链接，链接本身会标记为不支持。

从编辑菜单打开设置弹窗，可调整外观、语言、添加偏好和日志保存期限，修改立即生效。外观和语言默认跟随系统。

桌面版在配置目录保存设置、面板布局和窗口状态，对应 `settings.json`、`ui-state.json` 和 `window-state.json`。重命名日志 `renamed.log` 位于数据目录。

| 平台    | 默认配置目录                                       | 默认数据目录                        |
| ------- | -------------------------------------------------- | ----------------------------------- |
| Windows | `%APPDATA%\dev.govo\mrenamer\`                     | `%LOCALAPPDATA%\dev.govo\mrenamer\` |
| macOS   | `~/Library/Application Support/dev.govo/mrenamer/` | 同配置目录                          |
| Linux   | `~/.config/dev.govo/mrenamer/`                     | `~/.local/share/dev.govo/mrenamer/` |

Linux 会优先使用 `XDG_CONFIG_HOME` 和 `XDG_DATA_HOME` 指定的基目录。升级后应用直接使用新目录，旧目录文件保留原位。配置损坏时会保留备份并提示。浏览器预览使用浏览器本地存储。

主窗口将菜单和快捷工具放在同一行。Linux 使用系统标题栏，工具栏位于标题栏下方。macOS 使用系统圆角和原生窗口按钮，Windows 在右上角提供自定义窗口按钮。Windows 和 macOS 可拖动工具栏空白处移动窗口。

操作记录从底部抽屉展开，可查看本次会话的批次、撤销操作及清除已结束记录。退出应用后，本次会话的记录和撤销信息随即丢弃。中断的操作在重启后仍可恢复。

日志文件存在时，可在操作记录中选择「打开记录文件」。每行记录一次成功改名或撤销的时间及前后路径。日志默认保留 7 天。可在设置中改为 1 天、30 天、3 个月、1 年、永久或关闭。选择关闭会立即删除日志。清除抽屉里的批次仅移除本次会话的记录。

从使用 `history.sqlite3` 的版本升级前，请先在旧版完成待恢复的操作。旧数据库保留在原处。

添加与补齐的内容、替换内容支持`<Date>_<ParentDir>_<Stem>`等变量，可手动输入或右键选择“插入变量”。变量名不区分大小写。通过“编辑 → 可用变量”可在弹窗中查看完整列表、格式和说明。`Name/Stem/Ext`读取原名称，`CName/CStem/CExt`读取当前规则开始前的名称；`<<`和`>>`表示字面量尖括号，最终名称仍须符合文件系统要求。

日期时间使用本地时区，在每次生成预览时统一取值，执行沿用预览值。上级目录不存在或文件时间不可用时，对应对象会标记错误；修正规则或取消勾选后才能执行。

## 开发与构建

使用 Tauri 2、React、TypeScript、Vite、shadcn/ui 和 Rust。

准备Git、Node.js 24、pnpm 12、Rust稳定版及[Tauri平台依赖](https://v2.tauri.app/start/prerequisites/)，然后运行：

```bash
pnpm install --frozen-lockfile
pnpm tauri dev
```

使用 `pnpm dev` 可预览界面，文件操作需要桌面版。只编译桌面程序可运行 `pnpm tauri build --no-bundle`。

排查桌面开发版启动延迟时，在 WebView 开发者工具的控制台查看 `[MRenamer startup]`，可对照 Vite 首次响应、页面加载和 React 挂载的耗时。

### 打包安装程序

在对应系统的项目根目录先运行 `pnpm install --frozen-lockfile`，再执行该平台的打包命令。版本由 Git Tag 生成，安装包默认位于 `src-tauri/target/release/bundle/` 下。

#### Windows

运行 `pnpm tauri build --bundles nsis`，安装程序 `*-setup.exe` 位于 `nsis/`。

#### macOS

运行 `pnpm tauri build --bundles dmg`，安装包 `.dmg` 位于 `dmg/`。

#### Fedora

```bash
sudo dnf install gcc pkgconf-pkg-config webkit2gtk4.1-devel
pnpm tauri build --bundles rpm \
  --config '{"bundle":{"linux":{"rpm":{"depends":["webkit2gtk4.1","gtk3"]}}}}'
```

安装包 `.rpm` 位于 `rpm/`。在该目录运行 `sudo dnf install ./实际文件名.rpm` 即可安装或升级，DNF 会补齐缺少的运行依赖。

## 许可证

本项目采用 GNU 通用公共许可证第3版（GPL-3.0-only），详见 [LICENSE](LICENSE)。第三方依赖保留其原有许可证。
