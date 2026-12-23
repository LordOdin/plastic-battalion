"""Bake Sugar Siege and the bug models with Python, NumPy and SciPy."""
from math import sin, cos, tau, sqrt
import numpy as np
from random import Random
from pathlib import Path
from struct import pack

root = Path(__file__).resolve().parent
rng = Random(34761)
verts, indices, chunks, blocks = [], [], [], []


def mesh(levels=1):
    extent = max(abs(x) for p, _, _ in verts for x in p)
    data = bytearray()
    for p, n, color in verts:
        x, y, z = (v / sum(map(abs, n)) for v in n)
        if y < 0:
            x, z = (1 - abs(z)) * (-1 if x < 0 else 1), (1 - abs(x)) * (-1 if z < 0 else 1)
        data += pack('<3hH2h', *(round(v * 32767 / extent) for v in p),
                     32767, round(x * 32767), round(z * 32767))
        data += bytes.fromhex(color) + bytes([255, 103, 0, 0, 255])
    data += pack(f'<{len(indices)}H', *indices)
    hdr = pack('<4sI4f', b'PSH1', levels, 0, 0, 0, extent)
    hdr += pack('<II', len(verts), len(indices)) * levels
    verts.clear()
    indices.clear()
    return hdr + data * levels


def face(points, color):
    a, b, c = points[:3]
    x, y, z = (v - u for u, v in zip(a, b))
    i, j, k = (v - u for u, v in zip(a, c))
    n = (y*k-z*j, z*i-x*k, x*j-y*i)
    if sum(map(abs, n)) < 1e-8:
        return
    if len(verts) > 64000:
        chunks.append(mesh())
    base = len(verts)
    verts.extend((p, n, color) for p in points)
    for l in range(2, len(points)):
        indices.extend((base, base + l - 1, base + l))


def at(x, z, a, u, v=0):
    return x + cos(a)*u - sin(a)*v, z + sin(a)*u + cos(a)*v


def poly(x, z, y, coords, color, high=0):
    upper = [(x+u, y+high, z+v) for u,v in coords]
    face(upper[::-1], color)
    if high:
        for a, b in zip(upper, upper[1:] + upper[:1]):
            face([a,b,(b[0],y,b[2]),(a[0],y,a[2])],color)


def box(x,z,y,w,d,h,c,a=0):
    poly(x,z,y,[at(0,0,a,u*w/2,v*d/2) for u,v in [(-1,-1),(1,-1),(1,1),(-1,1)]],c,h)


def disk(x,z,y,r,c,h=0,n=32):
    poly(x,z,y,[at(0,0,tau*i/n,r) for i in range(n)],c,h)


def ring(x,z,y,r,t,c,n=96,skip=1,h=0):
    for i in range(0,n,skip):
        pts = [at(0,0,tau*j/n,l) for j,l in [(i,r),(i,r+t),(i+1,r+t),(i+1,r)]]
        poly(x,z,y,pts,c,h)


def orb(x,z,y,w,d,h,c,n=9):
    def pt(i,j):
        b = (j/6-.5)*tau/2
        return (x + w*cos(b)*cos(tau*i/n), y+h*sin(b), z+d*cos(b)*sin(tau*i/n))
    for j in range(6):
        for i in range(n):
            points = [pt(i,j),pt(i,j+1),pt(i+1,j+1),pt(i+1,j)]
            if j == 0:
                points.pop()
            if j == 5:
                points.pop(2)
            face(points,c)


def limb(a,b,r,c):
    # Hexagonal tubes following each articulated segment.
    x,y,z = (j-i for i,j in zip(a,b))
    l = sqrt(x*x+z*z)
    t = sqrt(l*l+y*y)
    def edge(p,k):
        u,v = cos(k*tau/6)*r, sin(k*tau/6)*r
        return (p[0]+u*z/l-v*x*y/(l*t), p[1]+v*l/t, p[2]-u*x/l-v*z*y/(l*t))
    for k in range(6):
        face([edge(a,k),edge(a,k+1),edge(b,k+1),edge(b,k)],c)


