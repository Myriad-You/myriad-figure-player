# Charamove Player（Rust）

Charamove Player 的 Rust/wgpu 实现，crate 名是 `myriad-figure-player`：读入并校验一套 rig 包，按每帧给定的驱动值完成变形、物理结算，用 wgpu 绘制（头显上走 Vulkan，GLES 兜底，Mac 上走 Metal）。它与仓库根目录的 TypeScript 版是同一个播放器的不同实现，行为跟随 TS 版。

## 边界

- **本 crate 负责**：读包（`Rig::read`，第 7、8、9、10 版播放包，第 9 版起的件照 §5.14.5 画、照 TS 版摆动，第 10 版的换序、裁剪和角色自己的眼和嘴照 §5.15 画，见 [docs/format.md](../docs/format.md)）、网格（`Mesh::build`）、舞台 `Stage`（头壳转头与关键形、表情形状、头发/胸/衣物/饰物物理、手臂与站姿骨架、各图层透明度、闭眼两张图的交替、虹膜回弹）、驱动接口 `Driving` 与基础驱动 `BasicDriving`（待机摆动与站姿重心、自动眨眼与视线跳动眨眼、指针跟随、哭嘴、贴纸脸接管嘴、头随身体、动作包络、按 TS 的速率缓动）、把两者装在一起的 `FigurePlayer`（按 TS 的时钟追帧、头身惯性、抬手时身体的回应）、触摸命中（`Stage::hit_at`、`region_at`）、渲染器 `Renderer`，以及搭驱动用的零件：眨眼时钟 `Idle`、`GazeBlink`、驱动响应 `PoseResponse` / `respond`、`Inertia`。
- **与 TS 版的差别**：
  - 换包（`FigurePlayer::swap`、`FigureCore::replace`，对应 `replaceLivePackage`）照 TS 承接状态：驱动与开关、时钟、眨眼、头身惯性、抬手回应、思考贴纸、躯干转动、躯干随点头和呼吸的抬落与俯仰、手臂摆动（按左右）、头部软体、头壳进场、呼吸权重、胸部弹簧、下巴、眉毛透出头发照旧往下走，其余（头发、件与耳饰的摆动、袖子软体、闭眼图的选择、嘴型交接、手势臂）在新包上从静止开始。手臂接着摆、头和胸部接着颤，但旧包的肩膀、下巴和胸部在哪里不带过来：从新包的位置重新量，头的伸缩按头长、胸部落后的量按脸的大小换算，所以换到位置、大小不同的包时不会被甩一下。新包的读取与制作（`Prepared::read`）由宿主做，可以放在别的线程，失败时她原样不动；网页版是边画旧包边分片制作。手臂在半身与站姿之间同样承接。胸部弹簧只在相邻两个包的胸部都开着时承接，头部软体只在两个包都有时承接，否则从静止开始。
  - 驱动值照 TS 用 f64 存，但宿主设进来、读出去的是 f32（`set`、`set_key`、`FigureCore::get`），对照门槛见 `src/tests/tests_driving.rs`；嘴形的分数仍按 f32 算。疯狂嘴底下两张普通嘴的分数正好相同时，舍入可能让它选到另一张（比如 `maniac` 0.65、`mouthRound` 0.35、`mouthNarrow` 0.3）。
  - 图层的 `role`、`fade`、`side`、`group` 乱搭时（比如闭眼图标成 `mouthOpen`）和 TS 版画得不一样，不修：导入写不出这样的包。随手搭的 60 个包里有 5 个不同。
  - 不给每帧计时：`Driving::frame` 只在掉帧（一帧超过 50 ms）时调用，`cpu_ms` 为空。基础驱动两者都不读。
  - 多出几样宿主用的：`set_blink`（宿主自己播的眨眼叠在她的眼皮上）、`answer_modelled_arms`（身体回不回应三维手臂举起的手：默认回应，和 TS 一样，不画三维手臂的宿主关掉；`FigureCore` 的帧里没有三维手臂，默认不回应）。
  - 能力表（`Driving::measure_capabilities`）拿到的是播放数据（`Playback`），TS 拿整份 manifest（`MeropeRigManifest`）。基础驱动两边都不读、恒为空，所以现有行为没有差别；宿主自己的驱动若要按 manifest 判断，自己读 manifest。
  - 制作工具只在 TS 版：编辑预览（`previewEdits`、`pickPackageLayer`、`canvasPointAtClient`、`clientPointOfCanvas`）、录序列帧（`recordFigureFrames`）、查看图层（`inspect`）、姿势修正的制作（`poseStage`、`previewPoseCorrections`）。`./workbench` 入口整个没有对应。
  - 这几样也只在 TS 版：把包改写成旧版本（`writeAnime25DPlayback`）、工作台看的 `debugSnapshot`、比较两份 manifest 是不是同一套的 `sameLiveFaceRuntime`、带代码和参数的错误（`FigureError.code`、`FIGURE_ERROR_TEXT`；这里的 `RigError` 只有一句说明，姿势的版本不对由 `PoseError::Version` 说）。`isAnime25DPlayback` 没有对应：`Playback::read` 只保证能画，不等于包合法（它收下许多 TS 版拒收的包，比如骨骼、手臂模型、身体的转身键 `bodyTurnKeyforms`（结构读不成时整个没有）或件的定义写坏了，读不成的那一项当作没有；manifest 里播放数据以外的字段也不因写错而拒收：`outfitProfile`、`parts` 或其中的项类型不对，按没写处理；头的转头键 `turnKeyforms` 读不成时和 TS 版一样整包拒收，但有些 TS 版拒收的写法照收，比如框是平的或反的、`multiply` 写坏了、写成 `null`、坐标超过 16384。画布每边 1 到 8192、嘴形 `mouthProfile` 必须有且完整，这两样和 TS 版查得一样。反过来整份 manifest 不能超过 32 MiB，图层、头发束和锚点（身体、脖子、脸、眼、嘴）的坐标不能超过画布长边的 16 倍，TS 版分别是不限和一律 16384），要校验请用 TS 版。`contracts/figure_package_conformance.json` 里的用例收不收都和 TS 版一样。按声音算口型的 `./voice` 入口也只在 TS 版：原生宿主可以自己从音频算好 `jaw`、`mouthWide`、`mouthRound`、`mouthNarrow`、`mouthSeal`，再逐个 `player.set(名字, 值)`（换算与 TS 相同，见 `src/voice/articulation.ts`）。
  - 闭眼两张图的交替和虹膜回弹由舞台自己走，自己写的驱动换不了（TS 的驱动可以自带 `Anime25DClosedEyePresentation`、`Anime25DIrisRebound`）。贴纸脸随头转的份额（TS 的 `stickerFaceHeadShare`）没有单独的一项，由驱动并进 `sticker_head_offset`。
  - 姿势的 JSON 有三种写法 TS 读得了、这里报 `PoseError::Unreadable`：大到存不下的数（`1e400`）、落单的代理字符（`"\ud800"`）、嵌套超过 127 层。第 1 版姿势的 `driver` 写成数组时 TS 按下标当作对象，这里原样留着。三端自己写出来的都没有这些。
  - 网页版管自己的画布：`resize`、按网址取图的 `loadAtlas` 和 `loadLightAtlas`、`dispose` 这里都没有，由宿主管。
