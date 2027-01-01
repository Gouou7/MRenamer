# MRenamer

批量重命名工具，支持文件和文件夹，重命名预览。

## 功能

- 六类重命名操作：添加与补齐、替换、删除与保留、自动编号、移动、字母大小写。
- 重命名操作可以自由组合。
- 自动编号支持数字、大写字母和小写字母，字母按A…Z、AA…AZ或a…z、aa…az连续编号，可直接输入字母起始值。
- 实时预览重命名。
- 名称冲突检查、操作记录、撤销和中断恢复
- macOS和Windows支持跟随系统强调色，未读取到时使用`#3478F7`。

## 下载与安装

在 [GitHub Releases](https://github.com/gouou7/MRenamer/releases) 下载对应的安装包：

- macOS（Apple Silicon）使用 `.dmg`。应用使用临时签名，首次打开时可能需要在「隐私与安全性」中确认。
- Linux（x86_64）在 Debian、Ubuntu 等系统使用 `.deb`，在 Fedora 等系统使用 `.rpm`。可分别通过 `sudo apt install ./文件名.deb` 或 `sudo dnf install ./文件名.rpm` 安装。
- Windows（x64）使用 `*-setup.exe`。安装程序暂未签名，可能出现 SmartScreen 提示。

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

从编辑菜单打开设置弹窗，可调整外观、语言、添加偏好、日志保存期限以及视频时间解释方式，修改立即生效。外观和语言默认跟随系统。

桌面版在配置目录保存设置、面板布局和窗口状态，对应 `settings.json`、`ui-state.json` 和 `window-state.json`。重命名日志 `renamed.log` 位于数据目录。

| 平台    | 默认配置目录                                       | 默认数据目录                        |
| ------- | -------------------------------------------------- | ----------------------------------- |
| Windows | `%APPDATA%\dev.govo\mrenamer\`                     | `%LOCALAPPDATA%\dev.govo\mrenamer\` |
| macOS   | `~/Library/Application Support/dev.govo/mrenamer/` | 同配置目录                          |
| Linux   | `~/.config/dev.govo/mrenamer/`                     | `~/.local/share/dev.govo/mrenamer/` |

Linux 会优先使用 `XDG_CONFIG_HOME` 和 `XDG_DATA_HOME` 指定的基目录。升级后应用直接使用新目录，旧目录文件保留原位。配置损坏时会保留备份并提示。浏览器预览使用浏览器本地存储。

主窗口将菜单和快捷工具放在同一行。Linux 使用系统标题栏，工具栏位于标题栏下方。macOS 使用系统圆角和原生窗口按钮，Windows 在右上角提供自定义窗口按钮。Windows 和 macOS 可拖动工具栏空白处移动窗口。

操作记录在弹窗中打开，可查看本次会话的批次、撤销操作及清除已结束记录。退出应用后，本次会话的记录和撤销信息随即丢弃。中断的操作在重启后仍可恢复。

日志文件存在时，可在操作记录中选择「打开记录文件」。每行记录一次成功改名或撤销的时间及前后路径。日志默认保留 7 天。可在设置中改为 1 天、30 天、3 个月、1 年、永久或关闭。选择关闭会立即删除日志。清除操作记录弹窗里的批次仅移除本次会话的记录。

从使用 `history.sqlite3` 的版本升级前，请先在旧版完成待恢复的操作。旧数据库保留在原处。

添加与补齐的内容、替换内容支持 `<变量>` 和 `<变量:参数>` 写法（如 `<Date>_<Parent:2>_<Stem>`、`<Modified:YYYYMMDD>`、`<Track:2>`），变量名不区分大小写。输入 `<` 可触发实时补全，输入框支持语法高亮、即时校验、日期格式快捷选择以及当前选中文件的实时示例，也可右键选择“插入变量”或点击浏览变量图标。通过“编辑 → 可用变量”可在弹窗中搜索、按分类筛选并点击插入。

除日期时间、名称、上级目录和文件时间外，还支持照片 EXIF、视频容器与音频标签元数据，包括 `<Taken>`、`<TakenOrModified>`、`<Camera>`、`<Width>`、`<Height>`、`<Duration>` 以及标题、艺术家、专辑、专辑艺术家、流派、曲目编号、碟号和发行年份等。`Name/Stem/Ext` 读取原名称，`CName/CStem/CExt` 读取当前规则开始前的名称；`<<` 和 `>>` 表示字面量尖括号。元数据中的非法文件名字符会自动替换为 `_`，原有变量名（如 `ParentDir2`、`CreatedDate`、`ModifiedDateTime`）继续可用。

常用日期格式占位符（按最长匹配解析，其余字符原样保留）：

| 占位符        | 含义                           | 示例          |
| ------------- | ------------------------------ | ------------- |
| `YYYY` / `YY` | 年（4 位 / 2 位）              | `2026` / `26` |
| `MM` / `M`    | 月（补零 / 不补零）            | `01` / `1`    |
| `DD` / `D`    | 日（补零 / 不补零）            | `05` / `5`    |
| `HH` / `H`    | 时，24 小时制（补零 / 不补零） | `09` / `9`    |
| `mm` / `m`    | 分（补零 / 不补零）            | `03` / `3`    |
| `ss` / `s`    | 秒（补零 / 不补零）            | `07` / `7`    |

日期时间使用本地时区，在每次生成预览时统一取值，执行沿用预览值。MP4 的 `mvhd` 创建时间默认按 UTC 换算为本地时间（`0` 值视为无拍摄时间），可在设置中开启「视频时间按本地时间解释」；自带时区的 QuickTime MOV 不受影响。`<TakenOrModified>` 在无拍摄时间时回退为修改时间并在预览中提示。上级目录不存在或所需信息不可用时，对应对象会标记错误；修正规则或取消勾选后才能执行。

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

推送新建的 `vMAJOR.MINOR.PATCH` Tag 会触发 GitHub Actions 的 Release 工作流，四个安装包上传成功后自动公开版本。可在 Actions 中手动运行 Release 工作流试打包，完成后从该次运行下载产物。

在对应系统的项目根目录先运行 `pnpm install --frozen-lockfile`，再执行该平台的打包命令。版本由 Git Tag 生成，安装包默认位于项目根目录的 `target/release/bundle/` 下。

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
