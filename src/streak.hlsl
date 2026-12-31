// GPU instances for a line, a faceted shard, an impact star or a curved blade.
// All fragment coordinates are in the same 960 x 540 space as the hit logic.
struct Streak {
    float4 endpoints : POSITION;
    float4 tint : COLOR;
    float2 shape : TEXCOORD0; // half-width, profile
};
struct Fragment {
    float4 position : SV_POSITION;
    nointerpolation float4 tint : COLOR;
    float2 uv : TEXCOORD0;
    nointerpolation float3 shape : TEXCOORD1;
};
Fragment vs(Streak s, uint id : SV_VertexID) {
    float2 d = s.endpoints.zw - s.endpoints.xy;
    float len = max(0.001, length(d));
    float2 t = d / len;
    float2 n = float2(-t.y, t.x);
    float u = id & 1;
    float v = (id & 2) - 1.0;
    float r = s.shape.x;
    float pad = s.shape.y < 1.5 ? r : 0;
    float along = lerp(-pad, len + pad, u);
    float2 p = s.endpoints.xy + t * along + n * (r * v);
    Fragment f;
    f.position = float4(p.x / 480.0 - 1, 1 - p.y / 270.0, 0, 1);
    f.uv = float2(along / len, v);
    f.shape = float3(len / r, s.shape.y, r);
    f.tint = s.tint;
    return f;
}
float4 ps(Fragment f) : SV_TARGET {
    float u = saturate(f.uv.x);
    float v = f.uv.y;
    float radius = f.shape.z;
    float mode = f.shape.y;
    float3 color = f.tint.rgb;
    float opacity = f.tint.a;
    float3 rgb;
    float alpha;
    // Single local quad per curved slash. A bright leading edge and a
    // split, translucent inner face share an exactly aligned tangent.
    [branch] if (mode > 3.5) {
        float q = 4*u*(1-u);
        float y = v - (0.39 - 0.86*q);
        float w = max(.015, q * (.68-.45*u));
        float sd = y / w;
        float blade = saturate(sd * 12 + .5) * saturate((1-sd)*7);
        float ridge = y * radius / (0.38 + .88*q);
        float edge = exp2(-2.7*ridge*ridge);
        float bevel = exp2(-34*sd*sd);
        float band = (v - (0.44 - 0.62*q))*radius;
        float filament = exp2(-4*band*band) * (1 - smoothstep(.3,.85,u));
        float split = saturate(1 - abs(sd - .59)*8);
        float tail = smoothstep(0,.19,q);
        float halo = exp2(-13*y*y) * .14;
        float3 shade = float3(.08,.09,.74)*.72 + color*.14;
        float3 surface = lerp(color,shade,saturate(sd * 1.7));
        rgb = (surface*blade*(.65-.37*split) + color*(halo + bevel*.88) +
               float3(.94,1,1)*(edge + filament*.71))*tail;
        alpha = (blade*.85 + halo*1.38 + bevel + edge + filament*.8)*tail;
    } else if (mode > 2.5) {
        float2 p=abs(float2(2*u-1,v));
        float2 root=sqrt(p);
        float core=saturate((.805 - root.x-root.y)*19);
        float fall=saturate(1-max(p.x,p.y));
        float spikes=exp2(-100*min(p.x,p.y))*fall;
        float bloom=exp2(-14*dot(p,p)) * fall;
        rgb = color * (spikes*1.45 + bloom*.82) + float3(1,.97,.90)*core;
        alpha = core + spikes*1.5 + bloom*.98;
    } else if (mode > 1.5) {
        // A cut-metal kite. Put the wide bevel towards the leading tip.
        float crossSection = min(u*1.47,(1-u)*3.125);
        float coverage = saturate((crossSection-abs(v))*radius*2+.48);
        float ridge = saturate(1-abs(v+.14*crossSection)*radius*1.75);
        float bevel = saturate((v-.04)*9+.5);
        float facet = saturate((u-.68+.21*v)*22+.5);
        float3 face = color*(.40+bevel*.74+facet*.43);
        float halo=exp2(-5*v*v)*crossSection*.24;
        rgb= (face + (.30+.55*facet)*ridge)*coverage + color*halo;
        alpha=coverage+halo*1.1;
    } else {
        float2 d = float2((f.uv.x-u)*f.shape.x, v);
        float width = lerp(1, .06+.94*(1-abs(2*u-1)), mode);
        float dist = dot(d,d)/(width*width);
        float light = .25*exp2(-6*dist)+.56*exp2(-49*dist)+.91*exp2(-300*dist);
        rgb = color * light;
        alpha = light+.14*exp2(-3*dist);
    }
    // Alpha must cover the brightest colour channel on the desktop.
    return float4(rgb,max(alpha,max(max(rgb.r,rgb.g),rgb.b)))*opacity;
}
