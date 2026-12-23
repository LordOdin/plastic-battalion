from math import floor
# Brick pitch in scene centimetres.
P=1.64
rust=enamel('Vermilion ABS','b53c29');sienna=enamel('Clay ABS','cb6a43')
indigo=enamel('Navy ABS','254368');sage=enamel('Mineral ABS','317876')
dune=enamel('Sand ABS','cbac75');bone=enamel('Limestone ABS','ead9b2')
ash=enamel('Basalt ABS','555d62');slab=enamel('Paver ABS','9a9b90')
savoy=enamel('Buttercup ABS','eab025');scarlet=enamel('Signal ABS','d72721')
blueglass=enamel('Acrylic glazing','244856');skyglass=enamel('Tinted ABS','49788b')
forest=enamel('Conifer','276340');grass=enamel('Meadow','709448')
trunk=enamel('Bark','6f4834')
lampglass=M('Warm filament','ffe8a6',.34)
shader=lampglass.node_tree.nodes['Principled BSDF']
shader.inputs['Emission Color'].default_value=rgb('ffbb55');shader.inputs['Emission Strength'].default_value=2.4
sign=M('Neon • amber','ff8a38',.3);sign.node_tree.nodes['Principled BSDF'].inputs['Emission Color'].default_value=rgb('ff6626');sign.node_tree.nodes['Principled BSDF'].inputs['Emission Strength'].default_value=2.8
def start(n,x,y,z=0,a=0):
 global g,parts,tops
 g=group(n,(x,y,z),a)
 parts=defaultdict(list);tops=defaultdict(list)
def B(x,y,z,w,d,h,m,stud=False,a=0):
 parts[m].append(((x,y,z+h/2),(w-.028,d-.028,h-.018),a))
 if stud:
  for i in range(round(w/P)):
   for j in range(round(d/P)):
    dx=P*(i-(round(w/P)-1)/2);dy=P*(j-(round(d/P)-1)/2)
    tops[m].append((x+dx*cos(a)-dy*sin(a),y+dx*sin(a)+dy*cos(a),z+h))
def end():
 for m,v in parts.items():batch('Bricks | '+m.name,v,m,.054)
 for m,l in tops.items():
  vs=[];fs=[];n=12
  for x,y,z in l:
   k=len(vs)
   for h,r in [(-.029,.476),(.296,.476),(.366,.414)]:
    vs.extend([(x+r*cos(tau*i/n),y+r*sin(tau*i/n),z+h) for i in range(n)])
   for j in [k,k+n]:
    fs.extend([(j+i,j+(i+1)%n,j+n+(i+1)%n,j+n+i) for i in range(n)])
   fs.append(tuple(range(k+2*n,k+3*n)))
  geo('Studs | '+m.name,vs,fs,m)
 bundle(g)
def plaque(s,x,y,z,h,m):
 label(s,(x,y,z),h,m,ax)
def course(x,y,z,w,d,h,m):
 for j in range(h):
  u=-w/2
  while u<w/2-.004:
   q=min(P*(2 if j%2 and u==-w/2 else 4),w/2-u)
   B(x+u+q/2,y,z+j*1.48,q,d,1.48,m)
   u+=q
def pane(x,y,z,w,h,frame,m,shutters=False):
 B(x,y,z,w,1.04,h,frame)
 B(x,y-.53,z+.32,w-.74,.43,h-.64,m)
 B(x,y-.82,z+.18,.26,.21,h-.36,frame)
 B(x,y-.82,z+h*.68,w-.46,.21,.24,frame)
 B(x,y-.41,z-.45,w+.84,1.89,.53,frame)
 if shutters:
  for s in [-1,1]:B(x+s*(w*.5+.49),y-.44,z,.85,.81,h,indigo)
def hvac(x,y,z):
 B(x,y,z,5.86,4.54,1.52,slab)
 for i in range(7):B(x-2.44+i*.8,y,z+1.48,.4,3.76,.28,ash)
