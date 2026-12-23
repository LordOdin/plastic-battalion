markers=[dict(type='green',name='Green HQ',x=-118,z=0),dict(type='tan',name='Tan HQ',x=118,z=0)]
for i,(x,z) in enumerate([(-125,29),(-125,-29),(125,-29),(125,29),(-19,-65),(19,-65),(-14,81),(14,81)]):
 markers.append(dict(type='pile',name='Plastic '+str(i+1),x=x,z=z))
areas=[dict(type='walk',name='Mat boundary',points=[[-149,-89],[149,-89],[149,89],[-149,89]])]
for x,z,cost,n in [(0,0,18,'Cinema sightline'),(-90,60,14,'South crossing'),(90,-60,14,'North crossing')]:
 areas.append(dict(type='danger',name=n,points=[[x-10,z-8],[x+10,z-8],[x+10,z+8],[x-10,z+8]],cost=cost))
doc=dict(version=1,name='Brickside',assets=[dict(file='Brickside.blend',edits={},copies=[])],blocks=blocks,markers=markers,areas=areas)
if 'save' in sys.argv:(root/'Brickside.workshop').write_text(json.dumps(doc,indent=2),encoding='utf8')

