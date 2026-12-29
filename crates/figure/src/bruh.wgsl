// Bruh, from one source: wgpu turns it into Metal on the Mac and into HLSL for Direct3D 12 on Windows.
// It is Resources/Bruh.metal line by line, with the same 46 vectors. What WGSL asks to write another way is marked.

struct Raster { @builtin(position) pos:vec4f, @location(0) uv:vec2f }

@group(0) @binding(0) var<uniform> u:array<vec4f,46>;
@group(0) @binding(1) var lyric:texture_2d<f32>;
@group(0) @binding(2) var signs:texture_2d<f32>;
@group(0) @binding(3) var linear:sampler;

@vertex fn vertex_main(@builtin(vertex_index) index:u32) -> Raster {
    let uv = vec2f(f32((index<<1u)&2u),f32(index&2u));
    return Raster(vec4f(uv*vec2f(2,-2)+vec2f(-1,1),0,1),uv);
}

// The one of Metal also takes its edges the other way round, which WGSL does not promise.
fn ease(a:f32,b:f32,x:f32) -> f32 { let t = saturate((x-a)/(b-a)); return t*t*(3.-2.*t); }
// Outside the texture there is nothing. Metal has it as an address mode; here the last half texel fades by hand, with the same result.
fn ink_at(sheet:texture_2d<f32>,uv:vec2f) -> f32 {
    let size = vec2f(textureDimensions(sheet)); let at = uv*size;
    let inside = saturate(at+.5)*saturate(size-at+.5);
    return textureSampleLevel(sheet,linear,uv,0.).r*inside.x*inside.y;
}
fn rot(p:vec2f,a:f32) -> vec2f { let c = cos(a); let s = sin(a); return vec2f(c*p.x-s*p.y,s*p.x+c*p.y); }
fn cov(d:f32,aa:f32) -> f32 { return 1.-ease(-aa,aa,d); }
fn sm(x:f32) -> f32 { return ease(0.,1.,x); }
fn dye(f:f32) -> vec3f {
    let x = clamp(f*4.,0.,3.999);
    let i = i32(x);
    return mix(u[i].rgb,u[i+1].rgb,sm(fract(x)));
}
// A 5x7 luminance ramp for the text surface: . : + x # @
const ramp = array<u32,42>(0,0,0,0,0,4,4, 0,4,4,0,4,4,0, 0,4,4,31,4,4,0,
    0,17,10,4,10,17,0, 10,10,31,10,31,10,10, 14,17,29,21,29,1,30);
fn glyph(uv:vec2f,l:f32) -> f32 {
    let g = vec2i(fract(uv)*vec2f(6,8));
    if (g.x>4 || g.y>6) { return 0.; }
    var rows = ramp;
    return f32((rows[min(5,i32(l*6.))*7+g.y]>>u32(g.x))&1u);
}
fn trace_at(x:f32) -> f32 {
    let pos = saturate(x)*62.99;
    let a = i32(pos); let b = a+1;
    return mix(u[14+a/4][a%4],u[14+b/4][b%4],fract(pos));
}
fn hash1(q:vec2f) -> f32 { var p = fract(q*vec2f(123.34,456.21)); p += dot(p,p+45.32); return fract(p.x*p.y); }
fn noise2(p:vec2f) -> f32 {
    let i = floor(p); var f = fract(p); f = f*f*(3.-2.*f);
    return mix(mix(hash1(i),hash1(i+vec2f(1,0)),f.x),mix(hash1(i+vec2f(0,1)),hash1(i+1.),f.x),f.y);
}
fn fbm(q:vec2f) -> f32 {
    var p = q; var v = 0.; var a = .5;
    for (var i = 0; i<4; i++) { v += a*noise2(p); p = rot(p,.6)*2.03+17.; a *= .5; }
    return v;
}
// Black and white: liquid silver with film grain. The folds run and swirl, but stay
// in middle greys so the white eyes always read and nothing looks like a skull.
// keep is zero around the eyes. beat, band and push come from the music.
fn silver(shade:f32,q:vec2f,p:vec2f,t:f32,keep:f32,beat:f32,band:f32,push:f32) -> f32 {
    let warp = vec2f(fbm(q*1.2+vec2f(t*.21,-t*.14)),fbm(q*1.2+vec2f(5.2-t*.16,1.3+t*.19)));
    let flow = fbm(q*1.05+2.2*warp+vec2f(0,t*.10));
    let fold = .5+.5*sin(6.283185*flow*2.1+t*.45);
    var ink = ease(.10,.90,fold);
    // Where the colour version travels through hues, light and dark travel here.
    ink = mix(ink,ease(.12,.88,band),beat*.80);
    // Horizontal smear, as if the picture had been dragged sideways.
    let drag = ease(.50,.68,fbm(q*.9+vec2f(9.-t*.09,t*.07)));
    let smear = .65*noise2(vec2f(p.x*.045+t*.6,p.y*1.15))+.35*noise2(vec2f(p.x*.10-t*.35,p.y*2.3));
    ink = mix(ink,smear,.50*drag);
    var g = mix(.29-.05*beat,.70+.24*beat,ink)*mix(.72,1.18,shade);
    // A slow patch in soft negative. The bass makes it swell.
    let blot = ease(.56-.15*push,.64-.15*push,fbm(q*1.1+vec2f(21.+t*.07,-t*.10)+warp*.8));
    g = mix(g,max(.24,1.-g),blot*keep*.75);
    let speck = hash1(floor(p*1.6)+vec2f(floor(t*12.)*7.1,floor(t*12.)*3.7));
    let edge = 1.-abs(ink-.5)*2.;
    return g+(speck-.5)*(.12+.16*edge);
}
// Torn rows that flip to negative, for the colour version.
fn torn(p:vec2f,t:f32) -> f32 {
    let tick = floor(t*11.); let row = floor((p.y+84.)/5.5);
    return step(.60,hash1(vec2f(row,tick)))*step(.42,noise2(vec2f(p.x*.035+tick*3.1,row*.7)));
}
// Matrix. The figure is a grid of 32 x 28 cells. Each one leaves at its own moment:
// from the bottom up, some columns a little before others, like rain that is taken back.
const cell_size = vec2f(5,6);
fn leaves(cell:vec2f) -> f32 { return .20*hash1(vec2f(cell.x*1.7+3.,9.1))+.66*(1.-cell.y/28.)+.14*hash1(cell+.37); }
fn symbol(uv:vec2f,pick:f32) -> f32 {
    let i = floor(fract(pick)*31.99);
    return ink_at(signs,(vec2f(i%8.,floor(i/8.))+saturate(uv))/vec2f(8,4));
}
// One hand over the edge of a window. q is measured from the middle of the hand, on the edge, with y going down and x away from him.
// x is the distance to it and y how much of it faces the front: one soft mitt whose four fingers only part near the tips.
fn grasp(q:vec2f) -> vec2f {
    let back = abs(q-vec2f(0,-.6))-vec2f(5.6,0.);
    var d = length(max(back,vec2f(0)))+min(max(back.x,back.y),0.)-6.2;
    var front = saturate(-d/6.2);
    var reach = array<f32,4>(5.0,7.6,7.2,4.4);
    for (var i = 0; i<4; i++) {
        let way = f32(i)-1.5;
        var f = q-vec2f(way*5.7+way*.045*max(q.y,0.),abs(way)*.35);
        f.y -= clamp(f.y,-3.,reach[i]);
        let one = length(f)-3.35; let k = mix(4.2,1.7,saturate(q.y/8.));
        let h = saturate(.5+.5*(d-one)/k);
        d = mix(d,one,h)-k*h*(1.-h);
        front = mix(front,max(front,saturate(-one/3.35)),ease(0.,7.,q.y));
    }
    return vec2f(d,front);
}
// The same for who has the ears of an animal: a short round paw with three toes. z is how deep the crease between two toes is.
fn paw(q:vec2f) -> vec3f {
    let back = abs(q-vec2f(0,-.8))-vec2f(2.6,0.);
    var d = length(max(back,vec2f(0)))+min(max(back.x,back.y),0.)-9.2;
    var front = saturate(-d/9.2);
    for (var i = 0; i<3; i++) {
        let way = f32(i)-1.;
        let one = length((q-vec2f(way*7.3,5.6-abs(way)*2.1))*vec2f(1.,.94))-4.9;
        let h = saturate(.5+.5*(d-one)/2.6);
        d = mix(d,one,h)-2.6*h*(1.-h);
        front = mix(front,max(front,saturate(-one/4.9)),ease(1.,6.,q.y));
    }
    let slit = vec2f(abs(q.x)-3.7-.05*q.y,q.y-clamp(q.y,5.,12.));
    return vec3f(d,front,(1.-ease(.1,1.5,length(slit)))*step(d,0.));
}
// What comes over the edge: paws for the cat, the bear and the rabbit, hands for the others.
fn holds(q:vec2f,crest:i32) -> vec3f { if (crest==1 || crest==4 || crest==5) { return paw(q); } return vec3f(grasp(q),0.); }

