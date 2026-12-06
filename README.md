# ive-rs

Windows 上的实时视觉目标检测与瞄准辅助引擎。Rust 编写，ONNX Runtime 推理，GPUI 控制台。

项目只做屏幕捕获与鼠标/键盘输入模拟：不读取目标进程内存、不注入 DLL、不修改游戏文件，所有识别结果都来自屏幕上看到的画面。

> **使用范围**：本项目用于本地计算机视觉实验、性能测试和获得授权的环境。在联机游戏中使用可能违反游戏服务条款；是否使用及由此产生的后果由使用者自行承担。

## 功能

- **截屏**：WGC（窗口/显示器）、DXGI 桌面复制、GDI 中心截取三种后端，失败自动回退；DXGI 只把中心裁剪区域拷回 CPU。
- **推理**：ONNX Runtime 动态加载，按 TensorRT → DirectML → CPU 顺序选择设备；支持 YOLOv5 / v8 / v11 / v26 输出布局自动探测，按类 NMS。
- **跟踪**：IoU/距离关联、时间窗速度回归、平滑和画面位移补偿；瞄准使用当前帧原始检测，预测只用于叠加层和“是否移动”判定。
- **选敌**：类别过滤、轨道确认、场景过滤、粘性锁定（`吸附强度` 调节牵绳半径与分数容忍）和 FOV 范围。
- **瞄准**：部位瞄准点、水平偏移、贴边修正、收敛比档位、弧线路径、拟人化、单帧步长；不足 1 count 的余量跨帧保留。
- **输出**：Win32、G HUB、KMBox、MAKCU、GVInput、HIDMaestro、外部 HID 七种鼠标后端；压枪、自动扳机。
- **界面**：GPUI 控制台，纸白 + 深海玻璃主题；首页、模型库、采集推理、瞄准、战斗、输入与热键、叠加伪装、运行日志八个页面；无系统标题栏，顶部胶囊自带拖动区与最小化/最大化/关闭。
- **伪装**：`System Monitor` / 随机辅助工具窗口标题与窗口类、`ThreadHideFromDebugger` + 调试端口/PEB 清理、只画锁定目标、`WDA_EXCLUDEFROMCAPTURE` 反截图/防录制。
- **模型库**：`%APPDATA%\DesktopHelper\Models` + `models.json`；支持 `.onnx` / 机器码容器 `.mbonx` 导入、扫描、删除、ONNX 元数据类别名和每模型类别开关。
- **诊断**：`--replay` 离线截图、`IVE_*` 环境变量、文件日志与界面日志页。

## 工作流

```
WGC / DXGI / GDI 截屏（中心裁剪）
        │
        ▼
ONNX Runtime（TensorRT / DirectML / CPU）
        │  YOLO 解码 · 按类 NMS
        ▼
类别过滤 → 跟踪 / 平滑（叠加层与移动判定）
        │
        ▼
粘性选敌 → 部位瞄准点 → 贴边修正 → FOV 判定
        │
        ▼
死区 · 收敛比 · 弧线 · 拟人化 · 单帧步长
        │
        ▼
Win32 / G HUB / KMBox / MAKCU / HID 鼠标输出 → 叠加层 · 压枪 · 扳机
```

## 目录结构

```
src/
  main.rs          启动、命令行、日志初始化
  config/          config.json 类型 / 默认值 / 读写
  capture/         WGC / DXGI / GDI 截屏、中心裁剪与窗口几何
  detector/        ORT 会话、预处理、YOLO 解码、NMS、输出布局探测
  predict/         跟踪、速度回归、平滑、画面位移
  aim/             部位瞄准点、贴边、FOV、粘性锁定、形状与步长
  engine/          引擎线程：driver / pipeline / targeting / output /
                   overlay / status / hotkeys / control / mouse / session
  input/           Win32、G HUB、KMBox、MAKCU、GVInput、外部 HID、键盘
  overlay/         分层窗口与 32bpp 光栅化
  models/          模型库、内置模型、索引与维护
  classes/         类别表与 ONNX 元数据
  ui/              GPUI 页面、控件、动作与对话框
  backend.rs       ORT / GPU 探测
  diagnose.rs      模型诊断（输入尺寸、输出布局、类别数）
  log.rs           文件 + 内存日志
  recoil.rs        按帧压枪
  replay.rs        离线截图诊断
  winutil.rs       截屏排除、窗口显示切换
  file_io.rs       文件读写辅助
  test_dir.rs      测试目录（仅测试）
```

