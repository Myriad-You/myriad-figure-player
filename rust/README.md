# myriad-figure-player（Rust）

Myriad 2.5D 形象渲染层的 Rust/wgpu 实现：读入并校验一套 rig 包，按每帧给定的驱动值完成变形、物理结算，用 wgpu 绘制（头显上走 Vulkan，GLES 兜底，Mac 上走 Metal）。它与仓库根目录的 TypeScript 版是同一个播放器的不同实现，行为跟随 TS 版。

## 边界

- **本 crate 负责**：读包（`Rig::read`，第 7、8、9 版播放包（第 9 版的件不读），见 [docs/format.md](../docs/format.md)）、网格（`Mesh::build`）、舞台 `Stage`（头壳转头与关键形、表情形状、头发/胸/衣物/饰物物理、手臂与站姿骨架、各图层透明度、闭眼两张图的交替、虹膜回弹）、驱动接口 `Driving` 与基础驱动 `BasicDriving`（待机摆动与站姿重心、自动眨眼与视线跳动眨眼、指针跟随、哭嘴、贴纸脸接管嘴、头随身体、动作包络、按 TS 的速率缓动）、把两者装在一起的 `FigurePlayer`（按 TS 的时钟追帧、头身惯性、抬手时身体的回应）、触摸命中（`Stage::region_at`）、渲染器 `Renderer`，以及搭驱动用的零件：眨眼时钟 `Idle`、`GazeBlink`、驱动响应 `PoseResponse` / `respond`、`Inertia`。
- **与 TS 版的差别**：
  - 换包（`FigurePlayer::swap`、`FigureCore::replace`，对应 `replaceLivePackage`）照 TS 承接状态：驱动与开关、时钟、眨眼、头身惯性、抬手回应、思考贴纸、躯干转动、手臂摆动（按左右）、头部软体、头壳进场、呼吸权重、胸部弹簧、下巴、眉毛透出头发照旧往下走，其余（姿态起伏、头发、件与耳饰的摆动、袖子软体、闭眼图的选择、嘴型交接、手势臂）在新包上从静止开始。新包的读取与制作（`Prepared::read`）由宿主做，可以放在别的线程，失败时她原样不动；网页版是边画旧包边分片制作。手臂在半身与站姿之间同样承接。从某一侧没有袖子的包换到那一侧有袖子的包时，TS 的那只摆锤在没有袖子时也一直在走、换过去接着走，这里从静止开始；站姿包上 TS 的两臂编排也照走，这里不走。TS 的胸部弹簧在没有胸的包上停着不动、到下一个有胸的包接着用，头部软体在没有脸高的包上同样，这里只在相邻两个包都有时承接。
  - 驱动值存成 f32（TS 是 f64），对照门槛见 `src/tests_driving.rs`。
  - 不给每帧计时：`Driving::frame` 只在掉帧（一帧超过 50 ms）时调用，`cpu_ms` 为空。基础驱动两者都不读。
  - 多出几样宿主用的：`set_blink`（宿主自己播的眨眼叠在她的眼皮上）、`answer_modelled_arms`（画三维手臂的宿主让身体也回应它们）；`set` 的数值也认第 1 版姿势的旧名（`poseV1Key`，如 `angleX`），TS 的 `set` 收下但不起作用。开关只认 `docs/driver.json` 的名字，和 TS 一样：`idle`、`phys` 等旧名什么也不开（TS 只在读第 1 版姿势时认它们）。
  - 能力表（`Driving::measure_capabilities`）拿到的是播放数据（`Playback`），TS 拿整份 manifest（`MeropeRigManifest`）。基础驱动两边都不读、恒为空，所以现有行为没有差别；宿主自己的驱动若要按 manifest 判断，自己读 manifest。
- **不含**：决定她做什么的部分（心情、表演指令、说话口型、触摸反应、注视、待机生活、轻量模式、按需帧率），以及主机同步与包的内容 id 校验。这些在各 App 里。

## 用法

```rust
use myriad_figure_player::{FigurePlayer, Prepared};

// 基础驱动的随机数（眨眼）由调用方给：同一串数，同一套眨眼
let mut player = FigurePlayer::read(&manifest_bytes, &atlas_png, rand_0_to_1)?;
player.set("headYaw", 0.4);          // docs/driver.json 的名字，夹到范围内；她缓动过去
player.set_switch("idleSway", true); // 开关同理
let pose = player.tick(dt);          // 每帧：距上一帧的秒数
renderer.draw(&device, &queue, &view, size, &pose, player.positions());

// 换包：先在旁边做好（可在别的线程，失败不影响她），再一步换上
let next = Prepared::read(&next_manifest, &next_atlas)?;
player.swap(next);
// 渲染器由宿主按新包重建：灯光（set_light）和淡出（set_bust_fade）照旧设上，光照图集按新包重做（网页版同样）
```

自己写驱动的宿主实现 `Driving`，用 `FigurePlayer::with_driving(rig, driving)`；或者直接用 `Stage`，逐子步给出 `StageFrame`（`StageFrame::new(t, elapsed, &driver)` 只给驱动值时其余取中性值）。

打光（见 [docs/light.md](../docs/light.md)）：`renderer.set_light(&light_json, immediate)` 设定，随舞台每帧 `renderer.advance_light(elapsed)` 渐变；包的光照图集用 `light::atlas_of(&manifest, &atlas_png)` 生成后交给 `renderer.set_light_atlas`（宽度与图集不同或比图集高时不收，原有的光照图集也一并放掉；Swift 的 `setLightAtlas` 此时抛错）。关灯时什么都不分配、不绘制。

`FigurePlayer::tick` 照 TS 的时钟走：至少 1 ms，最多追 0.25 秒，等分成不超过 50 ms 的子步。直接用 `Stage` 时由调用方照此追帧。各模块为了让 App 在舞台之上搭完整驱动而公开（`#[doc(hidden)]`），1.0 之前不作跨版本承诺；用上面重导出的名字。

## 开发

```sh
cargo clippy --all-targets -- -D warnings
cargo test --release
```

- 代码是手排的，**不要跑 `cargo fmt`**。
- GPU 测试在没有适配器的机器上打印 `no GPU here; skipped` 后通过；CI 装 Mesa 的软件 Vulkan（lavapipe）让它们真正跑。
- `fixtures/driving-oracle.json` 由 `scripts/driving-oracle.ts` 在本仓库的 TS 基础驱动上逐子步录出（`pnpm exec tsx rust/scripts/driving-oracle.ts > rust/fixtures/driving-oracle.json`），`src/tests_driving.rs` 与 Swift 的 `DrivingTests.swift` 拿它逐值对照。
- `fixtures/figure-oracle.json` 由 `scripts/figure-oracle.ts` 在本仓库的 TS 运行时上算出，与 TS 版逐值一致；`fixtures/arm3d-oracle.json` 由 `scripts/arm3d-oracle.ts` 在本仓库的 TS 运行时上算出（跑法见脚本头部）。

## 许可

MIT，见仓库根目录的 [LICENSE](../LICENSE) 与 [NOTICE](../NOTICE)。
