# myriad-figure-player（Rust）

Myriad 2.5D 形象渲染层的 Rust/wgpu 实现：读入并校验一套 rig 包，按每帧给定的驱动值完成变形、物理结算，用 wgpu 绘制（头显上走 Vulkan，GLES 兜底，Mac 上走 Metal）。它与仓库根目录的 TypeScript 版是同一个播放器的不同实现，行为跟随 TS 版。

## 边界

- **本 crate 负责**：读包（`Rig::read`，第 7、8、9 版播放包（第 9 版的件不读），见 [docs/format.md](../docs/format.md)）、网格（`Mesh::build`）、舞台 `Stage`（头壳转头与关键形、表情形状、头发/胸/衣物/饰物物理、手臂与站姿骨架、各图层透明度）、触摸命中（`Stage::region_at`）、渲染器 `Renderer`，以及搭驱动用的零件：眨眼时钟 `Idle`、`GazeBlink`、驱动响应 `PoseResponse` / `respond`、`Inertia`。
- **暂缺**：TS 版的驱动接口 `Anime25DDriving`、基础驱动 `Anime25DBasicDriving` 和把两者装在一起的 `FigurePlayer` 在 Rust 版还没有对应物；现在由调用方逐帧给出驱动值（`StageFrame`）并自己按 50 ms 子步追帧。TS 版把上衣、下装沿画出来的轮廓布网格（`garmentMesh.ts`），拆出来的衣服件按种类各自摆动（`piecePhysics.ts`，[docs/format.md](../docs/format.md) §5.10.1、§5.12）；Rust 版还是方格网格，件不单独摆。
- **不含**：决定她做什么的部分（心情、表演指令、说话口型、触摸反应、注视、待机生活、轻量模式、按需帧率），以及主机同步与包的内容 id 校验。这些在各 App 里。

## 用法

```rust
use myriad_figure_player::{Driver, Mesh, Rig, Stage, StageFrame};

let rig = Rig::read(&manifest_bytes, &atlas_png)?;
let mesh = Mesh::build(&rig.playback)?;
let mut stage = Stage::new(&rig.playback, &mesh, Some(&rig.atlas));
let driver = Driver::default(); // 由你的驱动逐帧写入
// 只给驱动值时其余取中性值；表演、贴纸脸等字段按需在其上改写
let pose = stage.step(&rig.playback, &mesh, &StageFrame::new(t, elapsed, &driver));
renderer.draw(&device, &queue, &view, size, &pose, stage.positions());
```

打光（见 [docs/light.md](../docs/light.md)）：`renderer.set_light(&light_json, immediate)` 设定，随舞台每帧 `renderer.advance_light(elapsed)` 渐变；包的光照图集用 `light::atlas_of(&manifest, &atlas_png)` 生成后交给 `renderer.set_light_atlas`（宽度与图集不同或比图集高时不收，原有的光照图集也一并放掉；Swift 的 `setLightAtlas` 此时抛错）。关灯时什么都不分配、不绘制。

`elapsed` 不超过 0.25 秒；帧间隔超过 50 ms 时由调用方按 50 ms 的子步追帧（App 里的 `Motion::frame` 就是这样做的）。各模块为了让 App 在舞台之上搭完整驱动而公开（`#[doc(hidden)]`），1.0 之前不作跨版本承诺；用上面重导出的名字。

## 开发

```sh
cargo clippy --all-targets -- -D warnings
cargo test --release
```

- 代码是手排的，**不要跑 `cargo fmt`**。
- GPU 测试在没有适配器的机器上打印 `no GPU here; skipped` 后通过；CI 装 Mesa 的软件 Vulkan（lavapipe）让它们真正跑。
- `fixtures/figure-oracle.json` 由 `scripts/figure-oracle.ts` 在本仓库的 TS 运行时上算出，与 TS 版逐值一致；`fixtures/arm3d-oracle.json` 由 `scripts/arm3d-oracle.ts` 在本仓库的 TS 运行时上算出（跑法见脚本头部）。

## 许可

MIT，见仓库根目录的 [LICENSE](../LICENSE) 与 [NOTICE](../NOTICE)。