def storefront(x,y,name,m,fr,trim,floors=1,width=16,idx=0):
 w=P*width;d=P*11;front=-d*.5
 start(name,x,y)
 B(0,0,0,w+3.28,d+4.92,.59,ash,True)
 B(0,0,.58,w,d,1.54,fr)
 course(0,0,2.08,w,d,5,m)
 for j in range(3):
  k=(j-1)*w*.31
  pane(k,front-.21,2.4,w*.265,6.71,fr,pick([blueglass,skyglass,blueglass]))
  if j==1:
   B(k,front-1.22,.69,4.32,1,7.65,trim)
   B(k,front-1.79,2.76,3.24,.22,4.89,blueglass)
   B(k,front-2.21,3.46,.41,.44,1.62,bare)
 for s in [-1,1]:
  for j in [-1,0,1]:
   B(s*w/2,j*5.6,2.32,1.08,4.71,6.37,fr)
   B(s*(w/2+.54),j*5.6,2.77,.36,4.06,5.56,blueglass)
   B(s*(w/2+.81),j*5.6,2.79,.29,.35,5.55,fr)
 B(0,0,9.41,w+.98,d+1.18,.98,fr,True)
 B(0,front-1,9.42,w-.48,1.5,3.69,trim)
 plaque(name,0,front-1.81,11.36,2.68,ivory)
 for j in range(width):
  B((j-(width-1)/2)*P,front-2.5,8.81,P,4.05,.58,trim if j%2 or idx==1 else bone,True)
  B((j-(width-1)/2)*P,front-4.34,7.91,P,.48,.92,trim if j%2 or idx==1 else bone)
 h=10.4
 for j in range(floors):
  course(0,0,h,w,d,6,m)
  for i in [-1,0,1]:pane(i*w*.308,front-.31,h+2.37,4.71,5.48,fr,pick([skyglass,blueglass,blueglass,lampglass]),idx==2)
  for s in [-1,1]:
   for u in [-5.2,0,5.2]:
    B(w*.5*s,u,h+1.77,.73,4.1,5.94,fr);B((w*.5+.46)*s,u,h+2.18,.38,3.42,5.1,skyglass)
    B((w*.5+.69)*s,u,h+2.19,.34,.26,5.08,fr)
  h+=8.88;B(0,0,h,w+.81,d+.91,.74,fr);h+=.74
 B(0,0,h,w+1.64,d+1.64,.75,trim)
 B(0,0,h+.75,w,d,.63,ash,True)
 for s in [-1,1]:
  B(0,s*5*P,h+1.35,w,P,1.33,fr,True)
  B(s*(w/2-.82),0,h+1.35,P,9*P,1.33,fr,True)
 hvac(w*.21,2,h+1.66)
 if idx==1:
  for i in range(3):B(-6+i*3.5,-.6,h+1.63,3.24,7.79,.5,indigo)
 if idx==2:
  for s in [-1,1]:
   B(-5.4+s*2.4,1,h+1.71,.75,5.62,5.21,iron)
  cyl('Water tank',(-5.4,1,h+9.28),3.94,6.44,trunk,0,.12,16)
  for k in [7,9,11.7]:ring('Hoop',(-5.4,1,h+k),3.92,.17,ash,n=16)
  cyl('Tank cap',(-5.4,1,h+13.45),4.52,2.12,ash,0,.04,12,.51)
 end();block(name,x,y-1.02,w+3.27,d+6.79)
layer('02   /   Market Street')
storefront(-64,31,'D E L I',sienna,bone,forest,1,16,2)
storefront(64,31,'B O O K S',sage,bone,indigo,2,16,1)
storefront(-64,-30,'G A R A G E',rust,dune,ebony,0,16,1)
storefront(64,-30,'C O F F E E',dune,ivory,rust,1,16,0)
layer('03   /   Orbit • art deco movie house')
start('Orbit • premiere screen',0,32)
B(0,0,0,39.36,24.6,.72,ash,True)
course(0,0,.71,36.08,19.68,14,sienna)
for i in [-1,1]:
 x=i*14
 B(x,-10.35,.74,6.57,3.28,21.96,indigo,True)
 for j in [-1,1]:B(x+2.62*j,-12,1,1.08,1.06,20.31,bone)
 B(x,-12.19,3.16,4.11,.74,5.69,savoy)
 B(x,-12.61,3.68,3.48,.22,4.71,ebony if i<0 else sage)
 plaque('IX' if i<0 else 'GO',x,-12.76,6.53,2.56,ivory)
 for j in range(3):B(x,-12.28,14.77+j*1.63,5.11,.63,.54,savoy)
 for k in range(5):
  B(i*18.06,-7.22+k*3.6,.86,1.41,1.6,20.72,dune,True)
