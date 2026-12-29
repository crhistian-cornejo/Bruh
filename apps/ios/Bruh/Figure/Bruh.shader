#include <metal_stdlib>
using namespace metal;

struct Raster { float4 pos [[position]]; float2 uv; };
vertex Raster vertexMain(uint index [[vertex_id]]) {
    float2 uv = float2((index<<1)&2, index&2);
    return {float4(uv*float2(2,-2)+float2(-1,1),0,1),uv};
}
float2 rot(float2 p, float a) { float c=cos(a),s=sin(a); return float2(c*p.x-s*p.y,s*p.x+c*p.y); }
float cov(float d, float aa) { return 1.-smoothstep(-aa,aa,d); }
float sm(float x) { return smoothstep(0.,1.,x); }
float3 dye(float f,constant float4 *u) {
    float x=clamp(f*4.,0.,3.999);
    int i=int(x);
    return mix(u[i].rgb,u[i+1].rgb,sm(fract(x)));
}
// A 5x7 luminance ramp for the text surface: . : + x # @
float glyph(float2 uv,float l) {
    const uint rows[42]={0,0,0,0,0,4,4, 0,4,4,0,4,4,0, 0,4,4,31,4,4,0,
        0,17,10,4,10,17,0, 10,10,31,10,31,10,10, 14,17,29,21,29,1,30};
    int2 g=int2(fract(uv)*float2(6,8));
    if(g.x>4||g.y>6) return 0.;
    return float((rows[min(5,int(l*6.))*7+g.y]>>g.x)&1);
}
float traceAt(float x, constant float4 *u) {
    float pos = saturate(x)*62.99;
    int a = int(pos), b=a+1;
    return mix(u[14+a/4][a%4],u[14+b/4][b%4],fract(pos));
}
float hash1(float2 p) { p=fract(p*float2(123.34,456.21)); p+=dot(p,p+45.32); return fract(p.x*p.y); }
float noise2(float2 p) {
    float2 i=floor(p),f=fract(p); f=f*f*(3.-2.*f);
    return mix(mix(hash1(i),hash1(i+float2(1,0)),f.x),mix(hash1(i+float2(0,1)),hash1(i+1.),f.x),f.y);
}
float fbm(float2 p) {
    float v=0.,a=.5;
    for(int i=0;i<4;i++) { v+=a*noise2(p); p=rot(p,.6)*2.03+17.; a*=.5; }
    return v;
}
// Black and white: liquid silver with film grain. The folds run and swirl, but stay
// in middle greys so the white eyes always read and nothing looks like a skull.
// keep is zero around the eyes. beat, band and push come from the music.
float silver(float shade,float2 q,float2 p,float t,float keep,float beat,float band,float push) {
    float2 warp=float2(fbm(q*1.2+float2(t*.21,-t*.14)),fbm(q*1.2+float2(5.2-t*.16,1.3+t*.19)));
    float flow=fbm(q*1.05+2.2*warp+float2(0,t*.10));
    float fold=.5+.5*sin(6.283185*flow*2.1+t*.45);
    float ink=smoothstep(.10,.90,fold);
    // Where the colour version travels through hues, light and dark travel here.
    ink=mix(ink,smoothstep(.12,.88,band),beat*.80);
    // Horizontal smear, as if the picture had been dragged sideways.
    float drag=smoothstep(.50,.68,fbm(q*.9+float2(9.-t*.09,t*.07)));
    float smear=.65*noise2(float2(p.x*.045+t*.6,p.y*1.15))+.35*noise2(float2(p.x*.10-t*.35,p.y*2.3));
    ink=mix(ink,smear,.50*drag);
    float g=mix(.29-.05*beat,.70+.24*beat,ink)*mix(.72,1.18,shade);
    // A slow patch in soft negative. The bass makes it swell.
    float patch=smoothstep(.56-.15*push,.64-.15*push,fbm(q*1.1+float2(21.+t*.07,-t*.10)+warp*.8));
    g=mix(g,max(.24,1.-g),patch*keep*.75);
    float speck=hash1(floor(p*1.6)+float2(floor(t*12.)*7.1,floor(t*12.)*3.7));
    float edge=1.-abs(ink-.5)*2.;
    return g+(speck-.5)*(.12+.16*edge);
}
// Torn rows that flip to negative, for the colour version.
float torn(float2 p,float t) {
    float tick=floor(t*11.), row=floor((p.y+84.)/5.5);
    return step(.60,hash1(float2(row,tick)))*step(.42,noise2(float2(p.x*.035+tick*3.1,row*.7)));
}
// Matrix. The figure is a grid of 32 x 28 cells. Each one leaves at its own moment:
// from the bottom up, some columns a little before others, like rain that is taken back.
constant float2 cellSize=float2(5,6);
float leaves(float2 cell) { return .20*hash1(float2(cell.x*1.7+3.,9.1))+.66*(1.-cell.y/28.)+.14*hash1(cell+.37); }
float symbol(float2 uv,float pick,texture2d<float> signs) {
    constexpr sampler smooth(coord::normalized,address::clamp_to_zero,filter::linear);
    float i=floor(fract(pick)*31.99);
    return signs.sample(smooth,(float2(fmod(i,8.),floor(i/8.))+saturate(uv))/float2(8,4)).a;
}
// One hand over the edge of a window. q is measured from the middle of the hand, on the edge, with y going down and x away from him.
// x is the distance to it and y how much of it faces the front: one soft mitt whose four fingers only part near the tips.
float2 grasp(float2 q) {
    float2 back=abs(q-float2(0,-.6))-float2(5.6,0.);
    float d=length(max(back,0.))+min(max(back.x,back.y),0.)-6.2, front=saturate(-d/6.2);
    const float reach[4]={5.0,7.6,7.2,4.4};
    for(int i=0;i<4;i++) {
        float way=float(i)-1.5;
        float2 f=q-float2(way*5.7+way*.045*max(q.y,0.),abs(way)*.35);
        f.y-=clamp(f.y,-3.,reach[i]);
        float one=length(f)-3.35, k=mix(4.2,1.7,saturate(q.y/8.));
        float h=saturate(.5+.5*(d-one)/k);
        d=mix(d,one,h)-k*h*(1.-h);
        front=mix(front,max(front,saturate(-one/3.35)),smoothstep(0.,7.,q.y));
    }
    return float2(d,front);
}
// The same for who has the ears of an animal: a short round paw with three toes. z is how deep the crease between two toes is.
float3 paw(float2 q) {
    float2 back=abs(q-float2(0,-.8))-float2(2.6,0.);
    float d=length(max(back,0.))+min(max(back.x,back.y),0.)-9.2, front=saturate(-d/9.2);
    for(int i=0;i<3;i++) {
        float way=float(i)-1.;
        float one=length((q-float2(way*7.3,5.6-abs(way)*2.1))*float2(1.,.94))-4.9;
        float h=saturate(.5+.5*(d-one)/2.6);
        d=mix(d,one,h)-2.6*h*(1.-h);
        front=mix(front,max(front,saturate(-one/4.9)),smoothstep(1.,6.,q.y));
    }
    float2 slit=float2(abs(q.x)-3.7-.05*q.y,q.y-clamp(q.y,5.,12.));
    return float3(d,front,(1.-smoothstep(.1,1.5,length(slit)))*step(d,0.));
}
// What comes over the edge: paws for the cat, the bear and the rabbit, hands for the others.
float3 holds(float2 q,int crest) { return crest==1||crest==4||crest==5 ? paw(q) : float3(grasp(q),0.); }
struct Drop { float4 pos [[position]]; float2 uv; float4 colour; float pick; };
// f[0] size of the panel and time, f[1] figure, f[2] destination and colourless, f[3] pixels per point.
vertex Drop rainVertex(uint v [[vertex_id]],uint i [[instance_id]],constant float4 *f [[buffer(0)]],constant float4 *colours [[buffer(1)]]) {
    uint cells=32*28, id=i%cells, ghost=i/cells;
    float2 cell=float2(id%32,id/32);
    float T=f[0].z, start=leaves(cell)*.40, seed=hash1(cell*1.31+4.);
    float s=saturate((T-start-float(ghost)*.020)/.52), e=s*s*s*(s*(s*6.-15.)+10.);
    float2 unit=f[1].zw/float2(160,168);
    float2 from=f[1].xy+(cell+.5)*cellSize*unit, to=f[2].xy+(float2(hash1(cell+8.),seed)-.5)*float2(6,26)*f[2].z;
    // First along its own column, then together towards the destination.
    float2 way=to-from, middle=from+float2(way.x*.10,way.y*.30)+float2(0,(seed-.35)*34.)+float2(-way.y,way.x)*(seed-.5)*.12;
    float2 at=mix(mix(from,middle,e),mix(middle,to,e),e);
    float2 corner=float2(v&1,v>>1);
    float size=mix(1.05,.55,e)*(1.-.09*float(ghost));
    float4 own=colours[id];
    float shown=step(.4,own.a)*step(.0001,s)*(1.-smoothstep(.90,1.,s))*smoothstep(0.,.07,s)*(ghost==0 ? 1. : pow(.56,float(ghost))*smoothstep(0.,.15,s));
    float3 matrix=mix(float3(.13,.92,.40),float3(.80),f[2].w);
    float3 c=mix(own.rgb,matrix,smoothstep(.0,.30,s));
    if(ghost==0) c=mix(c,float3(.90,1.,.94),.55*smoothstep(.15,.5,s));
    Drop out;
    float2 spot=at+(corner-.5)*cellSize.y*unit.y*size;
    out.pos=float4(spot/f[0].xy*float2(2,-2)+float2(-1,1),0,1);
    if(shown<=.001) out.pos=float4(2,2,0,1);
    out.uv=corner; out.colour=float4(c,1)*shown;
    out.pick=hash1(cell+floor(T*9.+seed*5.)*.73+float(ghost)*2.1);
    return out;
}
fragment float4 rainFragment(Drop in [[stage_in]],texture2d<float> signs [[texture(1)]]) { return in.colour*symbol(in.uv,in.pick,signs); }

