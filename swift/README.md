# Charamove Player（Swift）

Charamove Player 的 Swift/Metal 实现，包名和模块名是 `MyriadFigurePlayer`：读入并校验一套 rig 包，按每帧给定的驱动值完成变形、物理和材质，用 Metal 绘制（macOS 26 / iOS 26）。它与仓库根目录的 TypeScript 版是同一个播放器的不同实现，行为跟随 TS 版。手势臂两种都有：画出来的（扁平）和带三维模型的（`Arm3D`），抬手时身体的回应（`RigGestureCarry`）也一起接上了。

## 边界

- **本包负责**：读包与校验（`RigPreviewAsset`，第 7、8、9、10 版播放包，第 9 版起的件照 §5.14.5 画、照 TS 版摆动，第 10 版的换序、裁剪和角色自己的眼和嘴照 §5.15 画，见 [docs/format.md](../docs/format.md)）、场景绑定、舞台 `RigSceneMotion`（`step` 走物理，`present` 出一帧几何与材质）、驱动接口 `RigDriving` 与基础驱动 `RigBasicDriving`（待机摆动与站姿重心、自动眨眼与视线跳动眨眼、指针跟随、哭嘴、贴纸脸接管嘴、头随身体、动作包络、按 TS 的速率缓动，以及闭眼两张图的交替和虹膜回弹的步进）、把两者装在一起的 `RigFigurePlayer`（按 TS 的时钟追帧、头身惯性、姿态与抬手时身体的回应）、触摸命中、渲染器 `RigSceneRenderer`，以及运行时画嘴、画特殊眼用的表情形状像素函数。
- **与 TS 版的差别**：
  - 换包（`RigFigurePlayer.replace`，对应 `replaceLivePackage`）照 TS 承接状态：驱动与开关、时钟、眨眼、头身惯性、抬手回应、思考贴纸、躯干转动、躯干随点头和呼吸的抬落与俯仰、头壳进场、手臂摆动、头部软体、呼吸权重、胸部弹簧、下巴、眉毛透出头发照旧往下走，其余（头发、件与耳饰的摆动、袖子软体等）在新包上从静止开始。手臂接着摆、头和胸部接着颤，但旧包的肩膀、下巴和胸部在哪里不带过来：从新包的位置重新量，头的伸缩按头长、胸部落后的量按脸的大小换算，所以换到位置、大小不同的包时不会被甩一下。胸部弹簧只在相邻两个包的胸部都开着时承接。绑定失败时她原样不动。网页版是边画旧包边分片制作，这里在调用里一次做完。渲染器由宿主按新的 `scene.bindings` 重建，并把旧渲染器的 `lighting` 与 `bustFade` 搬过去（网页版换包时灯光与淡出照旧，只丢掉光照图集，要重新 `setLightAtlas`）。不用 `RigFigurePlayer` 的宿主换包时调 `scene.bind`，`RigBodyPosture` 接着用原来那个。
  - 不给每帧计时：`RigDriving.frame(dropped:cpuMs:)` 只在掉帧时调用，`cpuMs` 为空。
  - 能力表（`measureCapabilities`）拿到的是播放数据，不是整份 manifest（Rust 同样）。基础驱动两边都不读、恒为空，现有行为没有差别；自己的驱动要按 manifest 判断的，自己读 manifest。
  - 制作工具只在 TS 版：编辑预览（`previewEdits`、`pickPackageLayer`、`clientPointOfCanvas`）、录序列帧（`recordFigureFrames` 和它的片段表）、查看图层（`inspect`），以及 `./workbench` 里的探测表、`WORKBENCH_DRIVER` 和署名常量（项目名这里有：`RigPackageFormat.projectName`）。姿势修正的制作这里有（`RigPoseAuthoring`、`RigPoseCorrectionStage`、舞台的 `poseStage` 和 `previewPoseCorrections`）。
  - 这几样也只在 TS 版：把包改写成旧版本（`writeAnime25DPlayback`）、比较两份 manifest 是不是同一套的 `sameLiveFaceRuntime`、带代码和参数的错误（`FigureError.code`、`FIGURE_ERROR_TEXT`；这里的 `FigureError` 只有一句说明，姿势的版本不对由 `FigurePoseError.version` 说）。`debugSnapshot` 对应的是 `RigSceneInspection`，由宿主自己构造，不带每帧计时。按声音算口型的 `./voice` 入口也只在 TS 版：原生宿主可以自己从音频算好 `jaw`、`mouthWide`、`mouthRound`、`mouthNarrow`、`mouthSeal`，再交给 `player.set([...])`（换算与 TS 相同，见 `src/voice/articulation.ts`）。
  - 收哪些包和 TS 版不全一样。比 TS 严的：播放数据不能超过 4 MiB、整份 manifest 不能超过 32 MiB（TS 不限大小）；图层的坐标不能超过画布长边的 16 倍（TS 一律 16384）。比 TS 宽的：手臂模型、`pieces`、`enhancement`、转头键的 `multiply` 等写坏了，TS 拒收，这里照收。所以读得成不等于包合法，要校验请用 TS 版。`contracts/figure_package_conformance.json` 里的用例收不收都和 TS 版一样。
  - 传整份 manifest 时，只要求里面的播放数据合格，TS 播放器也只查这一部分（Rust 同样；只是 manifest 任何一处有大到不是有限数的数，比如 `1e400`，这里仍拒收，那两端照收）：整包的其他字段（骨骼、网格、槽位、配置等）缺了或不合法也照收照画，`asset.manifest` 这时是 `nil`（它只放校验过的整包）。原来的字节在 `asset.unvalidatedManifestData`（未校验），`importFiles` 照原样存回，自己存盘的宿主也该存它；`outfitProfile` 读成 `asset.outfit`，胸部的蒙皮权重能读就用，和 Rust 一样（上衣顶点超过整包上限 16384 时不读）。TS 用不用这两样，看宿主有没有把 manifest 另外传给它：不完整的包，本仓库的页面不传；传了而缺 `bones` 或 `parts`，胸部按几何取权重时会抛错。**宿主要挡住不完整的包，须自己先调 `RigManifestDocument(data:)`**，它不合格就抛错（对应 TS 的 `isRigManifest`）。姿势修正的制作（`RigPoseAuthoring`）仍要求整包合格。
  - 姿势的 JSON 有两种写法 TS 读得了、这里抛 `FigurePoseError.unreadable`：落单的代理字符（`"\ud800"`）、嵌套超过 127 层。第 1 版姿势的 `driver` 写成数组时 TS 按下标当作对象，这里原样留着。三端自己写出来的都没有这些。
  - 多出一个开关 `answersGestures`（身体回不回应举起的手，默认回应）；TS 一直回应。
  - 网页版管自己的画布：`resize`、按网址取图的 `loadAtlas` 和 `loadLightAtlas`、`dispose` 这里都没有，由宿主管。
  - 不用 `RigFigurePlayer` 的宿主仍可以自己逐子步给 `RigPhysicalMotion.Input` 与 `RigVisibleMotion.Input`（眨眼、闭眼呈现、虹膜回弹由它自己步进后传入）。
