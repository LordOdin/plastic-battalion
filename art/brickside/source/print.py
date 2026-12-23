"""Generate a neighborhood play mat in centimeters."""
from pathlib import Path
import cv2 as cv,numpy as np,random,math
from PIL import Image,ImageFont,ImageDraw
root=Path(__file__).resolve().parent.parent
P=16
W,H=P*308,P*188
r=random.Random(3117)
rng=np.random.default_rng(3117)
def pt(x,y):return round(W/2+x*P),round(H/2-y*P)
def noise(size):
 return cv.resize(rng.standard_normal((max(2,int(H/size)),max(2,int(W/size))),dtype='f'),(W,H),interpolation=cv.INTER_CUBIC)
def line(x,y,u,v,c,w=.14):cv.line(a,pt(x,y),pt(u,v),c,max(1,round(w*P)),cv.LINE_AA)
def rect(x,y,w,h,c):cv.rectangle(a,pt(x-w/2,y-h/2),pt(x+w/2,y+h/2),c,-1)
def border(x,y,w,h,c,t=.27):cv.rectangle(a,pt(x-w/2,y-h/2),pt(x+w/2,y+h/2),c,round(t*P))
def text(x,y,size,t,c,angle=0):
 f=ImageFont.truetype('C:/Windows/Fonts/impact.ttf',round(size*P))
 b=f.getbbox(t);im=Image.new('L',(b[2]+6,b[3]+6));ImageDraw.Draw(im).text((3,3),t,font=f,fill=255)
 im=im.rotate(angle,expand=True)
 h,w=im.height,im.width;u,v=pt(x,y);u-=w//2;v-=h//2
 m=np.asarray(im)>100
 a[v:v+h,u:u+w][m]=c
ivory=(216,211,187);gold=(227,165,54);tar=(51,51,48);char=(64,63,61)

a=np.full((H,W,3),(107,135,72),np.uint8)
for i in range(16000):
 x=r.uniform(-154,154);y=r.uniform(-94,94)
 c=r.choice([(119,145,76),(134,156,89),(103,124,63),(136,151,78)])
 cv.circle(a,pt(x,y),r.randint(2,17),c,-1)
# Concrete sidewalks and grass verges
for j in [-60,0,60]:rect(0,j,308,32,(162,154,135))
for i in [-90,-37,37,90]:rect(i,0,26,188,(162,154,135))
for x in [-64,0,64]:
 for y in [30,-30]:
  if x or y>0:rect(x,y,44 if x else 53,36,(152,150,138))
for i in range(-30,31):
 x=i*5
 for y in [-60,0,60]:
  line(x,y-16,x,y+16,(111,110,99),.12)
for i in range(-19,20):
 y=i*5
 for x in [-90,-37,37,90]:line(x-13,y,x+13,y,(111,110,99),.12)
for y in [-60,0,60]:
 rect(0,y,308,22,(197,190,172));rect(0,y,308,20.8,(66,72,75))
for x in [-90,-37,37,90]:
 for y,h in [(-82,23),(82,23),(-30,40),(30,40)]:
  rect(x,y,17.7,h,(197,190,172));rect(x,y,16.7,h,(66,72,75))
 for y in [-60,0,60]:
  for s in [-1,1]:
   for k in range(7):
    rect(x+11.04*s,y-7.84+2.6*k,3.15,1.15,ivory)
    rect(x-6.52+2.18*k,y+12.96*s,1.03,2.66,ivory)
   line(x+13.5*s,y,x+13.5*s,y+9.2*s,ivory,.42)
   line(x,y+15*s,x-7.4*s,y+15*s,ivory,.42)
 for k in range(-12,13):
  y=k*7.5
  if min(abs(y-Y) for Y in [-60,0,60])>17:rect(x,y,.5,4.66,ivory)
for y in [-60,0,60]:
 for i,j in [(-154,-103),(-77,-50),(-24,24),(50,77),(103,154)]:
  for s in [-1,1]:
   line(i,y+9.46*s,j,y+9.46*s,ivory,.29)
   if y==0:
    line(i,y+.49*s,j,y+.49*s,gold,.48)
 for x in range(-150,151,6):
  if y and abs(abs(x)-90)>15 and abs(abs(x)-37)>15:rect(x,y,3.66,.57,ivory)
 for s in [-1,1]:
  for x in [0,64*s,114*s]:
   j=y+4.83*s;w=x+2*s
   line(w-4*s,j,w+1.5*s,j,ivory,.84)
   cv.fillPoly(a,[np.array([pt(w+s,j+1.8),pt(w+s,j-1.8),pt(w+4*s,j)])],ivory)
for s in [-1,1]:
 for t in [-1,1]:
  rect(s*125,t*30,34,22,(136,151,81))
  border(s*125,t*30,34,22,(184,193,116),.65)
 for y in [-82,82]:
  rect(s*64,y,40,15,(106,110,107))
  for j in range(6):
   line(s*(45+j*7.56),y-6,s*(45+j*7.56),y+6,ivory,.31)
 text(s*124,5,3.8,'STOP',ivory,0 if s<0 else 180)
# Scuffed edges and woven heather
grain=noise(204)*3.6+noise(48)*3.86+noise(9)*3.5+noise(2)*6.3
for i in range(3):a[:,:,i]=np.clip(a[:,:,i]+grain,0,255)
Image.fromarray(a).save(root/'source'/'map-print.jpg',quality=96,subsampling=0)

