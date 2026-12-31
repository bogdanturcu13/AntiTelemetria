// Tablas de países por IP: node gen.mjs <carpeta de salida>. Después hay que repetir mapa.mjs.
import fs from 'fs';import readline from 'readline';import {createRequire} from 'module';
const rq=createRequire(import.meta.url),W=rq('world-countries');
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
fs.writeFileSync(O+'/paises.txt',ccs.map(c=>c+'\t'+(c?nom.of(c):'Desconocido')).join('\n'));
console.log('v4',s4.length,b4.length,'v6',s6.length,b6.length,'paises',ccs.length);