- **不含**：决定她做什么的部分（表演、说话、唱歌、行为、贴纸动态、轻量模式、帧节奏）与 rig 编译器。这些在 App 里。

## 已知的画面差别

和 TS 版比，画面上还剩下面这些差别。原因查清的几条不打算修，没查清的写明了。表里的数是 0.5.1 的代码量的；下面「原因」里做过对照试验的数，没有重量过的注明了是哪一版量的。

测法：`pnpm parity`，三端从静止走同样的步数，每帧都画，比最后一帧，或者途中列出的几个时刻。图宽 628–1355 像素，设备像素比大于 1 的到 2710。只在一台机器上测过：macOS 27.3、Apple M4，网页版跑在 Chromium 156（ANGLE Metal）。**没有对照过 iOS 设备，也没有对照过别的浏览器和显卡**，那里差多少不知道。测试包不在仓库里。

- **动作**：105 帧（`scripts/parity-cases-gestures.json`、`-standing.json`）。站姿 11 个包各 7 帧，有静止、前后倾、转躯干；画出来的手势臂、三维手势臂各一个包，各 14 帧手势。
- **头脸和打光**：776 帧（`-head.json`、`-face.json`、`-light.json`）。半身 4 个包（其中一个有三维手势臂）、站姿 3 个包，每包 110 帧，有手势臂的多 6 帧。有转头、抬头低头、歪头、头身一起转，身体倾斜和起落，手臂、刘海、胸部，眼睛开合和四个方向，眨眼过程，眉、嘴、哭、贴纸脸、各贴纸，调色、主光、背光、光照图集、光斑和尘点，下缘淡出。
- **途中的变化**：856 帧（`-moving.json`、`-pixels.json`、`-swap.json`），三端用同一串随机数。
  - 半身 3 个包（其中一个有三维手势臂）、站姿 2 个包，各 90 帧：跟随指针；唱歌、说话，以及驱动另给的张嘴幅度（`jawBoost`）；思考贴纸出现、转动、消失；灯光开、换、关的途中；待机摇摆、呼吸、头发随风；连着几次眨眼。
  - 设备像素比 1.5、2、3：半身、站姿各 2 个包，各 9 帧，静止、转头、打光。网页版最多按 2 画，所以 3 和 2 是同一张图。
  - 换包：10 对包，各 37 帧，从换包前一刻到换完后 2.5 秒内的几个时刻。半身换半身 5 对（其中一对从没有袖子的换到有袖子的），站姿换站姿 2 对，半身和站姿互换 3 对。

