// Bruh for WebGL2: fragment_main of crates/figure/src/bruh.wgsl, line by line and with the same numbers and names.
// What the site never shows is not here: black and white, letters, songs on his chest, voices, the rain and the hands on an edge.
// DANCE brings what only moves with music; without it the drawing compiles much sooner, and nothing of it would be seen.
#version 300 es
precision highp float;
precision highp int;
uniform vec4 u[46];
// The band of light that crosses a head at work: where it is and how strong (`glint` of crew/avatar.rs).
uniform vec2 shine;
in vec2 uv;
// The same place, from 0 to 1 of what is cut out of the canvas.
in vec2 cut;
out vec4 colour;
#define sat(x) clamp(x,0.,1.)

float ease(float a,float b,float x) { float t = sat((x-a)/(b-a)); return t*t*(3.-2.*t); }
vec2 rot(vec2 p,float a) { float c = cos(a); float s = sin(a); return vec2(c*p.x-s*p.y,s*p.x+c*p.y); }
float cov(float d,float aa) { return 1.-ease(-aa,aa,d); }
float sm(float x) { return ease(0.,1.,x); }
vec3 dye(float f) {
    float x = clamp(f*4.,0.,3.999);
    int i = int(x);
    return mix(u[i].rgb,u[i+1].rgb,sm(fract(x)));
}
vec3 turned(vec3 n,float bow,float turn) {
    vec2 a = rot(n.yz,bow); vec2 b = rot(vec2(n.x,a.y),turn);
    return vec3(b.x,a.x,b.y);
}
// What he wears on his head.
float blend(float a,float b,float k) { float h = sat(.5+.5*(a-b)/k); return mix(a,b,h)-k*h*(1.-h); }
float limb(vec2 p,vec2 a,vec2 b,float ra,float rb) { vec2 d = b-a; float t = sat(dot(p-a,d)/dot(d,d)); return length(p-a-t*d)-mix(ra,rb,t); }
float wedge(vec2 p,vec2 a,vec2 b,vec2 c,float r) {
    vec2 e0 = b-a; vec2 e1 = c-b; vec2 e2 = a-c; vec2 v0 = p-a; vec2 v1 = p-b; vec2 v2 = p-c;
    vec2 q0 = v0-e0*sat(dot(v0,e0)/dot(e0,e0)); vec2 q1 = v1-e1*sat(dot(v1,e1)/dot(e1,e1)); vec2 q2 = v2-e2*sat(dot(v2,e2)/dot(e2,e2));
    float s = sign(e0.x*e2.y-e0.y*e2.x);
    vec2 d = min(min(vec2(dot(q0,q0),s*(v0.x*e0.y-v0.y*e0.x)),vec2(dot(q1,q1),s*(v1.x*e1.y-v1.y*e1.x))),vec2(dot(q2,q2),s*(v2.x*e2.y-v2.y*e2.x)));
    return -sqrt(d.x)*sign(d.y)-r;
}
vec2 crest_fit(int kind) {
    switch (kind) {
        case 1: return vec2(.90,6.);
        case 2: return vec2(.88,7.);
        case 3: return vec2(.85,0.);
        case 4: return vec2(.84,5.);
        case 5: return vec2(.80,13.);
        case 6: return vec2(.84,10.);
    }
    return vec2(1.,0.);
}
float crest_of(vec2 p,int kind) {
    switch (kind) {
        case 1: return min(wedge(p,vec2(-.80,-.22),vec2(-.70,-1.06),vec2(-.12,-.72),.11),wedge(p,vec2(.14,-.74),vec2(.74,-1.18),vec2(.80,-.26),.11));
        case 2: return blend(limb(p,vec2(.06,-.80),vec2(.02,-1.10),.30,.17),limb(p,vec2(.02,-1.10),vec2(-.22,-1.25),.17,.08),.06);
        case 4: return min(length(p-vec2(-.70,-.80))-.33,length(p-vec2(.70,-.80))-.33);
        case 5: return min(limb(p,vec2(-.36,-.70),vec2(-.46,-1.50),.22,.19),blend(limb(p,vec2(.36,-.70),vec2(.48,-1.30),.22,.18),limb(p,vec2(.48,-1.30),vec2(.86,-1.36),.18,.15),.08));
        case 6: return blend(limb(p,vec2(.0,-.80),vec2(.06,-1.24),.13,.07),length(p-vec2(.08,-1.36))-.18,.07);
    }
    return 9.;
}
#ifdef DANCE
float trace_at(float x) {
    float pos = sat(x)*62.99;
    int a = int(pos); int b = a+1;
    return mix(u[14+a/4][a%4],u[14+b/4][b%4],fract(pos));
}
float hash1(vec2 q) { vec2 p = fract(q*vec2(123.34,456.21)); p += dot(p,p+45.32); return fract(p.x*p.y); }
float noise2(vec2 p) {
    vec2 i = floor(p); vec2 f = fract(p); f = f*f*(3.-2.*f);
    return mix(mix(hash1(i),hash1(i+vec2(1,0)),f.x),mix(hash1(i+vec2(0,1)),hash1(i+1.),f.x),f.y);
}
// Torn rows that flip to negative.
float torn(vec2 p,float t) {
    float tick = floor(t*11.); float row = floor((p.y+84.)/5.5);
    return step(.60,hash1(vec2(row,tick)))*step(.42,noise2(vec2(p.x*.035+tick*3.1,row*.7)));
}
// The eyes of each dance, at the drop.
float gesture(vec2 e,vec2 radius,float side,int style,float age,float wave,float high) {
    float x = e.x/max(.01,radius.x);
    float undulation = .066*sin(4.4*x*side+age*15.)+.051*wave;
    float ribbon = max(abs(e.y-undulation)-.046-.025*high,abs(e.x)-radius.x*1.1);
    vec2 q = vec2(x,e.y/max(.1,u[9].y));
    float d = length(q);
    float a = atan(q.y,q.x);
    float beat = sin(age*10.);
    switch (style) {
        case 1: return abs(d-.8-.14*beat)*.15-.032;
        case 2: return (abs(q.x)+abs(q.y)-1.)*.13;
        case 3: return max(abs(e.y+.108-.16*x*x)-.04,abs(x)*.18-.17);
        case 4: return (d-.74-.30*cos(a*4.+age*7.))*.16;
        case 5: return max(abs(e.y)-.083-.061*cos(14.*x+age*11.)-.028*wave,abs(x)*.15-.15);
        case 6: return abs(d-.7+.14*sin(a*6.+age*8.))*.14-.034;
        case 7: return max(abs(abs(e.y)+.68*e.x-.075)-.037,abs(x)*.14-.13);
        case 8: return side>0. ? ribbon : (d-.87-.13*beat)*.14;
        case 9: return min(max(abs(e.y)-.038,abs(x)*.16-.19),max(abs(e.x)-.037,abs(e.y)-.16));
        case 10: return (d-.78-.22*cos(5.*a+age*6.))*.14;
        case 11: return max(abs(e.y+.067*sin(6.*x+age*8.))-.038,abs(x)*.17-.18);
        case 12: return (length(q*vec2(.94,1.12))-.79-.18*cos(3.*a-age*8.))*.17;
        case 13: return max(abs(e.y-.068*sign(sin(6.*x+age*9.)))-.04,abs(x)*.17-.17);
        case 14: return (min(length(q-vec2(.49,0)),length(q+vec2(.49,0)))-.42)*.16;
        case 15: return max(max(abs(e.y)-.11-.052*cos(x*6.+age*9.),abs(x)*.16-.15),.022-abs(e.x));
        case 16: return abs((max(abs(q.x),abs(q.y))-.79)*.17)-.027;
        case 17: return min(max(abs(e.y-.072*cos(3.14*x+age*9.))-.03,abs(x)*.16-.18),(d-.28)*.12);
        case 18: return max((abs(q.y+.46*sin(3.*q.x))-max(.05,.78-abs(q.x)))*.17,abs(e.x)-.17);
        case 19: return max((d-.81-.16*sin(9.*a+age*5.))*.15,(.43-d)*.15);
        case 20: return abs(d-.67-.24*cos(3.*a-side*age*8.))*.17-.035;
        case 21: return max(abs(abs(q.y)-.53+.44*q.x*side)*.14-.029,abs(x)*.15-.14);
        case 22: return (length(vec2(q.x,q.y-.28*abs(x)))-.78-.18*cos(2.*a))*.16;
        case 23: return max(abs(abs(x)-.5)*.14-.033,abs(q.y)*.13-.065-.046*cos(x*4.+age*12.));
    }
    return ribbon;
}
#endif

