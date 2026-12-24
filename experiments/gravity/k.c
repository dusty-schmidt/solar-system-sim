// clang --target=wasm32 -O3 -msimd128 -nostdlib
#include <wasm_simd128.h>
#define MAX 65536
typedef double D; typedef float F; typedef v128_t V;
D x[MAX],y[MAX],z[MAX],m[MAX],c[MAX],r[MAX],ax[MAX],ay[MAX],az[MAX];
static int hx[MAX],hy[MAX],hz[MAX]; static F lx[MAX],ly[MAX],lz[MAX],fm[MAX],fc[MAX],fr[MAX];
#define EX(n) __attribute__((export_name(#n)))
EX(ptr) int ptr(int k){D*a[]={x,y,z,m,c,r,ax,ay,az};return (int)a[k];}
static D cb(D a,D g){for(int i=0;i<5;i++)g-=(g*g*g-a)/(3*g*g);return g;}
static D change(int i,int j,D d2){ // K
  D rs=r[i]+r[j],g=c[i]>c[j]?c[i]:c[j],a=c[i]*c[i]*c[i]+c[j]*c[j]*c[j];
  if(a==0)return 1; D rc=cb(a,g)*rs; if(d2>=rc*rc)return 1;
  D q=(__builtin_sqrt(d2)-0.1*rc)/(0.9*rc); return q<=0?0:q>=1?1:q*q/(2*q*q-2*q+1);}
EX(rows64) void rows64(int from,int to,int n,D G,D e2){
  if(n&1){m[n]=0;x[n]=1e9;c[n]=0;r[n]=0;y[n]=z[n]=0;}
  for(int i=from;i<to;i++){V xi=wasm_f64x2_splat(x[i]),yi=wasm_f64x2_splat(y[i]),zi=wasm_f64x2_splat(z[i]),ci=wasm_f64x2_splat(c[i]),ri=wasm_f64x2_splat(r[i]),E=wasm_f64x2_splat(e2),sx=wasm_f64x2_splat(0),sy=sx,sz=sx;
    for(int j=0;j<n;j+=2){V dx=wasm_f64x2_sub(wasm_v128_load(x+j),xi),dy=wasm_f64x2_sub(wasm_v128_load(y+j),yi),dz=wasm_f64x2_sub(wasm_v128_load(z+j),zi);
      V d2=wasm_f64x2_add(wasm_f64x2_add(wasm_f64x2_mul(dx,dx),wasm_f64x2_mul(dy,dy)),wasm_f64x2_mul(dz,dz)),r2=wasm_f64x2_add(d2,E);
      V k=wasm_f64x2_div(wasm_v128_load(m+j),wasm_f64x2_mul(r2,wasm_f64x2_sqrt(r2)));
      V b=wasm_f64x2_mul(wasm_f64x2_add(ci,wasm_v128_load(c+j)),wasm_f64x2_add(ri,wasm_v128_load(r+j)));
      V near=wasm_f64x2_lt(d2,wasm_f64x2_mul(b,b));
      if(__builtin_expect(wasm_v128_any_true(near),0)){D t[2],q[2];wasm_v128_store(t,k);wasm_v128_store(q,d2);for(int l=0;l<2;l++)t[l]=j+l==i?0:t[l]*change(i,j+l,q[l]);k=wasm_v128_load(t);}
      sx=wasm_f64x2_add(sx,wasm_f64x2_mul(k,dx));sy=wasm_f64x2_add(sy,wasm_f64x2_mul(k,dy));sz=wasm_f64x2_add(sz,wasm_f64x2_mul(k,dz));}
    ax[i]=G*(wasm_f64x2_extract_lane(sx,0)+wasm_f64x2_extract_lane(sx,1));ay[i]=G*(wasm_f64x2_extract_lane(sy,0)+wasm_f64x2_extract_lane(sy,1));az[i]=G*(wasm_f64x2_extract_lane(sz,0)+wasm_f64x2_extract_lane(sz,1));}}
#define S 1024.0
static int cell(D v){return (int)__builtin_floor(v*S+0.5);}
EX(prep32) void prep32(int n){for(int i=0;i<n;i++){hx[i]=cell(x[i]);lx[i]=x[i]-hx[i]/S;hy[i]=cell(y[i]);ly[i]=y[i]-hy[i]/S;hz[i]=cell(z[i]);lz[i]=z[i]-hz[i]/S;fm[i]=m[i];fc[i]=c[i];fr[i]=r[i];}
  for(int i=n;i&3;i++){hx[i]=1<<28;hy[i]=hz[i]=0;lx[i]=ly[i]=lz[i]=fm[i]=fc[i]=fr[i]=0;}}
