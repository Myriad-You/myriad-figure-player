# MyriadFigurePlayer（Swift）

Myriad 2.5D 形象渲染层的 Swift/Metal 实现：读入并校验一套 rig 包，按每帧给定的驱动值完成变形、物理和材质，用 Metal 绘制（macOS 26 / iOS 26）。它与仓库根目录的 TypeScript 版是同一个播放器的不同实现，行为跟随 TS 版；移植时的 TS 版本早于三维手臂，那部分还没跟上。

## 边界

- **本包负责**：读包与校验（`RigPreviewAsset`，第 7 版播放包，见 [docs/format.md](../docs/format.md)）、场景绑定、舞台 `RigSceneMotion`（`step` 走物理，`present` 出一帧几何与材质）、触摸命中、渲染器 `RigSceneRenderer`，以及运行时画嘴、画特殊眼用的表情形状像素函数。
- **暂缺**：TS 版的驱动接口、基础驱动和 `FigurePlayer` 在 Swift 版还没有对应物；眨眼、闭眼呈现、虹膜回弹的步进现在也由调用方做完后经输入值传进来。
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
let bindings = try asset.prepareSceneBindings()
var scene = try RigSceneMotion(bindings: bindings)
let renderer = try RigSceneRenderer(bindings: bindings, device: device)

// 每帧：只给驱动值和时间时其余取中性值
let physical = RigPhysicalMotion.Input(driver: driver, time: t)
try scene.step(physical, elapsed: dt)
let frame = try scene.present(physical: physical, visible: .init(driver: driver, time: t, irisRebound: rebound, closedEyes: closedEyes))
try renderer.encode(frame, to: texture, commandBuffer: commands)
```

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
