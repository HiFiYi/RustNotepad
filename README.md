# RustNotepad

> 用 Rust 重写的现代桌面文本编辑器 —— 保留 Notepad++ 的顺手，换上原生速度与现代界面。

![RustNotepad 主界面](docs/screenshot-editor.png)

RustNotepad 不是对 Notepad++ 源码的逐行翻译，而是一次从零开始的重写：用纯 Rust（[egui / eframe](https://github.com/emilk/egui) + [syntect](https://github.com/trishume/syntect)）重新实现了它最核心的编辑体验——多标签、语法高亮、文件树、查找替换、编码与行尾转换、主题切换、会话恢复——并换上了一套更现代的原生界面。

## 亮点

- **真正的原生应用**：编译为单个可执行文件，没有 Electron、WebView、Python 或 Node 运行时；macOS 上提供已打包的 `RustNotepad.app` 与 `.dmg`（ad-hoc 签名）。
- **面向中文用户**：界面、示例和文档均为中文；编辑器和界面通过系统字体回退完整支持中文显示。
- **克制的现代设计**：自绘矢量图标、四套明暗主题、紧凑的菜单 / 工具栏 / 标签页 / 面包屑 / 状态栏，致敬 Notepad++ 的高效布局。
- **开箱即用**：首次启动的欢迎页可以一键打开内置示例项目，立即体验高亮、查找替换、自动换行、主题切换等能力。

| 欢迎页 | 查找栏（模式、选区、历史） |
| --- | --- |
| ![欢迎页](docs/screenshot-welcome.png) | ![查找](docs/screenshot-find.png) |

| 替换栏（保留大小写 / 捕获组） | 在文件中查找 |
| --- | --- |
| ![替换](docs/screenshot-replace.png) | ![在文件中查找](docs/screenshot-find-files.png) |

| 转到位置（行:列 / 百分比 / 相对行） | 浅色主题 |
| --- | --- |
| ![转到位置](docs/screenshot-goto.png) | ![浅色主题](docs/screenshot-light.png) |

## 功能一览

### 编辑与导航
- 多标签编辑：新建 / 打开 / 保存 / 另存为 / 全部保存 / 关闭，未保存更改以圆点和标题 `●` 提示
- 完整的撤销 / 重做栈：原生输入、查找替换、复制 / 删除行、切换注释都能被 `⌘Z` / `⇧⌘Z` 撤销与重做
- 文本编辑：选择、剪切 / 复制 / 粘贴、全选、当前行高亮、行号边栏、活动行号强调
- 行操作：复制当前行 `⌘D`、删除当前行 `⇧⌘K`、切换行注释 `⌘/`（多行选区按最小缩进对齐）
- 转到位置 `⌘L`：支持行号、行:列、仅列、百分比与相对行（`+10` / `-5`），可组合列号；默认落在首个非空白字符并平滑滚动到视口中央
- 自动换行、字号缩放（`⌘+` / `⌘-` / `⌘0`）、缩放百分比显示
- 支持鼠标滚轮、横向滚动（关闭自动换行时）与可拖动的滚动条

### 文件与工作区
- 启动页：新建、打开文件、打开文件夹、最近文件（相对时间、一键清除）、打开示例项目
- 侧边栏「资源管理器」：文件夹树、懒加载展开、文件夹优先排序、自动忽略隐藏文件及 `node_modules` / `target` / `__pycache__` 等目录
- 侧边栏「已打开」：文档列表、路径、未保存标记、关闭按钮
- 拖放：把文件或文件夹直接拖进窗口即可打开
- 内置示例项目：`demo/main.rs`、`demo/config.toml`、`demo/README.md`，首次点击时写入配置目录
- 会话恢复：下次启动恢复工作区、标签页、活动文档与光标行列
- 最近文件、主题、字号、侧边栏宽度与展开状态自动持久化

### 查找、替换与定位
- **行内查找 / 替换**：`⌘F` / `⌥⌘F` 打开分行的紧凑查找栏，实时计数与 `当前 / 总数`，`⌘G` / `⇧⌘G` 或回车 / ⇧回车在匹配间跳转；从编辑器选区打开会自动预填查询词
- **匹配选项**：
  - `Aa` 区分大小写、`W` 全词匹配
  - `.*` 正则表达式：支持 `$1` / `${name}` 捕获组替换，非法正则实时提示并悬停显示错误详情
  - `\n` 扩展转义：查询与替换都支持 `\n`、`\t`、`\r`、`\0`、`\\`、`\xHH`、`\uXXXX`、`\u{...}`（与正则模式互斥）
  - `保持大小写`：替换时按匹配文本的大小写形式变换结果（全小写→全小写，全大写→全大写，首字母大写→首字母大写，混合大小写保持替换内容原样），正则捕获组展开后同样生效
  - `循环`：到达末尾 / 开头时从另一端继续；关闭后停在边界并给出提示
- **选区范围**：先选中一段文本，点击「选区」后查找、计数、替换当前与全部替换都只作用于该选区；计数显示 `（选区）`，替换后范围自动跟随长度变化，外部编辑导致选区失效时会自动退出选区模式
- **替换操作**：替换当前（回车）、全部替换（`⌘回车` / 按钮）；所有替换都进入撤销栈，可整体 `⌘Z` 撤销；空匹配自动忽略，不会死循环
- **查找历史**：查询框聚焦时按 `↑` / `↓` 翻阅最近 20 条查询（含临时草稿恢复），在跳转或替换时自动记录、去重，并随设置持久化到下次启动
- **实时高亮**：全部匹配淡色底纹、当前匹配强调色；切换匹配项、查找 / 替换完成后平滑滚动到当前匹配
- **在文件中查找（`⇧⌘F` / 工具栏 / 搜索菜单）**：
  - 递归搜索文件夹（默认工作区，其次当前文件所在目录；支持「选择文件夹…」临时切换），自动忽略隐藏项与 `node_modules` / `target` / `__pycache__` / `dist` / `build` 等目录
  - 文件名过滤支持 `*.rs, *.toml, *.md`（逗号、分号或空格分隔；只写 `rs` 也识别为 `*.rs`；留空搜索全部），支持 `*`、`?` 通配符
  - 与查找栏一致的 `Aa` / `W` / `.*` / `\n` 选项；后台线程扫描，不阻塞界面；单文件上限 2 MB、最多扫描 4000 个文件、最多收集 800 条结果，超限时在摘要中明确提示并跳过含 NUL 的二进制文件
  - 结果按文件分组：文件图标 + 名称 + 路径，每行显示 `行:列` 与去缩进的预览，命中片段高亮；点击任意结果会打开对应文件、滚动并**选中该匹配**
  - 只读搜索，不会修改磁盘上的文件；逐行匹配（查询中的 `\n` 不跨行匹配）
- **灵活定位（`⌘L`）**：
  - `42` 跳转到第 42 行首个非空白字符；`42:8` 跳转到第 42 行第 8 列；`:12` 跳到当前行第 12 列
  - `50%` 按文档比例定位（`0%` 首行、`100%` 末行）；`+10` / `-5` 相对当前行上下移动，越界自动钳制
  - 以上形式均可追加 `:列`（如 `+10:3`、`50%:1`）；支持中文全角 `：，％＋－`
  - 对话框实时显示当前行列与总行数，非法输入给出具体错误并保持对话框

### 语法高亮
- 基于 `syntect` 的 Sublime 语法定义，离线内置 34 种常用语言 / 文件类型
- 语言目录：Rust、Python、JavaScript、TypeScript、JSON、TOML、YAML、Markdown、C、C++、C#、Go、Java、Kotlin、Swift、HTML、CSS、XML、Shell、SQL、Lua、Ruby、PHP、Perl、R、Scala、Haskell、Lisp、Batch、Makefile、Diff、LaTeX、Properties/INI、Dockerfile、纯文本
- 按扩展名、特殊文件名（`Makefile`、`Dockerfile`、`.gitignore`、`Cargo.lock` 等）与 Shebang 自动识别；也可从「语言」菜单手动覆盖或恢复自动检测
- 每个文档独立缓存高亮结果，仅在文本 / 主题 / 语言变化时重算；超过 1.5 MB 的文档自动退化为高性能纯文本模式

### 编码与行尾
- 读取时自动识别 UTF-8、UTF-8 BOM、UTF-16 LE/BE，并对非 UTF-8 文件使用 `chardetng` + GB18030 回退（对中文遗留文件更友好）
- 支持在 UTF-8、UTF-8 BOM、UTF-16 LE/BE、GB18030、ISO-8859-1 之间转换
- 支持 LF / CRLF / CR 三种行尾符，保存时按所选格式写回
- 内部统一以 `\n` 存储并原子写入（临时文件 + 重命名），保留原文件权限位

### 外观
- 四套完整主题：**深海夜幕**（自定义 Ocean Dark）、**暖纸晨光**（自定义 Paper Light）、**Solarized Dark**、**Solarized Light**
- 每个主题同时驱动界面调色板与 syntect 语法配色，保持编辑器与界面一致
- 界面图标、Logo、文件类型徽标全部由 egui 矢量自绘，任意 DPI 下都清晰
- 内置 Inter 与 JetBrains Mono 字体，中文自动回退到系统中文字体

## 快速开始

### 下载预编译版本

前往 [Releases](https://github.com/HiFiYi/RustNotepad/releases) 下载对应平台的产物：

| 平台 | 文件 | 说明 | 构建方式 |
| --- | --- | --- | --- |
| macOS（Apple Silicon） | `RustNotepad-0.2.0-macOS-arm64.dmg` / `.app.zip` | 拖入「应用程序」即可 | 在 macOS 上通过 `scripts/bundle_macos.sh` 构建 |
| Windows x64 | `RustNotepad-0.2.0-Windows-x64.zip` | 解压后双击 `RustNotepad.exe`，免安装（GUI 子系统，不弹黑色控制台窗口） | GitHub Actions（windows-latest）构建并运行全部测试 |
| Linux x64 | `RustNotepad-0.2.0-Linux-x64.tar.gz` | 解压后运行 `./RustNotepad`，需要 X11 或 Wayland 桌面及 OpenGL | GitHub Actions（ubuntu-latest）构建并运行全部测试 |

> 应用为本地原生程序，不需要安装 Rust、Python 或任何运行时。macOS 产物为 ad-hoc 签名，首次打开若被 Gatekeeper 拦截，可右键「打开」或在终端执行 `xattr -dr com.apple.quarantine /Applications/RustNotepad.app`。

### 直接使用 macOS 应用
```bash
open dist/RustNotepad.app
# 或者挂载 DMG 后把 RustNotepad 拖进「应用程序」
open dist/RustNotepad-0.2.0-macOS.dmg
```
应用为 ad-hoc 签名；把文件路径作为参数也可以直接打开（等价于在 Finder 中用「打开方式」）：
```bash
dist/RustNotepad.app/Contents/MacOS/rustnotepad README.md demo/main.rs
```

### 从源码运行
需要 Rust 1.92+（eframe 0.38 的最低要求；项目使用 edition 2024，本机以 Rust 1.100 构建）。
```bash
cargo run --release
# 打开文件 / 文件夹
cargo run --release -- README.md src/main.rs
cargo run --release -- demo
```
首次构建会下载并编译依赖；后续增量构建只需数秒。

### 命令行参数
```text
rustnotepad [选项] [文件或文件夹...]

  --theme <ocean|paper|solarized-dark|solarized-light>   启动主题
  --font-size <px>                                        编辑器字号（10–28）
  --config-dir <目录>                                     自定义配置 / 示例目录
  --no-restore                                            不恢复上次会话
  -h, --help                                              帮助
  -V, --version                                           版本
```

### 测试
```bash
cargo test
# 打 tag 会自动构建 Windows / Linux 产物，连同 release-assets 分支中的 macOS 产物发布到 GitHub Release
git tag v0.2.0 && git push origin v0.2.0
```
包含 32 项测试：编码 / 行尾往返、Unicode 字符与字节偏移、语言识别、查找替换（字面量、正则、捕获组、扩展转义、保留大小写、选区范围、循环边界、历史与持久化、撤销）、跨文件查找（过滤、跳过二进制 / 噪声目录、后台线程状态、结果跳转选中）、灵活定位（行 / 列 / 百分比 / 相对 / 错误提示）、行操作、注释切换、未保存关闭 / 退出流程、工作区文件树、示例项目、会话恢复、主题 / 缩放 / 语言命令等。测试直接驱动真实的 `App` 状态机（无需窗口环境），跨文件查找还会在测试中实际扫描临时目录并等待后台线程完成。

## 键盘快捷键

![快捷键速查表](docs/screenshot-shortcuts.png)

| 操作 | 快捷键 | 操作 | 快捷键 |
| --- | --- | --- | --- |
| 新建文件 | `⌘N` | 打开文件 | `⌘O` |
| 打开文件夹 | `⇧⌘O` | 保存 | `⌘S` |
| 另存为 | `⇧⌘S` | 全部保存 | `⌥⌘S` |
| 关闭标签页 | `⌘W` | 撤销 | `⌘Z` |
| 重做 | `⇧⌘Z` | 复制当前行 | `⌘D` |
| 删除当前行 | `⇧⌘K` | 切换行注释 | `⌘/` |
| 查找 | `⌘F` | 替换 | `⌥⌘F` |
| 在文件中查找 | `⇧⌘F` | 转到位置 | `⌘L` |
| 查找下一个 | `⌘G` | 查找上一个 | `⇧⌘G` |
| 切换侧边栏 | `⌘B` | 关闭查找 / 菜单 / 对话框 | `Esc` |
| 放大 | `⌘+` | 缩小 | `⌘-` |
| 重置缩放 | `⌘0` | 全部替换（替换输入框） | `⌘↵` |

> 在 Windows / Linux 上，`⌘` 对应 `Ctrl`、`⌥` 对应 `Alt`。

## 实现说明

```text
src/
├── main.rs         命令行解析、窗口与图标初始化、eframe 启动
├── app.rs          应用状态、命令分发、文件 / 会话 / 工作区操作、快捷键
├── document.rs     文档模型（编码 / 行尾元数据、修订号、高亮缓存）与文本辅助函数
├── encoding.rs     6 种编码 × 3 种行尾的编解码与检测
├── highlight.rs    syntect 高亮缓存与 egui LayoutJob 构建 / 背景叠加
├── find.rs         查找 / 替换状态机（字面量、扩展转义、正则、捕获组、选区、大小写、历史）
├── goto.rs         定位语法解析（行:列、百分比、相对行、错误提示）
├── search.rs       跨文件查找引擎（递归扫描、过滤、后台线程状态）
├── language.rs     语言目录与扩展名 / 文件名 / Shebang 检测
├── theme.rs        四套调色板、样式注入与字体家族
├── icons.rs        自绘矢量图标、Logo 与文件类型徽标
├── widgets.rs      按钮、标签、输入框、键帽等通用自绘控件
├── settings.rs     配置与会话的 JSON 持久化
├── tests.rs        驱动真实 App 状态机的集成测试
└── ui/
    ├── chrome.rs   菜单栏、工具栏、标签栏、面包屑、状态栏、查找栏
    ├── editor.rs   TextEdit 渲染、活动行底层、行号边栏、高亮叠加、滚动定位
    ├── sidebar.rs  资源管理器文件树与已打开文档列表
    ├── welcome.rs  欢迎页与最近文件
    └── overlays.rs 菜单弹层、模态对话框（定位 / 在文件中查找）、提示条、拖放遮罩、截图模式
```

几个值得说明的设计取舍：

- **借力 `egui::TextEdit`，而非重写输入法**：文本输入、选择、IME、剪贴板、光标移动都交给久经考验的 egui 控件；RustNotepad 在其上接管布局（`LayoutJob`）、撤销栈同步（通过 `TextEditState::undoer`）与程序化编辑（查找替换、行操作），因此中文输入和系统级编辑行为保持可靠。
- **活动行与行号**：编辑区采用 `ScrollArea` + 自绘边栏。每次渲染先用相同 `LayoutJob` 预计算一次 galley，得到活动行（含自动换行的多行物理行）的精确纵坐标并绘制全宽底层；再调用 `TextEdit`，最后按渲染结果在左侧绘制行号、活动行号与强调条。两遍布局命中 egui 的 galley 缓存，滚动、换行与横向滚动时三者严格对齐。
- **文档修订号驱动的高亮缓存**：`Document` 在每帧比较文本哈希，变化时递增 `revision`；高亮缓存只在修订号 / 主题 / 语言变化时重建，避免每帧重复解析语法。
- **两套命令入口**：菜单、工具栏、状态栏、快捷键与欢迎页最终都落到同一个 `Cmd` 枚举，由 `App::execute` 处理，避免行为分叉。
- **可测试性**：核心状态机不依赖 `CreationContext`，`App::new_with_ctx` 可在无显示环境运行全部逻辑测试。
- **匹配与替换引擎共享**：`MatchOptions::compile` 同时服务行内查找与跨文件查找，`扩展 / 正则` 互斥由界面保证；替换统一经过 `expand_replacement`（捕获组 → 转义 → 保留大小写），三种模式不会出现行为分叉。
- **跨文件查找后台化**：扫描在独立线程执行并通过 `mpsc` 回传带 `generation` 的结果，关闭模态框或连续搜索都不会阻塞 UI 或把旧结果写回；单文件 2 MB、4000 文件与 800 结果上限保证极端目录下仍可预期。

### 与 Notepad++ 的差距（诚实说明）
这是一个可用的、完成度较高的重写版本，但不是 Notepad++ 的 100% 功能替代品。暂未实现：
- 插件系统、宏录制 / 回放、用户自定义语言（UDL）、多光标、分屏 / 同步滚动、十六进制编辑、列编辑模式
- 函数列表、文档结构图、代码折叠
- 大文件（>1.5 MB）的语法高亮与超大文件虚拟滚动优化（仍可正常打开和编辑，只是高亮关闭）
- syntect 默认语法集不包含 TypeScript / TOML / Kotlin / Swift 的专用语法，目前分别借用 JavaScript / Java Properties / Java / Java 的语法定义；TypeScript 类型注解、Kotlin 与 Swift 的独有关键字不会得到最精确的着色
- 编码识别对极短的非 UTF-8 文件、西欧/日韩遗留编码可能不准确；可以在「编码」菜单手动转换后保存
- 「在文件中查找」目前为只读查找，不支持跨文件批量替换；逐行匹配，不支持跨行正则；不搜索被忽略的隐藏目录与构建目录
- 转到位置不提供持久化的光标位置历史/书签；日常定位通过行号、列号、百分比与相对行完成

## 开发脚本
```bash
scripts/gen_icon.py assets/icon.png 512   # 纯标准库生成应用图标
scripts/bundle_macos.sh                   # 用 release 产物生成 .app 与 .dmg
```
调试用截图模式（开发 / 文档用途，不属于用户功能）：
```bash
RUSTNOTEPAD_CONFIG_DIR=/tmp/rn-demo ./target/release/rustnotepad \
  --screenshot /tmp/shot.png --state demo    # 可选 find / replace / goto / find-files / light / shortcuts 等
```

## 致谢与许可
- 精神来源：[Notepad++](https://notepad-plus-plus.org/)（本项目不包含其任何代码，与其无隶属关系）
- 界面框架：[egui / eframe](https://github.com/emilk/egui)（MIT / Apache-2.0）
- 语法高亮：[syntect](https://github.com/trishume/syntect)（MIT）
- 字体：[Inter](https://rsms.me/inter/)（OFL-1.1）、[JetBrains Mono](https://www.jetbrains.com/lp/mono/)（OFL-1.1）

RustNotepad 以 MIT License 发布，详见 [LICENSE](LICENSE)。