for i in range(5):
 x=(i-2)*3.97
 B(x,-10.57,.82,3.88,1.55,8.57,indigo)
 B(x,-11.47,2.26,3.37,.32,6.64,blueglass)
 B(x,-11.69,4.17,3.39,.22,.32,brass)
for k,m in enumerate([rust,ivory,scarlet]):
 B(0,-12.9,9.34+k*.66,25.93,9.4,.69,m)
B(0,-16.71,11.31,25.5,1.67,3.9,lampglass)
plaque('N O W    S H O W I N G',0,-17.61,13.4,1.91,ebony)
B(0,-12.95,15.17,26.5,9.81,.77,rust,True)
for i in range(18):
 for h in [10.93,15.61]:ball('Bulb',(-12.14+i*1.43,-17.91,h),(.254,.254,.254),lampglass,n=8)
for i in range(4):B(0,-10.26,15.7+i*2.33,23-i*2.51,3.28,2.35,bone,True)
B(0,-12.1,16.4,21.34,1.98,6.82,indigo)
plaque('O R B I T',0,-13.17,19.81,4.43,sign)
B(0,0,21.43,37.72,21.32,.74,indigo)
B(0,0,22.16,36.08,19.68,.66,ash,True)
for s in [-1,1]:B(s*17.22,0,22.76,P,19.68,1.47,bone,True)
B(0,9.02,22.76,32.8,P,1.47,bone,True)
for x in [-11,-4]:hvac(x,1,23.24)
B(8,1,23.19,8.2,8.2,2.88,indigo,True)
for j in range(4):B(5.68+j*1.59,1,26,1.42,7.31,.49,skyglass)
end();block('Cinema',0,29,39.5,30.1)


layer('04   /   Civic square')
start('Mercer clock • market hall',0,81)
B(0,0,0,44.28,16.4,.73,ash,True)
for s in [-1,1]:
 course(13.12*s,0,.73,13.12,13.12,9,rust)
 for i in [-1,1]:
  pane(13.12*s+i*3.12,-6.91,3.48,4.21,7.6,ivory,blueglass)
 for j in range(4):B(13.12*s,0,14.04+j*1.27,14.76,14.76-j*3.28,1.31,indigo,True)
course(0,0,.72,13.12,14.76,21,sienna)
for s in [-1,1]:
 for t in [-1,1]:
  B(5.74*s,6.56*t,.74,2.46,2.46,31,bone,True)
for z in [1.33,13.81,21.11,31.65]:B(0,0,z,14.76,16.4,1.23,bone,True)
pane(0,-7.51,1.5,5.95,8.84,bone,trunk)
for i in [-1,0,1]:pane(i*3.04,-7.53,15.25,2.73,5.19,bone,blueglass)
for a in [0,pi/2,pi,-pi/2]:
 x,y=sin(a),-cos(a)
 cyl('Clock bezel',(7.63*x,8.04*y,26.91),4.44,.83,indigo,(pi/2,0,a),.13,36)
 cyl('Enamel dial',(8.11*x,8.52*y,26.91),3.91,.24,ivory,(pi/2,0,a),.05,36)
 for j in range(12):
  r=j*tau/12
  box('Index',(8.29*x+cos(a)*sin(r)*3.28,8.7*y+sin(a)*sin(r)*3.28,26.91+cos(r)*3.28),(.27,.23,.72),ebony,.04,(0,r,a))
 for l,r in [(1.95,-1.04),(2.91,.98)]:
  rod('Hand',(8.41*x,8.83*y,26.91),(8.41*x+l*sin(r)*cos(a),8.83*y+l*sin(r)*sin(a),26.91+l*cos(r)),.21,ebony)
