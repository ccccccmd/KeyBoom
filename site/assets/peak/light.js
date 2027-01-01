const skyFrag =
  pre +
  `
in vec2 uv;
out vec4 color;
float fog(vec2 p) {
    return textureLod(stone,p*.095,3.6).b*.56+textureLod(stone,p*.21+.18,2.1).b*.33+
      textureLod(stone,p*.42+.62,1.2).b*.11;
}
void main() {
    vec2 p=(uv*2.-1.)/view.xy;
    vec2 center=vec2(.015,RISE);
    vec2 s=p-center;
    vec3 ray=plasma(Q+.25*HOT);
    float r=length(s);
    vec2 cloud=p*vec2(.95,1.51)+vec2(.115*DRIFT,.086*cos(PHASE));
    float cl=fog(cloud+fog(cloud+.39)*.63);
    float f=max(.025,cl-.31);
    vec3 night=vec3(.0021,.0033,.0058)*(1.-.7*smoothstep(.48,1.91,r));
    night+=vec3(.034,.054,.081)*exp(-dot(p-vec2(-.41,.187),p-vec2(-.41,.187))*1.63)*(.57+1.7*f);
    night+=vec3(.0039,.006,.009)*f;
    night+=vec3(.048,.034,.018)*exp(-length((p-vec2(.67,.48))*vec2(1.,1.3))*2.79)*f;
    float haze=exp(-r*r*2.15)*(.23+2.71*f);
    float energy=pow(Q,2.)*.021+HOT*.085;
    night+=ray*haze*energy;
    float cutoff=1.-smoothstep(.84,1.36,r);
    vec3 col=night*mix(1.,cutoff*(.002+.02*Q),view.z);
    float alpha=mix(1.,cutoff*(.035+.036*Q),view.z);
    // The advancing shadow is the counter. At totality the last sliver
    // coalesces into one hot bead on the face nearest the summit.
    vec2 d=p-vec2(.704-.009*DRIFT,.602+.009*DRIFT);
    // The slash bisects the solar disc on the same plane as the
    // fracture. In the fourth release the eclipse falls into the core.
    vec2 normal=normalize(vec2(-.74,1.));
    d+=vec2(.63,.50)*sat(corona());
    float side=dot(d,normal);
    float separation=.049*cutOpen();
    d-=normal*sign(side)*separation;
    float halfMask=smoothstep(separation-.004,separation+.004,abs(side));
    halfMask=mix(1.,halfMask,sat(cutOpen()*8.));
    float radius=.163+.016*Q+.093*corona();
    float dist=length(d), e=dist-radius;
    float aa=max(.001,fwidth(e)*.75);
    float sun=(1.-smoothstep(-aa,aa,e))*halfMask;
    float eclipse=smoothstep(.12,1.,Q);
    vec2 axis=vec2(.878,.479);
    float occluder=length(d-axis*radius*(2.15-2.14*eclipse))-radius*.957;
    float shadow=1.-smoothstep(-aa,aa,occluder);
    vec3 red=mix(vec3(.25,.017,.005),vec3(1.16,.135,.041),smoothstep(-.16,.086,d.y));
    red*=1.-(1.-smoothstep(-.098,.007,d.y+(f-.24)*.19+.04*d.x))*(.19+.59*f);
    vec3 disc=mix(red,vec3(.006,.0024,.0028),shadow);
    float angle=atan(d.y,d.x), rim=exp(-abs(e)/(.0048+.0038*eclipse));
    float rimHeat=smoothstep(.39,.98,Q);
    float bead=exp(-length(d+axis*radius)*54.)*rimHeat;
    vec3 gold=mix(vec3(1.39,.49,.071),vec3(.61,.29,2.1),sat(3.*thunder()))*halfMask;
    float sparks=.54+.28*sin(angle*7.+Q*4.)+.18*sin(angle*17.-Q*7.);
    float halo=exp(-max(0.,e)*13.);
    col+=vec3(.094,.019,.0031)*halo*(.28+f*1.72+Q*.4);
    col=mix(col,disc,sun);
    col+=gold*(rim*(.022+.31*eclipse+rimHeat*(.59+sparks))+
                (.094+.084*sparks)*rimHeat*exp(-abs(e)*33.)+bead*2.);
    // A torn outer corona expands with the fault and dissipates into mist.
    float breath=smoothstep(.0,.083,AGE)*(1.-smoothstep(.103,.33,AGE));
    float plume=e-.022-.104*(1.-exp(-max(0.,AGE)*7.));
    col+=gold*breath*(1.-sat(cutOpen()*3.))*(.61*exp(-abs(plume-.008*sparks)*157.)+.097*exp(-abs(plume)*31.))*
         smoothstep(-.31,.78,cos(3.*angle-AGE*9.));
    alpha=max(alpha,sun);
    // A deep incandescent seam is visible only through the physical gap.
    float shaft=abs(s.x-fault(s.y)+.007);
    float spine=1.-smoothstep(.28,.712,s.y);
    spine*=smoothstep(-.65,-.41,s.y);
    float power=energize(s.y);
    float inner=spine*exp(-sq(shaft/(.035+.14*GAP+.029*OPEN)));
    float z=s.y-.43*OPEN-.056*DRIFT;
    float a=texture(stone,vec2(.243+.07*DRIFT,z*.48)).b-.5;
    float b=texture(stone,vec2(.423,z*1.16)).b-.5;
    float fire=abs(s.x-fault(s.y)-.043*a-.015*b+.005*sin(s.y*96.));
    float tube=exp(-fire/(.005+.004*HOT));
    float wisp=exp(-abs(fire-.031-.031*b)*218.);
    float hot=sin(s.y*16.-OPEN*5.)*.5+.5;
    float focus=spine*power*(.49+Q*.93+HOT*1.21);
    float spineLight=1.-.997*smoothstep(.051,.49,cutOpen());
    focus*=spineLight;
    inner*=spineLight;
    col+=ray*inner*(power*(.094+.141*HOT)*(.66+f+a)+.013);
    col+=ray*focus*(tube*(1.12+.73*hot)+wisp*.17);
    col+=vec3(1.,.73,.33)*focus*HOT*(.154*inner+.82*tube);
    alpha=max(alpha,inner*power);
    if(mantle()>.001) {
        // The front and rear ledges reveal falling filaments and a hot spine.
        float curtain=texture(stone,vec2(2.13*p.x+.16*p.y,.26*p.y+.657*AGE)).b;
        float core=abs(p.x-.064-.127*p.y+.043*sin(p.y*19.+1.2)-.093*(curtain-.5));
        float height=smoothstep(-.89,-.65,p.y)*(1.-smoothstep(.15,.69,p.y));
        float lava=height*mantle()*(.48+1.1*curtain);
        col+=vec3(2.6,.20,.007)*lava*(.19*exp(-core*5.)+exp(-core*11.)*1.69);
        col+=vec3(1.81,.95,.124)*lava*exp(-core*31.)*4.1;
        col+=vec3(2.15,.45,.033)*lava*pow(sat(curtain+.19),14.)*exp(-core*3.8);
    }
    if(corona()>.001) {
        vec2 g=p-vec2(.042,.074);
        float phi=atan(g.y,g.x);
        float spiral=abs(sin(3.*phi+length(g)*9.-AGE*9.));
        col+=vec3(.076,.66,2.59)*corona()*exp(-spiral*17.)*exp(-length(g)*3.2);
    }
    color=vec4(col,alpha);
}
`;
const streakVert =
  pre +
  `
layout(location=0) in vec3 start;
layout(location=1) in vec3 endPt;
layout(location=2) in vec4 hue;
out vec3 emissive;
out vec2 xy;
flat out float extent;
void main(){
    vec2 a=start.xy/(1.-start.z*.118),b=endPt.xy/(1.-endPt.z*.118);
    vec2 dir=b-a;
    float l=length(dir);
    dir=l<.000001?vec2(1.,0.):dir/l;
    float radius=hue.a;
    extent=l/radius;
    float along=(gl_VertexID&1)==0?-1.:extent+1.;
    float across=(gl_VertexID&2)==0?-1.:1.;
    xy=vec2(along,across);
    vec2 p=a+radius*(dir*along+vec2(-dir.y,dir.x)*across);
    gl_Position=vec4(p*view.xy,-start.z*.45/(1.-.118*start.z),1.);
    emissive=hue.rgb;
}
`;
const streakFrag =
  pre +
  `
in vec3 emissive;
in vec2 xy;
flat in float extent;
out vec4 color;
void main() {
    vec2 offset=vec2(xy.x-clamp(xy.x,0.,extent),xy.y);
    float z=dot(offset,offset);
    float w=exp(-z*10.)+.078*exp(-z*2.);
    float tail=mix(1.,.12+.88*clamp(xy.x/max(.01,extent),0.,1.),smoothstep(.2,4.,extent));
    color=vec4(emissive*w*tail,.0);
}
`;

