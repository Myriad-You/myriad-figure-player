extends Node2D
## The figure fitted to the window, her head and eyes following the pointer; hold the mouse button for a smile.

@onready var figure: Node2D = $Figure


func _ready() -> void:
	get_viewport().size_changed.connect(_fit)
	_fit()


func _fit() -> void:
	var canvas: Vector2 = figure.canvas_size()
	if canvas == Vector2.ZERO:
		return
	var view := get_viewport_rect().size
	var s := minf(view.x / canvas.x, view.y / canvas.y) * 0.95
	figure.scale = Vector2(s, s)
	figure.position = (view - canvas * s) / 2.0


func _process(_delta: float) -> void:
	var canvas: Vector2 = figure.canvas_size()
	if canvas == Vector2.ZERO:
		return
	var at: Vector2 = figure.to_local(get_viewport().get_mouse_position()) / canvas * 2.0 - Vector2.ONE
	at = at.clamp(-Vector2.ONE, Vector2.ONE)
	figure.set_parameter("headYaw", at.x * 0.6)
	figure.set_parameter("headPitch", -at.y * 0.4)
	figure.set_parameter("gazeX", at.x)
	figure.set_parameter("gazeY", -at.y)
	var smile := 1.0 if Input.is_mouse_button_pressed(MOUSE_BUTTON_LEFT) else 0.0
	figure.set_parameter("eyeSmile", smile * 0.7)
	figure.set_parameter("lipCurve", smile * 0.6)