for j in range(5):B(0,0,32.86+1.53*j,16.4-3.28*j,16.4-3.28*j,1.58,forest,True)
cyl('Finial',(0,0,41),.34,4,brass)
ball('Finial',(0,0,43.42),(.87,)*3,brass)
end();block('Clock hall',0,81,44.3,17.8)
# Fountain plaza
start('Broadway fountain',0,-31)
pool=enamel('Turquoise acrylic','31aebe')
for r,z,h,m in [(12,.28,.69,slab),(10.77,1.02,1.04,bone),(9.45,1.55,.41,pool),(4.12,2.08,1.29,ash),(2.43,4.02,3.56,ivory),(5.1,5.87,.76,bone),(4.33,6.27,.33,pool),(1.52,7.68,2.87,ivory),(2.85,9.18,.67,bone)]:
 cyl('Octagon',(0,0,z),r,h,m,pi/12,.079,12)
for i in range(12):
 a=tau*i/12
 B(cos(a)*10.11,sin(a)*10.11,1.55,P,P,.43,bone,True,a)
 line('Crystal spray',[(cos(a)*u,sin(a)*u,h) for u,h in [(2,9.38),(3.12,10.31),(4.4,9.38),(5.73,5.48),(6.48,1.64)]],.197,mint,True)
ball('Silver globe',(0,0,11.3),(1.89,)*3,brass)
end();disc('Fountain',0,-31,12.1)
def bench(x,y,a):
 start('Park bench',x,y,0,a)
 for i in [-3,3]:B(i,0,0,.81,3.4,1.72,ebony);B(i,1.36,0,.81,.71,4.94,ebony)
 for j in [-1,0,1]:B(0,j,1.53,9.6,.92,.61,trunk)
 for j in [3.04,4.23]:B(0,1.16,j,9.62,.73,.99,trunk)
 end();block('Bench',x,y,9.7,3.42,a)
for s in [-1,1]:
 bench(16.1*s,-31,-s*pi/2);bench(17*s,10.8,pi)
 bench(s*132,42*s,.02)
def tree(x,y,h=1):
 start('Linden',x,y)
 B(0,0,0,6.56,6.56,.74,grass,True)
 B(0,0,.72,2.28,2.28,7*h,trunk)
 a=pick([leaf2,leaf3,forest,grass]);b=pick([forest,leaf,grass]);c=pick([a,grass,leaf2])
 B(0,0,5*h,6*P,4*P,3.3,b,True)
 B(0,0,5*h,4*P,6*P,3.3,b,True)
 B(0,0,5*h+3.24,5*P,5*P,3.88,a,True)
 B(-.76,.82,5*h+7.1,4*P,3*P,2.58,c,True)
 B(.12,.68,5*h+9.68,2*P,2*P,1.69,a,True)
 end();disc('Tree',x,y,3.61)
for s in [-1,1]:
 for x,y in [(24,-40),(24,-21),(25,40),(26,20),(80,44),(81,-20),(102,41),(145,22),(144,-42),(110,-38),(27,-82),(141,81),(135,-82),(101,-82),(28,81)]:
  tree(x*s,y,U(.74,1.61))
def flower(x,y):
 start('Tulips',x,y)
 B(0,0,-.021,P*6,P*2,1.18,bone)
 B(0,0,1.14,P*5.8,P*1.88,.44,forest,True)
 for i in range(5):
  for j in [-.72,.72]:
   cyl('Bloom',(3.57-1.77*i,j,2.14),.61,.66,pick([white,savoy,scarlet,pink]),0,.028,6)
 end();block('Flower bed',x,y,P*6,P*2)
for s in [-1,1]:
 for x,y in [(17,-43),(18,-18),(76,16),(50,-45),(112,45),(134,-20)]:
  flower(x*s,y*s)
layer('05   /   Brick-built townhouses')
def house(x,y,m,r):
 start('Brownstone',x,y)
 B(0,0,0,18.04,17.99,.61,ash,True)
 course(0,0,.61,16.4,13.12,9,m)
 B(0,0,7,16.81,13.54,.69,ivory)
 B(-3.33,-7,.64,4.14,1.03,6.3,trunk)
 B(-3.33,-7.68,3.46,3,.45,2.61,blueglass)
 pane(3.31,-6.88,2.58,5.33,3.98,ivory,skyglass)
 for t in [-1,1]:pane(t*3.84,-6.89,8.24,4.97,4.78,bone,pick([lampglass,blueglass]))
 for i in range(5):B(0,0,13.89+i*1.29,18.04,16.41-i*3.28,1.32,r,True)
 B(5.1,2.13,17.65,3.28,3.28,4.3,rust,True)
 B(5.1,2.13,21.97,3.4,3.4,.62,bone,True)
 end();block('Brownstone',x,y,18.04,17.99)
