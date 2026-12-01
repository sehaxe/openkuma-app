import bpy
import math

# ---------- reset ----------
bpy.ops.object.select_all(action='SELECT')
bpy.ops.object.delete(use_global=False)
for block in (bpy.data.meshes, bpy.data.curves, bpy.data.materials):
    for item in list(block):
        block.remove(item)

# ---------- materials ----------
def mat(name, base, metallic=0.0, rough=0.4, coat=0.0, emission=None, strength=0.0):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    bsdf = m.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (*base, 1)
    bsdf.inputs["Metallic"].default_value = metallic
    bsdf.inputs["Roughness"].default_value = rough
    if "Coat Weight" in bsdf.inputs:
        bsdf.inputs["Coat Weight"].default_value = coat
        bsdf.inputs["Coat Roughness"].default_value = 0.25
    if emission:
        bsdf.inputs["Emission Color"].default_value = (*emission, 1)
        bsdf.inputs["Emission Strength"].default_value = strength
    return m

black = mat("BlackShell", (0.004, 0.004, 0.005), 0.0, 0.38, 0.18)
black_soft = mat("BlackSoft", (0.008, 0.008, 0.010), 0.0, 0.62, 0.05)
cushion = mat("Cushion", (0.006, 0.006, 0.008), 0.0, 0.92, 0.0)
metal = mat("Metal", (0.22, 0.22, 0.24), 0.9, 0.42, 0.0)
red = mat("RedAccent", (1.0, 0.03, 0.02), 0.0, 0.35, 0.0, (1.0, 0.03, 0.02), 2.2)

# ---------- headband ----------
band_curve = bpy.data.curves.new("BandCurve", 'CURVE')
band_curve.dimensions = '3D'
band_curve.resolution_u = 24
spline = band_curve.splines.new('BEZIER')
spline.bezier_points.add(3)
pts = [(-0.15, 0.0, 0.14), (-0.15, 0.0, 0.26), (0.15, 0.0, 0.26), (0.15, 0.0, 0.14)]
for bp, co in zip(spline.bezier_points, pts):
    bp.co = co
    bp.handle_left_type = 'AUTO'
    bp.handle_right_type = 'AUTO'
band_curve.bevel_depth = 0.028
band_curve.bevel_resolution = 6
band = bpy.data.objects.new("Headband", band_curve)
bpy.context.collection.objects.link(band)
band.data.materials.append(black)

pad_curve = band_curve.copy()
pad_curve.bevel_depth = 0.009
pad = bpy.data.objects.new("HeadbandPad", pad_curve)
bpy.context.collection.objects.link(pad)
pad.data.materials.append(cushion)

# ---------- cups ----------
def add_cup(x, side):
    s = 1 if side == 'R' else -1
    bpy.ops.mesh.primitive_cylinder_add(radius=0.092, depth=0.060, location=(x, 0.0, 0.02), rotation=(0, math.radians(90), 0))
    cup = bpy.context.object
    cup.name = f"Cup_{side}"
    cup.data.materials.append(black)
    bpy.ops.object.modifier_add(type='BEVEL')
    cup.modifiers["Bevel"].width = 0.010
    cup.modifiers["Bevel"].segments = 4
    bpy.ops.object.shade_smooth()

    bpy.ops.mesh.primitive_cylinder_add(radius=0.082, depth=0.010, location=(x + s * 0.035, 0.0, 0.02), rotation=(0, math.radians(90), 0))
    plate = bpy.context.object
    plate.data.materials.append(black_soft)
    bpy.ops.object.modifier_add(type='BEVEL')
    plate.modifiers["Bevel"].width = 0.003
    plate.modifiers["Bevel"].segments = 3
    bpy.ops.object.shade_smooth()

    bpy.ops.mesh.primitive_torus_add(major_radius=0.070, minor_radius=0.024, location=(x - s * 0.040, 0.0, 0.02), rotation=(0, math.radians(90), 0), major_segments=40, minor_segments=16)
    cush = bpy.context.object
    cush.data.materials.append(cushion)
    bpy.ops.object.shade_smooth()

    bpy.ops.mesh.primitive_cylinder_add(radius=0.010, depth=0.09, location=(x, 0.0, 0.13), rotation=(0, 0, 0))
    yoke = bpy.context.object
    yoke.data.materials.append(metal)
    bpy.ops.object.shade_smooth()

    bpy.ops.mesh.primitive_torus_add(major_radius=0.078, minor_radius=0.0022, location=(x + s * 0.038, 0.0, 0.02), rotation=(0, math.radians(90), 0), major_segments=48, minor_segments=8)
    ring = bpy.context.object
    ring.data.materials.append(red)