- **不含**：决定她做什么的部分（心情、表演指令、说话口型、触摸反应、注视、待机生活、轻量模式、按需帧率），以及主机同步与包的内容 id 校验。这些在各 App 里。

## 已知的画面差别

和 TS 版比，画面上还剩下面这些差别。原因查清的几条不打算修，没查清的写明了。表里的数是 0.5.1 的代码量的，其中没有三维手势臂的 1637 帧，这一端用的是关掉顶点不变性的构建（见「原因」第二条），不是 0.5.1 的写法：两种写法都画过 388 帧，381 帧逐字节相同，另外 7 帧都是有三维手势臂的那个包的，只差 1/255 以内；下面「原因」里做过对照试验的数，没有重量过的注明了是哪一版量的。

测法：`pnpm parity`，三端从静止走同样的步数，每帧都画，比最后一帧，或者途中列出的几个时刻。图宽 628–1355 像素，设备像素比大于 1 的到 2710。只在一台机器上测过：macOS 27.3、Apple M4，网页版跑在 Chromium 156（ANGLE Metal），这一端走 Metal。**没有对照过 Vulkan、GLES、Direct3D，也没有对照过别的浏览器和显卡**，那里差多少不知道。测试包不在仓库里。

- **动作**：105 帧（`scripts/parity-cases-gestures.json`、`-standing.json`）。站姿 11 个包各 7 帧，有静止、前后倾、转躯干；画出来的手势臂、三维手势臂各一个包，各 14 帧手势。
- **头脸和打光**：776 帧（`-head.json`、`-face.json`、`-light.json`）。半身 4 个包（其中一个有三维手势臂）、站姿 3 个包，每包 110 帧，有手势臂的多 6 帧。有转头、抬头低头、歪头、头身一起转，身体倾斜和起落，手臂、刘海、胸部，眼睛开合和四个方向，眨眼过程，眉、嘴、哭、贴纸脸、各贴纸，调色、主光、背光、光照图集、光斑和尘点，下缘淡出。
- **途中的变化**：856 帧（`-moving.json`、`-pixels.json`、`-swap.json`），三端用同一串随机数。
  - 半身 3 个包（其中一个有三维手势臂）、站姿 2 个包，各 90 帧：跟随指针；唱歌、说话，以及驱动另给的张嘴幅度（`jawBoost`）；思考贴纸出现、转动、消失；灯光开、换、关的途中；待机摇摆、呼吸、头发随风；连着几次眨眼。
  - 设备像素比 1.5、2、3：半身、站姿各 2 个包，各 9 帧，静止、转头、打光。网页版最多按 2 画，所以 3 和 2 是同一张图。
  - 换包：10 对包，各 37 帧，从换包前一刻到换完后 2.5 秒内的几个时刻。半身换半身 5 对（其中一对从没有袖子的换到有袖子的），站姿换站姿 2 对，半身和站姿互换 3 对。