## 环境要求

- Windows 10 1809+ / Windows 11，x64。
- Rust stable（MSVC 工具链）。
- ONNX Runtime 1.20.1（API 20）的 `onnxruntime.dll` 和 `DirectML.dll`，放在 exe 同目录。
- 支持 DirectML 的 GPU（DX12）；没有可用 GPU 时回退 CPU。
- 构建时需要 `assets/sjz1.onnx` 和 `assets/v26m.onnx`（`src/models/presets.rs` 用 `include_bytes!` 内嵌）。仓库不包含模型文件，请自行放入 `assets/`。
- 可选：罗技 G HUB 与 `gh.dll`（放在 exe 同目录）、KMBox 的 `kb.dll`、MAKCU 串口设备、GVInput / 外部 HID 设备，用于对应鼠标后端。

## 构建

```bash
cargo test --locked
cargo check --release --locked
cargo build --release --locked
```

产物为 `target/release/ive-rs.exe`。把 `onnxruntime.dll`、`DirectML.dll`（以及可选的 `gh.dll`）复制到 exe 同目录即可运行。Release 构建是 GUI 程序，不弹控制台；`--replay` 和 `--encrypt-model` 会临时分配一个控制台用于输出。

## 运行

第一次启动会在 exe 同目录创建 `config.json`，并把内置模型安装到 `%APPDATA%\DesktopHelper\Models`（写入 `models.json`）。

界面八个页面（顶部浮动玻璃导航，品牌区、导航空白区与页面标题区均可拖动窗口）：

| 页面 | 用途 |
| --- | --- |
| 首页 | 当前激活模型、推理管线遥测、键位总览、战斗状态与最近日志 |
| 模型库 | 添加/扫描/删除 ONNX 模型，查看图结构，设置每个模型的输出格式与专属参数 |
| 采集推理 | 截屏方式、采集窗口标题、捕获倍率、执行后端、FOV、识别类别；推理分辨率固定自动（使用模型内建尺寸） |
| 瞄准 | 自瞄/狙击范围、瞄准/狙击部位下拉、死区、最大步长、拉枪档位、吸附、抖动与人味 |
| 战斗 | 自动扳机、后坐力压枪、目标预测与叠加平滑 |
| 输入与热键 | 移动后端、Win32 输出（仅 Win32 时显示）、KMBox / MAKCU 参数、瞄准热键循环与全部热键绑定 |
| 叠加伪装 | 方框开关/样式/粗细/透明度/颜色、只画锁定目标、窗口与进程伪装 |
| 运行日志 | 查看/筛选引擎日志，导出诊断日志 |

视觉规范：画布 `#E9E6DE`、纸白 `#F3F2ED`、墨色 `#202929`、深海 `#25414A`、盐雾 `#E4EFEB`、鼠尾草焦点 `#557B79`；卡片 24 px 圆角、8 px 间距、最大阅读宽度 1120 px。画布比纸面略深，半透明玻璃卡片才有可见边界。GPUI 是原生渲染器，没有 SVG 位移/折射滤镜，玻璃面由半透明填充、1 px 高光边和顶部渐变场景模拟（不使用模糊）。

自适应玻璃：导航天幕、纸面卡片和卡片内控件是三个已知背景上下文（Level 2 场景感知）。各自独立计算背景亮度、饱和度、局部明暗对比与纹理密度，输出染色、不透明度、边缘高光、阴影以及文字 / 图标 / 焦点颜色；文字对比按 WCAG 取所有采样点的最差值，低于 4.5:1 时自动加深染色或退回实心。模式为 Auto / Clear / Tinted / Frosted / Solid / Custom；「叠加伪装」页的「液态玻璃 · 自适应材质」卡可查看实时参数、手动调节、恢复自动或重置。材质变化按 180–420 ms 插值，系统关闭客户端动画时直接切换。

交互规范：

