"""Run by the editor only in an isolated background Blender process."""
import bpy
import sys
import json
from pathlib import Path

out = Path(sys.argv[sys.argv.index("--")+1])
if len(sys.argv) > sys.argv.index("--")+2:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=sys.argv[-1])
scene = bpy.context.scene
# Blender Suns shine down local -Z. A tracked Sun exposes its position as
# the handle while the evaluated orientation also accounts for its target.
available_suns = [o for o in scene.objects if o.type == 'LIGHT' and o.data.type == 'SUN'
                  and not o.hide_render]
suns = [o for o in available_suns if o.get('pb_map_sun')]
if len(suns) > 1:
    raise ValueError('Only one Sun may have pb_map_sun enabled')
# A single renderable Sun is unambiguous. Preserve explicit selection for
# scenes with several Suns, and respect an explicit opt-out on the light.
if not suns and len(available_suns) == 1 and 'pb_map_sun' not in available_suns[0]:
    suns = available_suns
if suns:
    sun = suns[0].evaluated_get(bpy.context.evaluated_depsgraph_get())
    x, y, z = sun.matrix_world.col[2].xyz.normalized()
    if z > 0:
        scene['pb_sun'] = [x, z, -y]  # Blender Z-up to glTF Y-up, towards the light
    elif sun.get('pb_map_sun'):
        raise ValueError('Rotate the map Sun so it shines down onto the ground')
# Vertex paints in the yard already include the diffuse tint. Convert its procedural
# shaders to ordinary metallic/roughness materials on the temporary export copy.
if scene.get("map_id") == "hosepipe_hollow":
    converted = {}
    for obj in scene.objects:
        if obj.type != 'MESH' or 'Dye' not in obj.data.color_attributes:
            continue
        for slot in obj.material_slots:
            old = slot.material
            if not old or old in converted.values():
                continue
            if old not in converted:
                mat = bpy.data.materials.new(old.name + " - vertex")
                mat.use_nodes = True
                bs = mat.node_tree.nodes.get('Principled BSDF')
                orig = old.node_tree.nodes.get('Principled BSDF')
                for key in ('Roughness', 'Metallic'):
                    bs.inputs[key].default_value = orig.inputs[key].default_value
                bs.inputs['Base Color'].default_value = (1,1,1,1)
                mat.use_backface_culling = old.name.split()[0] not in ('Fescue', 'Bloom')
                converted[old] = mat
            slot.material = converted[old]
    # Vertex colors on bevelled flat-painted objects can lose alpha at a seam.
    # glTF output stays opaque.
    for obj in scene.objects:
        if obj.type in {'MESH','EMPTY','CURVE','FONT'}:
            obj['layer'] = obj.users_collection[0].name
params=dict(filepath=str(out), export_format='GLB', use_active_scene=True,
            use_visible=True, export_yup=True, export_apply=True,
            export_animations=False, export_skins=False, export_morph=False,
            export_extras=True, export_lights=False, export_cameras=False,
            export_vertex_color='ACTIVE', export_all_vertex_colors=False)
available = bpy.ops.export_scene.gltf.get_rna_type().properties.keys()
done = bpy.ops.export_scene.gltf(**{k:v for k,v in params.items() if k in available})
if 'FINISHED' not in done or not out.exists():
    raise RuntimeError("glTF export did not complete")
out.with_suffix('.json').write_text(json.dumps(dict(
    scale=scene.unit_settings.scale_length*100 if scene.unit_settings.system!='NONE' else 100,
    name=scene.name, mapId=scene.get('map_id',''))),encoding='utf8')