def ant():
    dark, red = '41182b', 'be3731'
    orb(0,-.97,1.1,.72,1,.76,'771d32',12)
    orb(0,.10,.98,.54,.70,.53,red,12)
    orb(0,1.08,1.06,.76,.70,.69,'da4126',12)
    for s in (-1,1):
        for j in (-1,0,1):
            knee = (s*1.14,1.15,j*.81)
            limb((0,.86,j*.38),knee,.14,dark)
            limb(knee,(s*1.63,.05,j*1.38),.10,dark)
        orb(s*.55,1.41,1.27,.24,.23,.26,'241628')
        orb(s*.60,1.55,1.36,.10,.10,.10,'ffe992',6)
        limb((s*.28,1.58,1.30),(s*.67,2.04,1.74),.07,dark)
        limb((s*.67,2.04,1.74),(s*.88,2.06,2.30),.07,dark)
        limb((s*.38,.96,1.49),(s*.50,.80,1.97),.15,dark)
        limb((s*.50,.80,1.97),(s*.15,.78,2.25),.10,'ffb849')
    (root/'ant.mesh').write_bytes(mesh(4))


def cricket():
    # Folded wings, jointed jumping legs and long paired feelers.
    dark, leaf, gold = '183d32', '5fa634', 'e4dc51'
    orb(0,-.28,.87,.46,1.42,.46,dark,12)
    orb(0,.92,1.02,.64,.59,.62,leaf,12)
    for s in (-1,1):
        orb(s*.23,-.52,1.2,.23,1.22,.20,leaf)
        limb((s*.12,1.38,.30),(s*.27,1.3,-1.42),.05,gold)
        orb(s*.46,1.21,1.27,.23,.24,.24,'112038')
        orb(s*.5,1.34,1.43,.09,.1,.10,'f9f8bd',6)
        limb((s*.21,1.49,1.12),(s*.90,2.01,2.24),.045,dark)
        for j in (0,1):
            knee = (s*.84,.77,.78*j)
            limb((0,.84,j*.50),knee,.095,dark)
            limb(knee,(s*1.07,.06,j*1.3),.07,leaf)
        limb((s*.30,.62,-.45),(s*1.0,1.90,.12),.24,leaf)
        limb((s*1.0,1.90,.12),(s*1.39,.10,-1.52),.105,gold)
        limb((s*1.39,.10,-1.52),(s*1.51,.06,-1.06),.075,dark)
    (root/'cricket.mesh').write_bytes(mesh(4))


def beetle():
    # Cobalt shell with a split ridge, copper bands and a forked horn.
    dark, blue, copper = '1a1837', '235cbd', 'ff992b'
    orb(0,-.26,.98,1.27,1.52,.90,dark,12)
    orb(0,.92,.98,1.06,.76,.80,'173c78',12)
    orb(0,1.53,.78,.75,.61,.54,dark,12)
    limb((0,.87,1.80),(0,1.73,2.32),.21,copper)
    for s in (-1,1):
        orb(s*.55,-.48,1.28,.70,1.35,.90,blue,12)
        orb(s*.60,1.45,1.04,.13,.22,.13,'ffdb54')
        limb((0,1.73,2.32),(s*.37,2.08,2.42),.12,copper)
        for j in (-1,0,1):
            knee = (s*1.56,1.03,j*.96)
            limb((s*.84,.75,j*.59),knee,.18,dark)
            limb(knee,(s*1.87,.06,j*1.58),.13,'32214a')
            orb(s*1.55,j*.96,1.03,.18,.18,.19,copper,6)
        for z in (-.91, -.21):
            orb(s*.70,z,2.03,.21,.21,.10,copper)
    (root/'beetle.mesh').write_bytes(mesh(4))


