// Contornos del mapa: node mapa.mjs <paises.txt> <mapa.bin>
import fs from 'fs';import {feature} from 'topojson-client';import {presimplify,simplify,sphericalTriangleArea} from 'topojson-simplify';import {createRequire} from 'module';
const rq=createRequire(import.meta.url),W=rq('world-countries');
// Se simplifica sobre la topología, para que dos países vecinos sigan compartiendo la misma frontera.
const A=simplify(presimplify(rq('world-atlas/countries-50m.json'),sphericalTriangleArea),Number(process.argv[4]||6e-7));
const ccs=fs.readFileSync(process.argv[2],'utf8').split('\n').map(l=>l.split('\t')[0]);
// Proyección Natural Earth I
const pr=(lo,la)=>{const f=la*Math.PI/180,l=lo*Math.PI/180,p=f*f,q=p*p;return[l*(0.8707-0.131979*p+q*(-0.013791+q*(0.003971*p-0.001529*q))),-f*(1.007226+p*(0.015085+q*(-0.044475+0.028874*p-0.005916*q)))]};
const xm=pr(180,0)[0],y0=pr(0,84)[1],y1=pr(0,-57)[1];
const q=(lo,la)=>{const[x,y]=pr(lo,Math.max(-57,Math.min(84,la)));return[Math.round((x+xm)/(2*xm)*65535),Math.round((y-y0)/(y1-y0)*65535)]};
// Los contornos que cruzan el meridiano 180 se parten en dos, uno a cada lado del mapa.
const corta=(r,L,m)=>{const o=[];r.forEach((a,i)=>{const b=r[(i+1)%r.length],da=(a[0]-L)*m<=0,db=(b[0]-L)*m<=0;if(da)o.push(a);if(da!==db){const t=(L-a[0])/(b[0]-a[0]);o.push([L,a[1]+(b[1]-a[1])*t])}});
 return o.flatMap((a,i)=>{const b=o[(i+1)%o.length];if(a[0]!==L||b[0]!==L)return[a];const n=Math.ceil(Math.abs(a[1]-b[1])/2)||1;return[...Array(n).keys()].map(k=>[L,a[1]+(b[1]-a[1])*k/n])})};
const parte=r=>{r=r.slice(0,-1);let d=0,c=false;const u=r.map((p,i)=>{if(i){const s=p[0]-r[i-1][0];if(s>180){d-=360;c=true}else if(s<-180){d+=360;c=true}}return[p[0]+d,p[1]]});
 if(!c)return[r];return[-360,0,360].map(k=>corta(corta(u.map(p=>[p[0]+k,p[1]]),180,1),-180,-1)).filter(x=>x.length>2)};
const num={};for(const w of W)num[w.ccn3]=w;const poly={};
for(const f of feature(A,A.objects.countries).features){const w=num[f.id];if(w?.cca2==='AQ')continue;const cc=w?.cca2||(f.properties.name==='Kosovo'?'XK':'');const R=f.geometry.type==='Polygon'?f.geometry.coordinates:f.geometry.coordinates.flat();(poly[cc]??=[]).push(...R.flatMap(parte).map(r=>r.map(p=>q(...p)).filter((p,i,a)=>{const z=a.at(i-1);return p[0]!==z[0]||p[1]!==z[1]})))}
const L=[];const w16=v=>{const b=Buffer.alloc(2);b.writeUInt16LE(v);L.push(b)};
const all=ccs.map((c,i)=>i).filter(i=>ccs[i]!=='AQ');w16(all.length);
for(const i of all){const c=ccs[i],w=W.find(x=>x.cca2===c);let[lat,lo]=w?w.latlng:[0,0];const o={US:[39,-98],FR:[46.5,2.5],NO:[61.5,9],RU:[60,95],CA:[57,-105]}[c];if(o)[lat,lo]=o;const[cx,cy]=q(lo,lat);const R=(poly[c]||[]).filter(r=>r.length>2);w16(i);w16(cx);w16(cy);w16(R.length);for(const r of R){w16(r.length);for(const[x,y]of r){w16(x);w16(y)}}}
fs.writeFileSync(process.argv[3],Buffer.concat(L));
console.log('mapa',Buffer.concat(L).length,'puntos',Object.values(poly).flat().flat().length,'países',Object.keys(poly).length,'aspecto',(2*xm)/(y1-y0));