前两组的五个文件合起来用到 `docs/driver.json` 的每个数值。

没有量过的：站姿包上的手势臂，设备像素比大于 1 时抬着的手势臂；驱动另给的贴纸脸动作和占比（`stickerFaceMotion`、`stickerFaceHeadShare`、`stickerMouthShare`）、指定动作的占比（`directedBodyWeight`）；下缘淡出在途中开关或跨过换包；先换到没有脸高的包、再换回来；真的男性角色包（手上没有，下面表里的是把女性角色的包改成站点给男性的设置：胸部关掉、幅度为 0）。途中的变化只量了第 7 版的包，下面说的那个描线包也没有量。

下面表里都是第 7 版的包。第 9 版的件另用三个小包量了 21 帧：差了的像素 2，轮廓以内 0。

「差了」指某个颜色通道差超过 1/255；「轮廓以内」不算轮廓和半透明处。顶点差的 px 按包的画布算，出图比画布小时会按比例缩小。

| 测的内容 | 差了的像素 | 其中轮廓以内 |
|---|---|---|
| 站姿动作，77 帧 | 1273 | 19 |
| 画出来的手势臂，14 帧 | 78 | 0 |
| 三维手势臂，14 帧 | 2945 | 576 |
| 转头、身体、头发，224 帧 | 7944 | 57 |
| 眼睛和眨眼，147 帧 | 3463 | 29 |
| 眉、嘴、哭、贴纸，294 帧 | 7134 | 6 |
| 打光、淡出，105 帧 | 8316 | 964 |
| 三维手势臂的另 6 帧（一帧打光） | 1840 | 300 |
| 跟随指针，60 帧 | 1558 | 26 |
| 唱歌和说话的嘴，85 帧 | 1591 | 1 |
| 思考贴纸，45 帧 | 1295 | 3 |
| 灯光开、换、关的途中，100 帧 | 5257 | 397 |
| 待机、呼吸、头发随风，70 帧 | 1664 | 2 |
| 连着几次眨眼，90 帧 | 2303 | 39 |
| 换包，356 帧 | 18371 | 596 |
| 换包前后抬着三维手势臂，14 帧 | 7620 | 1587 |
| 男性设置的包，半身 3 个、站姿 3 个，各 11 帧：静止、左右转头、抬头低头、呼吸、待机 | 1653 | 21 |
| 换包，女换男 3 对、男换女 2 对、男换男 1 对，共 222 帧 | 5558 | 184 |
| 女性角色包与改成男性设置的女性角色包，换过去又换回来，或换完 0–3 帧里再换一次，共 141 帧，其中 40 帧只在女性包之间（图宽 471、575） | 4738 | 35 |
| 改成男性设置的女性角色包，半身 2 个、站姿 2 个，打光、画出来的和三维的手势臂、大幅动作，共 52 帧（图宽 471、575） | 2692 | 479 |
| 设备像素比 1.5、2、3，36 帧 | 2464 | 87 |

