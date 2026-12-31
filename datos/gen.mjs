import fs from 'fs';import readline from 'readline';import {feature} from 'topojson-client';import {createRequire} from 'module';
const rq=createRequire(import.meta.url),W=rq('world-countries'),A=rq('world-atlas/countries-110m.json');
const O=process.argv[2];const nom=new Intl.DisplayNames(['es'],{type:'region'});
const dir='node_modules/@ip-location-db/geo-whois-asn-country/geo-whois-asn-country-';
const ccs=[''],ix={};const id=c=>c?ix[c]??=ccs.push(c)-1:0;
for(const w of [...W].sort((a,b)=>a.cca2<b.cca2?-1:1))id(w.cca2);
// Los rangos pueden ir anidados: manda siempre el más pequeño, que es el más concreto.
async function rng(f,sh){const S=[],C=[],P=[];const pon=(x,k)=>{if(S.length&&S.at(-1)===x){S.pop();C.pop()}if(C.at(-1)!==k){S.push(x);C.push(k)}};
const cierra=t=>{while(P.length&&P.at(-1)[0]<t){const[e]=P.pop();while(P.length&&P.at(-1)[0]<=e)P.pop();if(P.length)pon(e+1n,P.at(-1)[1])}};
for await(const l of readline.createInterface({input:fs.createReadStream(dir+f)})){const[a,b,c]=l.split(',');const x=BigInt(a)>>sh,y=BigInt(b)>>sh;if(sh&&BigInt(b)-BigInt(a)+1n<(1n<<sh))continue;cierra(x);P.push([y,id(c)]);pon(x,id(c))}
cierra(1n<<130n);return[S,C]}
const[s4,c4]=await rng('ipv4-num.csv',0n);const b4=Buffer.alloc(s4.length*5);s4.forEach((v,i)=>b4.writeUInt32LE(Number(v>0xffffffffn?0xffffffffn:v),i*4));c4.forEach((v,i)=>b4[s4.length*4+i]=v);
const[s6,c6]=await rng('ipv6-num.csv',64n);const b6=Buffer.alloc(s6.length*9);s6.forEach((v,i)=>b6.writeBigUInt64LE(v,i*8));c6.forEach((v,i)=>b6[s6.length*8+i]=v);
if(ccs.length>255)throw Error(ccs.length);
fs.writeFileSync(O+'/ip4.bin',b4);fs.writeFileSync(O+'/ip6.bin',b6);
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
for(const f of feature(A,A.objects.countries).features){const w=num[f.id];if(w?.cca2==='AQ')continue;const cc=w?.cca2||(f.properties.name==='Kosovo'?'XK':'');const R=f.geometry.type==='Polygon'?f.geometry.coordinates:f.geometry.coordinates.flat();(poly[cc]??=[]).push(...R.flatMap(parte).map(r=>r.map(p=>q(...p))))}
const L=[];const w16=v=>{const b=Buffer.alloc(2);b.writeUInt16LE(v);L.push(b)};
const all=ccs.map((c,i)=>i).filter(i=>ccs[i]!=='AQ');w16(all.length);
for(const i of all){const c=ccs[i],w=W.find(x=>x.cca2===c);let[lat,lo]=w?w.latlng:[0,0];const o={US:[39,-98],FR:[46.5,2.5],NO:[61.5,9],RU:[60,95],CA:[57,-105]}[c];if(o)[lat,lo]=o;const[cx,cy]=q(lo,lat);const R=(poly[c]||[]).filter(r=>r.length>2);w16(i);w16(cx);w16(cy);w16(R.length);for(const r of R){w16(r.length);for(const[x,y]of r){w16(x);w16(y)}}}
fs.writeFileSync(O+'/mapa.bin',Buffer.concat(L));
fs.writeFileSync(O+'/paises.txt',ccs.map(c=>c+'\t'+(c?nom.of(c):'Desconocido')).join('\n'));
console.log('v4',s4.length,b4.length,'v6',s6.length,b6.length,'mapa',Buffer.concat(L).length,'paises',ccs.length,'aspecto',(2*xm)/(y1-y0), Object.keys(poly).length);
