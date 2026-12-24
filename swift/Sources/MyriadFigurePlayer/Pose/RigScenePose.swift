import Foundation

/// Her last frame as a pose, and a pose as a frame to draw (`capturePose`, `poseFits`, `poseFrame`, poseFrame.ts;
/// rust/src/pose/stage_pose.rs): the frame drawn for a pose is made beside her, and nothing of her is touched, so she goes on
/// from where she was.
extension RigSceneMotion {
    /// Whether a layer's vertices move (`moves`): worked out by its own deformation, turned by a key or bent by its swing,
    /// that of chains it is given too, where it is held on something, raised flat, or a bust's hung with its arm; any other is carried whole by its transform, its vertices as they
    /// rest. (The neck drawn through a collar's opening has none of its own.)
    private func moves(_ i: Int) -> Bool {
        let g = bindings.geometry.layers[i], s = g.entry.source
        if collar != nil && s.renderKind == .neck { return false }
        let held = bindings.surfaces.attachments.entries[i]
        return bindings.layers[i].policy.localDynamic || held.bridge != nil || held.turn != nil || held.hangBend != nil || !held.swing.isEmpty || gestures.raises(g.id) || modelled.hangs(g.id)
    }

    /// `frame`, as it was presented last, as a pose, drawn at `time` with `driver`.
    func pose(_ frame: Frame, driver: RigDriver, time: Double) -> FigurePose? {
        let layers = bindings.geometry.layers, canvas = document.pixelCanvas
        guard let key = poseKey.value, frame.layers.count == layers.count else { return nil }
        var asked = [RigRawJSON.Key: PoseValue]()
        for key in RigDriver.Key.allCases { asked[RigRawJSON.Key(FigurePose.driverName(key.rawValue))] = .number(driver[key]) }
        for (name, on) in driver.switches { asked[RigRawJSON.Key(FigurePose.driverName(name))] = .bool(on) }
        var field: KeyValuePairs<String, PoseValue> = [:]
        if let lift = frame.bodyLift {
            field = ["centerX": .number(lift.centerX), "upperY": .number(lift.upperY), "lowerY": .number(lift.lowerY), "amount": .number(lift.amount),
                     "pitch": .numberOrNull(lift.pitch), "depth": .numberOrNull(lift.depth), "shoulderY": .numberOrNull(lift.shoulderY)]
        }
        let (cosine, sine) = (cos(frame.bodyRoll), sin(frame.bodyRoll))
        var drawn: PoseValue = .record([
            "viewWidth": .number(canvas.width), "viewHeight": .number(canvas.height), "bodyPivotX": .number(frame.bodyPivot.x), "bodyPivotY": .number(frame.bodyPivot.y),
            "bodyRotationCosine": .number(cosine), "bodyRotationSine": .number(sine), "bodyBendHeight": .number(frame.bodyBendHeight),
            "time": .number(frame.time), "eyeCry": .number(frame.eyeCry),
        ])
        if frame.bodyLift != nil, case .record(var fields) = drawn {
            // (Not a field it has nothing of.)
            fields[RigRawJSON.Key("bodyLift")] = .record(Dictionary(uniqueKeysWithValues: field.filter { !$0.value.isNull }.map { (RigRawJSON.Key($0.key), $0.value) }))
            drawn = .record(fields)
        }
        let place = Dictionary(uniqueKeysWithValues: layers.enumerated().map { ($0.element.id, $0.offset) })
        let order: [UInt16] = (frame.order ?? layers.map(\.id)).map { UInt16(place[$0] ?? 0) }
        let own: [PoseValue] = frame.layers.enumerated().map { (i, l) -> PoseValue in
            let multiply: PoseValue = .of(multiplies[l.id]) { .f32([$0.x, $0.y, $0.z]) }
            return .record([
                "transform": .f32(l.transform),
                "opacity": .number(l.opacity),
                "multiply": multiply,
                "behindFace": .number(l.behindFace),
                "vertices": moves(i) ? .places(l.positions) : .null,
            ])
        }
        let mouth: PoseValue = .of(continuousMouth) { .record(["wide": .number($0.shape.wide), "round": .number($0.shape.round), "narrow": .number($0.shape.narrow)]) }
        let sticker: PoseValue = .of(frame.thinkingSticker) {
            .record(["time": .number(frame.time), "amount": .number($0.amount), "x": .number($0.x), "y": .number($0.y), "size": .number($0.size)])
        }
        let taken: PoseValue = .record([
            "version": .number(Double(FigurePose.version)),
            "figure": .text(key),
            "time": .number(time),
            "driver": .record(asked),
            "frame": drawn,
            "order": .u16(order),
            "layers": .list(own),
            "collar": .of(frame.collar) { .places($0.deformed) },
            "mouth": mouth,
            "browOverHair": .number(layers.contains { $0.entry.source.role == "eyebrow" } ? brows.shown : 0),
            "sticker": sticker,
            "arms": modelled.taken(frame.arms),
        ])
        // (Said only for a figure with switches.)
        guard !frame.switched.isEmpty, case .record(var fields) = taken else { return FigurePose(taken) }
        fields[RigRawJSON.Key("switched")] = .numbers(frame.switched)
        return FigurePose(.record(fields))
    }

