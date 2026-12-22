"""Optional README image. Run from the repo with blender -b -t 6 -P tools/render.py."""

from math import radians
from pathlib import Path

import bpy
from mathutils import Vector

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.render.engine = "CYCLES"
scene.cycles.samples = 12
scene.cycles.use_denoising = True
scene.render.resolution_x = 1440
scene.render.resolution_y = 810
scene.render.resolution_percentage = 100
scene.world = bpy.data.worlds.new("Studio")
scene.world.color = (0.38, 0.43, 0.5)


def material(name, c):
    mat = bpy.data.materials.new(name)
    mat.diffuse_color = (*c, 1)
    mat.use_nodes = True
    nodes = mat.node_tree.nodes
    bs = nodes.get("Principled BSDF")
    bs.inputs["Base Color"].default_value = (*c, 1)
    bs.inputs["Roughness"].default_value = 0.4
    return mat


core = material("Ochre", (0.97, 0.39, 0.08))
lid = material("Petrol", (0.015, 0.22, 0.235))
floor = material("Night", (0.022, 0.031, 0.045))


def part(name, x, y, mat, angle, flip=False):
    bpy.ops.wm.stl_import(filepath=str(Path("examples/Orbit", name + ".stl").resolve()))
    ob = bpy.context.object
    ob.data.materials.append(mat)
    ob.location = (x, y, ob.dimensions.z if flip else 0)
    ob.rotation_euler = (radians(180 if flip else 0), 0, radians(angle))
    bevel = ob.modifiers.new("Edge highlight", "BEVEL")
    bevel.width = 0.12
    bevel.segments = 2
    bevel.use_clamp_overlap = False
    bevel.angle_limit = 0.55


part("02-orbit-core", -63, 5, core, -123)
part("02-orbit-lid", 11, 16, lid, -68, True)
part("01-fit-core", 4, -61, core, -110)
part("01-fit-lid", 82, -14, lid, -62)
bpy.ops.mesh.primitive_plane_add(size=2000)
bpy.context.object.data.materials.append(floor)


def aim(obj, target):
    obj.rotation_euler = (
        (Vector(target) - obj.location).to_track_quat("-Z", "Y").to_euler()
    )


for pos, power, size in [
    ((-90, -110, 180), 480000, 115),
    ((25, 120, 125), 550000, 100),
    ((140, -80, 70), 150000, 110),
]:
    bpy.ops.object.light_add(type="AREA", location=pos)
    lamp = bpy.context.object
    lamp.data.energy = power
    lamp.data.shape = "DISK"
    lamp.data.size = size
    aim(lamp, (0, 0, 20))
bpy.ops.object.camera_add(location=(90, -320, 230))
scene.camera = bpy.context.object
scene.camera.data.type = "ORTHO"
scene.camera.data.ortho_scale = 265
aim(scene.camera, (5, -12, 21))
scene.render.filepath = str(Path("docs/orbit.png").resolve())
bpy.ops.render.render(write_still=True)
