"""Models the kuizer mascot in Blender and renders it.

blender -b --factory-startup -P packaging/mascot/mascot.py -- <out> <sweep|stills> <pixels>
"""

import math
import os
import sys

import bpy
from mathutils import Vector

OUT, MODE, PIXELS = sys.argv[sys.argv.index("--") + 1 :][:3]
OUT = os.path.abspath(OUT)
DEPTH = 0.74
HEAD_RADIUS = 1.04
HEAD_EDGE = 0.16
HEAD_HEIGHT = 1.30
SWEEP_FRAMES = 24
VIOLET, AMBER, ORANGE = "#a48dfb", "#ffc12e", "#e9683a"

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
tufts = []
eyes = []
pupils = []
smiles = []


def linear(color):
    channels = [int(color[i : i + 2], 16) / 255 for i in (1, 3, 5)]
    return [c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in channels] + [1]


def material(name, color=None, rough=0.38, scatter=0.12, coat=0.25, glow=0):
    made = bpy.data.materials.new(name)
    made.use_nodes = True
    tree = made.node_tree
    surface = tree.nodes["Principled BSDF"]
    surface.inputs["Roughness"].default_value = rough
    surface.inputs["Subsurface Weight"].default_value = scatter
    surface.inputs["Subsurface Radius"].default_value = (0.4, 0.15, 0.05)
    surface.inputs["Coat Weight"].default_value = coat
    surface.inputs["Coat Roughness"].default_value = 0.25
    surface.inputs["Emission Color"].default_value = (1, 1, 1, 1)
    surface.inputs["Emission Strength"].default_value = glow
    if color:
        surface.inputs["Base Color"].default_value = linear(color)
    else:
        painted = tree.nodes.new("ShaderNodeVertexColor")
        painted.layer_name = "Col"
        tree.links.new(painted.outputs["Color"], surface.inputs["Base Color"])
    return made


def add(name, data, parent):
    made = bpy.data.objects.new(name, data)
    scene.collection.objects.link(made)
    made.parent = parent
    return made


def skin(name, rings, surface, parent):
    """Joins rings of points into one smooth mesh."""
    around = len(rings[0])
    faces = [
        (i * around + s, i * around + (s + 1) % around, (i + 1) * around + (s + 1) % around, (i + 1) * around + s)
        for i in range(len(rings) - 1)
        for s in range(around)
    ]
    data = bpy.data.meshes.new(name)
    data.from_pydata([tuple(point) for ring in rings for point in ring], [], faces)
    data.update()
    data.materials.append(surface)
    for face in data.polygons:
        face.use_smooth = True
    return add(name, data, parent)


def circle(radius, height, depth=1, steps=96):
    turns = [2 * math.pi * s / steps for s in range(steps)]
    return [(radius * math.cos(t), depth * radius * math.sin(t), height) for t in turns]


def quarter(steps):
    return [math.pi / 2 * k / steps for k in range(steps + 1)]


def paint(target, stops, position):
    layer = target.data.color_attributes.new("Col", "FLOAT_COLOR", "POINT")
    for index, vertex in enumerate(target.data.vertices):
        at = min(1, max(0, position(vertex.co.z)))
        for (low, start), (high, end) in zip(stops, stops[1:]):
            if at <= high:
                mix = (at - low) / (high - low)
                layer.data[index].color = [
                    a + (b - a) * mix for a, b in zip(linear(start), linear(end))
                ]
                break


def ellipsoid(name, surface, scale, location, parent):
    rings = [
        [
            (scale[0] * math.sin(p) * math.cos(t), scale[1] * math.sin(p) * math.sin(t), scale[2] * math.cos(p))
            for t in (2 * math.pi * s / 64 for s in range(64))
        ]
        for p in (math.pi * r / 40 for r in range(41))
    ]
    made = skin(name, rings, surface, parent)
    made.location = location
    return made


def build_head(parent):
    inner = HEAD_RADIUS - 0.2
    profile = [(0, 0), (0, inner)]
    profile += [(HEAD_EDGE * (1 - math.cos(a)), inner + 0.2 * math.sin(a)) for a in quarter(10)[1:-1]]
    for angle in quarter(44):
        rise = math.sin(angle)
        profile.append((HEAD_EDGE + HEAD_HEIGHT * rise, HEAD_RADIUS * max(0, 1 - rise**2.35) ** 0.5))
    head = skin("head", [circle(r, z, DEPTH) for z, r in profile], material("head"), parent)
    paint(head, [(0, "#ffa95c"), (0.45, "#f07a45"), (1, "#d24e28")], lambda z: z / 1.48)


