import { makeConfig, G, EARTH } from '/js/core/params.js'; import { makeDisk } from '/js/core/disk.js'; import { rng } from '/js/core/rng.js';
export { G };
// spread: dN/dm ~ m^-1.6, heaviest/lightest = ratio
export function spreadDisk(n, seed=1, ratio=100, earths=30, q=1.6, extra={}) {
  const cfg=makeConfig({n:Math.min(n,5000),seed,diskMass:earths*EARTH,...extra}); const c={...cfg,n}, b=makeDisk(c), R=rng(seed^77), p=1-q; let s=0;
  const w=b.map(()=>{const u=R();const v=(1+u*(ratio**p-1))**(1/p);s+=v;return v});
  b.forEach((o,i)=>{const f=w[i]/s*c.diskMass/o.m;for(const k of ['m','ice','metal','sulfide','oxides','organics','co2','co'])o[k]*=f});
  let P=[0,0,0],M=c.starMass; const V=['vx','vy','vz']; for(const o of b){M+=o.m;V.forEach((k,d)=>P[d]+=o.m*o[k])} 
  // star moves at -P/starMass: zero total momentum by shift
  for(const o of b)V.forEach((k,d)=>{o[k]-=P[d]/M});
  return {cfg,bodies:b};
}