原因：

- **三维手势臂的轮廓抗锯齿。** 手和手臂的轮廓形状在这里按每像素 4×4 个点取样填充（`Sources/MyriadFigurePlayer/Arm3D/Arm3DPrepare.swift` 的 `fill`），和 Chromium 画布的填充结果不同（Skia 用的是哪种算法没有对着源码核过，uncertain）。查过的一帧里，手臂图边缘的透明度差到 20/255；袖子贴图按半透明为界取色，界线两边的像素会跟着变。0.5.0 时让 TS 版也用这里的取样，14 帧的轮廓以内从 574 降到 209，另外 6 帧从 299 降到 14，换包后抬着手的 8 帧从 1128 降到 379。有三行比 0.5.0 略多：「三维手势臂」差了的像素 2940 → 2945、轮廓以内 574 → 576，「另 6 帧」轮廓以内 299 → 300，「换包前后抬着三维手势臂」轮廓以内 1586 → 1587。都是 TS 版换了读图集的办法之后多的，没有查。剩下的多在抬手途中的几帧，在袖口和袖里布的边上，没有查清（uncertain）。
- **一个站姿包的衣服描线。** 衣服的描线按颜色找，颜色差一级，裙子和上衣的网格就跟着变，最多 0.04 px；11 个站姿包里只有一个这样，这里叫它描线包。0.5.1 之前 TS 版在 Chromium 里用显卡上的画布读图集，读回来的颜色会差一级；0.5.1 起改用 CPU 上的画布，读回来的颜色和这里的算法一致。这个包站姿 7 帧的轮廓以内从 70 降到 0，不再单独列。
- **思考贴纸的颜色差一点点。** 颜色取睫毛图层的平均色。TS 版用画布读回来的颜色算，这里从预乘过的颜色除回来，两边的舍入办法不同，每个通道差不到 0.02/255，贴纸上很淡的像素舍入时会差一级。「思考贴纸」从 1226 变成 1295，轮廓以内没变，是 TS 版换了读图集的办法之后多的：原来的颜色推测碰巧更靠近这里。这里的颜色是照代码的算式从 PNG 推出来的，没有在运行时取出来对（uncertain）。
- **各向异性过滤的取样数会跳。** 图集按 4 倍各向异性读，正着看时横竖缩放比几乎是 1（测过的一个包是 1.00005），推测显卡取 1 个点还是 2 个点就看最后一位舍入：位置只差千分之几像素，也会有一小片跟着变色，单点能差到 18/255。TS 版对自己也一样：驱动值只挪 0.000001（位移不到千分之一像素），站姿的一帧轮廓以内就有 6–126 个像素不同（这一条的数都是 0.5.0 时量的）。除去描线包、手势臂、打光和淡出后，这里的 640 帧一共差 104 px，单帧最多 6 px，推测也是这个原因（uncertain：在一个站姿包不打光的 28 帧上两端都关掉过，轮廓以内 9 变成 12，本来就太少，看不出来）。不是位置差：站姿动作那组除去描线包，各图层顶点（含耳饰和物件）和 TS 版到 0.0001 px 都相同。
- **打光会放大很小的差。** 光照图集的明暗分界把最后一位的舍入差变成一片颜色差（这一条的数都是 0.5.0 时量的）。TS 版把驱动值挪 0.000001，光照图集的一帧对自己差 4–37 px，这里除去描线包对它差 0–77 px；没有逐帧查（uncertain）。一个站姿包换灯途中的 6 帧，把两端的各向异性都关掉，从 87 降到 40，其中用光照图集的 3 帧从 30 降到 1。开灯、换灯的途中不比停住后差得更多。
- **换包的三行，「差了的像素」比 0.5.0 略多。** 换包 18312 → 18371，男女换包 5242 → 5558，换过去又换回来 4735 → 4738。0.5.1 里三端都改了换包后裙摆、头发和耳饰的起步，换包后的画面本身变了，舍入落在哪些像素上也跟着变；换包之前的帧没变。新算进来的像素约 99% 差不到 2/255，差得更多的没有变多（4420 → 4398、194 → 186、308 → 308，TS 版改读图集的办法之前量的）。男女换包多出的 316 个里，37 个是贴纸那条说的，245 个来自打光的两帧：一帧里网页版把转头挪 0.000001 再画，对自己就差 104–166 个；另一帧集中在头发边上很淡的光晕，只在那一刻出现（拿 Rust 版比的：那一帧光晕里差 101 个，那些像素 Rust 和 Swift 相同；前后 0.1 秒各剩 4 个和 3 个）。其余 34 个没有逐个查。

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