cricket()
beetle()
ant()
# The two inland trails each have an outer and an inner nest approach.
# Tuples are X, Z and the local half-width in cm. All props and navigation
# use this same distance field, so each visible bend is physically enforced.
pads = [(0,29),(0,-29),(-29,0),(29,0)]
nests, piles, paths = [], [], []
for side in (1,-1):
    if side == 1:
        sources = [(225,-141),(213,-77),(277,-124),(277,-64)]
        inside = [(240,-50,14),(225,-14,13),(231,24,14),(216,63,12),(205,91,14)]
        outside = [(270,-40,14),(278,5,15),(269,53,16),(243,82,14),(205,91,14)]
        main = [(205,91,14),(183,108,11),(158,132,15),(121,131,16),
                (94,111,13),(95,82,14),(116,58,15),(157,44,14),(175,16,13),
                (164,-16,16),(133,-32,15),(115,-66,13),(82,-91,16),
                (55,-100,14),(29,-85,11),(18,-49,15)]
    else:
        sources = [(212,-133),(227,-88),(281,-143),(272,-69)]
        inside = [(230,-49,14),(219,-12,14),(237,29,13),(226,67,14),(198,101,15)]
        outside = [(276,-40,13),(268,0,14),(281,49,15),(256,88,14),(198,101,15)]
        main = [(198,101,15),(176,121,11),(148,142,15),(113,131,16),
                (88,105,14),(101,76,15),(137,67,13),(174,39,15),
                (173,1,14),(151,-23,16),(109,-41,13),(95,-73,15),
                (66,-104,14),(35,-91,13),(24,-61,11),(11,-39,15)]
    def bend(route):
        return [(round(x*.94),round(z*.77),r) for x,z,r in route]
    inside, outside, main = map(bend,(inside,outside,main))
    sources = [(round(x*.94),round(z*.77)) for x,z in sources]
    for i,(x,z) in enumerate(sources):
        nests.append((side*x,side*z))
        u,v,_ = (inside if i<2 else outside)[0]
        paths.append([(side*x,side*z,17), (side*u,side*v,13)])
    for route in (inside,outside,main):
        paths.append([(side*x,side*z,r) for x,z,r in route])
    for x,z in [(53,0),(38,37),(5,54),(48,-24),main[4][:2],main[9][:2]]:
        piles.append((side*x,side*z))


def field(x,z):
    d = np.hypot(x,z) - 66
    for path in paths:
        for (a,b,r),(c,e,s) in zip(path,path[1:]):
            u,v = c-a,e-b
            t = np.clip(((x-a)*u+(z-b)*v)/(u*u+v*v),0,1)
            d = np.minimum(d,np.hypot(x-a-u*t,z-b-v*t) - (r+(s-r)*t))
    return d


def walls(step):
    # Combine adjacent spans of impassable woodland into PBM1 colliders.
    z,x = np.mgrid[-180:180:step,-300:300:step]
    mask = field(x+step/2,z+step/2) > 0
    rects, active = [], {}
    for row,line in enumerate(mask):
        ends = np.flatnonzero(np.diff(np.r_[False,line,False]))
        next_row = {}
        for a,b in ends.reshape(-1,2):
            if (a,b) in active:
                rects[active[a,b]][3] += step
            else:
                active[a,b] = len(rects)
                rects.append([int(a)*step-300,row*step-180,int(b-a)*step,step])
            next_row[a,b] = active[a,b]
        active = next_row
    return [(0,x+w/2,z+h/2,w/2,h/2,0.) for x,z,w,h in rects]


blocks.extend(walls(4))
assert len(blocks) <= 512

# All terrain heights and vegetation placement are sampled from one soil surface.
# Smooth value noise provides large patches, small clods and a broken path edge.
from scipy.ndimage import zoom
random_field = np.random.default_rng(5698)
width,height = 432,270
z,x = np.mgrid[-height:height+1,-width:width+1]
distance = field(x,z)


def noise(size):
    base = random_field.normal(size=(int(2*height/size)+1,int(2*width/size)+1))
    return zoom(base,np.array(x.shape)/base.shape,order=3)