前两组的五个文件合起来用到 `docs/driver.json` 的每个数值。

没有量过的：站姿包上的手势臂，设备像素比大于 1 时抬着的手势臂；驱动另给的贴纸脸动作和占比（`stickerFaceMotion`、`stickerFaceHeadShare`、`stickerMouthShare`）、指定动作的占比（`directedBodyWeight`）；下缘淡出在途中开关或跨过换包；先换到没有脸高的包、再换回来；真的男性角色包（手上没有，下面表里的是把女性角色的包改成站点给男性的设置：胸部关掉、幅度为 0）。途中的变化只量了第 7 版的包，下面说的那个描线包也没有量。

下面表里都是第 7 版的包。第 9 版的件另用三个小包量了 21 帧：差了的像素 25，轮廓以内 0。

「差了」指某个颜色通道差超过 1/255；「轮廓以内」不算轮廓和半透明处。顶点差的 px 按包的画布算，出图比画布小时会按比例缩小。

| 测的内容 | 差了的像素 | 其中轮廓以内 |
|---|---|---|
| 站姿动作，77 帧 | 3103 | 591 |
| 画出来的手势臂，14 帧 | 412 | 22 |
| 三维手势臂，14 帧 | 3134 | 589 |
| 转头、身体、头发，224 帧 | 11757 | 507 |
| 眼睛和眨眼，147 帧 | 3579 | 46 |
| 眉、嘴、哭、贴纸，294 帧 | 7518 | 51 |
| 打光、淡出，105 帧 | 9163 | 1064 |
| 三维手势臂的另 6 帧（一帧打光） | 1931 | 302 |
| 跟随指针，60 帧 | 2576 | 122 |
| 唱歌和说话的嘴，85 帧 | 2134 | 53 |
| 思考贴纸，45 帧 | 1634 | 41 |
| 灯光开、换、关的途中，100 帧 | 5982 | 449 |
| 待机、呼吸、头发随风，70 帧 | 2562 | 144 |
| 连着几次眨眼，90 帧 | 3393 | 125 |
| 换包，356 帧 | 23134 | 1126 |
| 换包前后抬着三维手势臂，14 帧 | 7704 | 1599 |
| 男性设置的包，半身 3 个、站姿 3 个，各 11 帧：静止、左右转头、抬头低头、呼吸、待机 | 2886 | 137 |
| 换包，女换男 3 对、男换女 2 对、男换男 1 对，共 222 帧 | 9107 | 535 |
| 女性角色包与改成男性设置的女性角色包，换过去又换回来，或换完 0–3 帧里再换一次，共 141 帧，其中 40 帧只在女性包之间（图宽 471、575） | 6621 | 82 |
| 改成男性设置的女性角色包，半身 2 个、站姿 2 个，打光、画出来的和三维的手势臂、大幅动作，共 52 帧（图宽 471、575） | 2963 | 519 |
| 设备像素比 1.5、2、3，36 帧 | 4183 | 159 |

