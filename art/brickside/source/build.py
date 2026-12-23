import bpy, math, random, os, struct, json
import numpy as np
from pathlib import Path
from mathutils import Vector as V, Euler, Quaternion
from math import sin,cos,pi,tau,radians as rad,sqrt,atan2
root=Path(__file__).resolve().parents[1]
random.seed(2712)
U=random.uniform
pick=random.choice
assert bpy.app.background, 'Run in an isolated background process'
bpy.ops.wm.read_factory_settings(use_empty=True)
sc=bpy.context.scene
sc.name="Brickside"
win=bpy.context.window_manager.windows[0]
win.scene=sc
sc.unit_settings.system='METRIC'
sc.unit_settings.scale_length=.01
sc.unit_settings.length_unit='CENTIMETERS'
def layer(name):
 global col
 col=bpy.data.collections.new(name)
 sc.collection.children.link(col)
 return col
def obj(name,data,loc=(0,0,0),mat=None):
 o=bpy.data.objects.new(name,data)
 col.objects.link(o)
 o.location=loc
 if mat and data and not len(data.materials): data.materials.append(mat)
 return o
def rgb(c):
 return tuple(((int(c[i:i+2],16)/255+.055)/1.055)**2.4 for i in [0,2,4])+(1,)
def M(name,c,r=.48,metal=0):
 m=bpy.data.materials.new(name)
 m.diffuse_color=rgb(c)
 m.use_nodes=True
 p=m.node_tree.nodes.get('Principled BSDF')
 p.inputs['Base Color'].default_value=rgb(c)
 p.inputs['Roughness'].default_value=r
 p.inputs['Metallic'].default_value=metal
 return m
def geo(name,vs,fs,mat=None,smooth=False,loc=(0,0,0)):
 me=bpy.data.meshes.new(name)
 me.from_pydata(vs,[],fs)
 me.update()
 if smooth: me.polygons.foreach_set('use_smooth',np.ones(len(fs),dtype=bool))
 return obj(name,me,loc,mat)
from mathutils import Matrix
cache={}
def rot(o,a):
 if isinstance(a,Quaternion):o.rotation_mode='QUATERNION';o.rotation_quaternion=a
 elif isinstance(a,(float,int,np.floating)):o.rotation_euler[2]=a
 else:o.rotation_euler=a
 return o
def prefab(name,verts,faces,mat,loc,a,b,smooth=False,key=None):
 if key in cache: o=obj(name,cache[key],loc)
 else:
  o=geo(name,verts,faces,mat,smooth,loc)
  if key:cache[key]=o.data
 if b:
  mod=o.modifiers.new('Soft tooling','BEVEL')
  mod.width=b;mod.segments=2;mod.harden_normals=True
  mod.limit_method='ANGLE'
 return rot(o,a)
cube=[(i,j,k) for k in (-.5,.5) for j in (-.5,.5) for i in (-.5,.5)]
cf=[(0,2,3,1),(4,5,7,6),(0,1,5,4),(3,2,6,7),(2,0,4,6),(1,3,7,5)]
def box(name,p,d,m,b=.05,a=0):
 return prefab(name,[(x*d[0],y*d[1],z*d[2]) for x,y,z in cube],cf,m,p,a,b,key=('b',tuple(d),m))
def cyl(name,p,r,h,m,a=0,b=.04,n=24,r2=None):
 rt=r if r2 is None else r2
 vs=[(q*cos(t*tau/n),q*sin(t*tau/n),z) for z,q in ((-h/2,r),(h/2,rt)) for t in range(n)]
 fs=[(i,(i+1)%n,n+(i+1)%n,n+i) for i in range(n)]+[tuple(reversed(range(n))),tuple(range(n,n*2))]
 o=prefab(name,vs,fs,m,p,a,b,key=('c',r,h,m,n,rt))
 if not o.data.polygons[0].use_smooth and n>=12:
  for i in range(n):o.data.polygons[i].use_smooth=True
 return o