broad, patch, grit = noise(35),noise(8),noise(2)
fringe = distance + patch*1.65 + grit*.53
shoulder = np.clip((distance-1)/11,0,1)
turf = np.clip((fringe+2.7)/9,0,1)
rise = -.17 + .07*patch + .025*grit + shoulder**1.5 * np.maximum(.6,4.6+2*broad+1.25*patch+.31*grit)
rise += .14*np.clip(distance-30,0,95)
earth = np.array([145,95,60]) + np.clip(-fringe/10,0,1)[:,:,None]*[25,28,25]
moss = np.array([80,91,40])+np.clip(patch*1.1+broad,-1,1)[:,:,None]*[13,25,6]
pigment = earth + (moss-earth)*turf[:,:,None]
pigment += (broad*9+patch*7+grit*6+noise(1)*3)[:,:,None]
# Darken the floor immediately under the grassy verge and soften the approach to the clearing.
pigment -= np.maximum(0,1-np.abs(fringe-1)/6)[:,:,None]*[29,25,22]
pigment = np.clip(pigment,16,244).astype('uint8')
nz,nx = np.gradient(-rise)
den = 1+abs(nx)+abs(nz)


def ground():
    # Indexed terrain tiles share border samples exactly.
    for row in range(0,height,90):
        for col in range(0,width,108):
            sl = np.s_[row*2:row*2+181,col*2:col*2+217,]
            n = np.arange(181*217,dtype=np.uint16).reshape(181,217)
            idx = n[:-1,:-1,None]+np.array([0,217,1,1,217,218],dtype=np.uint16)
            data = np.zeros((181,217,20),dtype='u1')
            i16 = data.view('<i2')
            for i,coord in enumerate((x,rise,z)):
                i16[:,:,i]=np.rint(coord[sl]*32767/width)
            i16[:,:,3]=32767
            i16[:,:,4]=np.rint((nx[sl]/den[sl])*32767)
            i16[:,:,5]=np.rint((nz[sl]/den[sl])*32767)
            data[:,:,12:15]=pigment[sl]
            data[:,:,15:]=[255,228,0,0,255]
            chunks.append(pack('<4sI4fII',b'PSH1',1,0,0,0,width,n.size,idx.size)+data.tobytes()+idx.tobytes())


ground()
rand, pick = rng.uniform, rng.choice
soil = ['715040','855338','845338','5d3827','734832']
rock = ['897463','9d8e77','a48a74','6c6457','857463','6c5140','827973']
greens = ['54621f','69772a','879339','445b22','677939','708734']
straw = ['bc7732','d4933d','d9a64c','864821','a25527','ce983c','a96028']


def sample(img,x,z):
    return float(img[round(z)+height,round(x)+width])


def floor(x,z):
    return sample(rise,x,z)


def bank(x,z):
    return sample(distance,x,z)


def point(x,z,a,u,y,v=0):
    px,pz = at(x,z,a,u,v)
    return px,y,pz


def around(x,z,y,r,n=12,wobble=.15):
    return [point(x,z,tau*i/n, r*rand(1-wobble,1+wobble),y) for i in range(n)]


def join(low,high,c):
    for j in range(len(low)):
        face([low[j-1],high[j-1],high[j],low[j]], c if isinstance(c,str) else c[j])


def pebble(x,z,r,h,c):
    y = floor(x,z)-.08
    n = 6 if r<3 else 9
    a=rand(0,6)
    rim=[point(x,z,a+tau*j/n,r*rand(.73,1.25),y+rand(.12,.46)*h) for j in range(n)]
    base=[(u,y-h*.5,v) for u,_,v in rim]
    top=[(x+(u-x)*.57,y+h*rand(.77,1.02),z+(v-z)*.57) for u,_,v in rim]
    join(base,rim,c)
    join(rim,top,c)
    face(top[::-1],c)