// The rain on its way. It has its own inputs, in its own group.
struct Drop { @builtin(position) pos:vec4f, @location(0) uv:vec2f, @location(1) colour:vec4f, @location(2) pick:f32 }
struct Trip { panel:vec4f, body:vec4f, goal:vec4f, scale:vec4f, colours:array<vec4f,896> }
// panel: size of the panel and time; body: the figure; goal: destination and colourless; scale: pixels per point.
@group(1) @binding(0) var<uniform> trip:Trip;

@vertex fn rain_vertex(@builtin(vertex_index) v:u32,@builtin(instance_index) i:u32) -> Drop {
    let cells = 32u*28u; let id = i%cells; let ghost = i/cells;
    let cell = vec2f(f32(id%32u),f32(id/32u));
    let T = trip.panel.z; let start = leaves(cell)*.40; let seed = hash1(cell*1.31+4.);
    let s = saturate((T-start-f32(ghost)*.020)/.52); let e = s*s*s*(s*(s*6.-15.)+10.);
    let unit = trip.body.zw/vec2f(160,168);
    let origin = trip.body.xy+(cell+.5)*cell_size*unit; let to = trip.goal.xy+(vec2f(hash1(cell+8.),seed)-.5)*vec2f(6,26)*trip.goal.z;
    // First along its own column, then together towards the destination.
    let way = to-origin; let middle = origin+vec2f(way.x*.10,way.y*.30)+vec2f(0,(seed-.35)*34.)+vec2f(-way.y,way.x)*(seed-.5)*.12;
    let at = mix(mix(origin,middle,e),mix(middle,to,e),e);
    let corner = vec2f(f32(v&1u),f32(v>>1u));
    let size = mix(1.05,.55,e)*(1.-.09*f32(ghost));
    let own = trip.colours[id];
    let shown = step(.4,own.a)*step(.0001,s)*(1.-ease(.90,1.,s))*ease(0.,.07,s)*select(pow(.56,f32(ghost))*ease(0.,.15,s),1.,ghost==0u);
    let green = mix(vec3f(.13,.92,.40),vec3f(.80),trip.goal.w);
    var c = mix(own.rgb,green,ease(.0,.30,s));
    if (ghost==0u) { c = mix(c,vec3f(.90,1.,.94),.55*ease(.15,.5,s)); }
    var out:Drop;
    let spot = at+(corner-.5)*cell_size.y*unit.y*size;
    out.pos = vec4f(spot/trip.panel.xy*vec2f(2,-2)+vec2f(-1,1),0,1);
    if (shown<=.001) { out.pos = vec4f(2,2,0,1); }
    out.uv = corner; out.colour = vec4f(c,1)*shown;
    out.pick = hash1(cell+floor(T*9.+seed*5.)*.73+f32(ghost)*2.1);
    return out;
}
@fragment fn rain_fragment(in:Drop) -> @location(0) vec4f { return in.colour*symbol(in.uv,in.pick); }

