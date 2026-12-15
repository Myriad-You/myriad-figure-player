# MyriadFigurePlayer（Swift）

Myriad 2.5D 形象渲染层的 Swift/Metal 实现：读入并校验一套 rig 包，按每帧给定的驱动值完成变形、物理和材质，用 Metal 绘制（macOS 26 / iOS 26）。它与仓库根目录的 TypeScript 版是同一个播放器的不同实现，行为跟随 TS 版。手势臂两种都有：画出来的（扁平）和带三维模型的（`Arm3D`），抬手时身体的回应（`RigGestureCarry`）也一起接上了。

## 边界

- **本包负责**：读包与校验（`RigPreviewAsset`，第 7 版播放包，见 [docs/format.md](../docs/format.md)）、场景绑定、舞台 `RigSceneMotion`（`step` 走物理，`present` 出一帧几何与材质）、驱动接口 `RigDriving` 与基础驱动 `RigBasicDriving`（待机摆动与站姿重心、自动眨眼与视线跳动眨眼、指针跟随、哭嘴、贴纸脸接管嘴、头随身体、动作包络、按 TS 的速率缓动，以及闭眼两张图的交替和虹膜回弹的步进）、把两者装在一起的 `RigFigurePlayer`（按 TS 的时钟追帧、头身惯性、姿态与抬手时身体的回应）、触摸命中、渲染器 `RigSceneRenderer`，以及运行时画嘴、画特殊眼用的表情形状像素函数。
- **与 TS 版的差别**：
  - 换包（`RigFigurePlayer.replace`，对应 `replaceLivePackage`）照 TS 承接状态：驱动与开关、时钟、眨眼、头身惯性、抬手回应、思考贴纸、躯干转动、头壳进场、手臂摆动、头部软体、呼吸权重、胸部弹簧、下巴、眉毛透出头发照旧往下走，其余在新包上从静止开始；绑定失败时她原样不动。网页版是边画旧包边分片制作，这里在调用里一次做完。渲染器由宿主按新的 `scene.bindings` 重建，并把旧渲染器的 `lighting` 与 `bustFade` 搬过去（网页版换包时灯光与淡出照旧，只丢掉光照图集，要重新 `setLightAtlas`）。不用 `RigFigurePlayer` 的宿主换包时调 `scene.bind` 和 `posture.rebind()`。
  - `set` 的数值也认第 1 版姿势的旧名（`angleX` 等），TS 的 `set` 收下但不起作用；开关只认 `docs/driver.json` 的名字，和 TS 一样，`idle`、`phys` 等旧名什么也不开。
  - 不给每帧计时：`RigDriving.frame(dropped:cpuMs:)` 只在掉帧时调用，`cpuMs` 为空。
  - 能力表（`measureCapabilities`）拿到的是播放数据，不是整份 manifest（Rust 同样）。基础驱动两边都不读、恒为空，现有行为没有差别；自己的驱动要按 manifest 判断的，自己读 manifest。
  - 不用 `RigFigurePlayer` 的宿主仍可以自己逐子步给 `RigPhysicalMotion.Input` 与 `RigVisibleMotion.Input`（眨眼、闭眼呈现、虹膜回弹由它自己步进后传入）。
- **不含**：决定她做什么的部分（表演、说话、唱歌、行为、贴纸动态、轻量模式、帧节奏）与 rig 编译器。这些在 App 里。

## 用法

清单在仓库根的 `Package.swift`：

```swift
.package(url: "https://github.com/Myriad-You/myriad-figure-player.git", revision: "<提交>")
// target 里：.product(name: "MyriadFigurePlayer", package: "myriad-figure-player")
```

```swift
import MyriadFigurePlayer

let asset = try RigPreviewAsset(playbackData: manifest, atlasData: atlasPNG)
// 传整份 manifest、胸部启用且来源不是 ai-vision 时，胸部照网页版按包里上衣对胸骨的蒙皮权重摆
// （只传 playback、缺胸骨或上衣部件、蒙皮不成方格时，整件上衣都算胸部）
// 基础驱动的随机数（眨眼）可以由调用方给：同一串数，同一套眨眼；manifest 里的 outfitProfile 照网页版收紧动作范围
var player = try RigFigurePlayer(asset: asset)
let renderer = try RigSceneRenderer(bindings: player.scene.bindings, device: device)

player.set(["headYaw": .number(0.4), "idleSway": .bool(true)])   // docs/driver.json 的名字，夹到范围内；她缓动过去
// 每帧：距上一帧的秒数
let frame = try player.tick(dt)
try renderer.encode(frame, to: texture, commandBuffer: commands)
```

自己写驱动的宿主实现 `RigDriving`（只答自己需要的，其余有不表演时的默认值），用 `RigFigurePlayer(asset:driving:)`。

`FigureJSONValue` 是单独的 product：App 可以让自己的 JSON 值类型就是它，整条链只有一种 `JSONValue`。公开面目前按 App 用到的名字放得偏宽，1.0 之前不作跨版本承诺。

## 开发

在仓库根目录：

```sh
swift build
swift test
```

Metal 绘制测试在没有 Metal 设备的机器上跳过；设了 `MYRIAD_REQUIRE_GPU`（CI 会设）时改为失败。

## 许可

MIT，见仓库根目录的 [LICENSE](../LICENSE) 与 [NOTICE](../NOTICE)。`Sources/FigureOrderedJSON` 是改名收进来的 swift-json-schema OrderedJSON（MIT，许可在该目录的 `LICENSE.txt`）。