原因：

- **各向异性过滤的取样数会跳。** 图集按 4 倍各向异性读，正着看时横竖缩放比几乎是 1（测过的一个包是 1.00005），推测显卡取 1 个点还是 2 个点就看最后一位舍入：位置只差千分之几像素，也会有一小片跟着变色，单点能差到 19/255。TS 版对自己也一样：驱动值只挪 0.000001（位移不到千分之一像素），站姿的一帧轮廓以内就有 6–126 个像素不同（0.5.0 时量的）。这里的位置舍入和 TS 版不同，现在剩下的原因是下面「有几步的位置存成 f32」那条。把两端的各向异性都关掉再画，站姿动作那 77 帧的轮廓以内从 978 降到 33（这一条往下的数都是 0.5.1 改下一条说的那一步、改读图集的办法之前量的，现在是 591）。受影响最大的是一个站姿包：抬头、举手和两帧歪头从 114、48、43、45 降到 1、0、0、1；途中的变化 90 帧从 1616 降到 124，其中灯光的 20 帧从 463 降到 86，剩下的主要是打光那条说的；有它的 3 对换包 111 帧从 1294 降到 256。表里途中那几行的轮廓以内，除了抬着手势臂换包、灯光、换过去又换回来和设备像素比，大半来自这个包。另一对换包的一帧里有一个点差到 26/255，0.5.0 时量过，现在仍是 26/255；0.5.0 时把两端的各向异性都关掉，这个点就没有了。
- **wgpu 在 Metal 上固定保持顶点不变性。** wgpu-hal 30.0.2 编译着色器时总是 `setPreserveInvariance(true)`（它的 `src/metal/device.rs:277`），除非另写一份 Metal 着色器，否则关不掉；Swift 版没有设。0.5.1 起把顶点落到画布的那一步写成一次乘加（`src/render/rig.wgsl` 的 `on_canvas`），和网页版的舍入对上了：眉、嘴那组除去描线包（见下面「一个站姿包的衣服描线」）后的轮廓以内从 885 降到 29，整张表从 16671 降到 12186（那时 TS 版读图集的办法还没改，现在是 8263）。三维手势臂有自己的着色器（`src/arm3d/arm3d.wgsl`），还是原来的写法。这是在 Metal 上量的；别的后端上乘加怎么舍入由驱动决定，没有对照过。
- **有几步的位置存成 f32，TS 到最后才转成 f32。** 半身的头、头发和随头走的部分照 TS 用 f64 算、最后舍入一次；站姿的头、头发要多舍入几次，因为骨骼是用 f32 带着它们动的；眼、嘴和挂着的物件等也有几步落在 f32 上。站姿 11 个包的动作和 6 个包的转头、歪头、头身一起转（第 7 版的包，0.5.1 的代码），各图层顶点静止时最多差 0.0003 px，动起来最多差 0.0021 px（一个半身包头身一起转时的后发，为什么最大的在这里没有查）。
- **打光会放大上面这些差。** 调色和主光本身算得一样：拿 TS 没打光的一帧给这里打光，试过的四种光轮廓以内一个像素都不差。光照图集的明暗分界把很小的位置差变成一片颜色差，单点能到 57/255（这一条的数都是 0.5.0 时量的）；TS 版把转头和歪头的驱动值挪 0.00003 再画，同一帧对自己差 163–360 个像素，最大也是 57–59，这里对它差 49 个。开灯、换灯的途中不比停住后差得更多。
- **挂在身上的单个物件**（比如袖子外的挂饰）位置也用 f32 算，测试里最多差 0.0009 px（`src/tests/tests_frame.rs` 的 `accessories_off_keyed_hosts_…`）；推算物件越大差得越多，大件没有量过。
- **设驱动值的口收 f32**（见上面的差别），驱动测试里最多差 4e-8。
- **三维手势臂的轮廓抗锯齿。** 手和手臂的轮廓形状在这里按每像素 4×4 个点取样填充（`src/arm3d/prepare.rs` 的 `fill`），和 Chromium 画布的填充结果不同（Skia 用的是哪种算法没有对着源码核过，uncertain）。查过的一帧里，手臂图边缘的透明度差到 20/255；袖子贴图按半透明为界取色，界线两边的像素会跟着变。0.5.0 时让 TS 版也用这里的取样，14 帧的轮廓以内从 605 降到 240，换包后抬着手的 8 帧从 1148 降到 399（现在 14 帧是 589，没有重做这个试验）。单点最多差到 40/255，在换包后抬着手的一帧里；单点差最大的 7 帧（换包后抬着手 6 帧、托腮 1 帧）用 0.5.0 重画过，最大值都和现在相同。「三维手势臂的另 6 帧」轮廓以内比 0.5.0 多 1 个（301 → 302），是 TS 版换了读图集的办法之后多的，没有查。剩下的 Swift 版也有，多在抬手途中的几帧，在袖口和袖里布的边上，没有查清（uncertain）。
- **一个站姿包的衣服描线。** 衣服的描线按颜色找，颜色差一级，裙子和上衣的网格就跟着变，最多 0.04 px；11 个站姿包里只有一个这样，这里叫它描线包。0.5.1 之前 TS 版在 Chromium 里用显卡上的画布读图集，读回来的颜色会差一级；0.5.1 起改用 CPU 上的画布，读回来的颜色和这里的算法一致。只换读图集的办法，这个包站姿 7 帧的轮廓以内从 80 降到 12，不再单独列。
- **思考贴纸的颜色差一点点。** 颜色取睫毛图层的平均色。TS 版用画布读回来的颜色算，读回时每个像素舍入成整级；这里从预乘过的颜色除回来，不舍入。每个通道差不到 0.03/255（照代码的算式从 PNG 推出来的，没有在运行时取出来对，uncertain），贴纸上很淡的像素舍入时会差一级。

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
// 渲染器由宿主按新包重建：灯光用 next_renderer.take_light(&renderer) 接着旧的往下渐变（网页版同样），
// 淡出（set_bust_fade）和 glow 照旧设上，光照图集按新包重做（网页版同样）
```

存帧和重放（[docs/format.md](../docs/format.md) §9，三端互通）：`player.get_pose()` 把最后一帧存成 `FigurePose`，`to_json` / `FigurePose::from_json` 写出读回（第 1 版也读），`FigurePose::blend(&a, &b, share)` 取两帧之间。`player.pose_frame(&pose)` 给出画它的那一帧，交给渲染器，不动她本人，下一次 `tick` 接着往下走；不是这个包的姿势返回 `None`。`FigureCore` 有同名的两个方法。重放时触摸判定仍按她自己的最后一帧算，宿主自己停掉。

```rust
let saved = player.get_pose().unwrap().to_json();
if let Some(shown) = player.pose_frame(&FigurePose::from_json(&saved)?) {
    renderer.draw(&device, &queue, &view, size, &shown.pose, &shown.positions);
}
```

她的手臂和触摸：`player.stage().arm_gestures()` 是两侧（`[L, R]`）画了哪些手势，`raised()` 是此刻举着的；有三维模型的手臂可以放到任意处：`player.aim_arm(Side::Left, Some(ArmAim { out: 0.4, up: 0.2, forward: 0.3, ..Default::default() }))`，从肩膀量、以臂长为单位，给 `None` 就放回去听驱动的；`stage().arm_gesture_aim(side, "wave")` 给出照某个手势摆好的位置，当作起点。举手时身体跟着动；不画三维手臂就 `player.answer_modelled_arms(false)`。`player.hit_at(point)` 说画布上一点碰到她的哪个部位、`Playback::layers` 里的哪个图层、包的图集上的哪里，`region_at` 只说部位。抬着的三维手臂按骨头和粗细判断，碰到时给它的手势图层，不给图集上的位置（`triangle`、`uv` 都是 0）。

自己写驱动的宿主实现 `Driving`，用 `FigurePlayer::with_driving(rig, driving)`；或者直接用 `Stage`，逐子步给出 `StageFrame`（`StageFrame::new(t, elapsed, &driver)` 只给驱动值时其余取中性值）：一帧分几个子步时，前几步用 `Stage::substep`，只走弹簧；要画的最后一步用 `Stage::step`，手势臂、耳饰、件的摆动、嘴型交接和两腿的前后照 TS 每帧只在这里走一次。两步之间不要读 `positions()`，也不要查触摸。

打光（见 [docs/light.md](../docs/light.md)）：`renderer.set_light(&light_json, immediate)` 设定，随舞台每帧 `renderer.advance_light(elapsed)` 渐变；现成的八套光 `light::preset("backlight")`（名字在 `light::PRESETS`，数值就是 TS 的 `FIGURE_LIGHT_PRESETS`）；包的光照图集用 `light::atlas_of(&manifest, &atlas_png)` 生成后交给 `renderer.set_light_atlas`（宽度与图集不同或比图集高时不收，原有的光照图集也一并放掉；Swift 的 `setLightAtlas` 此时抛错）。关灯时什么都不分配、不绘制。

`FigurePlayer::tick` 照 TS 的时钟走：至少 1 ms，最多追 0.25 秒，等分成不超过 50 ms 的子步。直接用 `Stage` 时由调用方照此追帧。各模块为了让 App 在舞台之上搭完整驱动而公开（`#[doc(hidden)]`），1.0 之前不作跨版本承诺；用上面重导出的名字。