- **键盘**：Tab / Shift+Tab 遍历所有按钮、开关、数值滑块、下拉框与文本输入；Enter / Space 激活按钮和开关。文本字段聚焦后 Enter / Space 进入编辑，Enter 保存、Esc 取消。下拉框 Enter 展开，↑/↓ 移动高亮，Enter 提交，Esc 关闭；Esc 也关闭文本编辑与模型弹窗。
- **数值滑块**：点击轨道直接跳值，按住拖动实时预览，松开才写入配置；右侧数值框可直接输入，失焦提交、无效值还原。聚焦后 ←/→ 或 ↑/↓ 按步长调整，Home / End 跳到端点，Enter 进入输入，Esc 取消。拖动中的预览值不会写盘。
- **异步**：模型导入、文件夹扫描、参数保存、日志导出都在后台线程执行，工具栏/弹窗显示脉冲圆点与「正在处理…/正在校验保存…」；重复提交由原子开关拦截，按钮在保存中降低不透明度。日志导出不再阻塞 UI 线程。
- **校验**：KMBox 地址/端口/授权码/延时、MAKCU 串口/延时和方框颜色在提交时校验；失败时保留输入、在字段旁用红色显示具体原因，不写入配置。模型参数弹窗有未保存修改时，第一次「取消」只提示，第二次才放弃。
- **动效**：页面切换 320 ms 淡入、菜单 160 ms、弹窗 240 ms、加载点 900 ms 脉冲；全部使用透明度（GPUI Div 不支持 transform）。系统关闭「客户端区域动画」时，所有动画与脉冲自动跳过；没有持续弹跳或自动形变。
- **限制**：GPUI 0.2 没有合成背景像素读取、背景模糊和着色器折射；自适应使用已知场景/纸面/卡片上下文（Level 2），不是逐像素采样，模糊与色散未实现，边缘高光承担折射的视觉近似。GPUI 的按压反馈只能用颜色/不透明度近似 0.96 缩放；未实现 ARIA/辅助技术语义与完整的弹窗焦点陷阱。

### 默认热键

| 功能 | 默认键 | 配置键 |
| --- | --- | --- |
| 自瞄热键 1 | 鼠标右键 | `自瞄热键1` |
| 自瞄热键 2 | 鼠标左键 | `自瞄热键2` |
| 自瞄热键 3 | 未绑定 | `自瞄热键3` |
| 扳机热键 | 未绑定 | `扳机热键` |
| 压枪热键 | 未绑定 | `压枪热键` |
| 切换部位档位 | F5 | `切换头胸腿热键` |
| 部位上 / 下 | ↑ / ↓ | `部位上切换热键` / `部位下切换热键` |
| 水平偏移左 / 右 | ← / → | `偏移左热键` / `偏移右热键` |
| 隐藏 / 显示窗口 | F9 | `F9热键` |
| 推理开关 | F10 | `F10热键` |
| 保存并退出 | F4 | `F4热键` |

所有热键都可以在「输入与热键」里重新绑定。热键 1/2 同时按住时共用同一个锁定，热键 2 只切换部位；热键 2 绑定左键时，程序自己合成的开火左键不会触发自瞄。

鼠标后端由 `移动方式` 选择（1–7）：

| 值 | 后端 | 说明 |
| --- | --- | --- |
| 1 | Win32 | `mouse_event` 或 `SendInput`（`Win32输出` 选择），无需额外文件 |
| 2 | G HUB | `gh.dll` 的 `Mach_Move`，需安装 G HUB 并把 `gh.dll` 放到 exe 同目录 |
| 3 | KMBox | `kb.dll` 网络盒子，`kmnetip` / `kmnetport` / `kmnetuuid`（默认 `192.168.2.188:8088`，UUID `529C5C53`） |
| 4 | MAKCU | 串口 `COM{makcuComPort}`，115200 8N1，`km.move` / `km.left` 命令 |
| 5 | GVInput | HID `VID 00FF / PID BACC`，65 字节输出报告 |
| 6 | HIDMaestro | 需要 HIDMaestro 驱动与 `HIDMaestro.Core.dll`；本构建不支持，按原版回退到 GVInput / Win32 |
| 7 | 外部 HID | RP2040 HID `VID 258A / PID 1007`，17 字节 feature report |

KMBox / MAKCU 的每步时间预算由 `kmnetms` 控制（默认 10 ms）。后端在设备暂时不可用时按原版回退到 Win32，并继续重试；模式 7 找不到设备、模式 6 始终不可用时，启动阶段回退到 GVInput（若存在）或 Win32。

