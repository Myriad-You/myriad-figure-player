<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/Myriad-You/myriad-figure-player/main/docs/brand/charamove-player-flat-on-dark.svg">
    <img src="https://raw.githubusercontent.com/Myriad-You/myriad-figure-player/main/docs/brand/charamove-player-flat.svg" alt="Charamove Player" width="480">
  </picture>
</p>

Charamove Player 是 2.5D 形象的播放器。网页版是 npm 包 [`@myriad-you/figure-player`](https://www.npmjs.com/package/@myriad-you/figure-player)：在一块画布上用 WebGL2 绘制一套 rig 包，由外部驱动逐帧写入参数，舞台按参数完成变形、物理结算与绘制。Rust、Swift 版和 Godot 插件也在本仓库。

> **预发布状态**：1.0 之前各入口导出的名字与数据形状随时可能调整，不作跨版本兼容承诺。

## 边界：是什么、不是什么

| 维度 | 说明 |
| --- | --- |
| **本层负责** | 舞台 `Anime25DStage`（服装上 GPU、网格变形、头壳转头与关键形、头发/胸/衣物/饰物物理、表情形状、WebGL2 绘制、触摸命中、姿势取出与重画）、驱动接口 `Anime25DDriving`、基础驱动 `Anime25DBasicDriving`（待机摆动、眨眼、参数平滑与可选指针跟随），以及整合两者的封装 `FigurePlayer`。 |
| **本层不含** | 表演编排系统（行为排程、说话与唱歌时的身体律动、表演指令调度、贴纸脸动态）以及从分层立绘制作 rig 包的工具。舞台不会自主行动，每帧呈现由驱动决定；基础驱动仅提供“活着”的基础动态，业务动作需由调用方写参数或自实现驱动。 |

## 安装与运行环境

```sh
pnpm add @myriad-you/figure-player
```

也可以按提交从 Git 安装：

```sh
pnpm add github:Myriad-You/myriad-figure-player#<提交>
```

- **来源产物差异**：从 npm 安装得到的是 `dist/` 下已编译的 ESM、`.d.ts` 与 source map；从 Git 安装得到的是 `src/` 下的 TypeScript 源码，需由宿主的打包工具（如 Vite）编译。两种方式入口名与导出一致。
- **运行环境**：运行于浏览器端，要求支持 **WebGL2**；无任何运行时依赖，也无需额外拷贝静态资源文件。`package.json` 未限定 `engines`，Node 版本要求取决于宿主使用的打包工具。
- **单实例约束**：一个应用中**只能存在一份**本包模块。切勿混用 npm 与 Git 两个来源（例如应用从 npm 安装，而它依赖的另一个包从 Git 安装），否则两套模块里的同名类互不兼容（`Anime25DClosedEyePresentation`、`Anime25DIrisRebound` 传给另一份 `Anime25DStage` 时 `instanceof` 与内部检查都会错位），着色器与缓存也会重复打包导致体积翻倍。更换安装来源时须让所有依赖包同步切换，并核对锁文件中只解析出一个 `@myriad-you/figure-player`。

### 图集加载、Worker 与 CSP 注意事项

载入与换装时，图集像素默认在内联的 Blob URL Worker 中读取，无需宿主配置打包工具查找 Worker 文件，但需留意以下规则：

1. **不可变 URL 与 CDN 格式一致**：Worker 会按传入的图集 URL 再次请求（优先命中缓存），因此图集 URL 应当内容寻址或保持不可变。不要让 CDN 根据 `Accept` 请求头对同一 URL 返回不同格式（`<img>` 与 `fetch` 的 `Accept` 不同）：若仅尺寸不同会退回主线程读取；若尺寸相同但格式不同（如有损 WebP 与 PNG）则无法检出，读出的像素会与 `<img>` 存在细微差异。
2. **CSP 策略**：页面 Content Security Policy 需在 `worker-src` 中允许 `blob:`，并在 `connect-src` 中允许图集所在源。若被策略拦截，包不会抛错而是静默退回主线程读取（浏览器控制台仍会记一条 CSP 违规，每个页面仅试一次）；若浏览器不支持 Worker / `OffscreenCanvas` / `createImageBitmap`，同样退回主线程。
3. **跨引擎解码差异**：在 Chromium 上图集会预解码（`<img>` 先调 `decode()`，纹理从再请求字节解码出的位图上传，解码不占主线程）；WebKit 与 Firefox 则照旧直接从 `<img>` 上传并在绘制时解码（实测在这些引擎上从位图上传或预解码 `<img>` 会产生不同的纹理字节）。
4. **分片让出主线程与竞争中断**：加载其余步骤均切成短段在帧间让出主线程，换装期间旧形象继续绘制；仅半身形象 3D 手臂会在换装最后一步统一上传 GPU（同样分片不卡死页面，但该短暂窗口内画布停在上一帧）。`replaceLivePackage` / `loadAtlas` 在新装就绪后 resolve；若被后续调用或 `dispose()` 顶替，则不论处于哪一步都会以 `name === 'AbortError'` reject。
5. **3D 手臂按需加载**：建模手势臂的代码不在主入口里，单独打成分块 `dist/chunks/arm3dRuntime.js`。页面第一次载入带建模手势臂的包时，才在准备阶段（旧形象照常绘制）用动态 `import()` 取这一块，之后的包不再等待；不带建模手势臂的包从不请求它。Vite、webpack 会照常把它拆成单独的文件，不需要额外配置。esbuild 要用 ESM 输出并打开 `splitting`（`format: 'esm', splitting: true`）才会拆出来；不开时它被并进主文件，照样能用，只是主文件不变小。CSP 的 `script-src` 要允许它所在的源。分块取不到时，这个包的手势臂退回扁平画法并在控制台警告（`[figure] gesture arm drawn flat: its 3D code could not be fetched`），载入不会失败；下一个包会再试着取（Chromium、Firefox、WebKit 实测都会重新请求失败过的分块）。

## 快速开始

### 最小页面示例

读取播放包（`playback.json`）与图集（`atlas.png`），完成绘制并驱动形象运转：

```ts
import { FigurePlayer, isAnime25DPlayback } from '@myriad-you/figure-player'

async function main(): Promise<void> {
  const canvas = document.createElement('canvas')
  canvas.style.cssText = 'display: block; width: 384px; height: 512px'
  document.body.append(canvas)

  const playback = await (await fetch('/figure/playback.json')).json()
  if (!isAnime25DPlayback(playback))
    throw new Error('Not a package this player reads.')

  const player = new FigurePlayer(canvas, playback)
  player.resize(canvas.clientWidth, canvas.clientHeight, window.devicePixelRatio)
  await player.loadAtlas('/figure/atlas.png')

  let last = performance.now()
  requestAnimationFrame(function frame(now) {
    player.tick((now - last) / 1000)
    last = now
    requestAnimationFrame(frame)
  })
}

main()
```

### `FigurePlayer` 用法与驱动开关

```ts
import { FigurePlayer } from '@myriad-you/figure-player'

const player = new FigurePlayer(canvas, playback, rigManifest)
player.resize(canvas.clientWidth, canvas.clientHeight, window.devicePixelRatio)
await player.loadAtlas(atlasUrl)

// 帧循环归页面：每帧将距上一帧的秒数传给 tick() 推进并绘制
let last = performance.now()
function frame(now: number): void {
  player.tick((now - last) / 1000)
  last = now
  requestAnimationFrame(frame)
}
requestAnimationFrame(frame)

// 目标参数经范围截断后平滑过渡；呼吸、摆动与眨眼由开关控制
player.set({ lipCurve: 0.4, headYaw: 0.2 })
```

- **生命周期**：在图集载入和 `resize()` 完成前不绘制；画布 CSS 尺寸或 `devicePixelRatio` 变化后需重新调用 `resize()`；不可见时请停止帧循环；销毁时调用 `dispose()`。
- **确定性眨眼**：构造函数第 4 个参数可传入自定义随机源（默认 `Math.random`），传入固定种子即可复现眨眼序列。
- **姿势快照与混合**：`getPose()` 取出最近一次绘制的帧数据，`renderPose(pose)` 可原样重画；`poseToJSON` / `poseFromJSON` 用于序列化，邻近帧插值可用 `blendPoses(a, b, share)`。

驱动开关可通过 `player.set({ ... })` 修改（均为布尔值）：

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `breathing` | `true` | 舞台呼吸（3.4 秒周期，头、身体轻微起伏与胸口鼓起）；关闭后缓至半口气停稳 |
| `torsoBreath` | `true` | 呼吸时同步带动上身抬落（`talking` 或 `singing` 为 `true` 时也会联动） |
| `hairWind` | `true` | 头发微风（依赖 `physics: true` 才会生效） |
| `physics` | `true` | 头发、胸、衣物与饰物物理；关闭后按当前姿势静止悬挂 |
| `idleSway` | `true` | 基础驱动的待机摆动（头缓慢转/点/歪、身体侧倾，站姿还会左右换重心） |
| `autoBlink` | `true` | 基础驱动的自动眨眼 |
| `followPointer` | `false` | 头与眼睛跟随指针（需配合 `setPointer(x, y, inside)`，坐标范围 `[-1, 1]`、向右向下） |

> 将上述前 6 项默认开启的开关及 `followPointer` 全部关闭并等待物理停稳后，形象将完全静止，连续帧逐像素一致。另有 `talking`、`singing`、`thinking` 三个状态位供上层表演系统记录：舞台仅在 `talking` 或 `singing` 开启时让呼吸带动上身，`thinking` 舞台不读取。

### 光照与氛围（`setLight`）

默认不打光。`setLight` 打开后，在画好的人物上叠一层光：人物本身的明暗（朝光一侧提亮、背光一侧压暗并偏阴影色，靠近轮廓处更圆润）、朝光一侧外轮廓的边缘光、轮廓外的泛光、整体调色，以及人物身后的散景和浮尘。每一项都按需开启。预设有 `backlight`、`warm`、`cool`、`atmosphere`（打轮廓；`warm`、`cool` 另有整体调色，`atmosphere` 另有身后光斑）和 `lit`、`dramatic`、`sunset`、`stage`（连人物本身一起打光）：

```ts
import { FIGURE_LIGHT_PRESETS } from '@myriad-you/figure-player'

player.setLight(FIGURE_LIGHT_PRESETS.backlight) // 随 tick 约 1 秒渐变过去；传 { immediate: true } 则下一帧直接生效
player.setLight({ angle: 135, rim: { strength: 0.35 }, atmosphere: { bokeh: 0.5, dust: 0.5 } })
player.setLight(null) // 渐变到关闭
```

- **对原画的影响**：主光（`key`）会改人物本身的明暗和颜色，按比例提亮或压暗，黑色线稿保持原样，亮部柔和过渡不会变成死白；边缘光只到外轮廓往里一圈（参数默认是画布高的 0.4%，预设是 0.8%），泛光和氛围只出现在人物没有覆盖的地方，氛围还会和轮廓保持距离。不开主光时，人物不透明的内部只有调色会改动。半透明部分如果背后是空画布，会按轮廓处理。
- **逐像素明暗与投影（光照图集）**：包如果带一张光照图集（`player.loadLightAtlas(url)` 或 `setLightAtlas(图片)`；可用导出的 `makeFigureLightAtlas` 从图集生成），主光会按每个像素的表面朝向算明暗，部件之间有随光源移动的投影（`cast`），头发在皮肤上的影子单独算（`cast.hair`，淡而细）。没有图集时退回按轮廓估计。`player.light()` 读取当前正在画的光照，实时调光每次调用 `setLight(light, { immediate: true })` 即可。
- **零变化保证**：没有请求光照、或者光照已渐变到全关时，不编译、不分配、不发送任何东西，画面与不打光时逐字节相同。
- **开销**：Apple M4 上画布 1073×1430 时，每帧 CPU 约 0.03 ms（带氛围约 0.09 ms），GPU 约多 1 ms（加主光约 2 ms，带氛围约 2.3 ms）。
- **三端一致**：参数、渐变、氛围布局和逐像素公式写在 [`docs/light.md`](docs/light.md)，各端按 `src/fixtures/lightConformance.json` 里的用例自查。什么时候用哪个预设由调度方决定。

### 胸像下沿淡出（`setBustFade`）

半身像默认在画布下沿直接截断。`player.setBustFade(true)` 后改为在下沿最后 12% 的高度里平滑淡出（smoothstep）。淡出作用在画完的整个人物上，光照也包括在内，所以叠在一起的图层会一起淡出。全身像（包里有 `groundY`）不受影响。宿主如果已经在自己的视图里给人物做了淡出，就不要打开，否则会淡两次。Rust 端是 `Renderer::set_bust_fade`，Swift 端是 `RigSceneRenderer.bustFade`。

### 录成首尾相接的循环（`setLoop`）

举着的手会自己轻轻晃，挥手会来回摆，头发和衣服里有微风（`hairWind`）。这些动作各走各的节奏，录成循环时首尾对不上。`player.setLoop(秒数)` 让它们各自取离原来最近、又能在这段时间里走完整数圈的节奏，录满这么长就能接回开头；`setLoop(null)`（默认）时一切照旧。

- 呼吸固定 3.4 秒一次，所以秒数要取 3.4 的整数倍，并且秒数乘帧率要是整数。每秒 30 或 60 帧时 3.4 秒就行，24 帧时要录 17 秒。循环越短，慢的晃动被带快得越多。
- 先调用，等手举稳、头发静下来再开始录：节奏一换，手和风会跳到新位置。
- 只管上面这几样。待机轻晃（`idleSway`）、自动眨眼、哭脸、思考时的转圈贴纸和光照氛围仍按自己的节奏走，录循环时请关掉或由宿主自己对齐。

Rust 端是 `FigurePlayer::set_loop`（或 `FigureCore::set_loop`），Swift 端是 `RigFigurePlayer.setLoop`。

### 自定义驱动（`Anime25DStage`）

若需自行控制每帧参数写入，可直接构造舞台并传入实现 `Anime25DDriving` 的驱动对象：

```ts
import { Anime25DClosedEyePresentation, Anime25DIrisRebound, Anime25DStage, IDENTITY_DRIVER } from '@myriad-you/figure-player'

const shared = {
  current: { ...IDENTITY_DRIVER },
  closedEyes: new Anime25DClosedEyePresentation(),
  irisRebound: new Anime25DIrisRebound(),
}
const stage = new Anime25DStage(canvas, playback, rigManifest, driving, shared)
await stage.loadAtlas(atlasUrl)
stage.tick(1 / 60) // 每个子步调用 driving.step()，由驱动写入 shared.current
```

也可以将 `Anime25DBasicDriving` 直接交给 `Anime25DStage`（`new Anime25DStage(canvas, playback, rigManifest, driving, driving.shared)`），在其 `target` 之上叠加自定义控制。

### 按声音动嘴（`@myriad-you/figure-player/voice`）

可选入口：从音频算出口型的驱动参数（`jaw`、`mouthWide`、`mouthRound`、`mouthNarrow`、`mouthSeal`，外加 `talking: false`），用于手上只有声音、没有文字的场合（麦克风、通话、音频文件）。它**只产出参数**：播放器不会自己听音频，这个入口也不接管播放器，宿主每帧把结果交给 `player.set()`，交之前可以自己改。入口里不含播放核心，只引用核心的类型。

```ts
import { FigurePlayer } from '@myriad-you/figure-player'
import { createVoiceMouth } from '@myriad-you/figure-player/voice'

const player = new FigurePlayer(canvas, playback)
// 也可以传麦克风的 MediaStream，或音频图里已有的 AudioNode
const mouth = createVoiceMouth(document.querySelector('audio')!)

let last = performance.now()
requestAnimationFrame(function frame(now) {
  player.set(mouth.read())
  player.tick((now - last) / 1000)
  last = now
  requestAnimationFrame(frame)
})

// 不再需要时：mouth.dispose()
```

- **怎么判断**：
  - 开合看音量：RMS 低于门限算静音，其余按近期峰值自动增益，录音电平高低都张得差不多；一次喷麦之后，小声说话仍能开门。
  - 口型看频谱包络的前两个共振峰，和五个参照元音比远近：a 给 `open`，i、e 给 `wide`（i 开得小些），o、u 给 `round`（u 开得小些）。两种口型差不多可能时给 `open`：宁可普通张嘴，也不很肯定地摆错嘴型。
  - m、n 这类鼻音（能量几乎全在低频）给 `closed`；s、气声、噪声这类嘶声给 `narrow`，采样率低于约 9 kHz 时读不出嘶声。
  - 口型切换有滞回，换过之后至少保持 65 ms；张嘴快、合嘴慢，静下来时保持原口型合上，合拢后才回到 `rest`。
- **说话人适应**：
  - 各人的共振峰高低差得很多（声道短的整体偏高，长的偏低），所以边听边记下这个人的共振峰分布，按他自己的分布去比；嗓音慢慢变了也会在几秒的有声时间里跟上。冷启动时按参照值直接比，听到约一秒、几个不同的元音之后才改用这个人的分布。同一个音拖长（唱歌、长音）超过约半秒就不再计入，免得把分布拉偏。
  - 换了一个人（比如孩子之后换低沉的男声）会自动察觉：在合成嗓音上，换人之后约 0.5–2 秒的语音就全部判对（冷启动是 0–0.3 秒）。察觉的过程中，会另学一份新分布；它学得越稳，旧分布就越不被信任，到接近冷启动的程度，最长约 1.5 秒，之后要么换成新分布，要么丢掉新分布、回到旧的。已学的分布不会被清掉。
  - 宿主如果事先知道要换人（换了来电、换了角色），调 `mouth.forgetSpeaker()`：只清掉说话人分布、保留增益，效果和冷启动一样。
- **与站点一致**：口型换成驱动参数（`articulationDriverPatch`）与 Myriad 站点按文字算口型时用的换算相同：`jaw` = 该口型的开度 × `amount` × `openness`，开度 `open` 0.78、`round` 0.64、`wide` 0.54、`narrow` 0.34，`closed` 与 `rest` 为 0；对应口型的那一项等于 `amount`，其余为 0；`talking` 为 `false`（开着时舞台会让呼吸带动上身，要这样就在 `read()` 的结果上自己改）。
- **音源的接法**：
  - `HTMLMediaElement`：元素的声音一旦交给音频上下文，元素本身就不再出声，所以默认把它接回 `destination` 播出（`monitor: false` 则不播）。这条连线在 `dispose()` 之后仍然保留：浏览器不会把声音还给元素，同一个元素也只能交出一次（同一上下文里再建一次会沿用第一次的节点）。所以元素一旦被播出过，之后再给它建 mouth 时传 `monitor: false` 会直接抛错，而不是悄悄照样出声；反过来，先不播、后来再要播出是可以的。跨域音频要设 `crossOrigin` 并由服务器给出 CORS 头，否则读到的是静音。
  - `MediaStream`：只听不放（播出来麦克风会回声），`monitor: true` 才播出；`dispose()` 不停止轨道，轨道归宿主。
  - `AudioNode`：须在一个正在用的 `AudioContext` 里（不收 `OfflineAudioContext`），在那里旁听，原有的连线不动；`monitor: true` 经它自己的一个增益节点播出，`dispose()` 只断这一条，不碰宿主接到 `destination` 的线。
  - 不传 `context` 时自建一个 `AudioContext`，并在 `dispose()` 时关掉（接过媒体元素的除外）。浏览器的自动播放策略会让不在用户手势里建的上下文处于暂停：这时 `read()` 每隔约半秒重试一次 `resume()`，媒体元素开始播放（`play` 事件）时也会立刻重试；仍然暂停时元素不出声、`read()` 给闭嘴。最稳妥的是在点击等手势里调一次 `mouth.resume()`（`dispose()` 之后再调什么也不做，直接成功）。传入的 `context` 归宿主管，这里不会替宿主恢复。
- **选项**：`gate`（静音门限，RMS，默认 0.004 约 −48 dBFS；环境吵的麦克风要调高。长时间静音后自动增益的峰值会降到下限 0.01，这时比门限略高一点的房间噪声也会让嘴张开一半左右，所以门限最好设在实际底噪 RMS 的 1.5–2 倍以上，或者改用固定 `gain`）、`gain`（默认 `'auto'`；给数字则 `energy = min(1, rms × gain)`，2.4 即站点按音量算的那一档）、`holdSeconds`（默认 0.065）、`attackSeconds` / `releaseSeconds`（张、合的时间常数，默认 0.02 / 0.05）。
- **不用 Web Audio**：
  - 底下是纯函数 `analyzeVoiceFrame({ samples, sampleRate, seconds }, state, options)`：一帧 PCM 进，`SpeechArticulation` 和留给下一帧的状态出，可以在 Worker、Node 或别的音频来源上用，再用 `articulationDriverPatch` 换成参数。只用这一部分时不需要 DOM 的类型库（从 npm 安装时，`lib` 里没有 `dom` 也能编译；那时 `createVoiceMouth` 的音源和上下文类型是 `never`）。
  - `samples` 要是滚动窗口，每帧含最近 32–50 ms 的音频（不到约 16 ms 时只读音量、当普通张嘴）。帧与帧重叠时（比如每个动画帧读一次分析器）一定要传 `seconds`（距上一帧的秒数），不传就按帧长算，各个时间常数会快好几倍。
  - 状态是普通数据，丢掉就从静音重新开始，说话人的分布也一起忘掉；只想忘掉说话人时用 `forgetSpeaker(state)`。交回的状态有坏值（`NaN`、`Infinity`、超出范围、缺项）时，坏的部分按初始值重来，说话人分布只要坏一项就整份重来；超过 ±1 的采样按 ±1 截断。
- **局限**：
  - 阈值是用合成的元音、鼻音、噪声，加上一批系统合成语音念的日语、中文长元音定的，还没有用真人录音验证。它判断的是嘴大致的形状，不是音素；夹着辅音的单词（比如英语）口型准确率明显更低。
  - 说话人适应起作用之前（开头约一秒、换人后的头一两秒），共振峰特别高或特别低的嗓音可能整体偏向一边。
  - 情绪或音量大起大落（音高、开口一起变）也可能被当成换了人：最长约 1.5 秒里口型几乎按冷启动读，之后可能换成新学的分布；这期间开口变大的 o 可能读成 `open`。
  - 抖动较大的长音（尤其 i、a）有时认不出是同一个音拖长，这一段会被计入分布。
  - 鼻音判断最弱：系统语音的 m 和 u 频谱几乎一样，这时 m 会读成 `round`；噪声稍大时鼻音就读不出来。

## 原生实现

同一个播放器的原生实现也在本仓库，与 TS 版共用 `contracts/` 与 [docs/format.md](docs/format.md)，行为跟随 TS 版：

| 目录 | 语言与图形接口 | 说明 |
| --- | --- | --- |
| [`rust/`](https://github.com/Myriad-You/myriad-figure-player/blob/main/rust/README.md) | Rust，wgpu（Vulkan / GLES / Metal） | crate `myriad-figure-player`：读包、舞台 `Stage`（变形、物理、透明度）、驱动接口 `Driving` 与基础驱动 `BasicDriving`、把两者装在一起的 `FigurePlayer`、触摸命中、渲染器。也可以不用驱动，逐子步把驱动值交给 `Stage`。 |
| [`swift/`](https://github.com/Myriad-You/myriad-figure-player/blob/main/swift/README.md)（清单在仓库根的 `Package.swift`） | Swift，Metal（macOS 26 / iOS 26） | Swift 包 `MyriadFigurePlayer`：读包与校验、舞台 `RigSceneMotion`（变形、物理、材质）、驱动接口 `RigDriving` 与基础驱动 `RigBasicDriving`、把两者装在一起的 `RigFigurePlayer`（也可以不用它，每帧自己给 `RigPhysicalMotion.Input` 与 `RigVisibleMotion.Input`）、画出来的与三维的手势手臂、触摸命中、渲染器 `RigSceneRenderer`。`FigureJSONValue` 是单独的 product，App 可从最底层起共用这一种 JSON 值。 |

三端对照：`pnpm parity run <包目录> <输出目录> scripts/parity-cases.json` 让本播放器（无头 Chromium）、Rust（`rust/examples/render.rs`，先 `cargo build --release --example render`）和 Swift（`swift test --filter rendersAPackageForComparison`）对同一个包、同一组驱动、同一时刻各画一帧，两两按预乘逐通道比，报 max/mean（1/255 单位）、超过 1/255 的像素数、落在轮廓带、半透明处还是内部、内部差异的成团位置，并写出差异热图；`pnpm parity diff <a.png> <b.png>` 比任意两帧。三端都由同一个基础驱动缓动到驱动值：本播放器和 Rust 都经 `FigurePlayer`，Swift 经 `RigFigurePlayer`；基础驱动的驱动值逐子步与 TS 对照（`rust/fixtures/driving-oracle.json`），所以姿态帧的差异来自舞台和绘制，而不是驱动过程。三端都把每一帧画出来，比的是最后一帧，或用例列出的几个时刻。分组的用例在 `scripts/parity-cases-*.json`：手势（`gestures`）、站姿的躯干动作（`standing`）、头身与手臂（`head`）、眼眉嘴与贴纸（`face`）、打光（`light`），合起来用到 `docs/driver.json` 的每个数值；另有途中的变化（`moving`：跟随指针、唱歌、思考贴纸、灯光渐变、待机、连着几次眨眼）、设备像素比（`pixels`）和换包（`swap`，用 `--next <包目录>` 给要换上的包）。后六组画站姿包时加 `--size 1150x1533`。`pnpm variants run <输出目录>` 把仓库里的测试小人穿戴、站立后逐项改动（胸部关掉、缺一层、少一个字段……，见 `scripts/variants.ts`），每种都三端各画几帧比一遍。

原生实现同样只是渲染层：表演、说话、触摸反应与行为排程留在各 App 里。Swift 包用 `.package(url: "https://github.com/Myriad-You/myriad-figure-player.git", …)` 依赖，Rust crate 用 git 依赖；两者在 1.0 之前都不作跨版本承诺。

## 改包程序

[`edit/`](https://github.com/Myriad-You/myriad-figure-player/tree/main/edit)：Rust crate `myriad-figure-edit`，把「编辑记录」（删掉一件、换色、调前后、改动法、从图片加一件、把画错层的像素划给另一件、挪关节点、换掉一层的图、标出手臂图里哪些像素是衣服的、挪手势停住的位置、给件摆动用的骨头、改头发一缕缕垂在哪、挪抬起或垂下的手臂的肩肘腕、挪头身脸转动依据的定位点、把头上一块在转满时的样子挪位和放缩、改件名）应用到一个形象包上，得出新包。加件、划归属、换图和标袖子用到的图片不放进记录，按内容哈希（PNG 字节的 SHA-256）引用，应用时由宿主一并交给它。各端保存编辑都调这一份，同一张记录在哪里做出来的包都一样；记录的格式与每一步的规则见 [docs/edit-record.md](docs/edit-record.md)，`edit/fixtures/cases.json` 钉住它写出的字节。它只改播放内容和图集像素，不挪图集里已有各层的像素（图集放不下新图时向下加高，各层的比例坐标随之改写）；包的命名（id）由宿主算。

## 游戏引擎导出

[`export/`](https://github.com/Myriad-You/myriad-figure-player/tree/main/export)：Rust crate `myriad-figure-export`，把一个形象包写成给游戏引擎用的导出包（文件夹或 zip）：原样的包、驱动参数清单（`docs/driver.json`）、可选的序列帧、播放器的许可。各端导出都调这一份；目录结构、`bundle.json` 字段、序列帧索引和各引擎的接法见 [docs/engine-export.md](docs/engine-export.md)。命令行：`cargo run --release --manifest-path export/Cargo.toml -- [--zip] [--frames <目录>] [--name <名字>] [--package-id <id>] <包目录> <输出>`。序列帧由本播放器画出、从画布读回（`recordFigureFrames`，在 `@myriad-you/figure-player/workbench`）：待机呼吸、眨眼、五个口型、几种表情和八个方向的转头；命令行 `pnpm record-frames <包目录> <输出目录> [--software] [--check]` 用无头 Chromium 录（见 docs/engine-export.md §4.1）。`src/fixtures/test-figure/` 是 `scripts/test-figure.ts` 用图形画出的测试形象，CI 用它，不含任何人的美术。引擎插件用的原生核心是 `rust/` 的 `FigureCore`：每帧按驱动参数和时间算出各层顶点、UV、不透明度、绘制顺序和裁剪关系，引擎自己画；它还画不了的部分列在 `docs/engine-support.json`，导出包的 `parameters.json` 里是 `engineCore`（见 docs/engine-export.md §8）。Godot 4 插件在 [`engines/godot/`](https://github.com/Myriad-You/myriad-figure-player/tree/main/engines/godot)：Rust 写的 GDExtension，一个 `MyriadFigure` 节点读包、把参数作为属性、用 Godot 自己的画布按序画出各层（虹膜由眼白遮罩裁剪），自带眨眼、呼吸和轻微晃动；`engines/godot/stage.sh` 构建并放进示例工程，CI 在 Linux 和 macOS 上构建并用 Godot 4.7.2 跑冒烟测试。

## 包入口一览

`package.json` 的 `exports` 公开以下入口（以及 `./package.json`），目录内其余文件均为内部实现：

| 入口 | 源码文件 | 稳定性 | 职责说明 |
| --- | --- | --- | --- |
| `@myriad-you/figure-player` | `src/index.ts` | 预发布 | 播放核心导出：`FigurePlayer`、`Anime25DStage`、驱动接口与基础驱动、`Anime25DPose` 序列化与混合（`poseToJSON` / `poseFromJSON` / `blendPoses`）、`FigureError`、`sameLiveFaceRuntime` 及直接相关类型。 |
| `@myriad-you/figure-player/contract` | `src/contract.ts` | 无稳定承诺 | 表演契约（`sanitizePerformanceDirective`、`meropePerformanceEventDetail`、`meropeStateEventDetail`、`moodBand`、`FACE_PRESETS`、`tierExtent`）与 rig 契约（`MeropeRigManifest`、版本上限、`CHARACTER_ASSET_PROFILES`、`isRigManifest`、`isLiveMeropeManifest`、`MeropeRigImportSource`、重画表情种类、`isDocumentTurnKeyforms` 等），以及驱动参数清单 `driverManifest()`（与 `docs/driver.json` 相同）。目录与校验逻辑统一在此维护。 |
| `@myriad-you/figure-player/workbench` | `src/workbench.ts` | 无稳定承诺 | 仅限制作/调试工作台使用：编辑预览（`Anime25DStage.previewEdits()` 藏起、换色、标出选中、先画出要加的件，`canvasPointAtClient()`/`clientPointOfCanvas()` 换算页面点与画布像素，`hangingPointOfWorn()`/`drawnPointOfWorn()` 换算戴在手臂上的件在垂手时和当前画面上的位置，`armBonesOnCanvas()`/`partChains()` 读出手臂骨头和部件骨头串在画布上的位置，`pickPackageLayer()` 点选回包里的层名，见 [docs/edit-record.md](docs/edit-record.md) §7）、舞台当前帧与 GPU 图层（`PoseCorrectionStageSource`，经 `Anime25DStage.poseStage()` 获取）、姿势修正拾取/投影/几何、`WORKBENCH_DRIVER`、运动包络探针与署名字段，以及给游戏引擎录序列帧的 `recordFigureFrames`、`FIGURE_FRAME_CLIPS`、`checkFrameClips`（docs/engine-export.md §4.1）。`Anime25DStage.previewPoseCorrections()` 亦仅面向工作台。 |
| `@myriad-you/figure-player/internals` | `src/internals.ts` | 无稳定承诺 | 供在舞台之上自建完整驱动的宿主使用的底层零件：包格式类型与图层名解析词表、驱动参数响应与合成步骤、变形与姿势辅助、以及基于图集像素的眼/嘴表情图形生成辅助。本身不含表演系统与 rig 制作工具，普通播放页无需引入。 |
| `@myriad-you/figure-player/voice` | `src/voice.ts` | 无稳定承诺 | 可选：从音频算口型驱动参数（`createVoiceMouth`、纯函数 `analyzeVoiceFrame`、与站点相同的换算 `articulationDriverPatch`），只产出参数，宿主自己 `player.set()`；不含播放核心。见上文「按声音动嘴」。 |

## 错误码

所有运行期与校验错误均以 `FigureError` 抛出，附带英文兜底消息与结构化参数，页面可按错误码映射本地化提示：

| 错误码 | 含义 |
| --- | --- |
| `anime25dWebglFailed` | 浏览器不支持或无法初始化 WebGL2 上下文 |
| `anime25dPlaybackFailed` | GPU 资源创建失败或图集加载/解码出错 |
| `anime25dPlaybackVersion` | 播放包 `version` 不被当前版本支持 |
| `anime25dPlaybackInvalid` | 第 7 版播放包缺少版本换算所需的形状字段 |
| `anime25dPlaybackUnconvertible` | 转换为另一格式版本会丢失字段（如第 7 版无法保存署名信息） |
| `anime25dPoseVersion` | 姿势 JSON 的版本号不被支持 |

## 包格式与契约

- **播放包格式**：详尽字段类型、单位、坐标约定与校验界限见 [docs/format.md](docs/format.md)。本包不包含生成或转换图集的工具。
- **格式版本**：由顶层 `version` 区分 **7**（当前写入版本；待所有读取方均支持新版本后再切换写出版本）、**8**（`kind: "myriad-figure"`，姿势修正轴直接使用驱动参数名）与 **9**（8 加上按件拆分：层的 `piece` 与包里的件表，见 format.md §5.14），其余版本一律拒绝。加载前应先用 `isAnime25DPlayback()` 校验（`FigurePlayer` 与 `Anime25DStage` 自身不做这项结构校验）；舞台内部经 `readAnime25DPlayback()` 统一读成版本 9 形状，`writeAnime25DPlayback()` 可按指定版本写回。TS、Rust 与 Swift 舞台都按 §5.14.5 播放件（同一角色的上衣/下装件当作一个面变形，`follow` 的宿主与自身关键形，已是件的层不再切出部件）。
- **姿势 JSON**：当前写出版本 **2**（驱动键使用本包参数名），读取时兼容版本 1。0.5.0 起多写两个可选字段（`browOverHair` 眉毛透出刘海的程度，`switching` 三维手臂换手势还剩多少），旧的姿势没有它们也照样读，旧版播放器读到会忽略。

## 开发、契约同步与发布

```sh
pnpm install
pnpm lint
pnpm typecheck
pnpm test
pnpm build   # 生成 dist/ 下五个入口的 ESM、.d.ts 与 source map
pnpm check-gl --software   # 真 WebGL2 上编译网页播放器的着色器、画每种光（需先 pnpm exec playwright install chromium）
```

- **真 GL 检查**：单元测试用的是不编译着色器的替身 WebGL，着色器编不过（比如用了 GLSL 保留字）只在真 GL 上暴露，而播放器遇到光照、胸像淡出、转圈贴纸的着色器链接失败时会照常画下去、只是不画那一步。`pnpm check-gl`（`scripts/check-gl.ts`）在浏览器的真 WebGL2 上画测试形象：不打光、每个光照预设和一个全开的光（带光照图集）、胸像淡出、转圈贴纸、图集三种取样变体并切回默认；再画一个带建模手臂的形象（`armFigure.test-support.ts`）把两侧手臂举起来。以下情况都算失败：任何着色器编译或程序链接失败；`getError` 不为零；预期的程序没有全部链接过（各取样变体、光照、胸像淡出、贴纸，以及手臂的 8 个程序）；某种光或贴纸没让画面有任何变化；某一帧什么都没画，或取样变体那几帧里人物不到完整时的一半；手臂退回平面画法；图集在页面上或读图线程里读出的像素和留在 CPU 上的画布不一样，读图线程没有读成，或图集里没有半透明像素。其中像素的差别只有带显卡的 Chromium 才看得出，软件渲染、Firefox、WebKit 的两种画布读出来一样；读法本身由单元测试守着。`--software` 用无头外壳里的 SwiftShader（CI 这样跑），不加时 Chromium 用完整浏览器的新无头模式、走本机 GPU（打印的渲染器名可核对）。`--engine firefox|webkit` 换引擎，`--headed` 开窗口画（Linux CI 上 Firefox 无头没有 WebGL，在 xvfb 里这样跑）。

- **源码目录**：三端用同一套文件夹名，TypeScript 在 `src/`、Rust 在 `rust/src/`、Swift 在 `swift/Sources/MyriadFigurePlayer/`（首字母大写）。新文件放进对应的夹子。Rust 的新模块还要在 `rust/src/lib.rs` 加一条带 `#[path]` 的声明（`arm3d/` 里的在 `arm3d/mod.rs` 声明，`stage` 的两个子模块在 `stage/stage.rs` 声明）。测试：TypeScript 的和被测文件放在一起，Rust 的在 `rust/src/tests/`、`rust/src/arm3d/tests.rs`，或写在模块文件里，Swift 的在 `swift/Tests/`；几端共用的用例在 `src/fixtures/` 和 `rust/fixtures/`。

  | 文件夹 | 内容 |
  | --- | --- |
  | `package` | 读包：版本、校验、数据类型、图层语义（TypeScript 的 `package/manifest` 是清单的契约与校验） |
  | `bind` | 载入时做一次的准备：读图集像素、把包编成能画的图层（TypeScript、Swift） |
  | `mesh` | 图层与衣服的网格 |
  | `head` | 转头、头壳、关键形、姿势修正 |
  | `face` | 眼、眉、嘴、表情图形、贴纸脸 |
  | `hair` | 头发 |
  | `clothes` | 衣服与饰物、拆件、部件摆动 |
  | `body` | 躯干、骨架、站姿、胸 |
  | `skin` | 动起来才露出来的皮肤与接缝 |
  | `arms` | 平面的手臂与手势 |
  | `arm3d` | 建模的手势臂 |
  | `motion` | 驱动、眨眼、待机晃动、惯性、动作幅度 |
  | `stage` | 每一帧怎么拼起来、换包 |
  | `pose` | 存帧：姿势数据、PNG 与序列帧 |
  | `light` | 灯光 |
  | `render` | 绘制、着色器、图集取样 |
  | `player` | 自己走动的播放器、帧时钟、触摸命中、逐帧数值 |
  | `edit` | 编辑与调姿势用（TypeScript、Swift） |
  | `performance`、`voice` | 表演词表、按声音动嘴（只有 TypeScript） |

- **打包与发版**：`package.json` 顶层 `exports` 指向 `src/` 以支持从 Git 直接消费源码；`publishConfig.exports` 会在打包发布时切换为 `dist/`，因此必须使用 `pnpm pack` / `pnpm publish`（`npm pack` 不会替换 `exports`）。`.github/workflows/release.yml` 在推送版本 tag（`v*.*.*`）时执行校验与 npm OIDC 可信发布（带 provenance）；若 `package.json` 含 `private: true`、版本仍为 `0.0.0`、tag 与版本不一致或提交不在 `main` 上，会在构建前中止。发布前还要求被标的提交推上 `main` 时那次 CI 已经跑完、最新一轮的每一项（含 rust、swift、swift-debug）都通过（`scripts/check-release-ci.sh`）；找不到那次 CI、还在跑或有一项没过都会中止并写明原因，CI 补绿（取消的任务用 `gh run rerun <id> --failed` 重跑）后重跑发布流水线即可。
- **第三方许可打包说明**：每个编译产物 JS 头部均保留 `/*! ... */` 第三方署名注释，[LICENSE](LICENSE) 末尾附有第三方 MIT 全文，[NOTICE](NOTICE) 列出源码归属。webpack（terser）压缩会提取至 `*.LICENSE.txt`；Vite 8 默认剥离许可注释，请开启 `build.license: true` 以生成包含本包及第三方完整许可的 `.vite/license.md`。
- **共享契约副本**：`contracts/merope_rig_contract.json`、`contracts/merope_performance_contract.json` 与 `contracts/figure_package_conformance.json` 是 [Myriad-You/myriad-core](https://github.com/Myriad-You/myriad-core) 对应契约与一致性文件的逐字节副本，**禁止直接手改**。副本来源提交记录在 `contracts/core-revision`，由 `src/performance/vocabulary.contract.test.ts` 与 CI 脚本 `scripts/check-contract-copies.sh` 逐字校验。
- **驱动参数清单**：`docs/driver.json` 列出每个驱动字段的静止值、范围和版本 1 的旧名，给其他语言的宿主（引擎插件、原生播放器）读。它由 `driverManifest()` 写出，`src/motion/driverManifest.test.ts` 校验两者一致（`DRIVER_MANIFEST_UPDATE=1 pnpm test` 重写），Rust 端 `rust/src/tests/tests.rs`、Swift 端 `swift/Tests/MyriadFigurePlayerTests/PlayerTests.swift` 双向校验各自旧名表：每个键的静止值和范围与它一致，它里的每个数值也都是各自的一个键。它是各端参数范围的唯一清单，游戏引擎导出包里的 `parameters.json` 就是它，末尾加上原生核心还不支持的部分（`engineCore`，来自 `docs/engine-support.json`）。JS 宿主可用 `@myriad-you/figure-player/driver.json` 取到它。

## 许可

采用 **MIT** 许可，详见 [LICENSE](LICENSE)。第三方衍生说明与完整署名见 [NOTICE](NOTICE)。

MIT 只管代码：Charamove Player 这个名字和 `docs/brand/` 里的标志不在授权范围内。