void main() {
    vec2 canvas = uv*vec2(160,168)-vec2(80,84);
    float aa = max(0.34,fwidth(canvas.x)*0.72);
    vec4 skull = u[39]; vec4 bust = u[40];
    float breathing = u[41].x; float finished = u[41].z;
    // Coordinates are in points on a 160 x 168 canvas.
    vec2 p = canvas;
    float t = u[7].x; float m = u[7].y; float thinking = u[10].z;
    vec2 look = u[8].xy;
    float tilt = u[8].z; float blink = u[8].w;
    float ball = sat(m); float accent = u[7].z;
    float nod = u[12].x+finished*.46;
    float torso_x = p.x;
#ifdef DANCE
    float amp = u[7].w; float lean = u[12].y; float kick = u[12].z; float high = u[12].w;
    float burst = u[13].x; float age = u[13].y; float pulse = u[13].z; float attack = u[13].w;
    int style = int(u[30].x); float styled = float(style);
    float hue = u[30].y; float shoulder_roll = u[30].z; float peak = u[30].w;
    float beat_sin = u[31].x; float beat_cos = u[31].y; float low = u[31].z;
    float lift = burst*sin(age*12.);
    float sub = u[33].x; float crack = u[33].y; float air = u[33].z; float width = u[33].w;
    float morph = u[34].x; float flick = u[34].y; float crest_power = u[34].z; float step_phase = u[34].w;
    float impact = u[35].x; float build = u[35].z;
    float pan = u[37].x; float hat = u[37].y;
    lean += .46*pan;
    tilt += .15*pan;
    shoulder_roll += .48*pan;
    look.x += pan*.36;
    int shape = style%5;
    // A short scan-line slip limited to strong drops.
    float glitch = 0.;
    if (impact>.23 && (shape==2 || style==0 || style==18)) {
        float tick = floor(age*14.);
        float row = floor((p.y+84.)/4.);
        float noise = fract(sin(row*17.7+tick*91.1)*1257.41);
        glitch = impact*ease(.78,.98,noise)*(1.-ease(.25,.62,age))*(1.-ease(5.,30.,p.y));
        p.x += glitch*sign(fract(row*.417)-.5)*7.5;
    }
    float slip = step(.18,u[38].z);
    if (slip>0.) {
        float row = floor((p.y+84.)/5.5); float tick = floor(t*11.);
        p.x += step(.66,hash1(vec2(row,tick+3.)))*(hash1(vec2(row+9.,tick))-.5)*15.;
    }
    vec2 dance = vec2(0);
    float sway = amp*.52+burst*.48;
    switch (style%6) {
        case 0: dance = vec2(lean*2.,4.*beat_cos); break;
        case 1: dance = vec2(6.*beat_sin,-5.*abs(beat_sin)); tilt += sway*.12*beat_sin; break;
        case 2: dance = vec2(7.*beat_cos,4.*beat_sin); tilt -= sway*.17*beat_cos; break;
        case 3: dance = vec2(5.*shoulder_roll,-4.*abs(beat_cos)); break;
        case 4: dance = vec2(-4.*beat_sin,5.*beat_sin*beat_cos); tilt += sway*.25*shoulder_roll; break;
        default: dance = vec2(6.*beat_sin*beat_cos,-4.*kick); tilt -= sway*.13*beat_sin;
    }
    float shake = burst*peak*.85;
    dance += vec2(sin(t*54.),cos(t*39.))*shake;
    tilt += .042*shake*sin(t*32.);
#endif
    int crest = int(u[38].w+.5);
    vec2 fit = crest_fit(crest);
    vec2 center = vec2(look.x*5.,-5.+5.*m+u[10].w*ball+breathing*2.+look.y*4.-accent*5.+u[11].w);
    center.y += fit.y*ball;
    center.y += nod*12.;
#ifdef DANCE
    center.y -= amp*6.;
    center += vec2(lean*12.,-amp*6.-high*2.-lift*4.);
    center += dance*sway;
    center += vec2(6.*flick+2.*width*beat_sin,-2.7*air+sub*3.);
    center.y = clamp(center.y,-30.+morph*10.,79.-44.*u[11].y-morph*5.);
#else
    center.y = clamp(center.y,-30.,79.-44.*u[11].y);
#endif
    vec2 local = rot(p-center,-tilt);
    float angle = atan(local.y,local.x);
    // The material breathes in place. Four soft lobes compress and release while reasoning.
    float breath = breathing*.009;
    float contour = (u[11].z+.049)*cos(angle*3.+1.2*sin(t*1.3))
                  +.046*sin(2.*angle+t*1.45)+.025*cos(5.*angle-t*1.7);
    // Flatten the underside smoothly near the physical edge.
    contour *= 1.-.85*ease(.48,.98,sin(angle+tilt));
    // At work he settles into his own shape: what moves is the colour.
    float work = u[41].w;
    contour *= 1.-.88*work;
    float ripple = thinking*.046*cos(4.*angle)*sin(t*4.4);
    float waves = 1.+mix(.48,1.,ball)*(breath+contour+ripple);
#ifdef DANCE
    waves += kick*.022*cos(4.*angle);
    if (morph>.002 || air>.02) {
        float crown = ease(-.14,.9,-sin(angle));
        float teeth = .5+.5*cos(angle*(14.+float(style%4)*2.)+1.1*beat_sin);
        float spike = pow(teeth,5.);
        float tip = shape==0 || shape==3 ? .33 : shape==1 ? 0. : .105;
        waves += crown*tip*spike*(morph+.39*air);
        if (shape==1) { waves += morph*(.113*cos(4.*angle+.42*beat_sin)+.046*cos(8.*angle)); }
        if (shape==2) { waves += morph*.108*sin(5.*angle+age*5.); }
        if (shape==3) { waves += morph*.085*cos(3.*angle-1.57); }
        if (shape==4) { waves += morph*.13*cos(6.*angle+t*2.5); }
        waves += .033*sub*sin(angle*9.+step_phase*6.28);
    }
#endif
    vec2 scale = mix(vec2(33,42)*mix(vec2(1),u[11].xy,.65),44.*u[11].xy,ball)*waves;
    scale *= vec2(1.-.055*accent,1.+.075*accent);
    scale *= 1.+skull.xy*(1.-.4*ball);
    scale *= mix(1.,fit.x,ball);
    scale.x *= 1.-(1.-ball)*.16*clamp(local.y/42.,-1.,1.)+skull.z*(1.-.45*ball)*clamp(local.y/42.,-1.,1.);
#ifdef DANCE
    scale *= vec2(1.+.046*nod+.046*sub,1.-.067*nod-.034*sub);
#else
    scale *= vec2(1.+.046*nod,1.-.067*nod);
#endif
    scale *= min(1.,(center.y+82.)/max(.1,scale.y));
    vec2 v = local/scale;
    float r = length(v);
    vec2 oval = v;
    if (skull.w>.01) {
        // Rounder or squarer, with the light still turning smoothly over it.
        float k = 2.+skull.w; float q = pow(pow(abs(v.x),k)+pow(abs(v.y),k),1./k);
        v *= q/max(r,.001); r = q;
    }
    float edge_d = r-1.;
    // On an ear there is no ball for the dots to turn with.
    float past = 0.;
    if (crest>0) {
        past = ease(.94,1.02,r);
        edge_d = blend(edge_d,crest_of(oval,crest),.12);
        // Out on an ear the light goes on as at the edge of the ball, without the flat rim.
        if (r>.93) { v *= .93/r; r = .93; }
        r = max(r,sat(1.+edge_d*1.4));
    }
    float head = max(edge_d*scale.x,p.y-82.);
    float bow = look.y*.36+nod*.39; float turn = look.x*.47+thinking*.16*sin(t*2.3);
#ifdef DANCE
    turn += lean*.28;
#endif
    vec3 n = turned(vec3(v,sqrt(max(0.,1.-r*r))),bow,turn);
    float lon = atan(n.x,n.z); float lat = asin(clamp(n.y,-1.,1.));
    float drift = sin(.79*t)*.09;
    float flow = .49+.46*n.y+.15*sin(2.4*n.x+drift*4.)+.08*cos(4.*n.y-t*.55);
#ifdef DANCE
    flow += .11*amp*sin(t*3.1+n.x*2.4)+.1*kick;
#endif
    // At work the colours drift like a slow fluid, inside a shape that does not change.
    if (work>.001) {
        vec2 q = n.xy+.16*vec2(sin(1.9*n.y+t*.50),cos(1.7*n.x-t*.43));
        flow += work*.11*(sin(2.3*q.x+1.4*q.y+t*.62)+.5*cos(3.1*q.y-1.2*q.x-t*.47));
    }
    vec3 col = dye(flow);
    vec2 cool = n.xy-vec2(-.68+drift,-.30);
    vec2 warm = n.xy-vec2(.56,.5+drift);
    col = mix(col,u[5].rgb,.70*exp(-2.6*dot(cool,cool)));
    col = mix(col,u[6].rgb,.51*exp(-3.1*dot(warm,warm)));
    float rim = pow(sat(r),6.);
    col = mix(col,u[0].rgb,.38*rim);
    col += .13*pow(max(0.,dot(n,normalize(vec3(-.45,-.55,.8)))),7.);
    // Dots wrap in longitude and latitude so they turn with the face.
    vec2 grid = vec2(lon,lat)*17.;
    float dots = (1.-ease(.09,.27,length(fract(grid+.5)-.5)))*(1.-past);
    col = mix(col,vec3(1),dots*u[10].x*(.045+.28*sm(.45+n.x*.6+n.y*.7))*(1.-sm((r-.9)*10.)));
#ifdef DANCE
    col += high*.35*dots*sm(r);
    col = mix(col,u[6].rgb,.45*kick*rim);
    // A travelling crest wraps around the surface, modulated by the trace of the sound.
    float wave = 0.;
    if (amp>.002 || burst>.001 || pulse>.001) {
        wave = trace_at(n.x*.5+.5);
        float band = lat+.18*sin(lon*3.+age*8.)-.21*wave;
        float sweep = abs(band+1.35-age*3.6);
        if (style%4==1) { sweep = abs(r-age*1.65+.06*wave); }
        if (style%4==2) { sweep = abs(abs(lon)-age*1.9+.13*wave); }
        if (style%4==3) { sweep = abs(.7*lon+.6*lat+1.15-age*3.2+.15*wave); }
        float ridge = 1.-ease(.015,.22,sweep);
        float trail = 1.-ease(.03,.55,sweep);
        float phase_color = .5+.45*sin(t*1.35+lon+attack*.5);
        vec3 tone = mix(u[5].rgb,u[6].rgb,phase_color);
        col = mix(col,tone,sat(.15*pulse+.18*high+.22*burst));
        col = mix(col,mix(col.gbr,col.brg,phase_color),sat(.30*burst+.22*trail*burst));
        col += burst*(.38*ridge+.16*trail)*vec3(.86,1.,1.);
        col += .14*attack*dots;
    }
    // Continuous hue travel follows the music. Do not flash the entire surface.
    float chroma = sat(.77*amp+.18*burst+.12*pulse);
    float tint = hue+styled*.088+.24*n.y+.13*n.x+.063*wave+.08*low+.07*high;
    vec3 phase = vec3(0.,.66667,.33333);
    vec3 spectral = .56+.42*cos(6.283185*(tint+phase));
    col = mix(col,spectral+.18*rim+.09*dots*u[10].x,chroma);
    // Bass fronts travel across the curved surface.
    if (u[35].w>.5) {
        float zone = lat+.25*sin(lon*3.+step_phase*5.)-.11*wave;
        float depth = style%3==0 ? r : style%3==1 ? (zone+1.36)*.4 : abs(lon)*.72;
        float dist = depth-step_phase*1.42+.054*wave;
        float front = exp(-abs(dist)*26.)+.48*exp(-abs(dist+.18)*35.);
        float filaments = 1.-ease(.012,.065,abs(lat-.26*wave-.11*sin(7.*lon+t*2.)));
        vec3 neon = .57+.43*cos(6.283185*(tint+.39+.08*width+phase));
        col = mix(col,neon,clamp(front*crest_power*.72+sub*filaments*.42,0.,.8));
        col += vec3(.52,.6,.69)*front*crest_power+.33*filaments*sub;
        float streak = lat+.52*lon*sign(pan+.001)-.32+hat*.55;
        col += hat*exp(-abs(streak)*22.)*vec3(.38,.52,.71);
        if (style>=20) {
            float rings = cos(17.*r-step_phase*7.+.68*sin(6.*lon+age*3.));
            col += neon*max(0.,rings)*(.16*sub+.12*crest_power);
        }
        col += glitch*vec3(.31,-.18,.24);
        col += dots*(.23*air+.09*build)*sm(r);
        col += rim*crack*vec3(.19,.09,.24);
    }
#endif
    float h = cov(head,aa);
    float retract = sm(ball*1.46);
    p.x = torso_x;
    float neck_top = center.y+8.;
    float extent = mix(max(70.,105.-neck_top),9.,retract);
    float s = (p.y-neck_top)/extent;
    float shoulder = s;
#ifdef DANCE
    shoulder += lean*p.x*.0012+kick*.067;
    float roll = shoulder_roll*(style%3==1 ? -.00175 : .0016);
    shoulder += roll*p.x+.039*amp*(style%3==0 ? abs(beat_cos) : beat_sin);
    shoulder += burst*.042*sin(age*11.+p.x*.045);
    shoulder += .0017*p.x*flick+.044*sub+.026*air*sin(.074*p.x+t*6.);
#endif
    float span = mix(16.+bust.x,71.+bust.y,sm((shoulder-.22+bust.z)*(2.3+bust.w)))*(1.-.83*retract);
    float body_dist = max(abs(p.x-center.x*(1.-s)*(1.-s))-span,max(neck_top-p.y,p.y-neck_top-extent));
    float torso = cov(body_dist,aa)*(1.-sm((s-.49)*2.2))*(1.-sm(retract*1.65));
    // Away from the bottom edge there is nothing to hide the cut of the chest.
    torso *= 1.-u[38].x*ease(60.,83.,p.y);
    vec3 body = mix(u[4].rgb,u[3].rgb,sm(s*2.+p.x*.006));
    body = mix(body,mix(u[5].rgb,u[6].rgb,sm(p.x*.009+.5)),sm((s-.37)*2.2));
#ifdef DANCE
    body = mix(body,.56+.42*cos(6.283185*(hue+styled*.088+.24+s*.25+p.x*.003+phase)),chroma*.86);
    body += vec3(.09,.17,.18)*crest_power*exp(-abs(s-.18-step_phase*.84)*23.);
    if (slip>0.) {
        float tear = torn(p,t);
        col = mix(col,1.-sat(col),tear);
        body = mix(body,1.-sat(body),tear);
    }
#endif
    if (skull.w>.01) {
        // The eyes keep their shape on a square head.
        vec3 o = turned(vec3(oval,sqrt(max(0.,1.-dot(oval,oval)))),bow,turn);
        lon = atan(o.x,o.z); lat = asin(clamp(o.y,-1.,1.));
    }
    vec2 e = vec2(abs(lon)-.36,lat-.018+.125*thinking);
    float side = sign(lon);
    vec2 radius = u[9].xy*vec2(1.,blink*(1.+.25*accent))*max(.45,1.+side*u[9].w);
#ifdef DANCE
    radius.x *= 1.+.25*burst;
    radius.y *= 1.+.18*high+.12*attack;
    e.y += side*flick*.06+air*sin(8.*lon)*.037;
    radius.x *= 1.+.10*sub;
    radius.y *= 1.-.23*crack+.26*hat*(1.+side*pan);
#endif
    float eye = (length(e/radius)-1.)*min(radius.x,radius.y);
    if (crest>0) {
        // The capsules of the icon, both leaning the same way.
        vec2 le = rot(vec2(e.x*side,e.y),.157); float hw = radius.x*.74; float hh = radius.y*1.14;
        eye = length(vec2(le.x,max(abs(le.y)-max(hh-hw,0.),0.)))-min(hw,hh);
    }
    float lid = u[9].z;
    if (abs(lid)>.01) { eye = max(eye,sign(lid)*e.y+e.x*.32+(.55-abs(lid))*.22); }
    // Smiling crescents.
    float arc = e.x/max(.01,radius.x);
    float smile = abs(e.y+.105-.11*arc*arc)-.036;
    smile = max(smile,abs(e.x)-radius.x);
    float grin = crest>0 ? ease(.40,.48,lid) : 0.;
#ifdef DANCE
    grin = max(ease(.60,1.1,nod)*sat(amp),grin);
#endif
    eye = mix(eye,smile,max(grin,ease(.15,.8,finished)));
#ifdef DANCE
    if (burst>.001) {
        eye = mix(eye,gesture(e,radius,side,style,age,wave,high),ease(.10,.45,burst));
    }
#endif
    float bright = cov(eye,.019)*cov(head,aa);
    // Over a light skin the eyes are of a deep ink of its own colour, and they do not glow.
    float night = 1.-sat(u[2].w);
    // Eyes that smile are thin: with the whole glow the light would close them into rings.
    float shy = crest>0 ? 1.-.8*sat(grin) : 1.;
    col += shy*(1.-night)*.32*exp(-max(0.,eye)*17.);
    float alpha = max(h,bright);
    vec4 made = vec4(mix(body*torso,col,alpha),alpha+torso*(1.-alpha));
    made = vec4(mix(made.rgb,mix(vec3(1),u[4].rgb*u[4].rgb*.16,night),bright),made.a);
    made = sat(made);
    if (shine.y>.01) {
        float away = (cut.x+(cut.y-.5)*.45-shine.x)/.17;
        made.rgb += (made.a-made.rgb)*.42*shine.y*exp(-away*away);
    }
    colour = made;
}
