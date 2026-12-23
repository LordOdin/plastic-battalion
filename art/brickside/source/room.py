
layer('07   /   Oak boards and plaster')
def wood(name,c):
 m=texture(M(name,c,.51),.79,.23,.083,(.065,1.22,2))
 nt=m.node_tree;bs=nt.nodes.get('Principled BSDF')
 tex=next(n for n in nt.nodes if n.type=='TEX_NOISE')
 ramp=nt.nodes.new('ShaderNodeValToRGB');ramp.location=(-232,326)
 for v,q in zip(ramp.color_ramp.elements,[.26,.67]):
  v.position=q;v.color=tuple(i*(.59 if q<.5 else 1.31) for i in rgb(c)[:3])+(1,)
 nt.links.new(tex.outputs[0],ramp.inputs[0]);nt.links.new(ramp.outputs[0],bs.inputs['Base Color']);return m
woodtones=[wood('Smoked oak '+str(i),c) for i,c in enumerate(['916345','875633','a06f49','7b5035','805336','97673e','ad8058'])]
walnut=wood('Black walnut','603c27')
birch=wood('Birch ply','bd8d61')
plaster=texture(M('Blue plaster','747e81',.93),.75,.12,.068)
trim=M('Window trim','c3bca8',.53)
for j in range(36):
 y=-217+j*12
 p=-285
 while p<283:
  d=min(283-p,U(52,148))
  box('Parquet',(p+d/2,y,-1.397),(d-.048,11.96,1.93),pick(woodtones),.057)
  p+=d
for s in [-1,1]:
 box('Side wall',(s*269,0,122),(8,396,250),plaster,.1)
 box('Skirting',(s*264,0,5.4),(2,396,12),trim,.09)
box('Sill wall',(0,187,29),(540,10,61),plaster)
box('Skirting',(0,180,5.5),(530,4,12),trim,.17)
box('Sill',(-87,178,60),(247,16,4.65),trim,.24)
for x,w in [(-237,66),(151,238)]:box('Window reveal',(x,187,147),(w,10,185),plaster)
for x in [-203,-127,-46,31]:box('Mullion',(x,184,146),(4.5,7,178),trim,.18)
for j in range(12):
 box('Venetian slat',(-86,174,72+j*14),(236,5.56,.39),trim,.12,(-.32,0,0))
for x in [-186,-87,14]:rod('Pull cord',(x,172,64),(x,172,235),.14,ivory)
# Doors on the left and rear give the daylight a natural falloff.
layer('08   /   Bed • stonewashed linen')
slate=texture(M('Washed indigo','34414b',.9),5,.34,.19,(1,2.1,1))
bluegrey=texture(M('French blue ticking','606e79',.9),5,.35,.18)
pillow=texture(M('Linen','c4baa8',.89),6,.49,.175)
plaid=texture(M('Blanket • charcoal','343435',.89),4,.37,.23)
box('Bed base',(-212,2,13),(96,216,17),walnut,1.1)
box('Board',(-212,107,39),(97,7,83),walnut,1.48)
box('Pocket sprung mattress',(-212,0,31.2),(94,207,22.5),pillow,4.41)
for x in [-251,-173]:
 for y in [-94,94]:box('Leg',(x,y,4.4),(8,8,12),walnut,.7)
def cloth(name,vs,mats,pickmat,thickness):
 n=len(vs);k=len(vs[0]);f=[];ms=[]
 for i in range(n-1):
  for j in range(k-1):
   u=i*k+j;f.append((u,u+k,u+k+1,u+1));ms.append(pickmat(i,j))
 o=geo(name,[p for row in vs for p in row],f,mats[0],True)
 for mat in mats[1:]:o.data.materials.append(mat)
 o.data.polygons.foreach_set('material_index',np.array(ms,dtype='i'))
 mod=o.modifiers.new('Hem and loft','SOLIDIFY');mod.thickness=thickness
 return o