    /// The frame that draws `pose`; nil if it is not of this figure, whole: every layer, vertex and arm she is drawn with.
    func frame(of pose: FigurePose) -> Frame? {
        let of = pose.value, layers = bindings.geometry.layers
        guard let version = of["version"]?.number, version == 1 || version == 2, let figure = of["figure"]?.text, let key = poseKey.value, figure.utf8.elementsEqual(key.utf8),
              case .u16(let sequence)? = of["order"], sequence.count == layers.count, Set(sequence).count == layers.count, sequence.allSatisfy({ Int($0) < layers.count }),
              let held = of["frame"], let own = of["layers"]?.list, own.count == layers.count else { return nil }
        func n(_ key: String) -> Double? { held[key]?.finite }
        guard n("viewWidth") != nil, n("viewHeight") != nil, let pivotX = n("bodyPivotX"), let pivotY = n("bodyPivotY"), let cosine = n("bodyRotationCosine"),
              let sine = n("bodyRotationSine"), let bend = n("bodyBendHeight"), let time = n("time"), let cry = n("eyeCry") else { return nil }
        var lift: RigBodyLift?
        if let field = held["bodyLift"] {
            guard let centerX = field["centerX"]?.finite, let upperY = field["upperY"]?.finite, let lowerY = field["lowerY"]?.finite, let amount = field["amount"]?.finite,
                  ["pitch", "depth", "shoulderY"].allSatisfy({ field[$0] == nil || field[$0]?.finite != nil }) else { return nil }
            lift = .init(centerX: centerX, upperY: upperY, lowerY: lowerY, amount: amount, pitch: field["pitch"]?.finite, depth: field["depth"]?.finite, shoulderY: field["shoulderY"]?.finite)
        }
        var drawn = [Layer]()
        for (i, (g, own)) in zip(layers, own).enumerated() {
            guard let transform = own["transform"]?.floats(9), let opacity = own["opacity"]?.finite, let behind = own["behindFace"]?.finite, let tint = own["multiply"],
                  let vertices = own["vertices"] else { return nil }
            var layer: Layer
            if moves(i) {
                // (A gesture's did not move up to 0.5.1: a pose of then has none, and it lay as it rests.)
                guard let at = vertices.isNull && g.entry.source.role == "arm-variant" ? g.rest : vertices.places(g.rest.count) else { return nil }
                layer = .init(id: g.id, positions: at, transform: transform, opacity: opacity, geometryChanged: true)
            } else {
                guard vertices.isNull else { return nil }
                layer = .init(id: g.id, positions: g.rest, transform: transform, opacity: opacity, geometryChanged: true)
            }
            if !tint.isNull {
                guard let c = tint.floats(3) else { return nil }
                layer.multiply = SIMD3(c[0], c[1], c[2])
            }
            layer.behindFace = behind
            drawn.append(layer)
        }
        var opening = collar
        if let clip = collar {
            guard let at = of["collar"]?.places(clip.deformed.count) else { return nil }
            opening!.place(at)
        } else if of["collar"]?.isNull != true { return nil }
        var mouth: RigMouthTextureSnapshot?
        if let painted = continuousMouth {
            let shape = of["mouth"]
            guard let wide = shape?["wide"]?.finite, let round = shape?["round"]?.finite, let narrow = shape?["narrow"]?.finite,
                  let shown = try? painted.shown(as: .init(wide: wide, round: round, narrow: narrow)) else { return nil }
            mouth = shown
        } else if of["mouth"]?.isNull != true { return nil }
        // (Not said in a pose written before it was: as hers show now.)
        guard let browsOverHair = of["browOverHair"].map(\.finite) ?? brows.shown else { return nil }
        var sticker: RigThinkingSticker.Sample?
        guard let thinking = of["sticker"] else { return nil }
        if !thinking.isNull {
            guard let time = thinking["time"]?.finite, let amount = thinking["amount"]?.finite, let x = thinking["x"]?.finite, let y = thinking["y"]?.finite,
                  let size = thinking["size"]?.finite else { return nil }
            sticker = .init(x: x, y: y, size: size, amount: amount, phase: RigThinkingSticker.phase(time))
        }
        guard let switched = switched(as: of["switched"]), let own = of["arms"], let arms = modelled.drawn(pose: own) else { return nil }
        // (What the renderer reads of a frame is said above; a presentation is a frame's, and says nothing of this one.)
        var still = presentation
        let sample = still.sample(.init(driver: .init(), time: time, irisRebound: .init(), closedEyes: .init()), secondary: secondary, jaw: .init(jawDrop: 0, jawOpen: 0))
        var frame = Frame(layers: drawn, collar: opening, visible: Set(drawn.filter { $0.opacity >= 0.004 }.map(\.id)), evaluated: [], deformationChanges: 0, presentation: sample,
                          bodyLift: lift, mouthTexture: mouth, thinkingSticker: sticker, bodyPivot: SIMD2(pivotX, pivotY), bodyBendHeight: bend, bodyRoll: atan2(sine, cosine))
        frame.posed = (time, cry)
        frame.order = sequence.map { layers[Int($0)].id }
        frame.switched = switched
        // (A glint passes, and is no part of a pose.)
        frame.browsOverHair = browsOverHair
        frame.arms = arms.draws; frame.follows = modelled.follows(); frame.worn = arms.worn; frame.armPictures = modelled.pictures
        return frame
    }

    /// How far a pose says the package's switches have moved its layers, none for one that does not say; nil if it is not of
    /// this package's. (A function of its own: its copy of the document is gone before anything deeper, StackTests.)
    private func switched(as said: PoseValue?) -> [Double]? {
        guard let said else { return [] }
        return said.numbers(document.drawing?.switches.count ?? 0)
    }
}
