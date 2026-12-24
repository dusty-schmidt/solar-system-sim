import { spreadDisk, G } from './disk.mjs'; import { GpuGravity } from '/js/core/gravity-gpu.js'; import { Sim } from '/js/core/sim.js'; import { rcritFactor } from '/js/core/encounter.js';
import { directSolver } from '/js/core/solvers.js'; import { splitForces } from '/js/core/encounter.js';
const log=t=>postMessage(t), q=new URLSearchParams(location.search);
const med=async(f,k=15)=>{const t=[];for(let i=0;i<k;i++){const a=performance.now();await f();t.push(performance.now()-a)}t.sort((a,b)=>a-b);return t[k>>1].toFixed(3)};
try{
 const {instance:{exports:K}}=await WebAssembly.instantiate(await(await fetch('k.wasm')).arrayBuffer());
 const A=[0,1,2,3,4,5,6,7,8].map(k=>new Float64Array(K.memory.buffer,K.ptr(k),65536));
 const gpu=await GpuGravity.create({anyAdapter:true}); log('gpu '+gpu?.name+' cores '+navigator.hardwareConcurrency+' isolated '+crossOriginIsolated);
 for(const n of [100,500,2500,5000,10000,20000,50000]){
  const {cfg,bodies}=spreadDisk(n); const N=bodies.length;
  const s=n<=5000?new Sim(cfg,bodies,{threads:1}):(()=>{const s={n:N,G,M:1,cfg,ax:new Float64Array(N),ay:new Float64Array(N),az:new Float64Array(N)};for(const k of ['x','y','z','m'])s[k]=Float64Array.from(bodies,b=>b[k]);return s})();
  let o=`n=${n}`;
  if(gpu){for(let i=0;i<30;i++)await gpu.accelerations(s);o+=` | gpu ${await med(()=>gpu.accelerations(s),n>1e4?21:101)} ms`}
  const g=[s.ax.slice(),s.ay.slice(),s.az.slice()];
  for(let i=0;i<N;i++){A[0][i]=s.x[i];A[1][i]=s.y[i];A[2][i]=s.z[i];A[3][i]=s.m[i];A[4][i]=rcritFactor(s.m[i],1);A[5][i]=Math.hypot(s.x[i],s.y[i],s.z[i])}
  if(n<=20000){o+=` | wasm64 1 thread ${await med(()=>K.rows64(0,N,N,G,1e-8),7)}`;
   const e=[];for(let i=0;i<N;i++)e.push(Math.hypot(g[0][i]-A[6][i],g[1][i]-A[7][i],g[2][i]-A[8][i])/Math.hypot(A[6][i],A[7][i],A[8][i]));e.sort((a,b)=>a-b);o+=` (gpu error median ${e[N>>1].toExponential(1)} max ${e[N-1].toExponential(1)})`;}
  o+=` | wasm32 ${await med(()=>{K.prep32(N);K.rows32(0,N,N,G,1e-8)},5)}`;
  o+=` | tree0.4 ${await med(()=>K.tree(N,G,1e-8,0.4),7)} | tree0.2 ${await med(()=>K.tree(N,G,1e-8,0.2),7)}`;
  if(n<=5000){o+=` | js1 ${await med(()=>{directSolver.accelerations(s);splitForces(s)},9)}`;
   if(crossOriginIsolated){s.threads=8;for(let i=0;i<20;i++)directSolver.accelerations(s);o+=` | js8 ${await med(()=>{directSolver.accelerations(s);splitForces(s)},15)}`;s.close()}}
  log(o);}
}catch(e){log('ERR '+e.stack)}
log('DONE');