def linen(u,v):
 edge=max(0,abs(u)-42)
 bottom=max(0,-v-98)
 fold=1.04*sin(.38*v+sin(.087*u))+.7*sin(u*.75+.18*v)+1.17*cos(.17*u+.19*v)+.63*sin(.113*u-.27*v)
 x=-211+np.sign(u)*(min(abs(u),42)+7*math.tanh(edge/7))
 y=max(v,-98)-8*math.tanh(bottom/8)
 z=50.4+fold+2.74*sin(u*.096+v*.052)+1.38*cos(v*.18)
 z-=edge-6*math.tanh(edge/6)+bottom-7*math.tanh(bottom/7)
 z+=3.7*math.exp(-((v-47)/6)**2)
 x+=min(edge/7,1)*(1.52*sin(.31*v+z*.08)+.76*cos(.66*v+.1*z))
 y+=min(bottom/6,1)*fold+1.64*sin(.14*u)
 return x,y,z
cloth('Pinstripe duvet',[[linen(u,v) for v in range(-121,56)] for u in range(-73,75)],[slate,bluegrey],lambda i,j: int(j%30 in [4,6] or j>164),1.32)
for i in [0,1]:
 o=box('Pillow',(-216+8*i,79-i*8,48+7*i),(76,42,12.5),pillow if i else bluegrey,5.86,(.09,-.073,-.13+i*.19))
 o.modifiers[0].segments=6
throw=[]
for i,u in enumerate(range(-64,89)):
 row=[]
 for j in range(54):
  x,y,z=linen(u,-89+j+.061*u)
  row.append((x+min(3.71,max(u-41,0)*.24)+.6*sin(.57*j),y+.63*sin(.15*i),z+4.91+1.98*sin(.28*j+.6*sin(.11*i))+.69*cos(u*.48+j*.09)))
 throw.append(row)
cloth('Wool throw • windowpane',throw,[plaid,pillow,bluegrey],lambda i,j:1 if j in (6,8,44,46) else int(i%16==0)*2,.65)
# Drawer chest and a project desk
layer('09   /   Study')
for x in [-132,-47]:
 for y in [122,162]:box('Plinth',(x,y,4),(6,6,9),coal)
box('Drawer unit',(-89,143,31),(100,48,51),walnut,.82)
for j in range(3):
 box('Drawer front',(-89,118.44,14.59+j*16.53),(97.87,2.16,15.91),woodtones[2],.35)
 for x in [-114,-64]:
  box('Leather pull',(x,116.11,15.51+j*16.53),(14.3,2.6,1.76),coal,.27)
box('Top',(-89,143,57.62),(103,51,3.51),birch,.62)
box('Desk top',(93,150,73),(155,61,4.7),birch,.575)
for x in [22,164]:
 for y in [125,172]:box('Powder coated frame',(x,y,35),(4.2,4.2,71),coal,.38)
 box('Foot',(x,148,.82),(5.46,54,2.12),ebony,.46)
 box('Rail',(x,148,68),(4.22,52,5.67),coal,.17)
box('Monitor foot',(95,158,76.48),(34,21,1.95),iron,.4)
box('Monitor arm',(95,161,90),(6,5,27),coal,.45)
box('Monitor',(95,155,104),(71,3.97,42),rubber,.82)
box('LCD',(95,152.88,104.6),(69,.43,39.41),glass,.34)
box('Keyboard',(93,133,76.73),(42.8,14.11,2.52),ebony,.72)
batch('PBT keycaps',[((73+i*1.91,127.8+j*1.91,78.34),(1.78,1.78,1.13)) for i in range(22) for j in range(6)],steel,.12)
ball('Mouse',(126,132,77.66),(3.56,6.27,2.56),coal)
for x in [45,146]:
 box('Studio monitor',(x,154,87),(16,18,23),coal,.84)
 for z,r in [(83,5.91),(94,2.86)]:
  cyl('Surround',(x,144.93,z),r,.96,rubber,ax)
  cyl('Cone',(x,144.37,z),r*.84,.29,iron,ax)
  ball('Dust cap',(x,144.06,z),(.47*r,.13*r,.47*r),ebony)
for i in range(6):
 box('Storage box',(184,70,5+i*9),(49,53,8.68),pick([walnut,coal,woodtones[2]]),.79)
 box('Recessed pull',(184,43,5+i*9),(13,.99,1.81),steel,.28)