@fragment fn fragment_main(in:Raster) -> @location(0) vec4f {
    // Derivatives come before any return: WGSL wants every pixel to reach them.
    let canvas = in.uv*vec2f(160,168)-vec2f(80,84);
    let aa = max(0.34,fwidth(canvas.x)*0.72);
    let soft = max(.5,fwidth(canvas.y)*.5);
    // The silhouette: width, height, jaw and squareness of the head; neck, shoulders, their height and opening.
    let skull = u[39]; let bust = u[40];
    let breathing = u[41].x; let veil = u[41].y; let finished = u[41].z;
    let cell = floor(in.uv*vec2f(160,168)/cell_size);
    let due = veil*1.02-leaves(cell);
    // It fades while the character that leaves takes its place, so nothing goes out at once.
    var left = 1.;
    if (veil>.001) { left = 1.-ease(0.,.09,due); }
    if (left<=0. || veil>=1.) { return vec4f(0); }
    // Coordinates are in points on a 160 × 168 canvas.
    // Ducking behind an edge he goes down whole, and the edge with his hands stays where it is.
    var p = canvas-vec2f(0.,u[44].y);
    let t = u[7].x; let m = u[7].y; let thinking = u[10].z; let amp = u[7].w;
    var look = u[8].xy;
    var tilt = u[8].z; let blink = u[8].w;
    let ball = saturate(m); let accent = u[7].z;
    let nod = u[12].x+finished*.46; var lean = u[12].y; let kick = u[12].z; let high = u[12].w;
    let burst = u[13].x; let age = u[13].y; let pulse = u[13].z; let attack = u[13].w;
    let style = i32(u[30].x); let styled = f32(style);
    let hue = u[30].y; var shoulder_roll = u[30].z; let peak = u[30].w;
    let beat_sin = u[31].x; let beat_cos = u[31].y; let low = u[31].z;
    let lift = burst*sin(age*12.);
    let sub = u[33].x; let crack = u[33].y; let air = u[33].z; let width = u[33].w;
    let morph = u[34].x; let flick = u[34].y; let crest_power = u[34].z; let step_phase = u[34].w;
    let impact = u[35].x; let build = u[35].z;
    let pan = u[37].x; let hat = u[37].y;
    // Holding on to an edge: where it is, how far the hands have closed, and the side he leans to.
    let hold = u[45];
    tilt += .085*hold.z*hold.w;
    lean += .46*pan;
    tilt += .15*pan;
    shoulder_roll += .48*pan;
    look.x += pan*.36;
    // Looking down from behind an edge he rises a little and bows less, or the edge would hide his eyes.
    let peer = max(0.,look.y)*hold.w;
    look.y -= .3*peer;
    let shape = style%5;
    // A short scan-line slip limited to strong drops. Nothing at idle.
    let torso_x = p.x;
    var glitch = 0.;
    if (impact>.23 && (shape==2 || style==0 || style==18)) {
        let tick = floor(age*14.);
        let row = floor((p.y+84.)/4.);
        let noise = fract(sin(row*17.7+tick*91.1)*1257.41);
        glitch = impact*ease(.78,.98,noise)*(1.-ease(.25,.62,age))*(1.-ease(5.,30.,p.y));
        p.x += glitch*sign(fract(row*.417)-.5)*7.5;
    }
    // The glitch arrives from the app: drops, peaks and changes of mood.
    let mono = u[38].y; let slip = step(.18,u[38].z);
    if (slip>0.) {
        let row = floor((p.y+84.)/5.5); let tick = floor(t*11.);
        p.x += step(.66,hash1(vec2f(row,tick+3.)))*(hash1(vec2f(row+9.,tick))-.5)*15.;
    }
    var dance = vec2f(0);
    let sway = amp*.52+burst*.48;
    switch (style%6) {
        case 0: { dance = vec2f(lean*2.,4.*beat_cos); }
        case 1: { dance = vec2f(6.*beat_sin,-5.*abs(beat_sin)); tilt += sway*.12*beat_sin; }
        case 2: { dance = vec2f(7.*beat_cos,4.*beat_sin); tilt -= sway*.17*beat_cos; }
        case 3: { dance = vec2f(5.*shoulder_roll,-4.*abs(beat_cos)); }
        case 4: { dance = vec2f(-4.*beat_sin,5.*beat_sin*beat_cos); tilt += sway*.25*shoulder_roll; }
        default: { dance = vec2f(6.*beat_sin*beat_cos,-4.*kick); tilt -= sway*.13*beat_sin; }
    }
    let shake = burst*peak*.85;
    dance += vec2f(sin(t*54.),cos(t*39.))*shake;
    tilt += .042*shake*sin(t*32.);
    // What he wears on his head, and how much smaller and lower the ball is for all of it to fit where a head goes.
    let crest = i32(u[38].w+.5);
    let fit = crest_fit(crest);
    var center = vec2f(look.x*5.,-5.+5.*m+u[10].w*ball+breathing*2.+look.y*4.-amp*6.-accent*5.+u[11].w);
    center.y += fit.y*ball-13.*peer;
    center += vec2f(lean*12.,nod*12.-amp*6.-high*2.-lift*4.);
    center += dance*sway;
    center += vec2f(6.*flick+2.*width*beat_sin,-2.7*air+sub*3.);
    center.y = clamp(center.y,-30.+morph*10.,79.-44.*u[11].y-morph*5.);
    let local = rot(p-center,-tilt);
    let angle = atan2(local.y,local.x);
    // The material breathes in place. Four soft lobes compress and release
    // while reasoning. They are part of the silhouette, never separate objects.
    let breath = breathing*.009;
    var contour = (u[11].z+.049)*cos(angle*3.+1.2*sin(t*1.3))
                  +.046*sin(2.*angle+t*1.45)+.025*cos(5.*angle-t*1.7);
    // Flatten the underside smoothly near the physical edge.
    contour *= 1.-.85*ease(.48,.98,sin(angle+tilt));
    // At work he settles into his own shape: what moves is the colour.
    let work = u[41].w;
    contour *= 1.-.88*work;
    let ripple = thinking*.046*cos(4.*angle)*sin(t*4.4);
    var waves = 1.+mix(.48,1.,ball)*(breath+contour+ripple)+kick*.022*cos(4.*angle);
    if (morph>.002 || air>.02) {
        let crown = ease(-.14,.9,-sin(angle));
        let teeth = .5+.5*cos(angle*(14.+f32(style%4)*2.)+1.1*beat_sin);
        let spike = pow(teeth,5.);
        let tip = select(select(.105,0.,shape==1),.33,shape==0 || shape==3);
        waves += crown*tip*spike*(morph+.39*air);
        if (shape==1) { waves += morph*(.113*cos(4.*angle+.42*beat_sin)+.046*cos(8.*angle)); }
        if (shape==2) { waves += morph*.108*sin(5.*angle+age*5.); }
        if (shape==3) { waves += morph*.085*cos(3.*angle-1.57); }
        if (shape==4) { waves += morph*.13*cos(6.*angle+t*2.5); }
        waves += .033*sub*sin(angle*9.+step_phase*6.28);
    }
    var scale = mix(vec2f(33,42)*mix(vec2f(1),u[11].xy,.65),44.*u[11].xy,ball)*waves;
    scale *= vec2f(1.-.055*accent,1.+.075*accent);
    scale *= 1.+skull.xy*(1.-.4*ball);
    scale *= mix(1.,fit.x,ball);
    scale.x *= 1.-(1.-ball)*.16*clamp(local.y/42.,-1.,1.)+skull.z*(1.-.45*ball)*clamp(local.y/42.,-1.,1.);
    scale *= vec2f(1.+.046*nod+.046*sub,1.-.067*nod-.034*sub);
    scale *= min(1.,(center.y+82.)/max(.1,scale.y));
    var v = local/scale;
    var r = length(v);
    let oval = v;
    if (skull.w>.01) {
        // Rounder or squarer, with the light still turning smoothly over it.
        let k = 2.+skull.w; let q = pow(pow(abs(v.x),k)+pow(abs(v.y),k),1./k);
        v *= q/max(r,.001); r = q;
    }
    var edge_d = r-1.;
    // On an ear there is no ball for the dots to turn with.
    var past = 0.;
    if (crest>0) { past = ease(.94,1.02,r); }
    if (crest>0) {
        edge_d = blend(edge_d,crest_of(oval,crest),.12);
        // Out on an ear the light goes on as at the edge of the ball, without the flat rim.
        if (r>.93) { v *= .93/r; r = .93; }
        r = max(r,saturate(1.+edge_d*1.4));
    }
    let head = max(edge_d*scale.x,p.y-82.);
    let bow = look.y*.36+nod*.39; let turn = look.x*.47+lean*.28+thinking*.16*sin(t*2.3);
    let n = turned(vec3f(v,sqrt(max(0.,1.-r*r))),bow,turn);
    var lon = atan2(n.x,n.z); var lat = asin(clamp(n.y,-1.,1.));
    let drift = sin(.79*t)*.09;
    // A live conversation: how present it is, how loud, who speaks (0 the user, 1 him) and the way of the fronts.
    let talk = u[42];
    var flow = .49+.46*n.y+.15*sin(2.4*n.x+drift*4.)+.08*cos(4.*n.y-t*.55);
    // The voice pushes the colours: the user's comes down into him, and his goes up and out.
    flow += talk.x*talk.y*(.34*sin(2.6*n.y-talk.w*6.+1.5*n.x)+mix(.16,-.16,talk.z));
    flow += .11*amp*sin(t*3.1+n.x*2.4)+.1*kick;
    // At work the colours drift like a slow fluid, inside a shape that does not change.
    if (work>.001) {
        let q = n.xy+.16*vec2f(sin(1.9*n.y+t*.50),cos(1.7*n.x-t*.43));
        flow += work*.11*(sin(2.3*q.x+1.4*q.y+t*.62)+.5*cos(3.1*q.y-1.2*q.x-t*.47));
    }
    var col = dye(flow);
    let cool = n.xy-vec2f(-.68+drift,-.30);
    let warm = n.xy-vec2f(.56,.5+drift);
    col = mix(col,u[5].rgb,.70*exp(-2.6*dot(cool,cool)));
    col = mix(col,u[6].rgb,.51*exp(-3.1*dot(warm,warm)));
    let rim = pow(saturate(r),6.);
    col = mix(col,u[0].rgb,.38*rim);
    col += .13*pow(max(0.,dot(n,normalize(vec3f(-.45,-.55,.8)))),7.);
    // Dots wrap in longitude and latitude so they turn with the face.
    let grid = vec2f(lon,lat)*17.;
    let dots = (1.-ease(.09,.27,length(fract(grid+.5)-.5)))*(1.-past);
    col = mix(col,vec3f(1),dots*u[10].x*(.045+.28*sm(.45+n.x*.6+n.y*.7))*(1.-sm((r-.9)*10.)));
    col += high*.35*dots*sm(r);
    col = mix(col,u[6].rgb,.45*kick*rim);
    var ring = 0.;
    if (talk.x>.001) {
        // Fronts of light that travel between the edge and the middle, as wide as the voice is loud.
        ring = .5+.5*cos(9.*r+talk.w*9.+.5*sin(3.*angle+t));
        let outer = ease(.30,.75,r);
        let mine = mix(u[2].rgb,vec3f(.36,.93,1.),.55); let his = mix(u[2].rgb,vec3f(1.,.50,.80),.55);
        let tone = mix(mine,his,saturate(talk.z+.22*sin(2.*n.x-1.6*n.y+talk.w*2.)));
        col = mix(col,tone,talk.x*(.20+.55*talk.y)*(.35+.65*pow(ring,2.)));
        col += talk.x*talk.y*(.34*pow(ring,5.)*outer+.22*rim)*mix(vec3f(.75,1.,1.),vec3f(1.,.86,.95),talk.z);
        // A calmer, deeper mask keeps the bars of the eyes crisp.
        let mask = exp(-pow(length((n.xy-vec2f(0,.03))*vec2f(1.15,1.75))/.82,4.));
        col = mix(col,col*col*.62,talk.x*.85*mask);
    }
    let rest = col;
    // A travelling crest wraps around the surface, modulated by the PCM trace.
    var wave = 0.;
    if (amp>.002 || burst>.001 || pulse>.001) {
        wave = trace_at(n.x*.5+.5);
        let band = lat+.18*sin(lon*3.+age*8.)-.21*wave;
        var sweep = abs(band+1.35-age*3.6);
        if (style%4==1) { sweep = abs(r-age*1.65+.06*wave); }
        if (style%4==2) { sweep = abs(abs(lon)-age*1.9+.13*wave); }
        if (style%4==3) { sweep = abs(.7*lon+.6*lat+1.15-age*3.2+.15*wave); }
        let crest = 1.-ease(.015,.22,sweep);
        let trail = 1.-ease(.03,.55,sweep);
        let phase_color = .5+.45*sin(t*1.35+lon+attack*.5);
        let tone = mix(u[5].rgb,u[6].rgb,phase_color);
        col = mix(col,tone,saturate(.15*pulse+.18*high+.22*burst));
        col = mix(col,mix(col.gbr,col.brg,phase_color),saturate(.30*burst+.22*trail*burst));
        col += burst*(.38*crest+.16*trail)*vec3f(.86,1.,1.);
        col += .14*attack*dots;
    }
    // Continuous hue travel follows the music. Do not flash the entire surface.
    let chroma = saturate(.77*amp+.18*burst+.12*pulse);
    let tint = hue+styled*.088+.24*n.y+.13*n.x+.063*wave+.08*low+.07*high;
    let phase = vec3f(0.,.66667,.33333);
    let spectral = .56+.42*cos(6.283185*(tint+phase));
    col = mix(col,spectral+.18*rim+.09*dots*u[10].x,chroma);
    // Bass fronts travel across the curved surface. The fine trace follows
    // the current samples while the broad envelope travels with the beat.
    if (u[35].w>.5) {
        let zone = lat+.25*sin(lon*3.+step_phase*5.)-.11*wave;
        let depth = select(select(abs(lon)*.72,(zone+1.36)*.4,style%3==1),r,style%3==0);
        let dist = depth-step_phase*1.42+.054*wave;
        let front = exp(-abs(dist)*26.)+.48*exp(-abs(dist+.18)*35.);
        let filaments = 1.-ease(.012,.065,abs(lat-.26*wave-.11*sin(7.*lon+t*2.)));
        let neon = .57+.43*cos(6.283185*(tint+.39+.08*width+phase));
        col = mix(col,neon,clamp(front*crest_power*.72+sub*filaments*.42,0.,.8));
        col += vec3f(.52,.6,.69)*front*crest_power+.33*filaments*sub;
        let streak = lat+.52*lon*sign(pan+.001)-.32+hat*.55;
        col += hat*exp(-abs(streak)*22.)*vec3f(.38,.52,.71);
        if (style>=20) {
            let rings = cos(17.*r-step_phase*7.+.68*sin(6.*lon+age*3.));
            col += neon*max(0.,rings)*(.16*sub+.12*crest_power);
        }
        col += glitch*vec3f(.31,-.18,.24);
        col += dots*(.23*air+.09*build)*sm(r);
        col += rim*crack*vec3f(.19,.09,.24);
    }
    let grey = vec3f(.30,.59,.11);
    let push = saturate(kick*.8+.6*sub+burst)*saturate(amp*3.);
    if (mono>.01) {
        let keep = ease(.45,.85,length((n.xy-vec2f(0,.05))*vec2f(.8,1.)));
        let shade = saturate(.45+.60*dot(n,normalize(vec3f(-.45,-.6,.66))));
        var g = silver(shade,n.xy*vec2f(1.35,1.2)+lean*.2,p,t,keep,saturate(chroma*1.25),.5+.5*cos(6.283185*(tint*1.6+.1*wave)),push);
        // Fronts, crests and sparks of the music, as light.
        g += dot(col-rest,grey)*.95*saturate(chroma*4.)-.04*chroma;
        g += .20*pow(max(0.,dot(n,normalize(vec3f(-.42,-.72,.55)))),24.)+.14*rim+dots*u[10].x*.06;
        g += talk.x*talk.y*(.62*(pow(ring,2.)-.35)+.25*rim);
        // A calmer, darker mask around the eyes keeps them crisp.
        g = mix(.17+.50*saturate(g),g,keep);
        col = mix(col,vec3f(saturate(g)),mono);
    }
    var h = cov(head,aa);
    let retract = sm(ball*1.46);
    p.x = torso_x;
    let neck_top = center.y+8.;
    let extent = mix(max(70.,105.-neck_top),9.,retract);
    let s = (p.y-neck_top)/extent;
    var shoulder = s+lean*p.x*.0012+kick*.067;
    let roll = shoulder_roll*select(.0016,-.00175,style%3==1);
    shoulder += roll*p.x+.039*amp*select(beat_sin,abs(beat_cos),style%3==0);
    shoulder += burst*.042*sin(age*11.+p.x*.045);
    shoulder += .0017*p.x*flick+.044*sub+.026*air*sin(.074*p.x+t*6.);
    let span = mix(16.+bust.x,71.+bust.y,sm((shoulder-.22+bust.z)*(2.3+bust.w)))*(1.-.83*retract)*(1.-.17*hold.w);
    let body_dist = max(abs(p.x-center.x*(1.-s)*(1.-s))-span,max(neck_top-p.y,p.y-neck_top-extent));
    var torso = cov(body_dist,aa)*(1.-sm((s-.49)*2.2))*(1.-sm(retract*1.65));
    // Away from the bottom edge there is nothing to hide the cut of the chest.
    torso *= 1.-u[38].x*ease(60.,83.,p.y);
    var body = mix(u[4].rgb,u[3].rgb,sm(s*2.+p.x*.006));
    body = mix(body,mix(u[5].rgb,u[6].rgb,sm(p.x*.009+.5)),sm((s-.37)*2.2));
    let calm = body;
    body = mix(body,.56+.42*cos(6.283185*(hue+styled*.088+.24+s*.25+p.x*.003+phase)),chroma*.86);
    if (talk.x>.001) {
        let front = .5+.5*cos(s*11.+talk.w*9.+p.x*.02);
        body = mix(body,mix(vec3f(.36,.90,1.),vec3f(1.,.52,.80),talk.z),talk.x*talk.y*.62*front);
    }
    body += vec3f(.09,.17,.18)*crest_power*exp(-abs(s-.18-step_phase*.84)*23.);
    if (mono>.01) {
        let band = .5+.5*cos(6.283185*(hue+styled*.088+s*.9+p.x*.006)*1.6);
        var g = silver(.74-.30*abs(p.x)/70.-.10*s,vec2f(p.x,p.y-neck_top)/50.+3.,p,t,.6,saturate(chroma*1.1),band,push);
        g *= 1.-.24*exp(-max(0.,s)*9.);
        g += talk.x*talk.y*.5*(cos(s*11.+talk.w*9.+p.x*.02)*.5);
        g += dot(body-calm,grey)*.4*chroma+.32*crest_power*exp(-abs(s-.18-step_phase*.84)*23.);
        // Lyrics need a calm, dark chest behind them.
        body = mix(body,vec3f(saturate(g)*mix(1.,.40,sm(u[32].x))),mono);
    }
    if (slip>0.) {
        let tear = torn(p,t);
        col = mix(col,1.-saturate(col),tear);
        body = mix(body,1.-saturate(body),tear);
    }
    if (u[10].y>.5) {
        let mark = glyph((p+84.)/vec2f(4.5,6.),saturate(.92-.6*r+.15*sin(8.*n.y+t)));
        h *= mark; torso *= glyph((p+84.)/vec2f(4.5,6.),.6);
    }
    if (skull.w>.01) {
        // The eyes keep their shape on a square head.
        let o = turned(vec3f(oval,sqrt(max(0.,1.-dot(oval,oval)))),bow,turn);
        lon = atan2(o.x,o.z); lat = asin(clamp(o.y,-1.,1.));
    }
    var e = vec2f(abs(lon)-.36,lat-.018+.125*thinking);
    let side = sign(lon);
    var radius = u[9].xy*vec2f(1.,blink*(1.+.25*accent))*max(.45,1.+side*u[9].w);
    radius.x *= 1.+.25*burst;
    radius.y *= 1.+.18*high+.12*attack;
    e.y += side*flick*.06+air*sin(8.*lon)*.037;
    radius.x *= 1.+.10*sub;
    radius.y *= 1.-.23*crack+.26*hat*(1.+side*pan);
    var eye = (length(e/radius)-1.)*min(radius.x,radius.y);
    if (crest>0) {
        // The capsules of the icon, both leaning the same way.
        let le = rot(vec2f(e.x*side,e.y),.157); let hw = radius.x*.74; let hh = radius.y*1.14;
        eye = length(vec2f(le.x,max(abs(le.y)-max(hh-hw,0.),0.)))-min(hw,hh);
    }
    let lid = u[9].z;
    if (abs(lid)>.01) { eye = max(eye,sign(lid)*e.y+e.x*.32+(.55-abs(lid))*.22); }
    // The strongest beats bend the eyes into smiling crescents.
    let arc = e.x/max(.01,radius.x);
    var smile = abs(e.y+.105-.11*arc*arc)-.036;
    smile = max(smile,abs(e.x)-radius.x);
    // In black and white the cheerful moods smile with the eyes.
    let grin = max(ease(.60,1.1,nod)*saturate(amp),max(mono,select(0.,1.,crest>0))*ease(.40,.48,lid));
    eye = mix(eye,smile,max(grin,ease(.15,.8,finished)));
    if (burst>.001) {
        eye = mix(eye,gesture(e,radius,side,style,age,wave,high),ease(.10,.45,burst));
    }
    if (talk.x>.001) {
        // Each eye becomes five bars of the voice. The newest is next to the nose and they travel outwards.
        let pitch = .078;
        let bar = i32(clamp(round(e.x/pitch),-2.,2.))+2;
        var value = u[44].x;
        if (bar<4) { value = u[43][bar]; }
        // Quiet, they are dots that breathe, so he still looks awake.
        let tall = .012+.012*sin(t*2.6-f32(bar)*.9)+.30*pow(value,1.25)*select(1.,.78,bar==0 || bar==4);
        let voice = length(vec2f(e.x-f32(bar-2)*pitch,max(abs(e.y)-tall,0.)))-.0265;
        eye = mix(eye,voice,ease(.15,.85,talk.x));
    }
    let bright = cov(eye,mix(.019,.011,talk.x))*cov(head,aa);
    // Over a light skin the eyes are of a deep ink of its own colour, and they do not glow.
    let night = (1.-saturate(u[2].w))*(1.-mono)*(1.-talk.x);
    // Eyes that smile are thin: with the whole glow the light would close them into rings.
    let shy = select(1.,1.-.8*saturate(grin),crest>0);
    col += shy*(1.-night)*mix(.32,.16,mono)*exp(-max(0.,eye)*mix(17.,30.,mono));
    let alpha = max(h,bright);
    var out = vec4f(mix(body*torso,col,alpha),alpha+torso*(1.-alpha));
    out = vec4f(mix(out.rgb,mix(vec3f(1),u[4].rgb*u[4].rgb*.16,night),bright),out.a);
    if (u[32].x>0. && m<.35) {
        // Stable layout throughout a phrase. Only the active word lifts into
        // focus; already sung words hold their position on the chest.
        let entry = sm(u[36].y); let leaving = 1.-sm(u[36].z);
        let first = u[32].y; let last = u[32].z; let progress = sm(u[32].w);
        let fade = sm(u[32].x)*sm((.35-m)*6.);
        var spot = p-vec2f(lean*1.7,62.+nod*.6+3.8*(1.-entry)-2.4*leaving);
        spot.y += p.x*shoulder_roll*.006;
        var uv = spot/vec2f(126.,23.625)+.5;
        let sung = ease(first-.009,first,uv.x)*(1.-ease(last,last+.009,uv.x));
        let edge = mix(first-.008,last+.013,progress);
        let reveal = 1.-ease(edge-.015,edge+.004,uv.x);
        let spring = sin(3.14159*progress);
        uv.y += sung*(.031*spring-.12*(1.-progress));
        let ink = ink_at(lyric,uv);
        // Only the glyphs change colour. Leave the gradient between letters intact.
        let dark = u[36].x>.5;
        var base_ink = select(vec3f(1.),vec3f(.13,.08,.27),dark);
        var accent_ink = select(vec3f(.64,1.,.96),vec3f(.16,.16,.54),dark);
        base_ink = mix(base_ink,vec3f(.74),mono); accent_ink = mix(accent_ink,vec3f(1.),mono);
        let shade = mix(base_ink,accent_ink,sung*u[36].w);
        out = mix(out,vec4f(shade,1.),ink*fade*reveal);
    }
    if (hold.w>.001) {
        // He is behind the edge, and his hands come over it.
        let at = canvas;
        out *= 1.-ease(-soft,soft,at.y-hold.x);
        let near = select(1.,-1.,at.x<0.); let open = saturate(hold.y*1.25-select(.25,0.,near*hold.z>0.));
        if (open>.01) {
            let size = open*(1.+.32*sin(3.14159*open));
            let q = vec2f(at.x*near-38.,at.y-hold.x)/size;
            let hand = holds(q,crest);
            // What they press on gets a shadow, close and soft.
            let under = step(hold.x,at.y)*(.20*(1.-ease(-2.,7.,holds(q-vec2f(0,3.2),crest).x))+.16*(1.-ease(-1.,2.2,holds(q-vec2f(0,1.),crest).x)));
            out = mix(out,vec4f(0,0,0,1),under*(1.-out.a));
            // The same skin as his face, where the light also comes from above.
            var skin = mix(dye(.50+.03*near+q.y*.012),u[5].rgb,.14-.08*near);
            skin = mix(skin,.56+.42*cos(6.283185*(hue+styled*.088+.31+at.x*.003+phase)),chroma*.86);
            skin = mix(skin,vec3f(.74),mono);
            let lit = sqrt(hand.y);
            skin = skin*mix(.90,1.05,ease(0.,.75,lit))+.16*pow(lit,2.)*ease(5.,-6.,q.y);
            skin = mix(skin,skin*skin*.72,.62*hand.z);
            out = mix(out,vec4f(saturate(skin),1.),cov(hand.x*size,soft));
        }
    }
    if (veil>.001) {
        // Just before leaving, the cell is already a character.
        let ink = ease(-.26,-.04,due);
        let mark = symbol(fract(in.uv*vec2f(160,168)/cell_size),hash1(cell+floor(t*7.+hash1(cell+4.)*5.)*.73));
        let green = mix(vec3f(.13,.92,.40),vec3f(.85),mono)*out.a;
        out = mix(out,vec4f(mix(out.rgb,green,.55),out.a)*mark*1.25,ink);
    }
    return saturate(out)*left;
}