def blade(x,z,y,a,length,w,up,c,tip):
    # Folded, curved grass. Each side is visible at the low camera angle.
    p=point(x,z,a,0,y,-w*.55)
    q=point(x,z,a,0,y,w*.55)
    m=point(x,z,a,length*.31,y+up*.76,-w)
    n=point(x,z,a,length*.31,y+up*.76,w)
    t=point(x,z,a,length,y+up)
    for pts,col in [([p,q,n,m],c),([m,n,t],tip)]:
        face(pts,col)
        face(pts[::-1],col)


def grass(x,z,s):
    y=floor(x,z)-.23
    base=pick(greens)
    top=pick(['90a53e','afae47','acb54a','839529','b8b35b','9dba4a'])
    for i in range(8):
        a=rand(0,tau)
        blade(*at(x,z,a,rand(0,1.7)*s),y,a,rand(2,7)*s,rand(.21,.64)*s,rand(3,12)*s,base,top)


def leaf(x,z,y,a,l,w,lift,c):
    # A raised central vein, two lateral lobes and an upswept tip.
    p = point(x,z,a,0,y)
    t = point(x,z,a,l,y+lift)
    m = point(x,z,a,l*.53,y+lift*.66+w*.2)
    for sign in (-1,1):
        b=point(x,z,a,l*.3,y+lift*.46,w*sign*.84)
        d=point(x,z,a,l*.62,y+lift*.62,w*sign)
        for f in [[p,b,m],[b,d,m],[m,d,t]]:
            face(f,c)
            face(f[::-1],c)


def fern(x,z,s):
    y = floor(x,z)
    for j in range(6):
        a=j*tau/6+rand(-.26,.26)
        length=rand(9,17)*s
        for i in range(6):
            t=i/6
            u,v = at(x,z,a,t*length)
            h = y+(sin(t*2.4)*6+.1)*s
            for sign in (-1,1):
                leaf(u,v,h,a+sign*.96,(5.6-2.8*t)*s,(1.25-.8*t)*s,1.4*s,pick(greens))
            blade(u,v,h,a,length/6,.18*s,(sin((t+1/6)*2.4)-sin(t*2.4))*6*s,'849437','a5ad4f')


def mushroom(x,z,h,r):
    y=floor(x,z)
    disk(x,z,y-.8,r*.32,'d6b48c',h+.8,8)
    foot=around(x,z,y+h*.85,r,10,.06)
    cap=around(x,z,y+h+r*.51,r*.54,10,.05)
    join(foot,cap,'b43519')
    face(cap[::-1],'d7501b')
    join(around(x,z,y+h*.73,r*.89,10,.05),foot,'f6dbb7')
    for i in range(3):
        disk(*at(x,z,i*2.1,r*.28),y+h+r*.51+.03,r*.106,'ffe4c8',n=6)


def stump(x,z,r,h):
    n=21
    y=floor(x,z)
    heights=[rand(-1,1) for _ in range(n)]
    bark=[pick(['503224','633820','472e25','765036','855639','553424']) for _ in range(n)]
    outer=around(x,z,y-6,r*1.33,n)
    mid=around(x,z,y+h*.38,r,n,.08)
    crown=[(a,y+h+b*1.1,c) for (a,_,c),b in zip(around(x,z,0,r*.94,n,.07),heights)]
    join(outer,mid,bark)
    join(mid,crown,bark)
    last=crown
    for size,c in [(.84,'774023'),(.76,'d19b59'),(.72,'9b642f'),(.59,'d4a060'),(.55,'b4763d'),
                   (.41,'cb8c46'),(.37,'975931'),(.23,'bd7d43'),(.15,'99542a')]:
        rim=[(x+(a-x)*size,y+h+(b-y-h)*size,z+(d-z)*size) for a,b,d in crown]
        join(last,rim,c)
        last=rim
    face(last[::-1],'864621')
    # Bark fissures and radial checks break up the broad cut surfaces.
    for j in range(0,n,2):
        u,v,w=crown[j]
        p,q,t=mid[j]
        limb((p,q,t),(u,v,w),r*.024,'3b261c')
        if j%4==0:
            limb((u,v+.04,w),(x+(u-x)*.4,y+h+(v-y-h)*.4+.04,z+(w-z)*.4),.16,'5a3921')
    for i in range(7):
        a=rand(0,tau)
        run=rand(1.7,2.7)*r
        for j in range(4):
            u,v=at(x,z,a,r*.78+(run-r*.78)*j/4,.15*r*sin(j*1.6))
            p,q=at(x,z,a,r*.78+(run-r*.78)*(j+1)/4,.15*r*sin((j+1)*1.6))
            if bank(p,q)<1: break
            limb((u,floor(u,v)+(.1-j*.07)*r,v),(p,floor(p,q)+(.03-j*.07)*r,q),(.31-.048*j)*r,pick(soil))