## 伪装与反截图

`伪装方式`（配置键同名）控制主窗口和叠加层的标题：

| 值 | 行为 |
| --- | --- |
| 0 | 关闭：主窗口 `IVE · 视觉推理控制台`，叠加层 `IVE Overlay` |
| 1 | `System Monitor`（原版 UI 使用的主题名） |
| 2 | 每次创建窗口时从原版标题池随机取一个：`Helper Tool` / `System Monitor` / `Display Helper` / `Color Adjuster` / `Screen Overlay` / `Monitor Tool` |

原版 `OverlayWindow` 还会用 `user32!SetClassName` 把窗口类改成 `Static` / `Button` / `Edit` / `ScrollBar` / `ToolTip` 之一；user32 并没有这个导出，调用会抛异常并被静默吞掉，所以窗口类实际从未改变。本项目保留这份名单作为逆向记录，并改为在注册窗口类时直接使用伪装名（`System Monitor` / `Helper Tool` / `Display Helper` / `Color Adjuster` / `Screen Overlay` / `Monitor Tool`），关闭伪装时仍是 `IveRsOverlay`。

叠加层窗口沿用原版的扩展样式：`WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`（0x80000 | 0x20 | 0x80 | 0x8000000），因此不出现在任务栏 / Alt-Tab，也不接收鼠标。

进程伪装在 `ProcessHider` 的基础上补全：

- `NtSetInformationThread(ThreadHideFromDebugger = 17)`；
- `NtSetInformationProcess` 清空 `ProcessDebugPort`(7)、`ProcessDebugFlags`(31)、`ProcessDebugObjectHandle`(30)；
- 清空 `PEB.BeingDebugged`（偏移 2）和 `PEB.NtGlobalFlag` 的堆调试位（x64 0xBC / x86 0x68）。

这样 `IsDebuggerPresent`、`CheckRemoteDebuggerPresent` 和 `NtQueryInformationProcess` 的调试查询都会报告“未调试”。伪装方式为 0 时以上全部跳过。

反截图/防录制：原版核心把 `反截图` 和 `防录制` 强制为 `true`，本实现对自身所有顶层窗口调用 `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)`，截图和录制都不会包含主界面或叠加层。

`只画锁定目标`（配置键同名，默认关）只绘制当前锁定目标，未锁定时不画任何方框；FOV 圆和瞄准点不受影响。

## 模型库

模型库目录：`%APPDATA%\DesktopHelper\Models`，索引文件 `models.json`。

内置模型（首次启动自动安装）：

| id | 名称 | 架构 | 输入 | 类别 | 输出 |
| --- | --- | --- | --- | --- | --- |
| `sjz1` | 三角洲 | YOLO11n | 320 | 7 | `[1, 11, 2100]` |
| `v26m` | V26m | YOLO26m | 640 | 9 | `[1, 300, 6]`（端到端，无 NMS） |

外部模型查找顺序（`扫描内置` 按 id 查找）：

1. `<exe>\Resources\<id>.onnx` / `<id>.mbonx`
2. `<exe>\<id>.onnx` / `<id>.mbonx`
3. `<exe>\Mods\<id>.onnx`、`<exe>\Mods\<id>.mbonx`、`<exe>\Mods\<id>\<id>.onnx`、`<exe>\Mods\<id>\model.onnx`
4. `Mods` 下文件名包含该 id 的任意 `.onnx` / `.mbonx`