// WGSL does not assign to two components at once, so the two turns of the head live here.
fn turned(n:vec3f,bow:f32,turn:f32) -> vec3f {
    let a = rot(n.yz,bow); let b = rot(vec2f(n.x,a.y),turn);
    return vec3f(b.x,a.x,b.y);
}
// The eyes of each dance, at the drop.
fn gesture(e:vec2f,radius:vec2f,side:f32,style:i32,age:f32,wave:f32,high:f32) -> f32 {
    let x = e.x/max(.01,radius.x);
    let undulation = .066*sin(4.4*x*side+age*15.)+.051*wave;
    let ribbon = max(abs(e.y-undulation)-.046-.025*high,abs(e.x)-radius.x*1.1);
    let q = vec2f(x,e.y/max(.1,u[9].y));
    let d = length(q);
    let a = atan2(q.y,q.x);
    let beat = sin(age*10.);
    switch (style) {
        case 1: { return abs(d-.8-.14*beat)*.15-.032; }
        case 2: { return (abs(q.x)+abs(q.y)-1.)*.13; }
        case 3: { return max(abs(e.y+.108-.16*x*x)-.04,abs(x)*.18-.17); }
        case 4: { return (d-.74-.30*cos(a*4.+age*7.))*.16; }
        case 5: { return max(abs(e.y)-.083-.061*cos(14.*x+age*11.)-.028*wave,abs(x)*.15-.15); }
        case 6: { return abs(d-.7+.14*sin(a*6.+age*8.))*.14-.034; }
        case 7: { return max(abs(abs(e.y)+.68*e.x-.075)-.037,abs(x)*.14-.13); }
        case 8: { if (side>0.) { return ribbon; } return (d-.87-.13*beat)*.14; }
        case 9: { return min(max(abs(e.y)-.038,abs(x)*.16-.19),max(abs(e.x)-.037,abs(e.y)-.16)); }
        case 10: { return (d-.78-.22*cos(5.*a+age*6.))*.14; }
        case 11: { return max(abs(e.y+.067*sin(6.*x+age*8.))-.038,abs(x)*.17-.18); }
        case 12: { return (length(q*vec2f(.94,1.12))-.79-.18*cos(3.*a-age*8.))*.17; }
        case 13: { return max(abs(e.y-.068*sign(sin(6.*x+age*9.)))-.04,abs(x)*.17-.17); }
        case 14: { return (min(length(q-vec2f(.49,0)),length(q+vec2f(.49,0)))-.42)*.16; }
        case 15: { return max(max(abs(e.y)-.11-.052*cos(x*6.+age*9.),abs(x)*.16-.15),.022-abs(e.x)); }
        case 16: { return abs((max(abs(q.x),abs(q.y))-.79)*.17)-.027; }
        case 17: { return min(max(abs(e.y-.072*cos(3.14*x+age*9.))-.03,abs(x)*.16-.18),(d-.28)*.12); }
        case 18: { return max((abs(q.y+.46*sin(3.*q.x))-max(.05,.78-abs(q.x)))*.17,abs(e.x)-.17); }
        case 19: { return max((d-.81-.16*sin(9.*a+age*5.))*.15,(.43-d)*.15); }
        case 20: { return abs(d-.67-.24*cos(3.*a-side*age*8.))*.17-.035; }
        case 21: { return max(abs(abs(q.y)-.53+.44*q.x*side)*.14-.029,abs(x)*.15-.14); }
        case 22: { return (length(vec2f(q.x,q.y-.28*abs(x)))-.78-.18*cos(2.*a))*.16; }
        case 23: { return max(abs(abs(x)-.5)*.14-.033,abs(q.y)*.13-.065-.046*cos(x*4.+age*12.)); }
        default: { return ribbon; }
    }
}

