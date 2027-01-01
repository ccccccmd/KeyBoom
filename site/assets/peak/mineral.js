// Derive a stone normal/roughness tile and connected mineral fault maps.
// These textures are generated once. No images, fonts or libraries to fetch.
function makeStoneTile(noise) {
  const size = 512,
    data = new Uint8Array(size * size * 4),
    heights = new Float32Array(size * size);
  const random = randomFrom(611);
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const p = y * size + x;
      let a = x + 0.38 * y + noise(x / 43, y / 34) * 11 + noise(x / 17, y / 17) * 3.9;
      let b = y + 0.2 * x + 0.71 * noise(x * 0.273, y * 0.273);
      const grains = noise(a * 0.09, b * 0.033);
      let h =
        0.175 * noise(a * 0.052, b * 0.061) + 0.51 * grains - 0.36 * Math.abs(noise(a * 0.14, b * 0.09));
      h += 0.47 * noise(a * 0.246, b * 0.096) + 0.19 * noise(a * 0.462, b * 0.13);
      h += 0.15 * noise(a * 0.611, b * 0.384) + 0.108 * noise(x * 0.789, y * 0.875);
      let z = noise(a * 0.036, b * 0.074);
      h += 0.34 * Math.tanh(z * 23);
      heights[p] = h;
      data[p * 4 + 2] = Math.round(255 * sat(0.52 + 0.275 * h + 0.15 * noise(x * 0.47, y * 0.45)));
      data[p * 4 + 3] = Math.round(255 * random());
    }
  }
  for (let y = 0; y < size; y++)
    for (let x = 0; x < size; x++) {
      const i = y * size + x,
        j = y * size;
      data[i * 4] = 255 * sat(0.5 + 0.57 * (heights[i] - heights[j + ((x + 1) % size)]));
      data[i * 4 + 1] = 255 * sat(0.5 + 0.57 * (heights[i] - heights[(i + size) % heights.length]));
    }
  return data;
}
function veins(seed) {
  const size = 1024;
  const canvas = typeof document === "undefined" ? new OffscreenCanvas(size, size) : document.createElement("canvas");
  canvas.width = size;
  canvas.height = size;
  const ctx = canvas.getContext("2d", { alpha: false }),
    r = randomFrom(seed);
  ctx.fillStyle = "black";
  ctx.fillRect(0, 0, size, size);
  ctx.lineJoin = "round";
  ctx.lineCap = "round";
  function branch(x, y, len, dir, w, depth) {
    const points = [[x, y]],
      n = Math.ceil(len / 13);
    let a = dir;
    for (let i = 0; i < n; i++) {
      const k = i / n;
      a = lerp(a, dir, 0.38) + (r() - 0.5) * 1.4;
      let l = (len / n) * (0.4 + 1.1 * r());
      let nx = x + cos(a) * l,
        ny = y + sin(a) * l;
      points.push([lerp(x, nx, 0.5) + (r() - 0.5) * 4, lerp(y, ny, 0.5) + (r() - 0.5) * 4], [nx, ny]);
      x = nx;
      y = ny;
      if (depth && r() < 0.136 && k < 0.92)
        branch(
          x,
          y,
          len * (0.14 + r() * 0.286),
          dir + (r() > 0.55 ? 1 : -1) * (0.4 + r() * 0.96),
          w * 0.47,
          depth - 1,
        );
    }
    ctx.globalCompositeOperation = "lighter";
    for (let i = 1; i < points.length; i++) {
      const k = i / points.length;
      const [px, py] = points[i - 1],
        [dx, dy] = points[i];
      const stroke = Math.max(0.18, w * (1 - 0.91 * k) * (r() * 0.78 + 0.68));
      ctx.beginPath();
      ctx.moveTo(px, py);
      ctx.lineTo(dx, dy);
      ctx.strokeStyle = "rgba(255,255,255," + (0.55 + 0.45 * r()) + ")";
      ctx.lineWidth = stroke;
      ctx.stroke();
    }
  }
  for (let i = 0; i < 27; i++) {
    let y = 73 + (i + r()) * 32;
    branch(
      -3,
      y,
      70 + pow(r(), 1.55) * 450,
      r() > 0.49 ? -0.32 - 0.99 * r() : 0.23 + 1.12 * r(),
      0.69 + r() * 2.76,
      2,
    );
  }
  // The longest vein follows the thrust of the mountain.
  branch(10, 251, 850, 1.055, 3.7, 2);
  branch(3, 552, 705, 0.68, 3.1, 2);
  branch(51, 776, 579, -0.77, 2.1, 2);
  return canvas;
}
const pre = `#version 300 es
precision highp float;
precision highp int;
uniform vec4 motion;  // time, charge, hot core, lift
uniform vec4 event;   // gap, angle, snap phase, release
uniform vec4 hammer; // spring displacement, contact x / y, contact age
uniform vec4 motion2; // pressure, tap, drift, phase
uniform float cadence;
// Act 1 cleaves the eclipse, 2 raises the crust, 3 tears it into orbit.
// The displacement is per vertex. Fragment cuts stay in object space.
uniform float act;
uniform float slab;
uniform vec4 view;    // x projection, y projection, transparent, pixel scale
uniform sampler2D stone;
#define T motion.x
#define Q motion.y
#define HOT motion.z
#define RISE motion.w
#define GAP event.x
#define YAW event.y
#define AGE event.z
#define OPEN event.w
#define PRESS motion2.x
#define TAP motion2.y
#define DRIFT motion2.z
#define PHASE motion2.w
float mantle(){return act==2. ? OPEN : 0.;}
float thunder(){return act==3. ? OPEN : 0.;}
float corona(){return act==4. ? OPEN : 0.;}
float cutOpen(){return act==1. ? OPEN : 0.;}
bool layered(){return (act==2. || act==4.) && OPEN>.001 && AGE<.38;}
float sat(float v){return clamp(v,0.,1.);}
float sq(float v){return v*v;}
float hash(vec2 p) {
    vec3 p3=fract(vec3(p.xyx)*vec3(.1031,.11369,.13787));
    p3+=dot(p3,p3.yzx+19.19);
    return fract((p3.x+p3.y)*p3.z);
}
mat2 rot(float a){float c=cos(a),s=sin(a);return mat2(c,s,-s,c);}
vec4 project(vec3 p){
    float w=1.-p.z*.118;
    return vec4(p.xy*view.xy,-p.z*.45,w);
}
vec3 camera(vec3 p){
    p.xz=rot(YAW)*p.xz;
    p.xy*=vec2(1.+hammer.x*.013-PRESS*.036,1.-hammer.x*.027-PRESS*.041);
    p.yz=rot(.075-.031*Q)*p.yz;
    p.y+=RISE-.013;
    return p;
}
float fault(float y) {
    if(y>.15) return .405*(y-.15)-.016;
    if(y>-.072) return -.016+(.15-y)*.846;
    return .173+(.072+y)*.612;
}
vec3 plasma(float v) {
    vec3 ice=mix(vec3(.026,.29,1.33),vec3(.24,.98,1.86),smoothstep(.15,.66,v));
    vec3 sun=mix(ice,vec3(1.77,.62,.096),smoothstep(.78,.997,v));
    sun=mix(sun,vec3(2.25,.267,.012),sat(mantle()*2.2));
    sun=mix(sun,vec3(.29,.13,1.94),sat(thunder()*3.));
    return mix(sun,vec3(.162,.86,2.36),sat(corona()*2.8));
}
float energize(float y) {
    return (1.-PRESS*.67)*smoothstep(.002,.056,Q)*(1.-smoothstep(-.669+1.39*Q,-.344+1.37*Q,y));
}
`;
const fullVert =
  pre +
  `
out vec2 uv;
void main() {
    vec2 pos=vec2((gl_VertexID<<1)&2,gl_VertexID&2);
    uv=pos;
    gl_Position=vec4(2.*pos-1.,.999,1.);
}
`;
const mountainVert =
  pre +
  `
layout(location=0) in vec3 position;
layout(location=1) in vec2 coord;
layout(location=2) in vec3 params;
layout(location=3) in vec3 pivot;
layout(location=4) in vec3 force;
layout(location=5) in float seed;
layout(location=6) in vec3 smoothN;
out vec3 shadeN;
out vec3 P;
out vec3 local;
out vec4 surface;
flat out vec3 meta;
void main(){
    float side=params.x, type=params.y;
    vec3 p=position;
    float fade=1.;
    float freeFlight=0.;
    if (slab!=0. && type>=3.) { gl_Position=vec4(2.,2.,2.,1.);return; }
    if(type>4.5) {
        // Ring fragments have their own axis, eccentricity and angular speed.
        float spin=max(AGE,0.)*(2.47+force.y*.66);
        float a=force.x*6.283185+.59*Q+spin;
        float ang=.319+.174*force.z+.074*Q+.19*corona();
        float radius=(.98+.21*force.y)*(1.-.30*PRESS+.053*corona());
        float front=sin(a);
        float orbit=smoothstep(.18+.17*seed,.65+.16*seed,Q);
        float eject=smoothstep(0.,.236,AGE);
        float size=orbit*(1.-smoothstep(.016,.244,AGE)+sat(corona())*.87);
        vec3 f=position;
        f.xy=rot(ang+.42*front+side*spin*2.)*f.xy;
        f.xz=rot(.71*front+seed+spin)*f.xz;
        vec2 xy=rot(ang)*vec2(radius*cos(a),-(.22+.07*force.z)*front);
        xy.y-=.078;
        xy*=1.+eject*(act==4. ? .02 : .17);
        p=vec3(xy,.823*front)+f*size*(.83+.46*front+.31*corona());
        fade=sat(size*1.6);
        freeFlight=1.;
    } else if(type>=3.) {
        float loft=view.w==0.?0.:smoothstep(.22+.28*seed,.81+seed*.17,Q);
        float drift=.012*sin(PHASE*2.+seed*43.);
        float turn=loft*(.18+seed*2.4);
        vec3 f=p-pivot;
        if(type>3.5) {
            // Newly fractured points leave the inner wall. Drag is
            // independent of the closing mountain and depends on mass.
            float age=max(0.,AGE-.04*seed);
            float progress=1.-exp(-(5.8-2.3*seed)*age);
            fade=smoothstep(0.,.035,age)*(1.-smoothstep(.165+.134*seed,.38+.196*seed,age));
            f*=fade;
            turn=age*(5.+seed*9.);
            p=pivot+force*progress;
            p.y-=1.57*age*age;
            freeFlight=1.;
        } else {
            vec3 dock=pivot+force*(loft*(.78+.35*cadence-.73*PRESS));
            dock.xy*=1.-PRESS*.127;
            dock.y+=drift*(.32+loft);
            dock.x+=.023*cos(PHASE+seed*35.)*loft;
            if(AGE>=0.) {
                // Heavy shards arc out around the silhouette. Their
                // magnetic catch is staggered, with a sharp stop and a
                // small residual tumble. No piece runs its flight backwards.
                float land=.344+.092*seed;
                float t=sat(AGE/land);
                float travel=1.-exp(-AGE*(10.4-4.7*seed));
                float catchUp=pow(t,4.);
                float arc=travel*(1.-catchUp);
                float bounce=max(0.,AGE-land);
                float hop=sin(bounce*47.)*exp(-bounce*32.);
                vec3 launch=pivot+force*.05;
                launch.xy*=.873;
                p=mix(launch,dock,catchUp);
                p+=force*arc*1.33;
                p.x+=side*(.24+.185*seed)*arc;
                p.y+=(.145-.22*seed)*arc+.109*sin(t*3.14159265)*side+.048*hop;
                p.z+=arc*(.16+.28*seed);
                turn+=side*(5.1+5.7*seed)*AGE*(1.-catchUp)+hop*.34;
                freeFlight=1.-catchUp;
            } else {
                p=dock;
            }
        }
        f.xy=rot(turn*side)*f.xy; f.xz=rot(turn*.87)*f.xz;
        p+=f;
    }
    if(type<3.5) {
        float lock=1.-freeFlight;
        p.y+=side*.12*thunder();
    p.xy=rot(.105*side*thunder())*p.xy;
    float gap=GAP-.058*thunder()+.053*cutOpen()-.128*mantle()+.035*corona();
        p.xy=rot(-side*(gap*.145+OPEN*.092)*lock)*p.xy;
        p.x+=side*gap*(.99+.21*p.y)*lock;
        p.y+=side*(-gap*.54+.008*Q)*lock;
        if (layered() && type<3.) {
            float level=slab;
            vec3 center=vec3(.02,.39*level,.14);
            vec3 axis=p-center;
            axis.xz=rot((level*.175+.07)*mantle()+(level*.48+side*.35)*corona())*axis.xz;
            axis.xy=rot((.08-level*level*.21)*mantle()+(.13*side+.27*level)*corona())*axis.xy;
            p=center+axis;
            p.y+=level*(.193*mantle()+.166*corona())-.065*OPEN;
            p.x+=(level==0. ? .189:-.099)*mantle()-.12*level*corona();
            p.z+=level*level*.106*mantle()+.14*level*side*corona();
        }
    }
    p=camera(p);
    p.y+=freeFlight*(-.015-RISE);
    gl_Position=project(p);
    P=p;
    shadeN=smoothN; shadeN.xy=rot(-side*(GAP*.114+OPEN*.062))*shadeN.xy;
    shadeN.xz=rot(YAW)*shadeN.xz;shadeN.yz=rot(.075-.031*Q)*shadeN.yz;
    local=position;
    surface=vec4(coord,params.z,fade);
    meta=vec3(side,type,seed);
}
`;
const mountainFrag =
  pre +
  `
uniform sampler2D veinL;
uniform sampler2D veinR;
in vec3 P;
in vec3 local;
in vec3 shadeN;
in vec4 surface;
flat in vec3 meta;
out vec4 color;
void main() {
    float side=meta.x, type=meta.y;
    // Clip on inclined, jagged geological bedding planes. The underside
    // and tip move independently; the material coordinates never slide.
    float bed=local.y-.228*local.x+.041*local.z
        +.025*sin(16.*local.x+local.z*17.)+.016*sin(local.x*51.+local.z*3.);
    if(layered() && type<3.) {
        float level=bed>.167 ? 1. : (bed<-.216 ? -1. : 0.);
        if(level!=slab) discard;
    }
    vec2 uv=surface.xy;
    vec3 v=normalize(vec3(0.,0.,8.5)-P);
    vec3 n=normalize(cross(dFdx(P),dFdy(P)));
    if(type<.5&&dot(shadeN,shadeN)>.01) n=normalize(mix(n,normalize(shadeN),.71));
    vec2 tex=vec2(local.x*side+.224*local.z,local.y+.09*local.z);
    vec4 bump=texture(stone,tex*vec2(1.18,.93));
    vec4 dust=texture(stone,tex.yx*vec2(2.31,3.18)+.247);
    n=normalize(n+vec3(side,1.,0.)*((bump.xy-.5)*.98+(dust.yx-.5)*.26).xyx);
    vec3 key=normalize(vec3(-.886,.713,-.173));
    vec3 fill=normalize(vec3(.94,.53,-.51));
    float edge=pow(1.-sat(dot(v,n)),3.);
    float sun=sat(dot(n,key));
    float glint=sat(dot(n,normalize(key+v)));
    float bright=smoothstep(.075,.92,bump.b)*(.69+.74*dust.a);
    float ao=surface.z;
    vec3 rock=vec3(.006,.008,.013)*(.7+ao)*(.55+bright);
    rock+=vec3(.139,.182,.226)*sun*sun*bright*ao*ao;
    rock+=vec3(.82,.918,1.)*(pow(glint,23.)*.28+pow(glint,99.)*.64)*bright*ao;
    rock+=vec3(.21,.28,.36)*edge*sun*bright*.82*ao;
    rock+=vec3(.217,.08,.026)*pow(sat(dot(n,fill)),2.5)*ao*(.22+.91*bright)*smoothstep(-.32,.54,P.x);
    rock*=vec3(1.16,1.21,1.29);
    rock+=vec3(.08,.112,.162)*pow(sun,3.)*bright;
    vec3 e=plasma(Q+.27*HOT);
    float y=local.y;
    float power=energize(y);
    float head=exp(-sq((y+.56-1.197*Q)/.119))*TAP;
    float flicker=.94+.06*sin(y*13.-PHASE*12.)+.079*TAP+.46*head;
    float thickness=.004+.0084*Q+.009*HOT+.003*head;
    float innerGlow=pow(1.-sat(uv.x),3.0);
    if(type<.5) {
        vec2 ve=uv;
        float vein=side<0.?texture(veinL,ve).r:texture(veinR,ve).r;
        float halo=side<0.?textureLod(veinL,ve,3.8).r:textureLod(veinR,ve,3.8).r;
        float edgeHeat=exp(-uv.x/thickness);
        float progress=sat(.615+.41*Q+.17*HOT-uv.x*1.32+.086*sin(35.*uv.y+4.*uv.x));
        float flow=power*progress*progress;
        float flash=.42+.46*pow(Q,2.)+.19*TAP+.67*head+1.61*HOT;
        float filament=edgeHeat*(.37+1.1*bump.b)*power*flicker*(1.73+1.62*HOT);
        // A narrow warm mineral seam at rest, overtaken locally by each hit.
        float restLight=1.-smoothstep(.01,.63,power);
        float patina=(.18+.94*bump.b)*(.63+.33*sin(23.*y+bump.b));
        rock+=vec3(1.,.41,.087)*restLight*patina*(.88*exp(-uv.x/.0058)
           +.052*exp(-uv.x/.056)+.017*vein*exp(-uv.x/.21));
        float reflection=pow(sat(dot(n,normalize(vec3(-side,.13,.19)))),2.)*bright;
        rock+=e*(.012+power)*innerGlow*(.018+.058*Q+.145*HOT)*(.33+1.14*reflection);
        rock+=e*(filament+flow*(vein*2.31+halo*.49)*flash);
        rock+=vec3(1.,.87,.53)*edgeHeat*power*Q*(.43+1.32*HOT);
        rock+=vec3(1.,.85,.44)*pow(vein,2.)*HOT*progress*1.17;
        rock+=vec3(.16,.21,.29)*exp(-abs(uv.x-1.)*137.)*(.13+.63*sun)*ao;
        rock+=vec3(.32,.48,.62)*edgeHeat*power*.061;
    } else if(type<1.5) {
        float inside=smoothstep(.03,.81,uv.x);
        float core=power*flicker*(.127+Q*.34+.63*HOT);
        float facets=.083+pow(sat(.14+bump.z*.97+.24*n.y+.24*n.z),5.)*1.59;
        rock*=.41;
        rock+=e*(core*facets*(.32+inside*.88)+.003);
        rock+=vec3(1.,.358,.074)*.145*facets*(1.-power);
        rock+=vec3(1.,.62,.31)*HOT*power*facets*inside*.157;
    } else {
        float sheen=pow(sat(dot(n,normalize(vec3(-side,.53,.31)))),2.);
        float emission=power*(.039+.051*Q+.138*HOT);
        rock+=e*emission*sheen*(.13+.76*bright+OPEN*.64);
        if(type>2.5) {
            float sideLight=smoothstep(.18,.91,Q)*(.58+.42*meta.z);
            float lip=pow(sat(dot(n,normalize(vec3(-side,.12,.29)))),4.);
            rock=rock*.82+e*sideLight*((.268+.92*HOT)*lip+.026*edge+.002);
        }
        if(type>3.5) rock=rock*.62+e*(.018+1.01*pow(meta.z,6.)+sheen*.65)*surface.w*surface.w;
    }
    if(type<3.) {
        // Suppress ambient light at the moment of compression.
        rock*=1.-.57*PRESS;
        float facet=pow(.29+.71*bump.z,2.)*(.62+1.22*dust.z);
        float fracture=exp(-uv.x*12.);
        if(type<1.5) {
            float rim=type<.5 ? fracture : .71;
            rock+=vec3(1.95,.622,.068)*cutOpen()*rim*facet;
    rock+=vec3(.21,.18,1.39)*thunder()*(rim*facet+.61*fracture);
            rock+=vec3(1.,.87,.53)*pow(rim,4.)*.57*HOT;
        }
        if(layered()) {
            float lip=min(abs(bed-.167),abs(bed+.216));
            float ridge=exp(-lip*(17.+9.*bump.b));
            float edgeFire=ridge*(.19+facet)+2.38*exp(-lip*114.);
            rock+=vec3(2.7,.33,.009)*mantle()*edgeFire;
            rock+=vec3(1.61,.84,.23)*mantle()*pow(ridge,5.);
            rock+=vec3(.16,1.18,2.)*corona()*edgeFire;
        }
    }
    if(type>4.5) {
        float sunEdge=pow(sat(dot(n,normalize(vec3(.5,-.89,.116)))),2.);
        float silver=pow(sat(dot(n,normalize(vec3(-.45,.91,.22)))),3.);
        rock=vec3(.01,.016,.026)+vec3(.56,.72,.94)*silver
            +vec3(2.,.83,.085)*sunEdge*(.58+meta.z*.85);
    }
    float dt=hammer.w;
    vec2 off=local.xy-hammer.yz;
    float rr=length(off);
    float glow=exp(-abs(rr-(1.-exp(-16.*dt))*.31)*44.)*exp(-dt*10.);
    float impulse=1.-smoothstep(.016,.24,dt);
    if(type<1.5){
        float strike=pow(sat(1.-rr*4.82),2.)*impulse;
        float reflectivity=.22+max(0.,dot(n,normalize(vec3(-off,.14))));
        rock+=plasma(max(Q,.14))*(glow*.238+strike*1.28)*reflectivity*(.47+bright);
    }
    color=vec4(rock*surface.w,surface.w);
}
`;