打光（见 [docs/light.md](../docs/light.md)）：`renderer.lighting.set(_:immediate:)` 设定，收一份 `FigureLight` JSON 或现成的八套之一（`RigFigureLight.Preset.backlight.light`，数值就是 TS 的 `FIGURE_LIGHT_PRESETS`）；每帧在 `encode` 之前 `renderer.lighting.advance(dt)` 渐变。

存帧和重放（[docs/format.md](../docs/format.md) §9，三端互通）：`player.getPose()` 把最后一帧存成 `FigurePose`，`json()` / `FigurePose(json:)` 写出读回（第 1 版也读），`FigurePose.blend(a, b, share)` 取两帧之间。`player.poseFrame(pose)` 给出画它的那一帧，和 `tick` 给的一样交给 `renderer.encode`，不动她本人，下一次 `tick` 接着往下走；不是这个包的姿势返回 `nil`。重放时触摸判定由宿主自己停掉。

```swift
let saved = player.getPose()!.json()
if let shown = player.poseFrame(try FigurePose(json: saved)) {
    try renderer.encode(shown, to: texture, commandBuffer: commands)
}
```

她的手臂和触摸：`player.scene.armGestures` 是两侧（`[L, R]`）画了哪些手势，`raisedGestures` 是此刻举着的；有三维模型的手臂可以放到任意处：`player.aimArm(.left, RigArmAim(out: 0.4, up: 0.2, forward: 0.3))`，从肩膀量、以臂长为单位，给 `nil` 就放回去听驱动的；`scene.armGestureAim(.left, gesture: "wave")` 给出照某个手势摆好的位置，当作起点。`RigSceneTouchSurface(geometry:).hit(point, frame:)` 说画布上一点碰到她的哪个部位、哪个图层、图集上的哪里（抬着的三维手臂按骨头和粗细判断，碰到时给它的手势图层，不给图集上的位置，`triangle`、`u`、`v` 都是 0）；视图上的点先用 `RigTouchPicking.aspectFitPoint` 换到画布上。

自己写驱动的宿主实现 `RigDriving`（只答自己需要的，其余有不表演时的默认值），用 `RigFigurePlayer(asset:driving:)`。

`FigureJSONValue` 是单独的 product：App 可以让自己的 JSON 值类型就是它，整条链只有一种 `JSONValue`。公开面目前按 App 用到的名字放得偏宽，1.0 之前不作跨版本承诺。

## 开发

测试用 swift-testing，只有 Command Line Tools 时编不了它的宏，要装 Xcode（或设 `DEVELOPER_DIR` 指向它）。在仓库根目录：

```sh
swift build
swift test
```

调试版的变体对照很慢（全部跑完约 20 分钟）。CI 用优化版跑同一套测试，并用 `-assert-config Debug` 留下优化版会去掉的标准库 debug 检查（如 unsafe buffer 的越界），本机也可以这样跑（冷编译约 4 分钟，测试约 1 分钟）：

```sh
swift build --build-tests -c release -Xswiftc -enable-testing -Xswiftc -assert-config -Xswiftc Debug
swift test --skip-build -c release
```

`--skip-build` 让测试直接跑刚编好的（两步都要带 `-c release`）；不加的话 `swift test` 会再编一遍。

Metal 绘制测试在没有 Metal 设备的机器上跳过；设了 `MYRIAD_REQUIRE_GPU`（CI 会设）时改为失败。

## 许可

MIT，见仓库根目录的 [LICENSE](../LICENSE) 与 [NOTICE](../NOTICE)。`Sources/FigureOrderedJSON` 是改名收进来的 swift-json-schema OrderedJSON（MIT，许可在该目录的 `LICENSE.txt`）。