## 开发

```sh
cargo clippy --all-targets -- -D warnings
cargo test --release
```

- 代码是手排的，**不要跑 `cargo fmt`**。
- GPU 测试在没有适配器的机器上打印 `no GPU here; skipped` 后通过；CI 装 Mesa 的软件 Vulkan（lavapipe）让它们真正跑。
- `fixtures/driving-oracle.json` 由 `scripts/driving-oracle.ts` 在本仓库的 TS 基础驱动上逐子步录出（`pnpm exec tsx rust/scripts/driving-oracle.ts > rust/fixtures/driving-oracle.json`），`src/tests/tests_driving.rs` 与 Swift 的 `DrivingTests.swift` 拿它逐值对照。
- `fixtures/pose-oracle.json`、`fixtures/host-oracle.json` 由 `scripts/pose-oracle.ts`、`scripts/host-oracle.ts` 在本仓库的 TS 播放器上录出（跑法见脚本头部），`src/tests/tests_pose.rs`、`src/tests/tests_host.rs` 与 Swift 的 `PoseTests.swift`、`HostTests.swift` 拿它们对照；`fixtures/mouth-oracle.json` 由 `scripts/mouth-oracle.ts` 录出，`src/tests/tests_mouth.rs` 与 `MouthOracleTests.swift` 拿它对照。
- `fixtures/figure-oracle.json` 由 `scripts/figure-oracle.ts` 在本仓库的 TS 运行时上算出，与 TS 版逐值一致；`fixtures/arm3d-oracle.json` 由 `scripts/arm3d-oracle.ts` 在本仓库的 TS 运行时上算出（跑法见脚本头部）。

## 许可

MIT，见仓库根目录的 [LICENSE](../LICENSE) 与 [NOTICE](../NOTICE)。