#define f4 wasm_f32x4_splat
EX(rows32) void rows32(int from,int to,int n,D G,D e2){
  for(int i=from;i<to;i++){V xi=wasm_i32x4_splat(hx[i]),yi=wasm_i32x4_splat(hy[i]),zi=wasm_i32x4_splat(hz[i]),xl=f4(lx[i]),yl=f4(ly[i]),zl=f4(lz[i]),ci=f4(fc[i]),ri=f4(fr[i]),E=f4(e2),U=f4(1/S),sx=f4(0),sy=sx,sz=sx;
    for(int j=0;j<n;j+=4){
#define DIF(h,l,hi,li) wasm_f32x4_add(wasm_f32x4_mul(wasm_f32x4_convert_i32x4(wasm_i32x4_sub(wasm_v128_load(h+j),hi)),U),wasm_f32x4_sub(wasm_v128_load(l+j),li))
      V dx=DIF(hx,lx,xi,xl),dy=DIF(hy,ly,yi,yl),dz=DIF(hz,lz,zi,zl);
      V d2=wasm_f32x4_add(wasm_f32x4_add(wasm_f32x4_mul(dx,dx),wasm_f32x4_mul(dy,dy)),wasm_f32x4_mul(dz,dz)),r2=wasm_f32x4_add(d2,E);
      V k=wasm_f32x4_div(wasm_v128_load(fm+j),wasm_f32x4_mul(r2,wasm_f32x4_sqrt(r2)));
      V b=wasm_f32x4_mul(wasm_f32x4_add(ci,wasm_v128_load(fc+j)),wasm_f32x4_add(ri,wasm_v128_load(fr+j)));
      V near=wasm_f32x4_lt(d2,wasm_f32x4_mul(b,b));
      if(__builtin_expect(wasm_v128_any_true(near),0)){F t[4],q[4];wasm_v128_store(t,k);wasm_v128_store(q,d2);for(int l=0;l<4&&j+l<n;l++)t[l]=j+l==i?0:t[l]*change(i,j+l,q[l]);k=wasm_v128_load(t);}
      sx=wasm_f32x4_add(sx,wasm_f32x4_mul(k,dx));sy=wasm_f32x4_add(sy,wasm_f32x4_mul(k,dy));sz=wasm_f32x4_add(sz,wasm_f32x4_mul(k,dz));}
#define H(v) ((D)wasm_f32x4_extract_lane(v,0)+wasm_f32x4_extract_lane(v,1)+wasm_f32x4_extract_lane(v,2)+wasm_f32x4_extract_lane(v,3))
    ax[i]=G*H(sx);ay[i]=G*H(sy);az[i]=G*H(sz);}}
// quadtree, leaves of up to 16
#define NODES 131072
static int kid[NODES],cnt[NODES],first[NODES],ord[MAX],tmp[MAX],nn; static D nx[NODES],ny[NODES],nz[NODES],nm[NODES],ns[NODES],nc[NODES],nr[NODES];
static void build(int q,int a,int b,D X,D Y,D h,int depth){
  first[q]=a;cnt[q]=b-a;kid[q]=0;
  if(b-a>16&&depth<40){int s[5]={0};for(int k=a;k<b;k++){int i=ord[k];s[1+((x[i]>=X)|((y[i]>=Y)<<1))]++;}
    s[0]=a;for(int k=1;k<5;k++)s[k]+=s[k-1];int p[4]={s[0],s[1],s[2],s[3]};for(int k=a;k<b;k++){int i=ord[k];tmp[p[(x[i]>=X)|((y[i]>=Y)<<1)]++]=i;}
    for(int k=a;k<b;k++)ord[k]=tmp[k];
    kid[q]=nn;int K=nn;nn+=4;for(int k=0;k<4;k++)build(K+k,s[k],s[k+1],X+(k&1?h:-h)/2,Y+(k&2?h:-h)/2,h/2,depth+1);
  }
  D M=0,sx=0,sy=0,sz=0,cm=0,rm=0;for(int k=a;k<b;k++){int i=ord[k];M+=m[i];sx+=m[i]*x[i];sy+=m[i]*y[i];sz+=m[i]*z[i];if(c[i]>cm)cm=c[i];if(r[i]>rm)rm=r[i];}
  nm[q]=M;if(M>0){sx/=M;sy/=M;sz/=M;}nx[q]=sx;ny[q]=sy;nz[q]=sz;nc[q]=cm;nr[q]=rm;
  D far=0;for(int k=a;k<b;k++){int i=ord[k];D u=x[i]-sx,v=y[i]-sy,w=z[i]-sz,d=u*u+v*v+w*w;if(d>far)far=d;}ns[q]=__builtin_sqrt(far);}
EX(tree) D tree(int n,D G,D e2,D theta){
  D h=0;for(int i=0;i<n;i++){ord[i]=i;D a=__builtin_fabs(x[i]),b=__builtin_fabs(y[i]);if(a>h)h=a;if(b>h)h=b;}
  nn=1;build(0,0,n,0,0,h,0);D pairs=0;
  for(int i=0;i<n;i++){int st[256],sp=0;st[sp++]=0;D sx=0,sy=0,sz=0;
    while(sp){int q=st[--sp];if(!cnt[q])continue;D dx=nx[q]-x[i],dy=ny[q]-y[i],dz=nz[q]-z[i],d2=dx*dx+dy*dy+dz*dz,s=ns[q],need=s/theta,b=(c[i]+nc[q])*(r[i]+nr[q])+s;
      if(b>need)need=b;
      if(d2>need*need){D r2=d2+e2,k=nm[q]/(r2*__builtin_sqrt(r2));sx+=k*dx;sy+=k*dy;sz+=k*dz;pairs++;}
      else if(kid[q])for(int k=0;k<4;k++)st[sp++]=kid[q]+k;
      else for(int p=first[q];p<first[q]+cnt[q];p++){int j=ord[p];if(j==i)continue;pairs++;D dx=x[j]-x[i],dy=y[j]-y[i],dz=z[j]-z[i],d2=dx*dx+dy*dy+dz*dz,r2=d2+e2,k=m[j]/(r2*__builtin_sqrt(r2)),b=(c[i]+c[j])*(r[i]+r[j]);if(d2<b*b)k*=change(i,j,d2);sx+=k*dx;sy+=k*dy;sz+=k*dz;}}
    ax[i]=G*sx;ay[i]=G*sy;az[i]=G*sz;}
  return pairs/n;}