layer('10   /   Desktop and hobby supplies')
def books(x,y,z,a,n):
 e=group('Paperbacks',(x,y,z),a)
 for i in range(n):
  c=[indigo,sage,rust,dune,coal][i%5]
  w=U(19,26);h=U(13.2,18.4);az=U(-.105,.105)
  b=group('Paperback',(0,0,i*2.81),az)
  for k in [0,2.57]:box('Board cover',(0,0,k+.11),(w,h,.22),c,.06)
  box('Paper',(0,0,1.4),(w-.35,h-.23,2.47),pillow,.067)
  box('Spine',(0,-h/2,1.39),(w,.43,2.72),c,.11)
  label(['METRO ATLAS','CITY LIGHTS','THE BIG SKY','FLIGHT','A HISTORY OF TYPE'][i%5],(0,-h/2-.25,1.4),1.25,ivory,ax)
  bundle(b)
 bundle(e)
books(-120,140,59.4,.12,4)
books(181,62,53.7,-.23,3)
books(161,-25,-.38,.16,3)
books(-26,112,-.38,.12,3)
# Loose headphone lead, hinged headband and turned ear cups
e=group('Studio headphones',(67,-107,0),.24)
for i in [-1,1]:
 for r,z,h,m in [(4.84,.78,1.92,charcoal),(5.15,2.26,1.81,rubber),(4.89,3.4,1.08,coal),(3.98,4.1,.64,iron)]:
  cyl('Ear cup',(5.61*i,-4,z),r,h,m,0,.41,36)
 ring('Aluminium rim',(5.61*i,-4,4.17),3.37,.15,bare)
 cyl('Baffle',(5.61*i,-4,4.39),2.91,.27,rubber)
 for j in range(5):box('Vent',(5.61*i-1.4+.7*j,-4,4.57),(.18,3,.09),iron)
 box('Hinge',(9.8*i,-1.9,2.82),(2.65,4.61,2.48),coal,.6)
for z in [1.53,3.95]:
 line('Headband spring',[(10.3*cos(a),13.01*sin(a),z) for a in np.linspace(0,pi,42)],.39,steel)
for z in [1.7,2.65,3.58]:
 line('Headband',[(10.46*cos(a),13.28*sin(a),z) for a in np.linspace(.29,pi-.29,41)],1.02,charcoal)
bundle(e)
line('Audio lead',[(60,-112,1),(52,-117,-.17),(31,-111,-.17),(14,-108,-.17),(7,-115,-.17),(26,-119,-.17),(46,-130,-.17)],.16,coal,True)
line('Desk cable',[(94,163,92),(95,177,77),(107,180,53),(111,168,5),(136,146,-.12),(160,157,.16)],.47,coal,True)
# Storage tray
e=group('Parts box',(124,-111,-.36),-.13)
box('Floor',(0,0,.49),(41,23,.91),dune)
for i in [-1,1]:
 box('Wall',(20*i,0,4.52),(1.09,22.68,9.15),walnut)
 box('Wall',(0,11.18*i,4.52),(41,.95,9.15),walnut)
for k in range(4):
 for i in range(5):
  for j in range(5):
   start('Spare brick',-15+i*7.46,-8.07+j*4.08,1.06+k*2.27,U(-.108,.108))
   B(0,0,0,4*P,2*P,1.96,pick([scarlet,indigo,savoy,dune,slab,forest,sage,bone]),True);end()
bundle(e)
# Study lamp
cyl('Desk light foot',(-56,143,60.19),7,1.51,coal)
rod('Lamp arm',(-56,143,60.48),(-48,143,81.78),.68,iron)
rod('Lamp arm',(-48,143,81.78),(-68,140,92.33),.68,iron)
cyl('Deep shade',(-69.24,139,87.59),7.63,10.41,sage,(-.32,.31,0),.4,36,2.65)
for i in range(4):box('Postcard',(181,181,110+i*17),(20,.2,13),[dune,slab,sage,ivory][i],.05,(0,U(-.14,.14),0))