def timber(x,z,a,l,r):
    y=floor(x,z)+r*.81
    n=14
    def end(d,size):
        return [point(x,z,a,d,y+sin(j*tau/n)*size,cos(j*tau/n)*size) for j in range(n)]
    left,right=end(-l/2,r),end(l/2,r)
    join(left,right,[pick(soil) for _ in range(n)])
    for sign in (-1,1):
        edge=end(sign*l/2,r)
        for scale,c in [(.83,'422b21'),(.58,'d59c5c'),(.53,'ad6d36'),(.31,'d5a064'),(.26,'b07341'),(.01,'d69451')]:
            inner=end(sign*l/2,scale*r)
            join(*((edge,inner) if sign>0 else (inner,edge)),c)
            edge=inner
    for i in range(9):
        b=rand(-1.3,1.3)
        u=y+cos(b)*r
        v=sin(b)*r
        limb(point(x,z,a,rand(-.48,-.2)*l,u,v),point(x,z,a,rand(.03,.47)*l,u,v),rand(.2,.65),pick(soil))


# Yard fence and weathered wood behind the banks.
for i in range(-13,14):
    x=i*30
    h=rand(62,87)
    box(x,-221,0,29.1,6,h,pick(['805438','814d2d','73482e','8a5430']),rand(-.07,.07))
    for j in range(10):
        box(x+rand(-13,13),-217.5,rand(6,38),rand(.13,.7),.35,rand(10,25),pick(soil))
box(0,-215,30,790,7,10,'673c28')
for x in range(-360,361,60):
    orb(x,-211,35,1.35,.5,1.35,'685346',6)

# A trunk frames each turn. Keep the tall silhouettes clear of the camera over the HQ.
trees=[(-310,-173,31,84),(-265,-145,23,45),(-161,-141,23,28),(-86,-170,27,65),
       (5,-152,25,24),(116,-168,31,42),(175,-133,17,19),(302,-117,23,55),
       (319,18,26,29),(-321,28,27,35),(-301,144,19,19),(63,155,23,16),
       (200,150,20,31),(317,114,24,39),(-196,152,22,21),(-49,145,23,29),
       (-124,6,13,14),(119,8,13,16),(41,78,11,13),(-43,-81,11,12)]
for x,z,r,h in trees:
    stump(x,z,r,h)

for x,z,a,l,r in [(15,-126,.28,57,7),(-101,-131,2.6,46,8),
        (137,136,.17,66,9),(182,-83,-1.37,57,7),(-170,87,1.12,54,8),
        (238,4,1.32,44,6),(-239,10,1.46,42,7),(69,-41,.68,33,5.6),
        (-71,46,.51,30,5),(78,16,1.72,39,6.8),(-80,-9,1.41,42,7),
        (123,73,-.1,34,4),(-133,-76,.34,34,4)]:
    # Trim anything overhanging a playable trail.
    while l>12 and min(bank(*at(x,z,a,j*l/8)) for j in range(-4,5))<r: l-=3
    if l>12: timber(x,z,a,l,r)