// What he wears on his head: 1 the ears of Bruh; the rest are of the agents. Measured in heads, from the middle of the ball.
fn blend(a:f32,b:f32,k:f32) -> f32 { let h = saturate(.5+.5*(a-b)/k); return mix(a,b,h)-k*h*(1.-h); }
fn limb(p:vec2f,a:vec2f,b:vec2f,ra:f32,rb:f32) -> f32 { let d = b-a; let t = saturate(dot(p-a,d)/dot(d,d)); return length(p-a-t*d)-mix(ra,rb,t); }
fn wedge(p:vec2f,a:vec2f,b:vec2f,c:vec2f,r:f32) -> f32 {
    let e0 = b-a; let e1 = c-b; let e2 = a-c; let v0 = p-a; let v1 = p-b; let v2 = p-c;
    let q0 = v0-e0*saturate(dot(v0,e0)/dot(e0,e0)); let q1 = v1-e1*saturate(dot(v1,e1)/dot(e1,e1)); let q2 = v2-e2*saturate(dot(v2,e2)/dot(e2,e2));
    let s = sign(e0.x*e2.y-e0.y*e2.x);
    let d = min(min(vec2f(dot(q0,q0),s*(v0.x*e0.y-v0.y*e0.x)),vec2f(dot(q1,q1),s*(v1.x*e1.y-v1.y*e1.x))),vec2f(dot(q2,q2),s*(v2.x*e2.y-v2.y*e2.x)));
    return -sqrt(d.x)*sign(d.y)-r;
}
fn crest_fit(kind:i32) -> vec2f {
    switch (kind) {
        case 1: { return vec2f(.90,6.); }
        case 2: { return vec2f(.88,7.); }
        case 3: { return vec2f(.85,0.); }
        case 4: { return vec2f(.84,5.); }
        case 5: { return vec2f(.80,13.); }
        case 6: { return vec2f(.84,10.); }
        default: { return vec2f(1.,0.); }
    }
}
fn crest_of(p:vec2f,kind:i32) -> f32 {
    switch (kind) {
        // Two uneven ears, one of them attentive.
        case 1: { return min(wedge(p,vec2f(-.80,-.22),vec2f(-.70,-1.06),vec2f(-.12,-.72),.11),wedge(p,vec2f(.14,-.74),vec2f(.74,-1.18),vec2f(.80,-.26),.11)); }
        // A lock that curls.
        case 2: { return blend(limb(p,vec2f(.06,-.80),vec2f(.02,-1.10),.30,.17),limb(p,vec2f(.02,-1.10),vec2f(-.22,-1.25),.17,.08),.06); }
        // The round ears of a bear.
        case 4: { return min(length(p-vec2f(-.70,-.80))-.33,length(p-vec2f(.70,-.80))-.33); }
        // Long ears, one of them bent.
        case 5: { return min(limb(p,vec2f(-.36,-.70),vec2f(-.46,-1.50),.22,.19),blend(limb(p,vec2f(.36,-.70),vec2f(.48,-1.30),.22,.18),limb(p,vec2f(.48,-1.30),vec2f(.86,-1.36),.18,.15),.08)); }
        // An antenna with its little ball.
        case 6: { return blend(limb(p,vec2f(.0,-.80),vec2f(.06,-1.24),.13,.07),length(p-vec2f(.08,-1.36))-.18,.07); }
        default: { return 9.; }
    }
}