for s in [-1,1]:
 house(112*s,82,pick([sage,sienna,dune]),rust if s>0 else ash)
 house(130*s,82,sienna if s>0 else dune,indigo if s>0 else forest)


layer('06   /   Street furniture and vehicles')
def car(x,y,a,m,taxi=False):
 start('Cab' if taxi else 'Hatchback',x,y,0,a)
 B(0,0,1.06,14.76,6.56,1.47,ebony)
 B(0,0,2.38,16.4,6.56,1.51,m,True)
 B(-.8,0,3.89,9.84,6.56,2.3,blueglass)
 for i in [-1,1]:
  for j in [-1,1]:
   u=5.1*i;v=3.39*j
   cyl('Tire',(u,v,1.68),1.69,1.39,rubber,ax,.16,16)
   cyl('Hubcap',(u,v+j*.72,1.68),.94,.31,slab,ax,.07,10)
   cyl('Reflector',(8.25*i,j*2.11,3.27),.61,.23,ivory if i>0 else scarlet,ay,.03,12)
  B(8.17*i,0,1.62,.65,6.57,.84,slab)
  B(-.74,3.27*i,3.88,.62,.27,2.42,m)
 B(-.82,0,6.15,8.2,6.56,.67,m,True)
 if taxi:
  B(-1,0,7.12,3.68,2.21,1.21,bone)
  plaque('TAXI',-1,-1.14,7.76,.96,ebony)
 end();block('Parked car',x,y,17,8.4,a)
for x,y,a,m,t in [(-68,82,pi/2,rust,0),(-53,82,pi/2,slab,0),(54,82,-1.57,savoy,1),(77,82,pi/2,navy,0),(71,-82,pi/2,scarlet,0),(60,-82,pi/2,ivory,0),(-54,-82,pi/2,sage,0),(-119,-82,.21,indigo,0),(115,-81,-.17,yellow,1),(-65,-48.1,.01,indigo,0),(60,13.6,pi,savoy,1)]:
 car(x,y,a,m,t)
def light(x,y,k):
 start('Crossing signal',x,y)
 B(0,0,0,2*P,2*P,.72,slab,True)
 cyl('Pole',(0,0,6.74),.39,12.6,coal)
 B(0,0,9.53,2.32,2.03,6.27,ebony)
 for i,m in enumerate([leaf2,savoy,scarlet]):
  cyl('Signal',(0,-1.1,10.68+i*1.92),.758,.38,m,ax,.068,12)
  B(0,-1.49,11.42+i*1.92,1.84,1.23,.18,coal)
 B(0,0,15.76,2.55,2.26,.33,slab,True)
 end();disc('Signal',x,y,1.91)
for s in [-1,1]:
 for x,y in [(46,13),(101,-14),(30,46),(101,71),(79,-71)]:
  light(x*s,y*s,1)
for s in [-1,1]:
 for x,y in [(82,12),(20,46),(106,-16),(54,47)]:
  start('Streetlight',x*s,y*s)
  B(0,0,0,3.28,3.28,.71,slab,True)
  cyl('Post',(0,0,7.63),.37,14.78,ebony)
  rod('Cantilever',(0,0,14.68),(2*s,0,17.56),.29,iron)
  B(3.63*s,0,17.39,4.92,1.64,.66,ash,True)
  B(4.3*s,0,16.98,3.57,1.43,.43,lampglass)
  end();disc('Streetlight',x*s,y*s,1.7)
for j in range(17):
 x,y=-145+(j%9)*10.8+U(-.81,.81),-100-(j//9)*9+U(-.52,.52)
 start('Loose two by four',x,y,-.4,U(-1.4,1.4))
 B(0,0,0,P*4,P*2,1.96,pick([indigo,sage,rust,savoy,ivory,forest]),True)
 end()


