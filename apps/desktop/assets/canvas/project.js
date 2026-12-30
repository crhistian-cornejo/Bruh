// ---------- a React project with Tailwind
// Every rule that can be said on the element itself becomes its utilities, with the cascade already worked out; what cannot (what a
// script switches on, what depends on another element's state, keyframes) stays as CSS with the classes it needs.
const project=(()=>{
// Tailwind puts these before their sides by itself. Any other that has one of its parts changed is opened into them, or the order would decide.
const ordered=/^(padding|margin|inset|border-radius|overflow|flex)$/,tray=document.createElement('i').style;
const opened=x=>{tray.cssText=`${x.k}: ${x.v}`;const side=/^border(-(?:top|right|bottom|left))?$/.exec(x.k),as=(k,v)=>({...x,k,v,css:c=>x.css(c).replace(`${x.k}: ${x.v}`,`${k}: ${v}`)});
 if(side){const at=side[1]||'-top',all=['width','style','color'].map(p=>[`border${side[1]||''}-${p}`,tray.getPropertyValue(`border${at}-${p}`)]);return all.every(p=>p[1])?all.map(p=>as(...p)):null}
 const all=[...tray].map(k=>[k,tray.getPropertyValue(k)]).filter(p=>!/^(initial|normal)$/.test(p[1])&&rested[p[0]]!==p[1]);return all.length&&all.every(p=>p[1])?all.map(p=>as(...p)):null};
const states={':hover':'hover',':focus':'focus',':focus-visible':'focus-visible',':focus-within':'focus-within',':active':'active',':disabled':'disabled',':checked':'checked',':placeholder-shown':'placeholder-shown','::before':'before','::after':'after','::placeholder':'placeholder','::marker':'marker','::selection':'selection'};
const tail=/(::?(?:hover|focus-visible|focus-within|focus|active|disabled|checked|placeholder-shown|before|after|placeholder|marker|selection))$/;
const weight=s=>{s=s.replace(/:where\((?:[^()]|\([^()]*\))*\)/g,'').replace(/:(?:not|is|has)\(/g,'(');const c=(r)=>(s.match(r)||[]).length,a=c(/#[\w-]+/g),els=c(/::[\w-]+/g);s=s.replace(/::[\w-]+/g,'').replace(/#[\w-]+/g,'');const b=c(/\.[\w-]+|\[[^\]]*\]|:[\w-]+/g);s=s.replace(/\.[\w-]+|\[[^\]]*\]|:[\w-]+(\([^()]*\))?/g,' ');return a*1e6+b*1e3+els+c(/[a-z][\w-]*/gi)};
const covers=(a,b)=>a===b||b.startsWith(a+'-')||a==='inset'&&/^(top|right|bottom|left)$/.test(b)||a==='gap'&&/^(row|column)-gap$/.test(b)||a==='border-radius'&&/^border-.*-radius$/.test(b)||/^border(-(top|right|bottom|left))?$/.test(a)&&b.startsWith('border-')&&!/radius|collapse|spacing|image/.test(b)&&(a==='border'||b.startsWith(a))||a==='flex'&&/^flex-(grow|shrink|basis)$/.test(b)||a==='all';
const shortFlex=(a,b)=>a==='flex'&&!/^flex(-(grow|shrink|basis))?$/.test(b)||a==='text'||a==='border'&&/radius|collapse|spacing/.test(b);
const over=(a,b)=>covers(a,b)&&!shortFlex(a,b);
const keywords={display:{block:'block','inline-block':'inline-block',inline:'inline',flex:'flex','inline-flex':'inline-flex',grid:'grid','inline-grid':'inline-grid',contents:'contents',none:'hidden',table:'table','flow-root':'flow-root'},position:{static:'static',fixed:'fixed',absolute:'absolute',relative:'relative',sticky:'sticky'},
 'flex-direction':{row:'flex-row',column:'flex-col','row-reverse':'flex-row-reverse','column-reverse':'flex-col-reverse'},'flex-wrap':{wrap:'flex-wrap',nowrap:'flex-nowrap'},'align-items':{center:'items-center','flex-start':'items-start','flex-end':'items-end',stretch:'items-stretch',baseline:'items-baseline'},
 'justify-content':{center:'justify-center','flex-start':'justify-start','flex-end':'justify-end','space-between':'justify-between','space-around':'justify-around','space-evenly':'justify-evenly'},'text-align':{left:'text-left',center:'text-center',right:'text-right',justify:'text-justify'},
 'text-transform':{uppercase:'uppercase',lowercase:'lowercase',capitalize:'capitalize',none:'normal-case'},'font-style':{italic:'italic',normal:'not-italic'},'white-space':{nowrap:'whitespace-nowrap',normal:'whitespace-normal',pre:'whitespace-pre','pre-wrap':'whitespace-pre-wrap'},
 'box-sizing':{'border-box':'box-border','content-box':'box-content'},'object-fit':{cover:'object-cover',contain:'object-contain',fill:'object-fill'},'pointer-events':{none:'pointer-events-none',auto:'pointer-events-auto'},visibility:{hidden:'invisible',visible:'visible'},
 'font-weight':{300:'font-light',400:'font-normal',normal:'font-normal',500:'font-medium',600:'font-semibold',700:'font-bold',bold:'font-bold',800:'font-extrabold',900:'font-black'},flex:{1:'flex-1','1 1 0%':'flex-1','1 1 auto':'flex-auto','0 0 auto':'flex-none',none:'flex-none'},'max-width':{none:'max-w-none'}};
for(const o of['overflow','overflow-x','overflow-y'])keywords[o]=Object.fromEntries(['hidden','auto','scroll','visible','clip'].map(v=>[v,o+'-'+v]));
keywords.cursor=Object.fromEntries(['pointer','default','text','grab','not-allowed'].map(v=>[v,'cursor-'+v]));
const sizes={width:'w',height:'h','min-width':'min-w','min-height':'min-h','max-width':'max-w','max-height':'max-h',top:'top',right:'right',bottom:'bottom',left:'left',inset:'inset','row-gap':'gap-y','column-gap':'gap-x','padding-top':'pt','padding-right':'pr','padding-bottom':'pb','padding-left':'pl','margin-top':'mt','margin-right':'mr','margin-bottom':'mb','margin-left':'ml'};
const hexed=v=>v.replace(/rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*(?:,\s*([\d.]+)\s*)?\)/g,(m,r,g,b,a)=>'#'+[r,g,b].map(n=>(+n).toString(16).padStart(2,'0')).join('')+(a===undefined?'':Math.round(a*255).toString(16).padStart(2,'0')));
const pieces=v=>v.match(/(?:[^\s()]|\((?:[^()]|\((?:[^()]|\([^()]*\))*\))*\))+/g)||[];
// Inside a class there are no blanks, and what is an underscore says so; the names of the variables are left as they are.
const sealed=v=>{v=hexed(v).replace(/"/g,m=>v.includes("'")?m:"'").replace(/,\s+/g,',');if(/["`{}\\&<>;]|url\(/.test(v)||v.length>260)return null;return v.split(/(var\(--[\w-]+)/).map((p,i)=>i%2?p:p.replace(/_/g,'\\_').replace(/\s+/g,'_')).join('')};
const room=(name,v,plain)=>{let m;if(v==='0'||v==='0px')return name+'-0';if(plain&&(m=/^(-?)(\d+)px$/.exec(v)))return(m[1]+name)+'-'+m[2]/4;if(v==='auto'&&/^(m|w|h|top|right|bottom|left|inset)/.test(name))return name+'-auto';if(v==='100%'&&/^(w|h|min|max)/.test(name))return name+'-full';const s=sealed(v);return s&&name+'-['+s+']'};
const colour=v=>/^(rgba?\(|#|oklch\(|hsla?\(|[a-z]+$)/i.test(v)&&!/gradient|inherit|initial|unset|none/.test(v);
// The utilities of one declaration; nothing when no class can say it.
function utilities(k,v,variant,plain){const named=keywords[k]&&keywords[k][v];if(named)return[named];if(sizes[k]){const u=room(sizes[k],v,plain);return u&&[u]}
 if(k==='gap'){const p=pieces(v),a=p.length<2?[room('gap',v,plain)]:[room('gap-y',p[0],plain),room('gap-x',p[1],plain)];return a.every(Boolean)?a:null}
 if(k==='padding'||k==='margin'){const l=k[0],[a,b=a,c=a,d=b]=pieces(v);if(!a)return null;const u=a===b&&b===c&&c===d?[room(l,a,plain)]:a===c&&b===d?[room(l+'y',a,plain),room(l+'x',b,plain)]:[room(l+'t',a,plain),room(l+'r',b,plain),room(l+'b',c,plain),room(l+'l',d,plain)];return u.every(Boolean)?u:null}
 const s=sealed(v);if(s===null)return null;const own=/^var\((--[\w-]+)\)$/.exec(v);
 if(k==='color')return[own?`text-(color:${own[1]})`:colour(v)?`text-[${s}]`:`[color:${s}]`];
 if(k==='background-color'||k==='background'&&!variant&&colour(v))return[own?`bg-(--${own[1].slice(2)})`:colour(v)&&!/^[a-z]+$/i.test(v)?`bg-[${s}]`:`[${k}:${s}]`];
 if(k==='font-size'&&/^[\d.]+(px|rem|em)$/.test(v))return[`text-[${s}]`];if(k==='line-height')return[`leading-[${s}]`];if(k==='letter-spacing'&&/^-?[\d.]+(px|em|rem)$/.test(v))return[`tracking-[${s}]`];
 if(k==='border-radius'&&pieces(v).length===1)return[/^(999+px)$/.test(v)?'rounded-full':`rounded-[${s}]`];if(k==='grid-template-columns')return[`grid-cols-[${s}]`];if(k==='z-index'&&/^\d+$/.test(v))return['z-'+v];if(k==='opacity'&&/^0?\.\d{1,2}$|^[01]$/.test(v))return['opacity-'+Math.round(v*100)];
 return[`[${k}:${s}]`]}
// «a: b» of a block, as the browser wrote it: with its shorthands together.
const declared=text=>(text.match(/(?:[^;"'(]|"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|\((?:[^()"']|"[^"]*"|'[^']*'|\((?:[^()]|\((?:[^()]|\([^()]*\))*\))*\))*\))+/g)||[]).map(p=>{const i=p.indexOf(':');if(i<1)return null;let v=p.slice(i+1).trim();const strong=/\s*!important$/.test(v);if(strong)v=v.replace(/\s*!important$/,'');return{k:p.slice(0,i).trim(),v,strong}}).filter(x=>x&&x.v);
// The sheet as it was written, in a tree: the browser rewrites it, and forgets a shorthand with a variable when one of its parts is changed after it.
const sheetOf=text=>{text=text.replace(/\/\*[\s\S]*?\*\//g,' ');const read=(i,end)=>{const out=[];let from=i;while(i<end){const c=text[i];if(c==='"'||c==="'"){for(i++;i<end&&text[i]!==c;i++)if(text[i]==='\\')i++;i++;continue}if(c==='('){let n=1;for(i++;i<end&&n;i++)if(text[i]==='(')n++;else if(text[i]===')')n--;continue}
  if(c===';'){const t=text.slice(from,i).trim();if(t[0]==='@')out.push({head:t+';'});from=++i;continue}if(c!=='{'){i++;continue}
  const head=text.slice(from,i).trim().replace(/\s+/g,' '),start=++i;let n=1;for(;i<end&&n;i++){const q=text[i];if(q==='"'||q==="'"){for(i++;i<end&&text[i]!==q;i++)if(text[i]==='\\')i++}else if(q==='{')n++;else if(q==='}')n--}
  const body=text.slice(start,i-1),group=/^@(media|supports|layer|container|scope|starting-style)/i.test(head);out.push(group?{head,rules:read(start,i-1)}:{head,body:body.trim().replace(/\s+/g,' '),deep:body.includes('{')});from=i}return out};return read(0,text.length)};
const rested={'animation-timing-function':'ease','animation-iteration-count':'1','animation-direction':'normal','animation-play-state':'running','animation-delay':'0s','animation-fill-mode':'none','animation-timeline':'auto','animation-range':'normal','animation-range-start':'normal','animation-range-end':'normal','animation-composition':'replace','transition-behavior':'normal','transition-delay':'0s'};
const ofMedia=t=>{const m=/^\(\s*(max|min)-width:\s*([\d.]+(?:px|em|rem))\s*\)$/.exec(t);if(m)return`${m[1]}-[${m[2]}]`;const w=/^\(\s*width\s*(<=|>=)\s*([\d.]+(?:px|em|rem))\s*\)$/.exec(t);if(w)return`${w[1]==='<='?'max':'min'}-[${w[2]}]`;if(/^\(prefers-reduced-motion:\s*reduce\)$/.test(t))return'motion-reduce';if(/^\(prefers-reduced-motion:\s*no-preference\)$/.test(t))return'motion-safe';if(/^\(prefers-color-scheme:\s*dark\)$/.test(t))return'dark';if(/^print$/.test(t))return'print';if(/^(only )?screen$/.test(t))return'';return null};

return(text,title)=>{const d=parse(text),code=[...d.querySelectorAll('script')].filter(s=>!s.src&&(!s.type||/javascript|module/.test(s.type))).map(s=>s.textContent.trim()).filter(Boolean).join('\n\n');
 const sheet=sheetOf(css(d));
 const literals=(code.match(/'(?:[^'\\\n]|\\.)*'|"(?:[^"\\\n]|\\.)*"|`(?:[^`\\]|\\.)*`/g)||[]).map(s=>s.slice(1,-1)),switched=new Set(literals.flatMap(s=>s.split(/\s+/)).filter(w=>/^[\w-]+$/.test(w))),said=new Set(code.match(/[\w-]+/g)||[]);
 const changes=s=>[...s.matchAll(/\.([\w-]+)/g)].some(m=>switched.has(m[1]))||[...s.matchAll(/\[\s*([\w-]+)/g)].some(m=>{const n=m[1].toLowerCase();return said.has(n)||said.has(camel(n.replace(/^data-/,'')))||said.has(camel(n))});
 const every=[...d.body.querySelectorAll('*')].filter(e=>!/^(SCRIPT|STYLE)$/.test(e.tagName)),said_=new Map(every.map(e=>[e,[]])),statics=[],base=[],loose=[],apart=[],used=new Set();let order=0;
 const keep=(s,list,line)=>{for(const m of s.matchAll(/\.([\w-]+)/g))used.add(m[1]);list.push(line)};
 const plainRoot=!sheet.some(r=>/^(:root|html)$/.test(r.head)&&/(^|[;\s])font(-size)?\s*:/.test(r.body||''));
 const walk=(rules,variants,wrap)=>{for(const r of rules){order++;
  if(r.head[0]!=='@'){if(r.deep){const t=`${r.head} { ${r.body} }`;keep(t,loose,wrap(t));continue}const list=declared(r.body);if(!list.length)continue;
   for(const s of each(r.head)){const line=wrap(`${s} { ${r.body} }`);
    if(/^(:root|html|body|\*)([,\s:.[]|$)/.test(s)&&!/^(body|html|:root)\b.*[\s>+~]/.test(s)){keep(s,base,line);continue}
    let bare=s,state=[],m;while(m=tail.exec(bare)){state.unshift(m[1]);bare=bare.slice(0,-m[1].length)}if(!bare||/[\s>+~]$/.test(bare))bare+='*';
    let own=[];try{own=[...d.querySelectorAll(bare)].filter(e=>said_.has(e))}catch(x){}const w=weight(s);
    const stuck=changes(s)||/:(hover|focus|active|disabled|checked|target|open|visited|has|fullscreen|popover-open)\b|::/.test(bare)||variants.includes(null)||own.some(e=>e.closest('svg')&&e.tagName!=='svg');
    if(stuck||!own.length){if(own.length||code)keep(s,loose,line);if(own.length)for(const e of own)statics.push({e,list,w,order});continue}
    const v=[...variants,...state.map(x=>states[x])].map(x=>x+':').join('');
    for(const e of own)for(const x of list)said_.get(e).push({...x,variant:v,css:(c)=>wrap(`.${c}${state.join('')} { ${x.k}: ${x.v}; }`),rank:[+x.strong,w,order]})}
   continue}
  if(/^@media/i.test(r.head)&&r.rules){const t=r.head.slice(6).trim();walk(r.rules,[...variants,...(t.includes(',')?[null]:t.split(/\s+and\s+/i).map(ofMedia)).filter(v=>v!=='')],c=>wrap(`@media ${t} { ${c} }`));continue}
  if(r.rules){walk(r.rules,[...variants,null],c=>wrap(`${r.head} { ${c} }`));continue}
  apart.push(r.body===undefined?r.head:`${r.head} { ${r.body} }`)}};
 walk(sheet,[],c=>c);
 const above=(a,b)=>{for(let i=0;i<3;i++)if(a[i]!==b[i])return a[i]>b[i];return false};let count=0;const own_=[],was=new Map();
 for(const e of every){const all=said_.get(e),svg=e.closest('svg')&&e.tagName!=='svg';
  if(e.hasAttribute('style')&&!svg){const mine=declared(e.getAttribute('style')),left=mine.filter(x=>x.k.startsWith('--'));for(const x of mine)if(!x.k.startsWith('--'))all.push({...x,variant:'',css:()=>'',inline:true,rank:[+x.strong,1e9,1e9]});left.length?e.setAttribute('style',left.map(x=>`${x.k}: ${x.v}`).join('; ')):e.removeAttribute('style')}
  all.sort((a,b)=>above(a.rank,b.rank)?1:above(b.rank,a.rank)?-1:0);const sets=new Map();
  for(const x of all){if(!sets.has(x.variant))sets.set(x.variant,[]);const s=sets.get(x.variant);for(let i=s.length;i--;)if(over(x.k,s[i].k))s.splice(i,1);else if(over(s[i].k,x.k)&&!ordered.test(s[i].k)){const parts=opened(s[i]);if(parts)s.splice(i,1,...parts.filter(p=>!over(x.k,p.k)));else x.strong=true}s.push(x)}
  const first=sets.get('')||[],raw=statics.filter(s=>s.e===e),classes=[],inline=[];
  for(const[v,s]of[...sets].sort((a,b)=>a[0].length-b[0].length))for(const x of s){if(v&&!/(before|after|placeholder|marker|selection):/.test(v)&&first.some(b=>over(b.k,x.k)&&above(b.rank,x.rank)))continue;
   // Plain CSS wins over the utilities whatever it says, so the ones that won before say it louder.
   const loud=x.strong||raw.some(r=>r.list.some(y=>over(y.k,x.k)||over(x.k,y.k))&&(r.w<x.rank[1]||r.w===x.rank[1]&&r.order<x.rank[2]))?'!':'';
   let u=null;if(x.k==='content'){const c=sealed(x.v);u=c===null?null:[`content-[${c}]`]}else if(!x.k.startsWith('--'))u=utilities(x.k,x.v,v,plainRoot);else{const c=sealed(x.v);u=c===null?null:[`[${x.k}:${c}]`]}
   if(u)classes.push(...u.map(n=>v+n+loud));else if(!v)inline.push(`${x.k}: ${x.v}`);else{const c='estilo-'+ ++count;own_.push(x.css(c));classes.push(c)}}
  if(inline.length)e.setAttribute('style',[e.getAttribute('style'),...inline].filter(Boolean).join('; '));
  was.set(e,[...e.classList]);e._next=classes}
 for(const e of every){const kept=was.get(e).filter(c=>used.has(c)||said.has(c)),all=[...new Set([...kept,...e._next])];all.length?e.setAttribute('class',all.join(' ')):e.removeAttribute('class');delete e._next}

 const files={},taken=new Set(['App']),unique=n=>{let m=n||'Seccion',i=2;while(taken.has(m))m=(n||'Seccion')+i++;taken.add(m);return m},parts=new Map(),real=e=>[...e.children].filter(c=>!/^(SCRIPT|STYLE|TEMPLATE)$/.test(c.tagName));
 const divide=e=>{for(const c of real(e)){const t=c.tagName.toLowerCase();if(t==='main'||real(e).length===1&&t==='div'&&real(c).length>1){divide(c);continue}
  if(/^(header|nav|section|article|aside|footer|form|dialog)$/.test(t)||t==='div'&&c.querySelectorAll('*').length>7)parts.set(c,unique(pascal(c.getAttribute('data-component')||'')||pascal(c.id)||pascal(c.getAttribute('aria-label')||'').slice(0,28)||pascal((was.get(c)||[])[0]||'')||pascal(t)))}};divide(d.body);
 const typed=(body,own)=>(body.includes('as CSSProperties')?"import type { CSSProperties } from 'react'\n":'')+own;
 for(const[e,n]of parts){const body=jsx(e,'    ');files[`src/components/${n}.tsx`]=typed(body,'')+(body.includes('as CSSProperties')?'\n':'')+`export function ${n}() {\n  return (\n${body}  )\n}\n`}
 const inner=real(d.body).map(e=>jsx(e,'      ',parts)).join('');
 files['src/App.tsx']=typed(inner,'')+(code?"import { useEffect } from 'react'\nimport { start } from './behaviour'\n":'')+[...parts.values()].map(n=>`import { ${n} } from './components/${n}'\n`).join('')+`\nexport default function App() {\n${code?'  useEffect(() => start(), [])\n':''}  return (\n    <>\n${inner}    </>\n  )\n}\n`;
 if(code)files['src/behaviour.ts']='// @ts-nocheck\n// Lo que hace la página: menús, pestañas y todo lo que responde.\nexport function start() {\n'+code.split('\n').map(l=>l?'  '+l:l).join('\n')+'\n}\n';
 const tidy=l=>l.join('\n\n');
 files['src/index.css']=`@layer theme, base, utilities;\n@import "tailwindcss/theme.css" layer(theme);\n@import "tailwindcss/utilities.css" layer(utilities);\n\n/* React pone la página dentro de #root: aquí no cuenta para nada. */\n#root { display: contents; }\n\n@layer base {\n${tidy(base)}\n}\n`+(own_.length?`\n@layer utilities {\n${tidy(own_)}\n}\n`:'')+(loose.length?'\n/* Lo que cambia con el uso o depende de otro elemento. */\n'+tidy([...new Set(loose)])+'\n':'')+(apart.length?'\n'+tidy(apart)+'\n':'');
 const word=s=>s.replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/"/g,'&quot;'),body=[...d.body.attributes].map(a=>` ${a.name}="${word(a.value)}"`).join(''),root=[...d.documentElement.attributes].filter(a=>a.name!=='lang').map(a=>` ${a.name}="${word(a.value)}"`).join('');
 files['index.html']=`<!doctype html>\n<html lang="${word(d.documentElement.lang||'es')}"${root}>\n  <head>\n    <meta charset="UTF-8" />\n    <meta name="viewport" content="width=device-width, initial-scale=1.0" />\n    <title>${word(title||d.title)}</title>\n  </head>\n  <body${body}>\n    <div id="root"></div>\n    <script type="module" src="/src/main.tsx"><\/script>\n  </body>\n</html>\n`;
 files['src/main.tsx']="import { createRoot } from 'react-dom/client'\nimport App from './App'\nimport './index.css'\n\ncreateRoot(document.getElementById('root')!).render(<App />)\n";
 return JSON.stringify(files)}})();