// What he wears on his head: 1 the ears of Bruh; the rest are of the agents. Measured in heads, from the middle of the ball.
float blend(float a, float b, float k) { auto h = saturate(.5+.5*(a-b)/k); return mix(a,b,h)-k*h*(1.-h); }
float limb(float2 p, float2 a, float2 b, float ra, float rb) { auto d = b-a; auto t = saturate(dot(p-a,d)/dot(d,d)); return length(p-a-t*d)-mix(ra,rb,t); }
float wedge(float2 p, float2 a, float2 b, float2 c, float r) {
    auto e0 = b-a; auto e1 = c-b; auto e2 = a-c; auto v0 = p-a; auto v1 = p-b; auto v2 = p-c;
    auto q0 = v0-e0*saturate(dot(v0,e0)/dot(e0,e0)); auto q1 = v1-e1*saturate(dot(v1,e1)/dot(e1,e1)); auto q2 = v2-e2*saturate(dot(v2,e2)/dot(e2,e2));
    auto s = sign(e0.x*e2.y-e0.y*e2.x);
    auto d = min(min(float2(dot(q0,q0),s*(v0.x*e0.y-v0.y*e0.x)),float2(dot(q1,q1),s*(v1.x*e1.y-v1.y*e1.x))),float2(dot(q2,q2),s*(v2.x*e2.y-v2.y*e2.x)));
    return -sqrt(d.x)*sign(d.y)-r;
}
float2 crest_fit(int kind) {
    switch (kind) {
        case 1: return float2(.90,6.);
        case 2: return float2(.88,7.);
        case 3: return float2(.85,0.);
        case 4: return float2(.84,5.);
        case 5: return float2(.80,13.);
        case 6: return float2(.84,10.);
        default: return float2(1.,0.);
    }
}
float crest_of(float2 p, int kind) {
    switch (kind) {
        // Two uneven ears, one of them attentive.
        case 1: return min(wedge(p,float2(-.80,-.22),float2(-.70,-1.06),float2(-.12,-.72),.11),wedge(p,float2(.14,-.74),float2(.74,-1.18),float2(.80,-.26),.11));
        // A lock that curls.
        case 2: return blend(limb(p,float2(.06,-.80),float2(.02,-1.10),.30,.17),limb(p,float2(.02,-1.10),float2(-.22,-1.25),.17,.08),.06);
        // The round ears of a bear.
        case 4: return min(length(p-float2(-.70,-.80))-.33,length(p-float2(.70,-.80))-.33);
        // Long ears, one of them bent.
        case 5: return min(limb(p,float2(-.36,-.70),float2(-.46,-1.50),.22,.19),blend(limb(p,float2(.36,-.70),float2(.48,-1.30),.22,.18),limb(p,float2(.48,-1.30),float2(.86,-1.36),.18,.15),.08));
        // An antenna with its little ball.
        case 6: return blend(limb(p,float2(.0,-.80),float2(.06,-1.24),.13,.07),length(p-float2(.08,-1.36))-.18,.07);
        default: return 9.;
    }
}