for _ in range(285):
    x,z=rand(-335,335),rand(-187,187)
    d=bank(x,z)
    if d<6: continue
    s=min(d*.70,rand(3,12))
    for i in range(5):
        u,v=at(x,z,rand(0,tau),rand(0,s*1.35))
        r=s*rand(.35,.95)
        if bank(u,v)>r*.7: pebble(u,v,r,r*rand(.45,1.35),pick(rock))

for _ in range(3800):
    x,z=rand(-345,345),rand(-195,195)
    d=bank(x,z)
    if d>1:
        grass(x,z,rand(.42,1.75))
        if d<10: grass(x+2,z-2,rand(.36,1.2))
    elif d>-3:
        grass(x,z,rand(.2,.48))

for _ in range(165):
    x,z=rand(-312,312),rand(-183,183)
    if bank(x,z)>6: fern(x,z,rand(.5,1.05))

for _ in range(1380):
    x,z=rand(-336,336),rand(-200,200)
    if bank(x,z)>2:
        for j in range(7):
            a=rand(0,tau)
            leaf(x,z,floor(x,z),a,rand(4,9),rand(1.5,3),rand(3.5,9),pick(greens))

for _ in range(104):
    x,z=rand(-300,300),rand(-170,170)
    if bank(x,z)<5: continue
    for i in range(3):
        u,v=at(x,z,i*tau/3,rand(2,4))
        mushroom(u,v,rand(4,9),rand(1.75,3.8))

# Leaf litter, twigs, gravel and fine dirt make the open paths read at squad height.
for _ in range(4500):
    x,z=rand(-310,310),rand(-179,179)
    d=bank(x,z)
    if d<-6 and rng.random()<.75: continue
    a=rand(0,tau)
    if rng.random()<.24:
        l=rand(2.4,8)
        u,v=at(x,z,a,l)
        limb((x,floor(x,z)+.12,z),(u,floor(u,v)+.11,v),rand(.08,.36),pick(soil))
    else:
        l=rand(1.8,6.9)
        leaf(x,z,floor(x,z)+.11,a,l,l*rand(.19,.39),rand(.15,.8),pick(straw))
        if l>4:
            limb(point(x,z,a,-1,floor(x,z)+.12),point(x,z,a,l*.53,floor(x,z)+.75),.08,'794d29')
for _ in range(13500):
    x,z=rand(-310,310),rand(-185,185)
    d=bank(x,z)
    if d>7: continue
    r=rand(.19,.75) if d<-6 else rand(.35,1.75)
    y=floor(x,z)
    pts=around(x,z,y-.01,r,5,.34)
    c=pick(rock+soil+['c49362','b4824a'])
    for i in range(5):
        face([pts[i],pts[i-1],(x,y+r*.76,z)],c)

# Inset burrow mouths surrounded by loose clay, scattered eggs and dark spoil.
for x,z in nests:
    disk(x,z,.08,10.2,'503021',n=24)
    disk(x,z,.12,8.4,'201413',n=18)
    for j in range(26):
        a=j*tau/26
        u,v=at(x,z,a,rand(9.1,11.7))
        h=rand(1.3,3.4)
        if cos(a)*x+sin(a)*z<0: h*=.33
        pebble(u,v,rand(1.5,3.1),h,pick(soil))
    for j in range(6):
        a=rand(0,tau)
        orb(*at(x,z,a,rand(10,14)),1,1.15,.88,1.68,'e6b570',7)

chunks.append(mesh())
data = bytearray(pack('<4sII',b'PBM1',len(chunks),len(blocks)))
for block in blocks:
    data += pack('<I5f',*block)
for chunk in chunks:
    data += pack('<I',len(chunk)) + chunk
data += pack('<4sII4fI',b'NAV2',300,180,*pads[0],*pads[1],len(piles))
for point in piles:
    data += pack('<ff',*point)
data += bytes(300*180) + pack('<4s3f',b'SUN1',-.48,.8,-.36) + b'BUG1'
for point in pads + nests:
    data += pack('<ff',*point)
(root/'Sugar Siege.pbmap').write_bytes(data)