def build_handle(parent):
    radius = 0.215
    profile = [(1.3 + 0.1 * k, radius) for k in range(7)]
    profile += [(2.0 + radius * math.sin(a), radius * math.cos(a)) for a in quarter(12)]
    surface = material("handle", VIOLET, rough=0.3, scatter=0.08, coat=0.5)
    skin("handle", [circle(r, z, steps=48) for z, r in profile], surface, parent)


def build_tuft(parent, surface, angle, ring, width, length, flare):
    cos, sin = math.cos(angle), math.sin(angle)
    top = Vector((cos * ring, sin * ring * DEPTH, 0.16))
    tip = Vector((cos * (ring + flare), sin * (ring + flare) * DEPTH, -length))
    axis = (tip - top).normalized()
    side = Vector((-sin, cos, 0))
    front = axis.cross(side).normalized()
    span = (tip - top).length
    sections = [(k / 22 * span, width * (0.82 + 0.18 * k / 22)) for k in range(23)]
    sections += [(span + width * math.sin(a), width * math.cos(a)) for a in quarter(10)[1:]]
    rings = []
    for distance, radius in sections:
        centre = top + axis * distance
        turns = [2 * math.pi * s / 28 for s in range(28)]
        rings.append([centre + side * radius * math.cos(t) + front * 0.8 * radius * math.sin(t) for t in turns])
    tuft = skin("tuft", rings, surface, parent)
    reach = length + width
    paint(tuft, [(0, "#ffe6a8"), (0.45, "#ffc766"), (1, "#f3923a")], lambda z: (z + reach) / (reach + 0.1))
    tufts.append((tuft, [v.co.copy() for v in tuft.data.vertices], top, axis, reach))


def build_bristles(parent):
    surface = material("bristle", rough=0.5, scatter=0.2, coat=0.08)
    for k in range(14):
        length = 0.50 + 0.02 * math.sin(k * 2.4)
        build_tuft(parent, surface, 2 * math.pi * (k + 0.5) / 14, 0.74, 0.19, length, 0.26)
    for k in range(8):
        build_tuft(parent, surface, 2 * math.pi * k / 8, 0.36, 0.2, 0.62, 0.05)


def build_smile(parent, surface):
    data = bpy.data.curves.new("smile", "CURVE")
    data.dimensions = "3D"
    data.bevel_depth = 0.05
    data.bevel_resolution = 8
    data.use_fill_caps = True
    data.materials.append(surface)
    line = data.splines.new("POLY")
    line.points.add(24)
    for index, point in enumerate(line.points):
        angle = math.pi * index / 24
        point.co = (0.17 * math.cos(angle), -0.045, 0.17 * math.sin(angle) - 0.07, 1)
    return add("smile", data, parent)


def build_face(parent):
    white = material("white", "#ffffff", rough=0.3, scatter=0, coat=0.3)
    black = material("pupil", "#1d100d", rough=0.3, scatter=0, coat=0.35)
    glint = material("glint", "#ffffff", glow=1.4)
    for side in (-1, 1):
        eye = add("eye", None, parent)
        eye.location = (0.34 * side, -DEPTH * 0.945, 0.74)
        eye.rotation_euler = (-0.15, 0, 0.27 * side)
        ellipsoid("white", white, (0.215, 0.075, 0.30), (0, 0, 0), eye)
        pupil = ellipsoid("pupil", black, (0.13, 0.04, 0.18), (0, -0.05, -0.03), eye)
        ellipsoid("glint", glint, (0.040, 0.018, 0.047), (0.045, -0.038, 0.07), pupil)
        ellipsoid("glint", glint, (0.018, 0.012, 0.020), (-0.04, -0.032, -0.07), pupil)
        eyes.append(eye)
        pupils.append(pupil)
        smile = build_smile(parent, white)
        smile.location = eye.location
        smile.rotation_euler = eye.rotation_euler
        smiles.append(smile)


def light(location, extent, energy, color):
    data = bpy.data.lights.new("light", "AREA")
    data.size, data.energy, data.color = extent, energy, color
    made = add("light", data, None)
    made.location = location
    made.rotation_euler = (Vector((0, 0, 0.5)) - made.location).to_track_quat("-Z", "Y").to_euler()