const flareFrag =
  pre +
  `
// A fixed branching channel with travelling current. Distances are in
// world units, so the thin core survives the corner-size downsample.
float wire(vec2 p,vec2 a,vec2 b){
    vec2 v=b-a;
    return length((p-a)-v*sat(dot(p-a,v)/dot(v,v)));
}
vec3 discharge(vec2 p,float t){
    float fade=smoothstep(-.012,.037,t)*(1.-smoothstep(.147,.342,t));
    float front=smoothstep(-.006,.061,t);
    vec2 a=vec2(.70,.60), b=vec2(.358,.525), d=vec2(.411,.417);
    vec2 e=vec2(.061,.301), f=vec2(.186,.191), g=vec2(-.132,-.036);
    vec2 h=vec2(.092,-.042), i=vec2(-.258,-.31), j=vec2(-.097,-.295);
    vec2 k=vec2(-.438,-.724);
    // Break up the channel with a fixed, fine sawtooth. Attenuate
    // towards the endpoints so branches never detach from the disc.
    float jag=1.-smoothstep(.57,1.05,length(p));
    p.x+=jag*(.015*(abs(fract(p.y*13.2)*2.-1.)-.5)+.009*sin(p.y*62.+p.x*11.));
    float bolt=min(min(wire(p,a,b),wire(p,b,d)),min(wire(p,d,e),wire(p,e,f)));
    bolt=min(bolt,min(wire(p,f,g),wire(p,g,h)));
    bolt=min(bolt,min(wire(p,h,i),min(wire(p,i,j),wire(p,j,k))));
    vec2 l=vec2(-.018,.60),m=vec2(-.14,.554);
    float fork=min(wire(p,e,l),min(wire(p,l,m),wire(p,m,vec2(-.282,.895))));
    vec2 n=vec2(-.427,.093),o=vec2(-.38,-.024);
    fork=min(fork,min(wire(p,g,n),min(wire(p,n,o),wire(p,o,vec2(-.91,.061)))));
    vec2 q=vec2(.457,-.18),r=vec2(.406,-.256);
    fork=min(fork,min(wire(p,h,q),min(wire(p,q,r),min(wire(p,r,vec2(.676,-.361)),wire(p,vec2(.676,-.361),vec2(.80,-.59))))));
    float crawl=smoothstep(.72-1.64*front,.90-1.64*front,p.y);
    float returnPulse=exp(-abs(p.y+.94-(t-.096)*17.)*6.);
    vec3 channel=vec3(.95,.93,1.)*(3.67*exp(-bolt*169.)+1.14*exp(-fork*224.));
    vec3 field=vec3(.351,.091,1.52)*(2.14*exp(-bolt*35.)+.92*exp(-fork*51.));
    vec3 arc=vec3(.11,.53,1.27)*exp(-bolt*58.)*1.65;
    return (channel+field+arc)*fade*crawl*(.86+.78*returnPulse);
}

in vec2 uv;
out vec4 color;
void main(){
    vec2 p=(uv*2.-1.)/view.xy;
    p.y-=RISE+.001;
    float r=length(p);
    float mask=1.-smoothstep(.9,1.34,r);
    float fade=HOT;
    float ad=max(0.,AGE);
    vec3 heat=vec3(1.23,.48,.105);
    vec3 c=vec3(0.);
    // The discharge cuts from the last bead of the eclipse to the bend
    // along a tapered arc. Catch light travels down it before the split.
    vec2 a=p+vec2(0.,RISE+.001);
    vec2 edge=vec2(.569-.009*DRIFT,.528+.009*DRIFT);
    vec2 aim=vec2(.009,.144+RISE);
    vec2 dir=edge-aim;
    float u=sat(dot(a-aim,dir)/dot(dir,dir));
    vec2 dirN=normalize(vec2(-dir.y,dir.x));
    float wave=4.*u*(1.-u);
    vec2 path=a-(aim+dir*u+dirN*(.048+.037*OPEN)*wave);
    float line=length(path);
    float cut=smoothstep(-.067,-.006,AGE)*(1.-smoothstep(.018,.144,AGE));
    float track=smoothstep(1.-smoothstep(-.067,.002,AGE)-.19,1.-smoothstep(-.067,.002,AGE),u);
    float blade=exp(-line*125.)+2.6*exp(-line*315.);
    c+=cut*track*(heat*(blade+.148*exp(-line*22.))+vec3(1.,.838,.41)*exp(-line*271.));
    c+=heat*cut*.66*wave*exp(-length(path-dirN*.035*wave)*206.);
    // Reconnection is a thin horizontal line confined to the seam.
    float latch=smoothstep(.353,.376,AGE)*(1.-smoothstep(.38,.471,AGE));
    vec2 join=p-vec2(.092,.016);
    c+=latch*(vec3(1.,.616,.193)*exp(-abs(join.y-.026*join.x)*245.-abs(join.x)*4.)*2.35
            +vec3(1.,.814,.53)*exp(-length(join)*31.)*1.25);
    // A bright pin at the bend, then the pressure wave leaves the core in
    // perspective. It is broken up by the two foreground banks.
    vec2 d=p-vec2(.015,.13);
    float g=length(d);
    float pin=fade*fade*.37;
    c+=heat*pin*(exp(-g*12.)*.51+exp(-g*55.)*3.);
    float bar=exp(-abs(d.y-.018*d.x)*400.-abs(d.x)*4.);
    c+=vec3(1.,.68,.34)*bar*fade*1.49;
    float jet=abs(p.x-.056-p.y*.074);
    float jetY=smoothstep(.17,.58,p.y)*(1.-smoothstep(.62,.98,p.y));
    c+=heat*jetY*(.27*exp(-jet*36.)+.89*exp(-jet*357.))*fade;
    float front=exp(-abs(p.x-fault(p.y))*13.)*smoothstep(-.57,.01,p.y)*(1.-smoothstep(.43,.71,p.y));
    c+=plasma(Q)*(.009*Q+.036*fade)*front;
    vec2 q=p;
    q.y-=p.x*.131-.09;
    q.y*=4.76;
    float axis=atan(q.y,q.x);
    float len=length(q);
    float rad=.112+1.25*(1.-exp(-ad*9.3));
    float theta=abs(len-rad);
    float arc=.23+pow(.5+.5*sin(4.*axis+.45),2.)*.64+pow(.5+.5*sin(2.*axis+1.3),4.)*.83;
    float part=.125+.875*(1.-smoothstep(-.015,.02,q.y));
    float shock=smoothstep(0.,.04,ad)*(1.-smoothstep(.139,.354,ad));
    float wake=abs(len-rad+.094+.019*sin(axis*8.));
    c+=heat*(exp(-theta*74.)*2.8+exp(-theta*15.)*.148+exp(-wake*97.)*.53)*arc*part*shock;
    float coast=1.-smoothstep(.98,1.32,r);
    float above=-.594+1.173*Q;
    vec2 tip=p-vec2(fault(above),above);
    float glint=smoothstep(.001,.055,Q)*min(1.,TAP)*(.75+.35*(1.-Q));
    c+=plasma(Q)*glint*(.18*exp(-length(tip)*26.)+.25*exp(-abs(tip.y+.044*tip.x)*260.-abs(tip.x)*14.));
    c+=vec3(1.2,.336,.026)*PRESS*PRESS*exp(-length(p-vec2(-.004,.112))*10.);
    // A crisp white core, a short anisotropic flare and a collapsing
    // crescent originate on the crack. No additive flash across the canvas.
    if(hammer.w<.34) {
        float t=hammer.w;
        vec2 impact=(camera(vec3(hammer.yz,.235)).xy-vec2(0.,RISE+.001));
        vec2 g=rot(-.14)*(p-impact);
        float fade=1.-smoothstep(.014,.137,t);
        float size=.016+.014*fade;
        float star=exp(-abs(g.y)/.004-abs(g.x)/.084)*1.92+
                   exp(-abs(g.x+.26*g.y)/.0038-abs(g.y)/.046)*1.43;
        c+=fade*vec3(1.,.962,.879)*(star+exp(-length(g)/size)*3.2);
        float k=length(g*vec2(.89,1.13));
        float rim=.056+.20*(1.-exp(-t*15.));
        float arc=exp(-abs(k-rim)*158.)*(.39+.55*sin(atan(g.y,g.x)*3.+.7));
        vec3 tint=plasma(max(.27,Q));
        c+=tint*(1.-smoothstep(.045,.245,t))*(.62*exp(-k*13.)+.63*max(arc,0.));
    }
    vec2 px=a-vec2(.704,.602);
    vec2 slashDir=normalize(vec2(1.,.74));
    float along=dot(px,slashDir);
    float delta=abs(dot(px,vec2(-slashDir.y,slashDir.x)));
    float tipReach=mix(-.70,-2.43,smoothstep(-.014,.073,AGE));
    float lineMask=smoothstep(tipReach-.065,tipReach,along)*(1.-smoothstep(.097,.648,along));
    float thread=smoothstep(.78,1.,Q)*(1.-smoothstep(-.22,-.115,along))*smoothstep(-.83,-.69,along);
    float streak=smoothstep(-.013,.034,AGE)*(1.-smoothstep(.161,.319,AGE));
    if (act<1.5) {
        // A single luminous plane. Hold an unlit Z of negative space
        // between the banks rather than flooding the entire core with bloom.
        c*=1.-.97*smoothstep(.005,.083,AGE);
        float bladeLight=thread*.83+lineMask*streak*3.16;
        c+=vec3(2.15,.76,.116)*bladeLight*(exp(-delta*151.)+.085*exp(-delta*26.));
        c+=vec3(1.,.91,.72)*bladeLight*exp(-delta*338.);
        c+=vec3(2.,.81,.18)*streak*exp(-length(vec2(along-tipReach,delta))*22.);
    } else if(act==2.) {
        c*=1.-.91*sat(mantle()*3.);
        vec2 outlet=vec2(a.x,(a.y+.555-a.x*.05)*4.5);
        float theta=atan(outlet.y,outlet.x);
        float flow=smoothstep(.004,.079,AGE)*(1.-smoothstep(.16,.415,AGE));
        float bedRing=abs(length(outlet)-(.22+.958*(1.-exp(-AGE*18.)))+.036*sin(7.*theta+AGE*19.));
        float visible=1.-smoothstep(-.4,.43,outlet.y);
        c+=vec3(2.69,.398,.012)*flow*visible*(exp(-bedRing*21.)+.31*exp(-bedRing*7.));
        c+=vec3(1.49,.74,.05)*mantle()*exp(-abs(a.x-.09-.17*a.y)*23.-abs(a.y+.041)*3.);
    } else if(act==3.) {
        c*=vec3(.055,.07,.29);
        c+=discharge(a,AGE);
    } else {
        c*=.41;
        vec2 point=a-vec2(.072,.101);
        float plunge=smoothstep(.012,.105,AGE)*(1.-smoothstep(.179,.388,AGE));
        float azimuth=atan(point.y,point.x);
        float pulse=abs(length(point)-.226-.037*sin(2.*azimuth-AGE*24.));
        c+=vec3(2.11,.97,.16)*plunge*(exp(-pulse*94.)*3.6+.31*exp(-pulse*27.));
        float column=abs(.969*point.x-.247*point.y);
        c+=vec3(.33,1.31,2.23)*plunge*(2.6*exp(-column*132.)+.28*exp(-column*28.))*exp(-abs(point.y)*.94);
        c+=vec3(1.,.78,.45)*plunge*exp(-abs(point.y+.27*point.x)*168.-abs(point.x)*3.);
    }
    color=vec4(c*mask*coast,0.);
}
`;

