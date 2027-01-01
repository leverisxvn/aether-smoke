// One triangular draw. All positions are relative to the experimental field.
cbuffer Field : register(b0) {
    float4 shape;  // width, height, phase, separation
    float4 cursor; // x,y,velocity x,y
    float4 mat;    // density, diffusion, light, softness
    float4 mode;   // flow, mono, quality, reserved
};
float4 vs(uint id : SV_VertexID) : SV_Position {
    float2 q = float2((id<<1)&2,id&2);
    return float4(q * float2(2,-2)+float2(-1,1),0,1);
}
float hash(float2 p) {
    float3 a = frac(p.xyx*float3(.1031,.1030,.0973));
    a += dot(a,a.yzx+33.33);
    return frac((a.x+a.y)*a.z);
}
float noise(float2 p) {
    float2 i=floor(p), f=frac(p); f=f*f*(3.-2.*f);
    return lerp(lerp(hash(i),hash(i+float2(1,0)),f.x),
                lerp(hash(i+float2(0,1)),hash(i+1.),f.x),f.y);
}
float fb(float2 p) {
    float v=0., a=.54;
    [unroll] for(int i=0;i<4;i++){
        v+=a*noise(p);
        p=mul(float2x2(1.64,1.23,-1.23,1.64),p)+15.8;
        a*=.51;
    }
    return v-.5;
}
float4 ps(float4 pos:SV_Position):SV_Target {
    float2 uv=pos.xy/shape.xy;
    float t=shape.z*(.16+.46*mode.x), split=saturate(shape.w);
    float2 p=(uv-.5)*float2(2.7,2.08);
    float2 focus=(cursor.xy-.5)*float2(2.7,2.08);
    float2 d=p-focus;
    float pull=exp(-dot(d,d)*3.1);
    float3 base=float3(.037,.052,.068)+float3(.025,.042,.050)*exp(-dot(p,p)*1.2);
    float2 q=p;
    q.y-=focus.y*pull*.83+cursor.w*.042*pull;
    q.x-=focus.x*.36*pull+cursor.z*.029*pull;
    float2 u=q+float2(-.29*t,.17*t);
    float a=fb(1.87*u+float2(.73,.31));
    float b=fb(2.1*u+3.3*a+float2(2.1,4.7));
    float c=fb(4.8*u+float2(b,a)*2.8);
    float e=0.;
    [branch] if(mode.z>.5) e=fb(9.*u+float2(a+c,b)*4.);
    float x=q.x;
    float wave=-.16*sin(x*3.45+.35*t)+.045*cos(x*6.7-.55*t);
    float y=q.y-wave;
    float w=lerp(.63,1.27,mat.y);
    float bend=(.40*a+.31*b+.14*c+.036*e)*w;
    float h=y+bend;
    float width=(.125+.155*(.5+.5*cos(4.8*x+1.9+t*.35))+.11*pull)*w;
    float fan=split*.27*smoothstep(-.4,.55,x);
    float fine=.034*e+.06*c;
    float3 energy=0.;
    // Different depths slip past one another as the field forks.
    [unroll] for(int i=0;i<7;i++){
        float k=(i-3.)/3.;
        float s=sin(3.85*x+k*2.46+t*.64+1.9*b);
        float f=h+k*(width+fan)+.102*s+fine*(1.3+k)+.09*b*k;
        float thick=(.012+.025*mat.w+.016*abs(k))*(1.+.54*s);
        float rim=exp2(-abs(f)/(thick*.27));
        float body=exp2(-abs(f)/(thick*2.35));
        float veil=exp2(-abs(f)/(.115*w));
        float edge=saturate(.55-.61*k+.48*a+.4*c);
        float3 pigment=lerp(float3(.53,.34,1.1),float3(.18,.71,.95),edge);
        pigment=lerp(pigment,float3(.46,1.,.78),saturate(.45-x+.18*k));
        energy+=pigment*(.05*veil+body*.20+rim*(.22+.65*mat.z))*(.68+.31*s+.53*b);
    }
    float fog=exp2(-abs(h)*3.75/w)*saturate(.45+1.5*c+1.1*b);
    energy+=float3(.11,.32,.37)*fog;
    float env=1.-smoothstep(.62,1.42,abs(p.x));
    env*=1.-smoothstep(.35,.78,abs(p.y));
    env*=1.-(1.-smoothstep(.30,.43,uv.y))*(1.-smoothstep(.34,.55,uv.x));
    env*=1.-smoothstep(.69,.79,uv.y);
    energy*=env*(.28+1.75*mat.x)*(1.+pull*.22);
    float3 col=base+.92*(1.-exp(-energy));
    col+=.055*pow(saturate(energy.g),3.)*mat.z;
    col=lerp(col,dot(col,float3(.2126,.7152,.0722)).xxx,mode.y);
    col+=(hash(pos.xy)-.5)*.012;
    return float4(col,1.);
}
