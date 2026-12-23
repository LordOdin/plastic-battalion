
layer('11   /   Photography')
sc.world=bpy.data.worlds.new('Daylight')
sc.world.use_nodes=True
bg=sc.world.node_tree.nodes.get('Background')
bg.inputs[0].default_value=(.64,.79,1,1);bg.inputs[1].default_value=.69
def lamp(name,kind,loc,color,power):
 m=bpy.data.lights.new(name,kind);m.color=rgb(color)[:3];m.energy=power
 o=obj(name,m,loc);rot(o,align((0,0,0),loc));return m
sun=lamp("Map Sun","SUN",(-82,127,171),"ffe3b4",4.25);sun.angle=.063
key_light=bpy.data.objects['Map Sun']
key_light['pb_map_sun']=True
aim=obj("Sun target",None)
aim.empty_display_size=2
track=key_light.constraints.new('DAMPED_TRACK')
track.target=aim
track.track_axis='TRACK_NEGATIVE_Z'
sky=lamp("Window","AREA",(-84,40,164),"fff2df",135000);sky.shape='DISK';sky.size=125
bounce=lamp("Warm floor","AREA",(130,-145,122),"ffdfc3",175000);bounce.size=145
def camera(name,p,aim,lens,ortho=False,dof=0):
 c=bpy.data.cameras.new(name);o=obj(name,c,p);rot(o,align(aim,p))
 if ortho:c.type='ORTHO';c.ortho_scale=lens
 else:c.lens=lens
 c.clip_start=.12;c.clip_end=2100
 if dof:
  c.dof.use_dof=True;c.dof.focus_distance=(V(aim)-V(p)).length;c.dof.aperture_fstop=dof
 return o
main=camera('01 • Brickside',(0,-288,356),(0,8,2),365,True)
above=camera('02 • Route plan',(0,0,421),(0,0,0),350,True)
above.rotation_mode='XYZ';above.rotation_euler=(0,0,0)
room=camera('03 • Afternoon',(86,-337,249),(0,18,8),34)
close=camera('04 • Orbit cinema',(12,-25,19),(0,23,12),28,False,.086)
plane=camera('05 • Fountain plaza',(27,-65,14),(0,-22,5),31,False,.084)
sc.camera=main
sc.render.engine='CYCLES';sc.cycles.samples=48;sc.cycles.use_denoising=True
sc.cycles.max_bounces=6;sc.cycles.diffuse_bounces=3
sc.view_settings.view_transform="AgX";sc.view_settings.look='AgX - Medium High Contrast'
sc.render.resolution_x=3200;sc.render.resolution_y=1800;sc.render.resolution_percentage=100
sc.render.image_settings.file_format='PNG';sc.render.image_settings.color_mode='RGB'
sc.render.filepath='//previews/Brickside.png'
for o in sc.objects:
 o['layer']=o.users_collection[0].name
 if o.type=='MESH' and len(o.data.materials)==1:o.data.materials[0].use_backface_culling=True
for a in win.screen.areas:
 if a.type=='VIEW_3D':
  s=a.spaces.active;s.clip_end=3000;s.clip_start=.1
  s.shading.type='SOLID';s.shading.color_type='TEXTURE';s.shading.show_cavity=True;s.shading.cavity_type='WORLD'
  s.shading.show_shadows=True;s.shading.shadow_intensity=.27;s.overlay.show_overlays=False
  s.region_3d.view_rotation=Euler((rad(35),0,rad(5))).to_quaternion()
  s.region_3d.view_location=(0,6,2);s.region_3d.view_distance=222;s.region_3d.view_perspective='ORTHO'
sc['blockers']=len(blocks)
bpy.context.preferences.filepaths.save_version=0
print('SCENE',len(sc.objects),'BLOCKERS',len(blocks))
args=sys.argv[sys.argv.index('--')+1:]
if 'save' in args:
 bpy.ops.wm.save_as_mainfile(filepath=str(root/'Brickside.blend'),compress=True)
if len(args):
 prefs=bpy.context.preferences.addons['cycles'].preferences
 prefs.compute_device_type='OPTIX';prefs.get_devices()
 for d in prefs.devices:d.use=d.type=='OPTIX'
 sc.cycles.device='GPU' if any(d.use for d in prefs.devices) else 'CPU'
for token in args:
 if token=='save':continue
 idx,name,w,h,q=token.split(',')
 sc.camera=[main,above,room,close,plane][int(idx)]
 sc.render.resolution_x=int(w);sc.render.resolution_y=int(h);sc.cycles.samples=int(q)
 sc.render.filepath=str(root/'previews'/(name+'.png'));bpy.ops.render.render(write_still=True)







