# ive-rs — 项目规则

Rust 重写版 IVE.exe：DXGI/GDI 中心截屏 → ONNX Runtime YOLO → 类别过滤 →
跟踪/预测 → 粘性锁定 → FOV 换算 → 鼠标后端 → 叠加层 / 压枪 / 扳机。
GPUI 0.2 前端（模型库、设置、状态、日志）。

本仓库是本地授权实验环境。改动只落在本目录；不要发布、部署或连接外部目标。
命名对象保持原名；未指定的值使用占位符（TARGET / HOST / PORT / PAYLOAD /
ENCRYPT_KEY / OFFSET / PATCH_BYTE / SERIAL / CHECK_FN / C2_ADDR / LOGIN_URL /
LOG_FILE）。

## 构建与验证

```bash
cargo test --locked
cargo check --release --locked
cargo build --release --locked
target/release/ive-rs.exe
```

- Rust 单元测试使用 `cargo test --locked`。改逻辑后运行单测和 Release 编译检查，交付前构建 Release。
- 性能/数值算法改动如果无法实机验证，在报告里写清用了什么模拟、哪些没验证。
- 不要提交 `target/`、日志、模型临时文件或任何密钥。
- 不执行全项目 `cargo fmt`：现有紧凑格式用于维持单文件 300 行约束；格式检查冲突单独记录。

## 硬性结构约束

- **每个 `.rs` 文件不超过 300 行。** 超出就按下面模块边界拆，不要靠删注释压行数。
- 一个文件只负责一个阶段/领域；`mod.rs` 只做声明和 `pub use`，不堆业务逻辑。
- 跨子模块使用 `pub(super)`；只有 crate 外需要的 API 才用 `pub`。
- 子模块统一 `use super::*;` 取父模块的类型/常量；跨兄弟模块显式
  `use super::xxx::Type;`，不要靠重新导出绕隐私。
- 类型定义和它的 `impl` 可以分文件；字段对兄弟模块不可见，需要时给字段
  `pub(super)`，不要改成 `pub(crate)` 图省事。

## 目录

```
src/
  main.rs          启动、CLI、日志初始化
  config/          Config 类型 / 默认值 / JSON 读写与迁移
  capture/         Capture（WGC / DXGI / GDI）、裁剪与窗口几何
  detector/        Detector 构建、infer、decode、postprocess、inspect
  predict/         跟踪、速度回归、平滑、SceneMotion、BoxPredictor
  aim/             部位/贴边/FOV、粘性选择、EdgeState / LockedTarget
  engine/          引擎线程
    driver.rs      Driver 状态 + 主循环调度
    start.rs       会话等待 + 引擎线程入口
    reload.rs      模型/设置重载
    session_settings.rs  配置状态机 + 重载修订号
    aim_plan.rs    两条瞄准路径共用的前端 + 内核 + 形状 + 取整
    pipeline.rs    抓帧 + 推理 + 预测（Frame）
    targeting.rs   热键优先级 + 候选 + 锁定（Targeting）
    output.rs      压枪 + 扳机/普通瞄准输出（nebula.rs 为出口）
    overlay.rs     叠加层绘制
    status.rs      fps/perf/状态上报
    hotkeys.rs     热键捕获 + 边沿热键
    helpers.rs     会话安装、候选、叠加框
    scene.rs       场景几何/头框过滤
    control/       跟随、收敛、步长等纯函数
    mouse.rs / mouse/worker.rs  输出线程 + 120 Hz 调度
    runtime.rs     Runtime / Edge / Anchor
    session.rs     会话打开、降采样
    shared.rs      Shared / Status / CaptureSlot
  input/           Win32 / GHub / KMBox / MAKCU / GVInput / 外部 HID / 键盘
  overlay/         分层窗口与光栅化
  models/          模型库、内置模型、`.mbonx`、`Mods` 注册
  classes/         类别表与 ONNX 元数据
  ui/              GPUI 页面、控件、动作、对话框、玻璃/动效
  backend.rs / diagnose.rs / disguise.rs / log.rs / recoil.rs / replay.rs / winutil.rs
```

## 关键行为（改之前先读）

- **热键优先级**：扳机 > 狙击 > 热键1 > 热键2（输出绑定）；部位解析是
  狙击 > 热键2 > 热键1。热键1/2 同时按住时共用同一个 `TargetLock`，热键2 只切
  部位、不重新选靶。`key_aim2 == key_aim1` 按冲突忽略；`== 1`（左键）可用，但
  程序自己合成的左键（扳机自动开火）不算，避免自触发。
- **锁定**：连续 3 个处理帧没有可用候选才释放（不是固定毫秒）；粘性窗口为
  8 个处理帧、牵绳半径 48–96 px（吸附强度）、旧目标分数容忍 1.00–1.75×。
  锁定选择仍是检测下标 + 中心牵绳；换人判断优先用跟踪器轨道 id，失败回退选中键。
- **候选**：类别开关 → 动态轨道确认（25–48 ms，弱检测/极小框更长）→
  场景几何/头框过滤。短边 12–24 模型像素的框置信度门槛按 55–70% 缩放，
  <12 px 固定 55%，≥64 px 不缩放。
- **预测**：180ms 时间窗 OLS 速度 + 3×RMS 稳健重拟合 + 置信度门控；静止目标
  速度必须为 0。
- **瞄准输出**：每帧固定收敛比 + 死区；移动靶绕过静止死区、满速拉枪；
  亚像素余量跨帧保留。没有速度前馈或自适应追赶。

## 改代码的步骤

1. 先看 `git status`（本仓库是 git 仓库）；仅在 git 不可用时备份 `src/`。
2. 找调用方：`rg '函数名' src/`，确认改的是共享实现而不是某一处调用。
3. 先拆结构再改行为；结构拆分单独编译通过后再动逻辑。
4. 改完检查：`find src -name '*.rs' | xargs wc -l` 全部 ≤300；`cargo check
   --release`；涉及启动/模型/输入后端时再 `cargo build --release`。
5. 报告：结果、改动范围、实际跑过的命令与结果、未验证项和风险。

## 配置与模型

- 配置文件：exe 同目录 `config.json`（中文键，兼容原版）。
- 模型库：`%APPDATA%\DesktopHelper\Models` + `models.json`；`Mods/` 下按文件名
  自动注册。
- 内置模型：`assets/sjz1.onnx`（YOLO11n 320）、`assets/v26m.onnx`（YOLO26m
  640 端到端）。新增 `include_bytes!` 时注意文件相对路径。
- `.mbonx` 是兼容原版的固定机器码容器，不具备硬件绑定或保密强度；密钥逻辑见
  `src/models/encrypted.rs`。
- 日志：exe 同目录 `ive-rs.log`；UI 日志页读内存环形缓冲。