def build_studio():
    world = bpy.data.worlds.new("world")
    world.use_nodes = True
    background = world.node_tree.nodes["Background"]
    background.inputs[0].default_value = (1, 0.95, 0.92, 1)
    background.inputs[1].default_value = 0.55
    scene.world = world
    light((3.2, -4, 4.6), 3, 300, (1, 0.93, 0.85))
    light((-4.5, -3, 1.5), 4, 85, (1, 0.8, 0.75))
    light((1.5, 4, 3.5), 3, 260, (1, 0.86, 0.7))
    light((-3.5, 3, 2.5), 2, 130, (0.78, 0.7, 1))
    lens = bpy.data.cameras.new("camera")
    lens.lens = 96
    camera = add("camera", lens, None)
    camera.location = (0, -11, 1.75)
    camera.rotation_euler = (Vector((0, 0, 0.62)) - camera.location).to_track_quat("-Z", "Y").to_euler()
    scene.camera = camera


def use_gpu():
    preferences = bpy.context.preferences.addons["cycles"].preferences
    for kind in ("OPTIX", "CUDA", "METAL", "HIP"):
        try:
            preferences.compute_device_type = kind
        except TypeError:
            continue
        preferences.get_devices()
        found = [device for device in preferences.devices if device.type == kind]
        for device in found:
            device.use = True
        if found:
            scene.cycles.device = "GPU"
            return


def configure_render():
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 96
    scene.cycles.use_denoising = True
    scene.render.film_transparent = True
    scene.render.resolution_x = scene.render.resolution_y = int(PIXELS)
    scene.view_settings.view_transform = "Standard"
    use_gpu()


def look(across, up):
    for pupil in pupils:
        pupil.location = (across * 0.07, -0.05 + 0.01 * abs(across), up * 0.1 - 0.02)


def smile(happy):
    for eye in eyes:
        for part in eye.children_recursive:
            part.hide_render = happy
    for arc in smiles:
        arc.hide_render = not happy


def bend(amount):
    """Curls every tuft along an arc, so it keeps its thickness."""
    for tuft, rest, top, axis, reach in tufts:
        for vertex, start in zip(tuft.data.vertices, rest):
            depth = max(0, 0.1 - start.z)
            if depth == 0 or abs(amount) < 1e-4:
                vertex.co = start
                continue
            centre = top.x + axis.x * (top.z - start.z) / -axis.z
            angle = amount * depth / reach
            radius = reach / amount
            offset = start.x - centre
            vertex.co = (
                centre + radius * (1 - math.cos(angle)) + offset * math.cos(angle),
                start.y,
                0.1 - radius * math.sin(angle) + offset * math.sin(angle),
            )
        tuft.data.update()


def pose(root, tilt=0, turn=0, shift=0, lift=0, curl=0):
    root.rotation_euler = (0, math.radians(tilt), math.radians(turn))
    root.location = (shift, 0, lift)
    bend(curl)


def shot(name):
    scene.render.filepath = os.path.join(OUT, name)
    bpy.ops.render.render(write_still=True)


def render_sweep(root):
    for frame in range(SWEEP_FRAMES):
        phase = 2 * math.pi * frame / SWEEP_FRAMES
        sin, cos = math.sin(phase), math.cos(phase)
        look(0.9 * cos, -0.5)
        pose(root, 15 * sin, 26 * cos, 0.3 * sin, 0.07 * sin * sin, -0.95 * cos)
        shot(f"sweep-{frame:02}.png")


def render_cubes(root):
    for part in root.children_recursive:
        part.hide_render = True
    for index, color in enumerate((VIOLET, AMBER, ORANGE), 1):
        bpy.ops.mesh.primitive_cube_add(size=1.9, location=(0, 0, 0.62), rotation=(0.5, 0.35, 0.9 + 0.25 * index))
        cube = bpy.context.object
        edge = cube.modifiers.new("edge", "BEVEL")
        edge.width, edge.segments = 0.48, 12
        bpy.ops.object.shade_smooth()
        cube.data.materials.append(material("cube", color, rough=0.32, coat=0.4))
        shot(f"cube-{index}.png")
        bpy.data.objects.remove(cube)


def render_stills(root):
    look(-0.75, -0.6)
    pose(root, 17, -16, curl=-0.5)
    shot("hero.png")
    look(0.1, -0.1)
    pose(root, 7, -8)
    shot("idle.png")
    smile(True)
    pose(root, -7, 8)
    shot("happy.png")
    smile(False)
    look(0, 0)
    pose(root)
    bpy.ops.export_scene.gltf(
        filepath=os.path.join(OUT, "kuizer.glb"), export_format="GLB", use_renderable=True
    )
    render_cubes(root)


def main():
    root = add("kuizer", None, None)
    build_head(root)
    build_handle(root)
    build_bristles(root)
    build_face(root)
    build_studio()
    configure_render()
    smile(False)
    if MODE == "sweep":
        render_sweep(root)
    else:
        render_stills(root)


main()
