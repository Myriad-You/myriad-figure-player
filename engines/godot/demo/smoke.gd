extends SceneTree
## CI's smoke test (engines/godot/stage.sh first): loads the test figure, steps it, checks what the core computed and,
## on a real renderer, that the frame read back shows her: her skin, and her blue irides clipped by their eye whites.
## Run with `godot --path engines/godot/demo -s res://smoke.gd` (add --headless where there is no display); exits 1 on
## any failure. With SMOKE_OUT set, the frame is saved there as a PNG.

var figure: Node2D
var frames := 0
var failures := PackedStringArray()


func _initialize() -> void:
	RenderingServer.set_default_clear_color(Color.BLACK)
	figure = ClassDB.instantiate("MyriadFigure")
	if figure == null:
		_finish(["MyriadFigure is not a class: the extension did not load"])
		return
	figure.playing = false
	root.add_child(figure)
	if not figure.load_package("res://figure"):
		_finish(["the test figure did not load"])
		return
	root.size_changed.connect(_fit)
	_fit()
	# Looking ahead with her eyes open, so her irides stand where the test figure paints them.
	figure.set_switch("autoBlink", false)
	figure.set_switch("idleSway", false)
	figure.set_parameter("jaw", 0.4)


func _fit() -> void:
	if figure == null:
		return
	var canvas: Vector2 = figure.canvas_size()
	var view := root.get_visible_rect().size
	if canvas == Vector2.ZERO or view.x <= 0.0 or view.y <= 0.0:
		return
	var s := minf(view.x / canvas.x, view.y / canvas.y)
	figure.scale = Vector2(s, s)
	figure.position = (view - canvas * s) / 2.0


func _process(_delta: float) -> bool:
	if figure == null:
		return true
	frames += 1
	if frames == 1:
		_fit()
	if frames <= 40:
		figure.advance(1.0 / 60.0)
		return false
	if frames < 44:
		return false
	_check()
	return true


func _check() -> void:
	var problems := PackedStringArray()
	if not figure.is_loaded():
		problems.append("not loaded")
	if figure.draw_count() < 15:
		problems.append("%d draws" % figure.draw_count())
	if figure.mask_count() < 2:
		problems.append("%d mask draws: the eye whites are missing" % figure.mask_count())
	var canvas: Vector2 = figure.canvas_size()
	var drawn: Rect2 = figure.drawn_rect()
	if drawn.size.x < canvas.x * 0.5 or not Rect2(Vector2.ZERO, canvas).grow(canvas.x * 0.2).encloses(drawn):
		problems.append("her vertices stand at %s on a %s canvas" % [drawn, canvas])
	if figure.missing().size() > 0:
		problems.append("missing %s" % ", ".join(figure.missing()))
	if not is_equal_approx(figure.get_parameter("jaw"), 0.4) or figure.set_parameter("noSuchNumber", 1.0):
		problems.append("parameters by name")
	if DisplayServer.get_name() != "headless":
		problems.append_array(_check_pixels())
	_finish(problems)


## Her skin and her irides in the frame read back: skin is pale and warm; an iris saturated blue, counted only in her
## eyes (scripts/test-figure.ts paints them at (118, 140) and (182, 140) on her canvas), where nothing else is blue.
func _check_pixels() -> PackedStringArray:
	var image := root.get_texture().get_image()
	var out := OS.get_environment("SMOKE_OUT")
	if out != "":
		image.save_png(out)
	var skin := 0
	var drawn := 0
	for y in range(0, image.get_height(), 2):
		for x in range(0, image.get_width(), 2):
			var c := image.get_pixel(x, y)
			if c.r + c.g + c.b > 0.05:
				drawn += 1
			if c.r > 0.85 and c.g > 0.75 and c.b > 0.65 and c.r > c.b:
				skin += 1
	var irides: Array[int] = []
	for centre: Vector2 in [Vector2(118, 140), Vector2(182, 140)]:
		var count := 0
		var lo: Vector2 = figure.get_global_transform() * (centre - Vector2(20, 16))
		var hi: Vector2 = figure.get_global_transform() * (centre + Vector2(20, 16))
		for y in range(int(lo.y), int(hi.y)):
			for x in range(int(lo.x), int(hi.x)):
				if x < 0 or y < 0 or x >= image.get_width() or y >= image.get_height():
					continue
				var c := image.get_pixel(x, y)
				if c.b > 0.45 and c.b > c.r * 1.6 and c.b > c.g * 1.3:
					count += 1
		irides.append(count)
	print("smoke: %d pixels drawn, %d skin (every other pixel), irides %s" % [drawn, skin, irides])
	var problems := PackedStringArray()
	if drawn < image.get_width() * image.get_height() / 4 / 10:
		problems.append("only %d pixels drawn" % drawn)
	if skin < 200:
		problems.append("only %d skin pixels" % skin)
	for count in irides:
		if count < 30:
			problems.append("iris pixels %s: an iris is not drawn, or clipped away" % [irides])
			break
	return problems


func _finish(problems: PackedStringArray) -> void:
	for p in problems:
		printerr("smoke: ", p)
	print("smoke: ", "ok" if problems.is_empty() else "failed")
	quit(0 if problems.is_empty() else 1)
