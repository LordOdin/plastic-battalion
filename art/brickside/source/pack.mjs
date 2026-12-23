// Run from art/brickside using the repository editor packages.
import fs from 'node:fs';
import {GLTFLoader} from '../../../editor/node_modules/three/examples/jsm/loaders/GLTFLoader.js';
import {compile,mapSun,pack} from '../../../editor/mesh.mjs';
import {bake,center,cell,findPath} from '../../../editor/nav.mjs';
const doc=JSON.parse(fs.readFileSync('Brickside.workshop','utf8'));
const nav=bake(doc);
if(nav.errors.length)throw new Error(nav.errors.join('\n'));
const checks={blockers:nav.blocks.length,piles:nav.piles.length,lanes:{}};
for (const z of [-60,0,60]){
 const clipped=nav.state.map((v,i)=>Math.abs(center(i)[1]-z)>8?2:v);
 const pts=findPath(clipped,nav.danger,cell(-100,z),cell(100,z));
 if(!pts.length)throw Error('No clear passage on lane '+z);
 checks.lanes[z]=pts.length;
}
const buf=fs.readFileSync(process.argv[2]||'previews/town.glb');
const gltf=await new GLTFLoader().parseAsync(buf.buffer.slice(buf.byteOffset,buf.byteOffset+buf.byteLength),'');
const pieces=compile(gltf.scene);
const sun=mapSun(gltf.scene);
if(!sun)throw Error('Missing Map Sun. Convert the Blender scene again.');
const bytes=pack(pieces,nav.blocks,nav,sun);
console.log('Sun direction',sun.toArray());
fs.writeFileSync('Brickside.pbmap',Buffer.from(bytes));
console.log({...checks,bytes:bytes.byteLength,chunks:pieces.length});