const downFrag =
  pre +
  `
uniform sampler2D src;
uniform float first;
in vec2 uv;
out vec4 color;
void main() {
    vec2 t=.62/vec2(textureSize(src,0));
    vec3 x=texture(src,uv+vec2(t.x,t.y)).rgb+texture(src,uv+vec2(t.x,-t.y)).rgb
        +texture(src,uv+vec2(-t.x,t.y)).rgb+texture(src,uv-t).rgb;
    x*=.25;
    float a=max(x.r,max(x.g,x.b));
    x*=mix(1.,smoothstep(.12,.91,a),first);
    color=vec4(x,1.);
}
`;
const finishFrag =
  pre +
  `
uniform sampler2D src;
uniform sampler2D soft;
uniform sampler2D glow;
uniform sampler2D air;
uniform sampler2D cloud;
uniform sampler2D haze;
in vec2 uv;
out vec4 color;
vec3 film(vec3 x) {
    return clamp((x*(2.51*x+.03))/(x*(2.43*x+.59)+.14),0.,1.);
}
vec3 blur(sampler2D image) {
    vec2 t=1./vec2(textureSize(image,0));
    return (texture(image,uv).rgb*2.+texture(image,uv+t).rgb+
        texture(image,uv-t).rgb+texture(image,uv+vec2(t.x,-t.y)).rgb+
        texture(image,uv+vec2(-t.x,t.y)).rgb)/6.;
}
void main(){
    vec4 base=texture(src,uv);
    vec3 b=.16*blur(soft)+.108*blur(glow)+.095*blur(air)+.071*blur(cloud)+.048*blur(haze);
    vec3 col=pow(film(base.rgb+b*.62),vec3(1./2.2));
    float grain=hash(gl_FragCoord.xy)-.5;
    col+=grain*(.008+.018*col.g)*base.a;
    float alpha=max(base.a,sat(max(col.r,max(col.g,col.b))*1.14));
    color=vec4(col,alpha);
}
`;