def align(a,b):return (V(b)-V(a)).to_track_quat('Z','Y')
def rod(name,a,b,r,m,n=12):
 return cyl(name,(V(a)+V(b))/2,r,(V(a)-V(b)).length,m,align(a,b),0,n)
def bar(name,a,b,w,m,h=None,bev=.04):
 return box(name,(V(a)+V(b))/2,(w,h or w,(V(a)-V(b)).length),m,bev,align(a,b))
def line(name,pts,r,m,bezier=False,res=2):
 c=bpy.data.curves.new(name,'CURVE')
 c.dimensions='3D';c.bevel_depth=r;c.bevel_resolution=res;c.use_fill_caps=True;c.resolution_u=16
 s=c.splines.new('BEZIER' if bezier else 'POLY')
 if bezier:
  s.bezier_points.add(len(pts)-1)
  for b,p in zip(s.bezier_points,pts):b.co=p;b.handle_left_type=b.handle_right_type='AUTO'
 else:
  s.points.add(len(pts)-1)
  for b,p in zip(s.points,pts):b.co=(*p,1)
 return obj(name,c,mat=m)
def ring(name,p,r,wire,m,a=0,n=40):
 o=line(name,[(r*cos(t*tau/n),r*sin(t*tau/n),0) for t in range(n)],wire,m)
 o.data.splines[0].use_cyclic_u=True;o.location=p
 return rot(o,a)