也可以把任意 `.onnx` / `.mbonx` 放进 `<exe>\Mods\`，启动时按文件名自动注册（文件名即 id）。

### 加密模型（.mbonx）

原版 `MachineCodeService` 的容器格式已完整移植：`PDAIMBEN` 头、32 字节 salt、16 字节 IV、AES-256-CBC/PKCS7 密文、版本号、机器码 SHA-256，以及 v3 的可选过期时间。密钥为 `PBKDF2-HMAC-SHA256(机器码, salt, 100000)`；原版发布版把机器码硬编码为 `8F4C2B9D-7A31-4E26-B18C-90D4A77E5B39`，所以该格式实际是固定密钥而非硬件绑定，本项目保持同样行为以兼容旧模型。

加载 `.mbonx` 时在内存中解密后直接交给 ONNX Runtime（`commit_from_memory`），不写临时 ONNX 文件；原版会写 `%TEMP%\PDAI_GUI_TempModels\..._decrypted_....onnx` 并在 Dispose 时删除。模型库导入、`Mods` 扫描、模型探测都支持该格式。内置模型首次安装时也会加密成 `.mbonx`，模型库目录不再落盘原始 ONNX。生成加密模型：

```bash
ive-rs.exe --encrypt-model model.onnx model.mbonx
```

输出格式默认从 ONNX 元数据自动判断（`names`、`task`、`end2end`、`nms` 和输出轴）。元数据不足时，在「模型库 → 编辑模型参数」里指定：原始类别分数、原始 YOLOv5、成品 xyxy、像素 cxcywh、归一化 cxcywh。

类别表优先使用模型 ONNX 元数据里的类名。默认启用规则：

- 名称包含 `body` / `head` / `身体` / `头` 的类别默认打开；
- 端到端 YOLO26 模型同样只默认打开身体/头部；
- 其他带类别元数据的模型默认启用全部类别；没有类名时只启用第 0 类。

头部类别即使不参与选敌，也会用于头框校准和与身体框去重。修改类别开关会即时生效，不需要重载模型。

## 配置

配置文件是 exe 同目录的 `config.json`，中文键，首次运行自动生成；缺失的字段使用默认值，无法解析时整体回退到默认配置。

界面修改会即时写回并热重载：瞄准参数、热键、类别等直接生效；模型、截屏方式、输入尺寸等会重建推理会话。

主要配置分组：

| 分组 | 键示例 |
| --- | --- |
| 瞄准 | `热键1范围`（热键1/2 共用）、`瞄准部位`（共用）、`狙击部位`、`拉枪档位`、`吸附强度`、`瞄准死区`、`最大步长` |
| 热键 | `自瞄热键1..3`、`扳机热键`、`压枪热键`、`F4热键`、`F9热键`、`F10热键` |
| 推理 | `置信度`、`截屏方式`、`捕获倍率`、`推理方式`、`GPU设备索引`、`当前模型`、`帧间隔`；`图像尺寸` 仅为旧配置兼容，加载时固定为自动 |
| 输出 | `移动方式`、`Win32输出`、`kmnetms`、`kmnetip`、`kmnetport`、`kmnetuuid`、`makcuComPort`、`开启压枪`、`压枪强度`、`扳机模式`、`狙击扳机延时` |
| 叠加层 | `透视开`、`方框目标颜色`、`方框普通颜色`、`方框线条粗细`、`方框样式`、`方框透明度`、`显示距离`、`伪装方式`、`只画锁定目标` |
| 玻璃 | `玻璃模式`、`玻璃环境继承`、`玻璃对比增强`、`玻璃透明度`、`玻璃染色浓度`、`玻璃边缘高光`、`玻璃阴影`、`玻璃过渡` |
| 类别 | `类别筛选`；`类别筛选启用` 仅保留旧配置兼容，加载时固定为开启 |

几个关键行为：

- **推理分辨率固定自动**：界面不再提供分辨率设置，模型选择与启动都按模型内建/保存分辨率执行；旧配置的 `图像尺寸` 会被归零。
- **类别筛选固定开启**：采集推理页与热键页不再提供筛选总开关，逐类别开关仍可单独控制；旧配置里的 `类别筛选启用=false` 会在加载时改回开启。
- **热键1/2 共用范围与部位**：旧配置里的 `热键2范围`、`瞄准部位2` 在加载时归并到 `热键1范围`、`瞄准部位`；界面只保留一个设置。
- **移动速度**只决定拉枪档位（`档位 = round((水平移动速度 - 700) / 260) + 1`，1–20 档），档位决定收敛比和单帧拉枪上限。
- **吸附强度**调节粘性锁定的牵绳半径（48–96 px）和旧目标分数容忍（1.0–1.75×），不改变瞄准增益。
- **压枪**：启用「开启压枪」或绑定压枪热键后，按住鼠标左键且锁定到目标时，每帧按 `max(1, 压枪强度 / 3)` 下压；压枪与拉枪使用同一个输出向量。
- **扳机模式**：关闭 / 按住连发 / 单发；单发使用「单发间隔」。
- **叠加层**：`透视开` 打开后绘制检测框、颜色、粗细、样式与可选距离文本。

## 命令行与诊断

```bash
ive-rs.exe --replay screenshot.png
ive-rs.exe --encrypt-model model.onnx model.mbonx
```

`--replay` 不启动引擎和界面，用当前配置的模型对图片跑一次检测，打印每个类别的最高分和框数量；预处理与实时模式一致。`--encrypt-model` 把普通 `.onnx` 封装成 `.mbonx` 后退出。配合 `IVE_BENCH=<次数>` 可以测稳态耗时：

| 环境变量 | 作用 |
| --- | --- |
| `IVE_BENCH=<n>` | `--replay` 模式下重复推理 n 次，输出预处理/推理/后处理平均耗时 |
| `IVE_DUMP_FRAME=1` | 引擎处理到指定帧时保存 `frame0.bmp` |
| `IVE_DUMP_AT=<n>` | 指定第几帧保存（默认第 1 帧） |
| `IVE_FAKE_CAPTURE=<image>` | 用固定图片代替屏幕输入，便于离线联调 |
| `IVE_AIM_TRACE=1` | 每帧打印瞄准输入/输出（部位、误差、速度、输出 counts、时长） |
| `IVE_ORT_PROFILE=<prefix>` | 打开 ONNX Runtime per-node 性能分析 |

日志默认写在 exe 同目录的 `ive-rs.log`；`伪装方式` 非 0 时改用 `system_monitor.log`。界面「运行日志」页读取内存环形缓冲，可按级别筛选和导出。常见标签：`[engine]` 帧率/框数/候选/目标，`[perf]` 捕获/预处理/推理/后处理耗时，`[lock]` 无候选原因，`[edge]` 瞄准输出，`[capture]` 截屏回退。

## 开发

```bash
cargo test --locked          # 单元测试
cargo check --release --locked
cargo build --release --locked
```

项目约定（详见 `CLAUDE.md`）：

- 每个 `.rs` 文件不超过 300 行；一个文件只负责一个阶段/领域。
- `mod.rs` 只做声明和 `pub use`，不堆业务逻辑。
- 跨子模块优先 `pub(super)`；只有 crate 外需要的 API 才用 `pub`。
- 逻辑改动需要补单元测试；性能/数值改动如果无法实机验证，在提交说明里写清用了什么模拟、哪些没验证。
- 不提交 `target/`、日志、模型权重和本机 `config.json`（见 `.gitignore`）。

## 常见问题

**启动时报「加载模型失败」**
模型 id 不在 `models.json` 中，常见于换机或手动删除了模型文件。到「模型库」重新「使用」一个条目，或重新导入模型。

**提示找不到 `onnxruntime.dll` / `DirectML.dll`**
把两个 DLL 放到 exe 同目录；也可以通过 `ORT_DYLIB_PATH` 指定 `onnxruntime.dll` 的路径。缺少 VC++ 运行库时系统会报 DLL 加载失败。

**日志显示 DirectML 不可用、回退 CPU**
检查 GPU 是否支持 DirectML、`GPU设备索引` 是否正确；显式指定不存在的 GPU 时程序会先尝试 GPU 0，再回退 CPU。

**截屏空白**
WGC 连续空白会自动回退 DXGI，DXGI 不可用时回退 GDI。「截屏方式」可以手动指定。独占全屏或受保护的画面可能无法捕获。

**帧率低**
看 `[perf]` 的推理耗时：模型越大、输入分辨率越高越慢；GPU 被其他程序占满时也会明显变慢。可以换更小的模型或降低输入尺寸。

**锁定不到目标 / 总锁队友**
先看类别筛选是否只启用了身体；再检查「置信度」和场景过滤（≥48 px 的无头身体需要 1.5× 置信度）。目标刚出现时需要 25–48 ms 的轨道确认，低帧率下会多等一两帧。

**压枪 / 扳机不触发**
确认「开启压枪」或压枪热键、扳机模式与扳机热键；压枪需要按住鼠标左键且当前有锁定目标，扳机需要准星在扳机范围内。

**热键 2 不生效**
热键 2 与热键 1 绑定同一个键时会按热键 1 处理（启动日志有提示）。热键 2 绑定左键是允许的，但程序自己合成的左键不算。

## 许可证

MIT，见 `Cargo.toml`。