add_cup(-0.155, 'L')
add_cup(0.155, 'R')

# ---------- boom mic ----------
bpy.ops.mesh.primitive_cylinder_add(radius=0.004, depth=0.14, location=(-0.19, 0.045, -0.02), rotation=(math.radians(70), 0, math.radians(20)))
mic_arm = bpy.context.object
mic_arm.data.materials.append(black_soft)
bpy.ops.object.shade_smooth()

bpy.ops.mesh.primitive_uv_sphere_add(radius=0.012, location=(-0.215, 0.075, -0.075))
mic_tip = bpy.context.object
mic_tip.data.materials.append(black_soft)
bpy.ops.object.shade_smooth()

# ---------- floor shadow catcher ----------
bpy.ops.mesh.primitive_circle_add(radius=0.6, location=(0, 0, -0.13))
floor = bpy.context.object
floor.data.materials.append(mat("Floor", (0.0, 0.0, 0.0), 0.0, 1.0))
floor.is_shadow_catcher = True

# ---------- camera ----------
bpy.ops.object.camera_add(location=(0.72, -1.02, 0.48))
cam = bpy.context.object
cam.data.lens = 85
cam.data.sensor_width = 36
bpy.context.scene.camera = cam

target = bpy.data.objects.new("Target", None)
bpy.context.collection.objects.link(target)
target.location = (0.0, 0.0, 0.10)
con = cam.constraints.new(type='TRACK_TO')
con.target = target
con.track_axis = 'TRACK_NEGATIVE_Z'
con.up_axis = 'UP_Y'

# ---------- lights ----------
def area(name, loc, energy, size, color=(1,1,1)):
    bpy.ops.object.light_add(type='AREA', location=loc)
    L = bpy.context.object
    L.name = name
    L.data.energy = energy
    L.data.size = size
    L.data.color = color
    return L

area("Key", (0.8, -1.0, 0.9), 110, 0.9)
area("Rim", (-0.6, 0.8, 0.5), 85, 0.6, (1.0, 0.08, 0.05))
area("Fill", (-0.8, -0.6, 0.2), 35, 0.9, (0.6, 0.7, 1.0))

world = bpy.data.worlds.new("World")
world.use_nodes = True
world.node_tree.nodes["Background"].inputs[0].default_value = (0.004, 0.004, 0.005, 1)
world.node_tree.nodes["Background"].inputs[1].default_value = 0.3
bpy.context.scene.world = world

# ---------- render ----------
scene = bpy.context.scene
scene.render.engine = 'CYCLES'
scene.cycles.device = 'CPU'
scene.cycles.samples = 128
scene.cycles.use_denoising = True
scene.render.resolution_x = 2048
scene.render.resolution_y = 2048
scene.render.resolution_percentage = 100
scene.render.film_transparent = True
scene.render.image_settings.file_format = 'PNG'
scene.render.image_settings.color_mode = 'RGBA'
scene.view_settings.view_transform = 'AgX'
scene.render.filepath = "/home/sehaxe/openkuma/app/assets/headphones-hero.png"

bpy.ops.render.render(write_still=True)