def ball(name,p,d,m,a=0,n=16):
 vs=[(cos(i*tau/n)*sin(j*pi/(n//2)),sin(i*tau/n)*sin(j*pi/(n//2)),-cos(j*pi/(n//2))) for j in range(1,n//2) for i in range(n)]
 l=len(vs);vs.extend([(0,0,-1),(0,0,1)])
 fs=[(j+i,j+(i+1)%n,j+(i+1)%n+n,j+i+n) for j in range(0,l-n,n) for i in range(n)]
 fs+=[(l,(i+1)%n,i) for i in range(n)]+[(l+1,l-n+i,l-n+(i+1)%n) for i in range(n)]
 o=prefab(name,vs,fs,m,p,a,0,True,('s',m,n));o.scale=d
 return o
def label(text,p,h,m,a=0):
 c=bpy.data.curves.new(text,'FONT');c.body=text;c.align_x=c.align_y='CENTER';c.size=h;c.extrude=.012;c.bevel_depth=.008
 return rot(obj('Print   /   '+text,c,p,m),a)
pine=[M('Cedar   /   '+str(i),c,.71) for i,c in enumerate(['b9773e','e5ab61','bd824e','d79953','f3c984'])]
iron=M("Oxidized iron","343339",.32,.72)
red=M("Enamel   /   vermilion","db3720",.33,.12)
gold=M("Safety yellow","ffb517",.36)
cream=M("Warm ivory","fff3ce")
rope=M("Braided jute","c58d4f",.83)
chrome=M("Cold rolled steel","b8c2c6",.25,.81)
brass=M("Brass","e3a245",.29,.69)
dark=M("Rubber","242429",.62)
blue=M("Pool blue","187fb1",.29)
navy=M("Blueprint","183957")
def group(name,p,a=0):
 e=obj(name,None,p);e.empty_display_size=.8;rot(e,a)
 return e
def bundle(e):
 for o in list(col.objects)[list(col.objects).index(e)+1:]:
  if not o.parent:o.parent=e



import sys
from collections import defaultdict
from math import hypot

sc['map_id']='brickside'
sc['playfield']=[300,180]
blocks=[]
def block(name,x,y,w,d,angle=0,shape='rect'):
 blocks.append(dict(name=name,x=x,z=-y,width=w,depth=d,angle=angle,shape=shape))
def disc(name,x,y,r):block(name,x,y,2*r,2*r,0,'circle')
def texture(m,scale,strength,dist,grain=(1,1,1)):
 nt=m.node_tree;n=nt.nodes;link=nt.links.new
 co=n.new('ShaderNodeTexCoord');co.location=(-940,-120)
 vec=n.new('ShaderNodeVectorMath');vec.operation='MULTIPLY';vec.inputs[1].default_value=grain;vec.location=(-742,-120)
 link(co.outputs['Object'],vec.inputs[0])
 tex=n.new('ShaderNodeTexNoise');tex.inputs['Scale'].default_value=scale;tex.inputs['Detail'].default_value=3;tex.inputs['Roughness'].default_value=.7
 tex.location=(-532,-120);link(vec.outputs[0],tex.inputs[0])
 bump=n.new('ShaderNodeBump');bump.location=(-225,-120)
 bump.inputs['Strength'].default_value=strength;bump.inputs['Distance'].default_value=dist
 link(tex.outputs[0],bump.inputs['Height']);link(bump.outputs[0],n.get('Principled BSDF').inputs['Normal'])
 return m
def felt(name,c):return texture(M('Tufted wool | '+name,c,.93),7,.52,.13,(1,1.48,1))
def enamel(n,c):return M(n,c,.285)
for m in pine:texture(m,2,.24,.095,(.08,1.7,2))
jade=enamel('Jade','0b897c');mint=enamel('Sea glass','70cec2');tomato=enamel('Tomato','f13f32')
yellow=enamel('Honey','ffc027');ebony=M('Lamp black','202835',.34)
white=M('Porcelain','fff5d9');denim=M('Indigo','304568')
leaf=M('Fir','196957');leaf2=M('Lime','87b231');leaf3=M('Spruce','2d9571')
pink=M('Melon','f78771')
ax=(pi/2,0,0);ay=(0,pi/2,0)
def star(name,x,y,z,r,m,a=0):
 return geo(name,[(r*(.47 if i%2 else 1)*cos(pi/2+a+i*pi/5),r*(.47 if i%2 else 1)*sin(pi/2+a+i*pi/5),0) for i in range(10)],[tuple(range(10))],m,False,(x,y,z))
def roundrect(x,y,w,h,r,n=12):
 return [(x+sx*(w*.5-r)+r*cos((i+j/n)*pi/2),y+sy*(h*.5-r)+r*sin((i+j/n)*pi/2)) for i,(sx,sy) in enumerate([(1,1),(-1,1),(-1,-1),(1,-1)]) for j in range(n+1)]
def circles(x,y,rx,ry,n=60):
 return [(x+rx*cos(i*tau/n),y+ry*sin(i*tau/n)) for i in range(n)]
def loop(name,pts,z,r,m):
 o=line(name,[(x,y,z) for x,y in pts],r,m);o.data.splines[0].use_cyclic_u=True;return o
def samples(pts,step,closed=True,start=0):
 d=start
 for a,b in zip(pts,pts[1:]+([pts[0]] if closed else [])):
  u=b[0]-a[0];v=b[1]-a[1];length=hypot(u,v)
  while d<length:
   yield a[0]+d*u/length,a[1]+d*v/length,atan2(v,u)
   d+=step
  d-=length


coal=M('Black oxide','272a29',.51,.32); charcoal=M('Charcoal','262626',.69)
steel=M('Anodized steel','6e767b',.33,.68); bare=M('Bare steel','b3ae9d',.27,.68)
glass=M('Smoked glass','1f353d',.16,.39)
ivory=M('Bone','e0dbbf',.56)
rubber=M('Tyres','282728',.73)
safety=M('Caution paint','e79820',.43,.22)
burnt=M('Signal orange','d65b24',.42,.24)
boxes=[]
for m in boxes+[coal,burnt,safety]:texture(m,1.79,.27,.084)
layer('01   /   Brickside • neoprene terrain')
# Sample the source print into an engine-friendly attribute. The Blender shader retains the full print.
im=bpy.data.images.load(str(root/'source'/'map-print.jpg'));im.pack()
W,H=im.size[:];pixels=np.empty(W*H*4,dtype=np.float32)
im.pixels.foreach_get(pixels);pixels=pixels.reshape(H,W,4)
mat=texture(M('Sublimation print • textile','ffffff',.91),13,.37,.083,(1,1.26,1))
tree=mat.node_tree;bs=tree.nodes.get('Principled BSDF')
img=tree.nodes.new('ShaderNodeTexImage');img.image=im;img.location=(-801,372)
# Pass through a vector node. The engine consumes vertex color, not a second tint.
mult=tree.nodes.new('ShaderNodeVectorMath');mult.operation='SCALE';mult.inputs['Scale'].default_value=1.0;mult.location=(-370,321)
tree.links.new(img.outputs[0],mult.inputs[0]);tree.links.new(mult.outputs[0],bs.inputs[0])
# Use an untextured white shader for glTF and the high-resolution print for Cycles.
out=tree.nodes['Material Output'];out.target='CYCLES'
export_bs=tree.nodes.new('ShaderNodeBsdfPrincipled');export_bs.location=(0,-560)
export_bs.inputs['Base Color'].default_value=(1,1,1,1);export_bs.inputs['Roughness'].default_value=.9
export_out=tree.nodes.new('ShaderNodeOutputMaterial');export_out.location=(340,-560);export_out.target='ALL'
attr=tree.nodes.new('ShaderNodeVertexColor');attr.layer_name='Dye';attr.location=(-240,-560)
tree.links.new(attr.outputs['Color'],export_bs.inputs['Base Color'])
tree.links.new(export_bs.outputs[0],export_out.inputs['Surface'])
export_out.is_active_output=True;out.is_active_output=True;tree.nodes.active=img
nx,ny=925,565
x=np.linspace(-154,154,nx);y=np.linspace(-94,94,ny)
u,v=np.meshgrid(x,y)
verts=np.stack((u,v,np.zeros_like(u)-.029),axis=-1).reshape(-1,3).astype('f')
idx=np.arange((ny-1)*nx,dtype=np.int32).reshape(ny-1,nx)[:,:-1].ravel()
faces=np.stack((idx,idx+1,idx+nx+1,idx+nx),axis=-1).reshape(-1)
me=bpy.data.meshes.new('Printed neoprene • 2.5 mm samples')
me.vertices.add(len(verts));me.vertices.foreach_set('co',verts.ravel())
me.loops.add(len(faces));me.loops.foreach_set('vertex_index',faces)
me.polygons.add(len(idx));me.polygons.foreach_set('loop_start',np.arange(len(idx),dtype='i')*4)
me.update()
ob=obj('Midtown • printed play mat',me,mat=mat)
uv=me.uv_layers.new(name='Print');uv.data.foreach_set('uv',np.ascontiguousarray(verts[faces,:2]/[308.,188.]+.5,dtype='f').ravel())
c=me.color_attributes.new(name='Dye',type='FLOAT_COLOR',domain='POINT')
colors=pixels[np.linspace(0,H-1,ny,dtype=int)[:,None],np.linspace(0,W-1,nx,dtype=int)]
colors[:,:,:3]=np.where(colors[:,:,:3]<.04045,colors[:,:,:3]/12.92,((colors[:,:,:3]+.055)/1.055)**2.4)
c.data.foreach_set('color',colors.astype('f').ravel());me.update()
del pixels,faces,verts,idx,colors,u,v
box('3 mm backing',(0,0,-.237),(308,188,.389),rubber,.12)
loop('Stitched hem',roundrect(0,0,308,188,.43),-.13,.28,charcoal)
# Batch small details on local origins to keep object count practical.
def batch(name,items,m,b=0):
 if not items:return
 vs=[];fs=[]
 for part in items:
  (x,y,z),(dx,dy,dz)=part[:2]
  q=Euler(part[2] if isinstance(part[2],tuple) else (0,0,part[2])).to_matrix() if len(part)>2 else None
  ix=len(vs)
  for i,j,k in cube:
   p=(i*dx,j*dy,k*dz);u,v,w=(q@V(p) if q else p)
   vs.append((x+u,y+v,z+w))
  fs.extend(tuple(ix+i for i in f) for f in cf)
 return prefab(name,vs,fs,m,(0,0,0),0,b)
for file in ['details','room','navigation','render']:
 mod=root/'source'/(file+'.py')
 if mod.exists():exec(compile(mod.read_text(encoding='utf8'),str(mod),'exec'))



