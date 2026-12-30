// What a design is like once it is laid out, read inside its own frame: how each element looks, to change it by hand, and what in it
// would keep somebody from using it or anybody would see is wrong.
window.bruhLook=(()=>{
const text=['color','background-color'],plain=['font-family','font-size','font-weight','line-height','letter-spacing','text-align','padding-top','padding-right','padding-bottom','padding-left','margin-top','margin-right','margin-bottom','margin-left','row-gap','border-top-left-radius','opacity','display','border-top-width','border-top-style','width','height','flex-direction','justify-content','align-items'],tinted=['border-top-color','background-image','box-shadow'];
// Whatever way a colour is written, the four numbers it ends up being.
const pen=Object.assign(document.createElement('canvas'),{width:1,height:1}).getContext('2d',{willReadFrequently:true}),known=new Map();
const rgba=c=>{if(!known.has(c)){pen.clearRect(0,0,1,1);pen.fillStyle='#000';pen.fillStyle=c;pen.fillRect(0,0,1,1);const d=pen.getImageData(0,0,1,1).data;known.set(c,[d[0],d[1],d[2],d[3]/255])}return known.get(c)};
const hex=c=>{const[r,g,b,a]=rgba(c);return a===0?'':'#'+[r,g,b,...(a<.995?[Math.round(a*255)]:[])].map(n=>n.toString(16).padStart(2,'0')).join('')};
const style=e=>{const c=getComputedStyle(e);return[...text.map(k=>hex(c.getPropertyValue(k))),...plain.map(k=>c.getPropertyValue(k)),...tinted.map(k=>told(c.getPropertyValue(k)))]};
// The same with every colour told as the others are.
const told=v=>v.length>1500?'?':v.replace(/\b(?:rgba?|hsla?|hwb|oklch|oklab|lch|lab|color|color-mix)\((?:[^()]|\([^()]*\))*\)/g,c=>hex(c)||'transparent');
const over=(a,b)=>[0,1,2].map(i=>a[i]*a[3]+b[i]*(1-a[3])).concat(1);
const light=c=>{const[r,g,b]=c.slice(0,3).map(v=>{v/=255;return v<=.04045?v/12.92:((v+.055)/1.055)**2.4});return .2126*r+.7152*g+.0722*b};
const ratio=(a,b)=>{const x=light(a),y=light(b);return(Math.max(x,y)+.05)/(Math.min(x,y)+.05)};
// What is behind the words. Over a picture or a gradient nobody can tell without looking, so nothing is said.
const behind=e=>{const up=[];for(let a=e;a;a=a.parentElement){const c=getComputedStyle(a);if(c.backgroundImage!=='none'||c.backdropFilter&&c.backdropFilter!=='none')return null;const g=rgba(c.backgroundColor);if(g[3]>0)up.push(g);if(g[3]>.995)break;if(c.position==='absolute'||c.position==='fixed'){if(!up.length)return null}}
 return up.reverse().reduce((under,g)=>over(g,under),[255,255,255,1])};
// The nearest colour of the same hue that can be read there.
const legible=(ink,under,need)=>{const to=light(under)>.18?[0,0,0]:[255,255,255];for(let k=.04;k<=1.001;k+=.04){const c=ink.slice(0,3).map((v,i)=>Math.round(v+(to[i]-v)*k));if(ratio(c,under)>=need+.05)return'#'+c.map(n=>n.toString(16).padStart(2,'0')).join('')}return''};
const shown=e=>{const r=e.getBoundingClientRect(),c=getComputedStyle(e);return r.width>1&&r.height>1&&c.visibility!=='hidden'&&!e.closest('[aria-hidden=true],[hidden],[inert]')};
const named=e=>{const by=(e.getAttribute('aria-labelledby')||'').split(/\s+/).map(i=>i&&document.getElementById(i)).filter(Boolean).map(x=>x.textContent).join(' ');
 return(by||e.getAttribute('aria-label')||e.textContent||[...e.querySelectorAll('img[alt],svg[aria-label],svg title')].map(x=>x.getAttribute('alt')||x.getAttribute('aria-label')||x.textContent).join(' ')||e.getAttribute('title')||'').trim()};
// The boxes the words of an element take, line by line.
const lines=e=>{const all=[];for(const n of e.childNodes)if(n.nodeType===3&&n.data.trim()){const r=document.createRange();r.selectNodeContents(n);all.push(...r.getClientRects())}return all.filter(r=>r.width>2&&r.height>2)};
const clips=c=>/hidden|clip|auto|scroll/.test(c.overflowX+c.overflowY);
const held=e=>{for(let a=e.parentElement;a&&a!==document.body;a=a.parentElement)if(clips(getComputedStyle(a)))return true;return false};
const visible=(e,rows)=>{for(let a=e;a&&a!==document.body;a=a.parentElement)if(clips(getComputedStyle(a))){const q=a.getBoundingClientRect();rows=rows.map(r=>({left:Math.max(r.left,q.left),right:Math.min(r.right,q.right),top:Math.max(r.top,q.top),bottom:Math.min(r.bottom,q.bottom)})).map(r=>({...r,height:r.bottom-r.top})).filter(r=>r.right-r.left>2&&r.height>2)}return rows};
// What anybody would see is wrong at first sight, measured: what is out of the page, cut, one over another, too small or empty.
const built=(all,say)=>{const wide=innerWidth,words=[],sizes=new Set(),tiny=new Set(),out=[];
 for(const e of all){if(e.closest('svg'))continue;const c=getComputedStyle(e),r=e.getBoundingClientRect();
  if(r.right>wide+2&&r.left<wide&&c.position!=='fixed'&&!held(e)&&!out.some(o=>o.contains(e))){out.push(e);if(out.length<4)say(e,'wide',{is:Math.round(r.right-wide)})}
  const rows=lines(e);
  if(rows.length){const px=parseFloat(c.fontSize),said=[...e.childNodes].filter(n=>n.nodeType===3).map(n=>n.data).join('').trim();sizes.add(Math.round(px));
   if(px<10.5&&said.length>2&&!tiny.has(e.className+px)){tiny.add(e.className+px);say(e,'tiny',{is:Math.round(px*10)/10,need:11})}
   // Cut on purpose, it says so with its dots.
   const dots=c.textOverflow==='ellipsis'||(c.webkitLineClamp&&c.webkitLineClamp!=='none'),line=parseFloat(c.lineHeight)||px*1.2;
   if(c.display!=='inline'&&!dots&&(e.scrollWidth>e.clientWidth+2||clips(c)&&!/auto|scroll/.test(c.overflowY)&&e.scrollHeight>e.clientHeight+line*.4))say(e,'cut');
   let dim=1;for(let a=e;a;a=a.parentElement)dim*=+getComputedStyle(a).opacity;
   // Only what is seen of them: the rest of a carousel or of a cut line is over nothing.
   if(dim>.3&&words.length<400){const seen=visible(e,rows);if(seen.length)words.push({e,rows:seen})}}
  const near=e.parentElement&&e.parentElement!==document.body?e.parentElement:null;
  if(near){const p=getComputedStyle(near),q=near.getBoundingClientRect(),R=parseFloat(p.borderTopLeftRadius)||0,x=parseFloat(c.borderTopLeftRadius)||0,gap=Math.min(r.left-q.left,r.top-q.top),pill=Math.min(r.width,r.height)/2-1;
   // A round thing inside of another is another matter: only the corner that shares its corner has to follow it.
   if(R>3&&gap>=0&&gap<R&&r.width>q.width*.6&&x<pill&&x>R+1&&rgba(c.backgroundColor)[3]>.1)say(e,'corner',{is:Math.round(x),need:Math.max(0,Math.round(R-gap))})}
  if(!e.children.length&&!e.textContent.trim()&&r.width>=160&&r.height>=100&&c.position==='static'&&c.backgroundImage==='none'&&rgba(c.backgroundColor)[3]>.1&&!/^(img|video|canvas|iframe|input|textarea|select|hr)$/i.test(e.tagName)&&['::before','::after'].every(k=>/^(none|normal)$/.test(getComputedStyle(e,k).content)))say(e,'empty')}
 let met=0;
 for(let i=0;i<words.length&&met<4;i++)for(let j=i+1;j<words.length;j++){const a=words[i],b=words[j];if(a.e.contains(b.e)||b.e.contains(a.e))continue;
  if(a.rows.some(s=>b.rows.some(t=>{const w=Math.min(s.right,t.right)-Math.max(s.left,t.left),h=Math.min(s.bottom,t.bottom)-Math.max(s.top,t.top);return w>4&&h>Math.min(s.height,t.height)*.45}))){met++;say(b.e,'over');break}}
 if(sizes.size>9)say(null,'sizes',{is:sizes.size,need:7})};
const review=()=>{const out=[],say=(e,kind,more)=>out.push(Object.assign({n:e&&e.dataset.b!==undefined?+e.dataset.b:null,kind},more)),all=[...document.body.querySelectorAll('[data-b]')].slice(0,900).filter(shown);
 if(!(document.documentElement.getAttribute('lang')||'').trim())say(null,'lang');
 built(all,say);
 let level=0;const seen=new Set();
 for(const e of all){const t=e.tagName.toLowerCase(),c=getComputedStyle(e);
  if([...e.childNodes].some(n=>n.nodeType===3&&n.data.trim())&&!e.closest('svg')&&!e.closest(':disabled,[aria-disabled=true]')){let dim=1;for(let a=e;a;a=a.parentElement)dim*=+getComputedStyle(a).opacity;const under=dim>.05&&behind(e);
   if(under){const own=rgba(c.color),ink=over([own[0],own[1],own[2],own[3]*dim],under),px=parseFloat(c.fontSize),need=px>=24||px>=18.66&&+c.fontWeight>=700?3:4.5,r=ratio(ink,under);
    // The same words in the same colours are one thing to fix, not twenty.
    const key=[c.color,under.join(),need,e.className].join('|');if(r<need-.005&&!seen.has(key)){seen.add(key);say(e,'contrast',{is:Math.floor(r*100)/100,need,fix:dim>.99?legible(ink,under,need):''})}}}
  if(t==='img'&&!e.hasAttribute('alt')&&e.getAttribute('role')!=='presentation')say(e,'alt');
  if(e.matches('a[href],button,[role=button],[role=link],summary')){if(!named(e))say(e,'name');
   const r=e.getBoundingClientRect();if(c.display!=='inline'&&Math.min(r.width,r.height)<24)say(e,'tap',{is:Math.floor(Math.min(r.width,r.height)),need:24})}
  if(e.matches('input:not([type=hidden],[type=submit],[type=button],[type=reset],[type=image]),select,textarea')&&!(e.labels&&e.labels.length)&&!e.getAttribute('aria-label')&&!e.getAttribute('aria-labelledby')&&!e.title)say(e,'label');
  const h=/^h([1-6])$/.exec(t);if(h){if(+h[1]>level+1&&level)say(e,'heading',{is:+h[1],need:level+1});level=+h[1]}}
 return out.slice(0,60)};
return{style,review}})();