fragment float4 fragmentMain(Raster in [[stage_in]],constant float4 *u [[buffer(0)]], texture2d<float> lyric [[texture(0)]],texture2d<float> signs [[texture(1)]]) {
    // The silhouette: width, height, jaw and squareness of the head; neck, shoulders, their height and opening.
    float4 skull=u[39], bust=u[40];
    float breathing=u[41].x, veil=u[41].y, finished=u[41].z;
    float2 cell=floor(in.uv*float2(160,168)/cellSize);
    float due=veil*1.02-leaves(cell);
    // It fades while the character that leaves takes its place, so nothing goes out at once.
    float left=veil>.001 ? 1.-smoothstep(0.,.09,due) : 1.;
    if(left<=0. || veil>=1.) return float4(0);
    // Coordinates are in points on a 160 × 168 canvas.
    float2 p=in.uv*float2(160,168)-float2(80,84);
    float t=u[7].x, m=u[7].y, thinking=u[10].z, amp=u[7].w;
    float aa=max(0.34,fwidth(p.x)*0.72);
    float2 look=u[8].xy;
    float tilt=u[8].z, blink=u[8].w;
    float ball=saturate(m), accent=u[7].z;
    float nod=u[12].x+finished*.46, lean=u[12].y, kick=u[12].z, high=u[12].w;
    float burst=u[13].x, age=u[13].y, pulse=u[13].z, attack=u[13].w;
    int style=int(u[30].x);
    float hue=u[30].y, shoulderRoll=u[30].z, peak=u[30].w;
    float beatSin=u[31].x, beatCos=u[31].y, low=u[31].z;
    float lift=burst*sin(age*12.);
    float sub=u[33].x, crack=u[33].y, air=u[33].z, width=u[33].w;
    float morph=u[34].x, flick=u[34].y, crestPower=u[34].z, stepPhase=u[34].w;
    float impact=u[35].x, build=u[35].z;
    float pan=u[37].x, hat=u[37].y;
    // Holding on to an edge: where it is, how far the hands have closed, and the side he leans to.
    float4 hold=u[45];
    tilt+=.085*hold.z*hold.w;
    lean+=.46*pan;
    tilt+=.15*pan;
    shoulderRoll+=.48*pan;
    look.x+=pan*.36;
    int shape=style%5;
    // A short scan-line slip limited to strong drops. Nothing at idle.
    float torsoX=p.x;
    float glitch=0.;
    if (impact>.23 && (shape==2 || style==0 || style==18)) {
        float tick=floor(age*14.);
        float row=floor((p.y+84.)/4.);
        float noise=fract(sin(row*17.7+tick*91.1)*1257.41);
        glitch=impact*smoothstep(.78,.98,noise)*(1.-smoothstep(.25,.62,age))*(1.-smoothstep(5.,30.,p.y));
        p.x+=glitch*sign(fract(row*.417)-.5)*7.5;
    }
    // The glitch arrives from the app: drops, peaks and changes of mood.
    float mono=u[38].y, slip=step(.18,u[38].z);
    if(slip>0.) {
        float row=floor((p.y+84.)/5.5), tick=floor(t*11.);
        p.x+=step(.66,hash1(float2(row,tick+3.)))*(hash1(float2(row+9.,tick))-.5)*15.;
    }
    float2 dance=float2(0);
    float sway=amp*.52+burst*.48;
    switch(style%6) {
        case 0: dance=float2(lean*2.,4.*beatCos); break;
        case 1: dance=float2(6.*beatSin,-5.*abs(beatSin)); tilt+=sway*.12*beatSin; break;
        case 2: dance=float2(7.*beatCos,4.*beatSin); tilt-=sway*.17*beatCos; break;
        case 3: dance=float2(5.*shoulderRoll,-4.*abs(beatCos)); break;
        case 4: dance=float2(-4.*beatSin,5.*beatSin*beatCos); tilt+=sway*.25*shoulderRoll; break;
        default: dance=float2(6.*beatSin*beatCos,-4.*kick); tilt-=sway*.13*beatSin;
    }
    float shake=burst*peak*.85;
    dance+=float2(sin(t*54.),cos(t*39.))*shake;
    tilt+=.042*shake*sin(t*32.);
    // What he wears on his head, and how much smaller and lower the ball is for all of it to fit where a head goes.
    int crest=int(u[38].w+.5); float2 fit=crest_fit(crest);
    float2 center=float2(look.x*5,-5.+5.*m+u[10].w*ball+breathing*2.+look.y*4-amp*6-accent*5+u[11].w);
    center += float2(lean*12., nod*12.-amp*6.-high*2.-lift*4.);
    center.y+=fit.y*ball;
    center+=dance*sway;
    center+=float2(6.*flick+2.*width*beatSin,-2.7*air+sub*3.);
    center.y=clamp(center.y,-30.+morph*10.,79.-44.*u[11].y-morph*5.);
    float2 local=rot(p-center,-tilt);
    float angle=atan2(local.y,local.x);
    // The material breathes in place. Four soft lobes compress and release
    // while reasoning. They are part of the silhouette, never separate objects.
    float breath = breathing*.009;
    float contour = (u[11].z+.049)*cos(angle*3.+1.2*sin(t*1.3))
                  +.046*sin(2.*angle+t*1.45)+.025*cos(5.*angle-t*1.7);
    // Flatten the underside smoothly near the physical edge.
    contour *= 1.-.85*smoothstep(.48,.98,sin(angle+tilt));
    // At work he settles into his own shape: what moves is the colour.
    float work=u[41].w;
    contour *= 1.-.88*work;
    float ripple = thinking*.046*cos(4.*angle)*sin(t*4.4);
    float waves=1.+mix(.48,1.,ball)*(breath+contour+ripple)+kick*.022*cos(4.*angle);
    if (morph>.002 || air>.02) {
        float crown=smoothstep(-.14,.9,-sin(angle));
        float teeth=.5+.5*cos(angle*(14.+float(style%4)*2.)+1.1*beatSin);
        float spike=pow(teeth,5.);
        float tip=(shape==0 || shape==3) ? .33 : (shape==1 ? 0. : .105);
        waves+=crown*tip*spike*(morph+.39*air);
        if(shape==1) waves+=morph*(.113*cos(4.*angle+.42*beatSin)+.046*cos(8.*angle));
        if(shape==2) waves+=morph*.108*sin(5.*angle+age*5.);
        if(shape==3) waves+=morph*.085*cos(3.*angle-1.57);
        if(shape==4) waves+=morph*.13*cos(6.*angle+t*2.5);
        waves+=.033*sub*sin(angle*9.+stepPhase*6.28);
    }
    float2 scale=mix(float2(33,42)*mix(float2(1.),u[11].xy,.65),44.*u[11].xy,ball)*waves;
    scale*=float2(1.-.055*accent,1.+.075*accent);
    scale*=1.+skull.xy*(1.-.4*ball);
    scale*=mix(1.,fit.x,ball);
    scale.x*=1.-(1.-ball)*.16*clamp(local.y/42.,-1.,1.)+skull.z*(1.-.45*ball)*clamp(local.y/42.,-1.,1.);
    scale *= float2(1.+.046*nod+.046*sub,1.-.067*nod-.034*sub);
    scale*=min(1.,(center.y+82.)/max(.1,scale.y));
    float2 v=local/scale;
    float r=length(v);
    float2 oval=v;
    if(skull.w>.01) {
        // Rounder or squarer, with the light still turning smoothly over it.
        float k=2.+skull.w, q=pow(pow(abs(v.x),k)+pow(abs(v.y),k),1./k);
        v*=q/max(r,.001); r=q;
    }
    float edgeD=r-1.;
    // On an ear there is no ball for the dots to turn with.
    float past=crest>0 ? smoothstep(.94,1.02,r) : 0.;
    if(crest>0) {
        edgeD=blend(edgeD,crest_of(oval,crest),.12);
        // Out on an ear the light goes on as at the edge of the ball, without the flat rim.
        if(r>.93) { v*=.93/r; r=.93; }
        r=max(r,saturate(1.+edgeD*1.4));
    }
    float head=max(edgeD*scale.x,p.y-82.);
    float3 n=float3(v,sqrt(max(0.,1.-r*r)));
    n.yz=rot(n.yz,look.y*.36+nod*.39);
    n.xz=rot(n.xz,look.x*.47+lean*.28+thinking*.16*sin(t*2.3));
    float lon=atan2(n.x,n.z),lat=asin(clamp(n.y,-1.,1.));
    float drift=sin(.79*t)*.09;
    // A live conversation: how present it is, how loud, who speaks (0 the user, 1 him) and the way of the fronts.
    float4 talk=u[42];
    float flow=.49+.46*n.y+.15*sin(2.4*n.x+drift*4.)+.08*cos(4.*n.y-t*.55);
    // The voice pushes the colours: the user's comes down into him, and his goes up and out.
    flow+=talk.x*talk.y*(.34*sin(2.6*n.y-talk.w*6.+1.5*n.x)+mix(.16,-.16,talk.z));
    flow+=.11*amp*sin(t*3.1+n.x*2.4)+.1*kick;
    // At work the colours drift like a slow fluid, inside a shape that does not change.
    if(work>.001) {
        float2 q=n.xy+.16*float2(sin(1.9*n.y+t*.50),cos(1.7*n.x-t*.43));
        flow+=work*.11*(sin(2.3*q.x+1.4*q.y+t*.62)+.5*cos(3.1*q.y-1.2*q.x-t*.47));
    }
    float3 col=dye(flow,u);
    float2 cool=n.xy-float2(-.68+drift,-.30);
    float2 warm=n.xy-float2(.56,.5+drift);
    col=mix(col,u[5].rgb,.70*exp(-2.6*dot(cool,cool)));
    col=mix(col,u[6].rgb,.51*exp(-3.1*dot(warm,warm)));
    float rim=pow(saturate(r),6.);
    col=mix(col,u[0].rgb,.38*rim);
    col+=.13*pow(max(0.,dot(n,normalize(float3(-.45,-.55,.8)))),7.);
    // Dots wrap in longitude and latitude so they turn with the face.
    float2 grid=float2(lon,lat)*17.;
    float dots=(1.-smoothstep(.09,.27,length(fract(grid+.5)-.5)))*(1.-past);
    col=mix(col,float3(1),dots*u[10].x*(.045+.28*sm(.45+n.x*.6+n.y*.7))*(1.-sm((r-.9)*10.)));
    col += high*.35*dots*sm(r);
    col=mix(col,u[6].rgb, .45*kick*rim);
    float ring=0.;
    if(talk.x>.001) {
        // Fronts of light that travel between the edge and the middle, as wide as the voice is loud.
        ring=.5+.5*cos(9.*r+talk.w*9.+.5*sin(3.*angle+t));
        float outer=smoothstep(.30,.75,r);
        float3 mine=mix(u[2].rgb,float3(.36,.93,1.),.55), his=mix(u[2].rgb,float3(1.,.50,.80),.55);
        float3 tone=mix(mine,his,saturate(talk.z+.22*sin(2.*n.x-1.6*n.y+talk.w*2.)));
        col=mix(col,tone,talk.x*(.20+.55*talk.y)*(.35+.65*pow(ring,2.)));
        col+=talk.x*talk.y*(.34*pow(ring,5.)*outer+.22*rim)*mix(float3(.75,1.,1.),float3(1.,.86,.95),talk.z);
        // A calmer, deeper mask keeps the bars of the eyes crisp.
        float mask=exp(-pow(length((n.xy-float2(0,.03))*float2(1.15,1.75))/.82,4.));
        col=mix(col,col*col*.62,talk.x*.85*mask);
    }
    float3 rest=col;
    // A travelling crest wraps around the surface, modulated by the PCM trace.
    float wave=0.;
    if (amp>.002 || burst>.001 || pulse>.001) {
        wave=traceAt(n.x*.5+.5,u);
        float band=lat+.18*sin(lon*3.+age*8.)-.21*wave;
        float sweep=abs(band+1.35-age*3.6);
        if(style%4==1) sweep=abs(r-age*1.65+.06*wave);
        if(style%4==2) sweep=abs(abs(lon)-age*1.9+.13*wave);
        if(style%4==3) sweep=abs(.7*lon+.6*lat+1.15-age*3.2+.15*wave);
        float crest=1.-smoothstep(.015,.22,sweep);
        float trail=1.-smoothstep(.03,.55,sweep);
        float phaseColor=.5+.45*sin(t*1.35+lon+attack*.5);
        float3 tone=mix(u[5].rgb,u[6].rgb,phaseColor);
        col=mix(col,tone,saturate(.15*pulse+.18*high+.22*burst));
        col=mix(col,mix(col.gbr,col.brg,phaseColor),saturate(.30*burst+.22*trail*burst));
        col+=burst*(.38*crest+.16*trail)*float3(.86,1.,1.);
        col+=.14*attack*dots;
    }
    // Continuous hue travel follows the music. Do not flash the entire surface.
    float chroma=saturate(.77*amp+.18*burst+.12*pulse);
    float tint=hue+float(style)*.088+.24*n.y+.13*n.x+.063*wave+.08*low+.07*high;
    float3 phase=float3(0.,.66667,.33333);
    float3 spectral=.56+.42*cos(6.283185*(tint+phase));
    col=mix(col,spectral+.18*rim+.09*dots*u[10].x,chroma);
    // Bass fronts travel across the curved surface. The fine trace follows
    // the current samples while the broad envelope travels with the beat.
    if (u[35].w>.5) {
        float zone = lat+.25*sin(lon*3.+stepPhase*5.)-.11*wave;
        float depth = (style%3==0) ? r : (style%3==1) ? (zone+1.36)*.4 : abs(lon)*.72;
        float dist = depth - stepPhase*1.42 + .054*wave;
        float front = exp(-abs(dist)*26.)+.48*exp(-abs(dist+.18)*35.);
        float filaments = 1.-smoothstep(.012,.065,abs(lat-.26*wave-.11*sin(7.*lon+t*2.)));
        float3 neon=.57+.43*cos(6.283185*(tint+.39+.08*width+phase));
        col=mix(col,neon,clamp(front*crestPower*.72+sub*filaments*.42,0.,.8));
        col+=float3(.52,.6,.69)*front*crestPower + .33*filaments*sub;
        float streak=lat+.52*lon*sign(pan+.001)-.32+hat*.55;
        col+=hat*exp(-abs(streak)*22.)*float3(.38,.52,.71);
        if(style>=20) {
            float rings=cos(17.*r-stepPhase*7.+.68*sin(6.*lon+age*3.));
            col+=neon*max(0.,rings)*(.16*sub+.12*crestPower);
        }
        col+=glitch*float3(.31,-.18,.24);
        col+=dots*(.23*air+.09*build)*sm(r);
        col+=rim*crack*float3(.19,.09,.24);
    }
    float3 grey=float3(.30,.59,.11);
    float push=saturate(kick*.8+.6*sub+burst)*saturate(amp*3.);
    if(mono>.01) {
        float keep=smoothstep(.45,.85,length((n.xy-float2(0,.05))*float2(.8,1.)));
        float shade=saturate(.45+.60*dot(n,normalize(float3(-.45,-.6,.66))));
        float g=silver(shade,n.xy*float2(1.35,1.2)+lean*.2,p,t,keep,saturate(chroma*1.25),.5+.5*cos(6.283185*(tint*1.6+.1*wave)),push);
        // Fronts, crests and sparks of the music, as light.
        g+=dot(col-rest,grey)*.95*saturate(chroma*4.)-.04*chroma;
        g+=.20*pow(max(0.,dot(n,normalize(float3(-.42,-.72,.55)))),24.)+.14*rim+dots*u[10].x*.06;
        g+=talk.x*talk.y*(.62*(pow(ring,2.)-.35)+.25*rim);
        // A calmer, darker mask around the eyes keeps them crisp.
        g=mix(.17+.50*saturate(g),g,keep);
        col=mix(col,float3(saturate(g)),mono);
    }
    float h=cov(head,aa);
    float retract=sm(ball*1.46);
    p.x=torsoX;
    float neckTop=center.y+8;
    float extent=mix(max(70.,105.-neckTop),9.,retract);
    float s=(p.y-neckTop)/extent;
    float shoulder = s + lean*p.x*.0012 + kick*.067;
    float roll=shoulderRoll*(style%3==1 ? -.00175:.0016);
    shoulder+=roll*p.x + .039*amp*(style%3==0 ? abs(beatCos):beatSin);
    shoulder+=burst*.042*sin(age*11.+p.x*.045);
    shoulder+=.0017*p.x*flick+.044*sub+.026*air*sin(.074*p.x+t*6.);
    float span=mix(16.+bust.x,71.+bust.y,sm((shoulder-.22+bust.z)*(2.3+bust.w)))*(1.-.83*retract)*(1.-.17*hold.w);
    float bodyDist=max(abs(p.x-center.x*(1.-s)*(1.-s))-span,max(neckTop-p.y,p.y-neckTop-extent));
    float torso=cov(bodyDist,aa)*(1.-sm((s-.49)*2.2))*(1.-sm(retract*1.65));
    // Away from the bottom edge there is nothing to hide the cut of the chest.
    torso*=1.-u[38].x*smoothstep(60.,83.,p.y);
    float3 body=mix(u[4].rgb,u[3].rgb,sm(s*2.+p.x*.006));
    body=mix(body,mix(u[5].rgb,u[6].rgb,sm(p.x*.009+.5)),sm((s-.37)*2.2));
    float3 calm=body;
    body=mix(body,.56+.42*cos(6.283185*(hue+float(style)*.088+.24+s*.25+p.x*.003+phase)),chroma*.86);
    if(talk.x>.001) {
        float front=.5+.5*cos(s*11.+talk.w*9.+p.x*.02);
        body=mix(body,mix(float3(.36,.90,1.),float3(1.,.52,.80),talk.z),talk.x*talk.y*.62*front);
    }
    body+=float3(.09,.17,.18)*crestPower*exp(-abs(s-.18-stepPhase*.84)*23.);
    if(mono>.01) {
        float band=.5+.5*cos(6.283185*(hue+float(style)*.088+s*.9+p.x*.006)*1.6);
        float g=silver(.74-.30*abs(p.x)/70.-.10*s,float2(p.x,p.y-neckTop)/50.+3.,p,t,.6,saturate(chroma*1.1),band,push);
        g*=1.-.24*exp(-max(0.,s)*9.);
        g+=talk.x*talk.y*.5*(cos(s*11.+talk.w*9.+p.x*.02)*.5);
        g+=dot(body-calm,grey)*.4*chroma+.32*crestPower*exp(-abs(s-.18-stepPhase*.84)*23.);
        // Lyrics need a calm, dark chest behind them.
        body=mix(body,float3(saturate(g)*mix(1.,.40,sm(u[32].x))),mono);
    }
    if(slip>0.) {
        float tear=torn(p,t);
        col=mix(col,1.-saturate(col),tear);
        body=mix(body,1.-saturate(body),tear);
    }
    if(u[10].y>.5) {
        float mark=glyph((p+84.)/float2(4.5,6.),saturate(.92-.6*r+.15*sin(8.*n.y+t)));
        h*=mark; torso*=glyph((p+84.)/float2(4.5,6.),.6);
    }
    if(skull.w>.01) {
        // The eyes keep their shape on a square head.
        float3 o=float3(oval,sqrt(max(0.,1.-dot(oval,oval))));
        o.yz=rot(o.yz,look.y*.36+nod*.39);
        o.xz=rot(o.xz,look.x*.47+lean*.28+thinking*.16*sin(t*2.3));
        lon=atan2(o.x,o.z); lat=asin(clamp(o.y,-1.,1.));
    }
    float2 e=float2(abs(lon)-.36,lat-.018+.125*thinking);
    float side=sign(lon);
    float2 radius=u[9].xy*float2(1.,blink*(1.+.25*accent))*max(.45,1.+side*u[9].w);
    radius.x*=1.+.25*burst;
    radius.y*=1.+.18*high+.12*attack;
    e.y+=side*flick*.06+air*sin(8.*lon)*.037;
    radius.x*=1.+.10*sub;
    radius.y*=1.-.23*crack+.26*hat*(1.+side*pan);
    float eye=(length(e/radius)-1.)*min(radius.x,radius.y);
    if(crest>0) {
        // The capsules of the icon, both leaning the same way.
        float2 le=rot(float2(e.x*side,e.y),.157); float hw=radius.x*.74, hh=radius.y*1.14;
        eye=length(float2(le.x,max(abs(le.y)-max(hh-hw,0.),0.)))-min(hw,hh);
    }
    float lid=u[9].z;
    if(abs(lid)>.01) eye=max(eye,sign(lid)*e.y+e.x*.32+(.55-abs(lid))*.22);
    // The strongest beats bend the eyes into smiling crescents.
    float arc=e.x/max(.01,radius.x);
    float smile = abs(e.y+.105-.11*arc*arc)-.036;
    smile = max(smile, abs(e.x)-radius.x);
    // In black and white the cheerful moods smile with the eyes.
    float grin=max(smoothstep(.60,1.1,nod)*saturate(amp),max(mono,crest>0 ? 1. : 0.)*smoothstep(.40,.48,lid));
    eye = mix(eye,smile,max(grin,smoothstep(.15,.8,finished)));
    if (burst>.001) {
        float x=e.x/max(.01,radius.x);
        float undulation=.066*sin(4.4*x*side+age*15.)+.051*wave;
        float ribbon=max(abs(e.y-undulation)-.046-.025*high, abs(e.x)-radius.x*1.1);
        float2 q=float2(x,e.y/max(.1,u[9].y));
        float d=length(q);
        float a=atan2(q.y,q.x);
        float pulseEye=sin(age*10.);
        float gesture=ribbon;
        switch(style) {
            case 1: gesture=abs(d-.8-.14*pulseEye)*.15-.032; break;
            case 2: gesture=(abs(q.x)+abs(q.y)-1.)*.13; break;
            case 3: gesture=max(abs(e.y+.108-.16*x*x)-.04,abs(x)*.18-.17); break;
            case 4: gesture=(d-.74-.30*cos(a*4.+age*7.))*.16; break;
            case 5: gesture=max(abs(e.y)-.083-.061*cos(14.*x+age*11.)-.028*wave,abs(x)*.15-.15);break;
            case 6: gesture=abs(d-.7+.14*sin(a*6.+age*8.))*.14-.034;break;
            case 7: gesture=max(abs(abs(e.y)+.68*e.x-.075)-.037,abs(x)*.14-.13);break;
            case 8: gesture=side>0. ? ribbon : (d-.87-.13*pulseEye)*.14;break;
            case 9: gesture=max(abs(e.y)-.038,abs(x)*.16-.19);gesture=min(gesture,max(abs(e.x)-.037,abs(e.y)-.16));break;
            case 10: gesture=(d-.78-.22*cos(5.*a+age*6.))*.14;break;
            case 11: gesture=max(abs(e.y+.067*sin(6.*x+age*8.))-.038,abs(x)*.17-.18);break;
            case 12: gesture=(length(q*float2(.94,1.12))-.79-.18*cos(3.*a-age*8.))*.17;break;
            case 13: gesture=max(abs(e.y-.068*sign(sin(6.*x+age*9.)))-.04,abs(x)*.17-.17);break;
            case 14: gesture=(min(length(q-float2(.49,0)),length(q+float2(.49,0)))-.42)*.16;break;
            case 15: gesture=max(abs(e.y)-.11-.052*cos(x*6.+age*9.),abs(x)*.16-.15);gesture=max(gesture,.022-abs(e.x));break;
            case 16: gesture=(max(abs(q.x),abs(q.y))-.79)*.17;gesture=abs(gesture)-.027;break;
            case 17: gesture=max(abs(e.y-.072*cos(3.14*x+age*9.))-.03,abs(x)*.16-.18);gesture=min(gesture,(d-.28)*.12);break;
            case 18: gesture=(abs(q.y+.46*sin(3.*q.x))-max(.05,.78-abs(q.x)))*.17;gesture=max(gesture,abs(e.x)-.17);break;
            case 19: gesture=(d-.81-.16*sin(9.*a+age*5.))*.15;gesture=max(gesture,(.43-d)*.15);break;
            case 20: gesture=abs(d-.67-.24*cos(3.*a-side*age*8.))*.17-.035;break;
            case 21: gesture=max(abs(abs(q.y)-.53+.44*q.x*side)*.14-.029,abs(x)*.15-.14);break;
            case 22: gesture=(length(float2(q.x, q.y-.28*abs(x))) -.78-.18*cos(2.*a))* .16;break;
            case 23: gesture=max(abs(abs(x)-.5)*.14-.033,abs(q.y)*.13-.065-.046*cos(x*4.+age*12.));break;
            default:break;
        }
        eye=mix(eye,gesture,smoothstep(.10,.45,burst));
    }
    if(talk.x>.001) {
        // Each eye becomes five bars of the voice. The newest is next to the nose and they travel outwards.
        float pitch=.078;
        int bar=int(clamp(round(e.x/pitch),-2.,2.))+2;
        float value=bar<4 ? u[43][bar] : u[44].x;
        // Quiet, they are dots that breathe, so he still looks awake.
        float tall=.012+.012*sin(t*2.6-float(bar)*.9)+.30*pow(value,1.25)*(bar==0||bar==4 ? .78 : 1.);
        float wave=length(float2(e.x-float(bar-2)*pitch,max(abs(e.y)-tall,0.)))-.0265;
        eye=mix(eye,wave,smoothstep(.15,.85,talk.x));
    }
    float bright=cov(eye,mix(.019,.011,talk.x))*cov(head,aa);
    // Over a light skin the eyes are of a deep ink of its own colour, and they do not glow.
    float night=(1.-saturate(u[2].w))*(1.-mono)*(1.-talk.x), shy=crest>0 ? 1.-.8*saturate(grin) : 1.;
    col+=shy*(1.-night)*mix(.32,.16,mono)*exp(-max(0.,eye)*mix(17.,30.,mono));
    float alpha=max(h,bright);
    float4 outColor=float4(mix(body*torso,col,alpha),alpha+torso*(1.-alpha));
    outColor.rgb=mix(outColor.rgb,mix(float3(1.),u[4].rgb*u[4].rgb*.16,night),bright);
    if(u[32].x>0. && m<.35) {
        // Stable layout throughout a phrase. Only the active word lifts into
        // focus; already sung words hold their position on the chest.
        float entry=sm(u[36].y), exit=1.-sm(u[36].z);
        float left=u[32].y, right=u[32].z, progress=sm(u[32].w);
        float fade=sm(u[32].x)*sm((.35-m)*6.);
        float2 local=p-float2(lean*1.7,62.+nod*.6+3.8*(1.-entry)-2.4*exit);
        local.y+=p.x*shoulderRoll*.006;
        float2 uv=local/float2(126.,23.625)+.5;
        float active=smoothstep(left-.009,left,uv.x)*(1.-smoothstep(right,right+.009,uv.x));
        float edge=mix(left-.008,right+.013,progress);
        float reveal=1.-smoothstep(edge-.015,edge+.004,uv.x);
        float spring=sin(3.14159*progress);
        uv.y+=active*(.031*spring-.12*(1.-progress));
        constexpr sampler linearSampler(coord::normalized,address::clamp_to_zero,filter::linear);
        float ink=lyric.sample(linearSampler,uv).a;
        // Only the glyphs change colour. Leave the gradient between letters intact.
        bool darkInk=u[36].x>.5;
        float3 baseInk=darkInk ? float3(.13,.08,.27) : float3(1.);
        float3 accentInk=darkInk ? float3(.16,.16,.54) : float3(.64,1.,.96);
        baseInk=mix(baseInk,float3(.74),mono); accentInk=mix(accentInk,float3(1.),mono);
        float3 tint=mix(baseInk,accentInk,active*u[36].w);
        outColor=mix(outColor,float4(tint,1.),ink*fade*reveal);
    }
    if(hold.w>.001) {
        // He is behind the edge, and his hands come over it.
        float2 at=in.uv*float2(160,168)-float2(80,84);
        float soft=max(.5,fwidth(at.y)*.5);
        outColor*=1.-smoothstep(-soft,soft,at.y-hold.x);
        float near=at.x<0. ? -1. : 1., open=saturate(hold.y*1.25-(near*hold.z>0. ? 0. : .25));
        if(open>.01) {
            float size=open*(1.+.32*sin(3.14159*open));
            float2 q=float2(at.x*near-38.,at.y-hold.x)/size;
            float3 shape=holds(q,crest);
            // What they press on gets a shadow, close and soft.
            float under=step(hold.x,at.y)*(.20*(1.-smoothstep(-2.,7.,holds(q-float2(0,3.2),crest).x))+.16*(1.-smoothstep(-1.,2.2,holds(q-float2(0,1.),crest).x)));
            outColor=mix(outColor,float4(0,0,0,1),under*(1.-outColor.a));
            // The same skin as his face, where the light also comes from above.
            float3 skin=mix(dye(.50+.03*near+q.y*.012,u),u[5].rgb,.14-.08*near);
            skin=mix(skin,.56+.42*cos(6.283185*(hue+float(style)*.088+.31+at.x*.003+phase)),chroma*.86);
            skin=mix(skin,float3(.74),mono);
            float lit=sqrt(shape.y);
            skin=skin*mix(.90,1.05,smoothstep(0.,.75,lit))+.16*pow(lit,2.)*smoothstep(5.,-6.,q.y);
            skin=mix(skin,skin*skin*.72,.62*shape.z);
            outColor=mix(outColor,float4(saturate(skin),1.),cov(shape.x*size,soft));
        }
    }
    if(veil>.001) {
        // Just before leaving, the cell is already a character.
        float ink=smoothstep(-.26,-.04,due);
        float mark=symbol(fract(in.uv*float2(160,168)/cellSize),hash1(cell+floor(t*7.+hash1(cell+4.)*5.)*.73),signs);
        float3 green=mix(float3(.13,.92,.40),float3(.85),mono)*outColor.a;
        outColor=mix(outColor,float4(mix(outColor.rgb,green,.55),outColor.a)*mark*1.25,ink);
    }
    return saturate(outColor)*left;
}
