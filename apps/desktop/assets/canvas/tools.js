// Taken word for word from `Sources/Canvas/CanvasPage.swift`.
var source={};
// ---------- changing and exporting the source
const nth=(d,n)=>d.body.querySelectorAll('*')[n];
// Where an element is in the source, in a way that survives most changes: from the closest id, or from the body.
function pathOf(id,n){const d=parse(source[id]||''),e=nth(d,n);if(!e)return'';const steps=[];for(let a=e;a&&a!==d.body;a=a.parentElement){if(a.id&&d.querySelectorAll('#'+CSS.escape(a.id)).length===1){steps.unshift('#'+CSS.escape(a.id));break}steps.unshift(a.tagName.toLowerCase()+':nth-of-type('+([...a.parentElement.children].filter(c=>c.tagName===a.tagName).indexOf(a)+1)+')')}return steps.join(' > ')}
function piece(id,n){const e=nth(parse(source[id]||''),n);return e?e.outerHTML:''}
function swap(text,n,next){const d=parse(text),e=nth(d,n);if(!e)return'';const t=d.createElement('template');t.innerHTML=next.trim();
 // Its own styles go with the rest, where the next change will find them.
 t.content.querySelectorAll('style').forEach(s=>{const home=d.querySelector('style');if(home)home.textContent+='\n'+s.textContent.trim()+'\n';else d.head.append(s.cloneNode(true));s.remove()});
 if(!t.content.firstElementChild)return'';e.replaceWith(t.content);return whole(d)}
const css=d=>[...d.querySelectorAll('style')].map(s=>s.textContent.trim()).filter(Boolean).join('\n\n');
// One element with the styles that reach it, as a design of its own.
function component(id,n){const d=parse(source[id]||''),e=nth(d,n);if(!e)return'';const inside=[e,...e.querySelectorAll('*')],up=[];for(let a=e.parentElement;a&&a!==d.body.parentElement;a=a.parentElement)up.push(a);
 const bare=s=>s.replace(/::?(before|after|hover|focus(-visible|-within)?|active|visited|placeholder|marker|selection|first-line|first-letter|checked|disabled|open|target|-webkit-[\w-]+|-moz-[\w-]+)(\([^)]*\))?/g,'').trim()||'*';
 const all=[...inside,...up,d.documentElement];
 const reach=r=>{if(r.selectorText!==undefined)return r.selectorText.split(',').some(s=>{try{const q=bare(s.trim());return /^(:root|html|\*)/.test(q)||all.some(x=>x.matches(q))}catch(x){return true}});return true};
 const keep=rules=>[...rules].map(r=>{if(r.cssRules&&r.selectorText===undefined&&!/keyframes/i.test(r.cssText.slice(0,24))){const inner=keep(r.cssRules);return inner?r.cssText.slice(0,r.cssText.indexOf('{')+1)+'\n'+inner+'\n}':''}return reach(r)?r.cssText:''}).filter(Boolean).join('\n');
 let text='';try{const s=new CSSStyleSheet();s.replaceSync(css(d));text=keep(s.cssRules)}catch(x){text=css(d)}
 const o=parse('<!doctype html><html><head><meta charset="utf-8"><title></title><style></style></head><body></body></html>');o.documentElement.lang=d.documentElement.lang||'es';o.title=(e.getAttribute('aria-label')||e.id||e.classList[0]||e.tagName.toLowerCase()).replace(/[-_]+/g,' ');
 o.querySelector('style').textContent=text+'\nbody{margin:0;min-height:0;padding:32px;display:block}\n';let spot=o.body;for(const a of[...d.body.attributes])o.body.setAttribute(a.name,a.value);
 // Its ancestors stay as empty shells, for the rules that go through them.
 for(const a of up.filter(a=>a!==d.body).reverse()){const s=a.cloneNode(false);s.style.cssText='display:contents';s.removeAttribute('id');spot.append(s);spot=s}spot.append(e.cloneNode(true));return whole(o)}

// ---------- components and where they are used
const twin=(name,variant)=>`[data-component="${CSS.escape(name)}"][data-variant="${CSS.escape(variant)}"]`;
// The commas that part two selectors, and not the ones inside a parenthesis.
const each=s=>{const out=[''];let deep=0;for(const c of s){if('([' .includes(c))deep++;if(')]'.includes(c))deep--;if(c===','&&!deep)out.push('');else out[out.length-1]+=c}return out.map(x=>x.trim()).filter(Boolean)};
// The styles of a component, kept to where it is put: two looks of the same thing share their class names. What it says of the page goes,
// and the variables only stay when the design has none with that name, so its colours go on being those of the design.
function within(text,name,variant,has){let s;try{s=new CSSStyleSheet();s.replaceSync(text)}catch(x){return''}const apart=[];
 const turn=rules=>[...rules].map(r=>{if(r.selectorText!==undefined){const picks=each(r.selectorText);if(picks.some(p=>p===':root')){const own=[...r.style].filter(k=>k.startsWith('--')&&!has.has(k)).map(k=>k+':'+r.style.getPropertyValue(k).trim());return own.length?':scope{'+own.join(';')+'}':''}
   const rest=picks.filter(p=>!/^(html|body|:root)\b/.test(p));return rest.length?rest.join(',')+r.cssText.slice(r.cssText.indexOf('{')):''}
  if(/^@(-webkit-)?(keyframes|font-face|property)/i.test(r.cssText)){apart.push(r.cssText);return''}
  if(r.cssRules){const inner=turn(r.cssRules);return inner?r.cssText.slice(0,r.cssText.indexOf('{')+1)+'\n'+inner+'\n}':''}return''}).filter(Boolean).join('\n');
 const inner=turn(s.cssRules);return(inner?`@scope (${twin(name,variant)}) {\n${inner}\n}`:'')+(apart.length?'\n'+apart.join('\n'):'')}
// The words and the pictures of each use are its own: a card goes on saying what it said.
function keepWords(old,next){const key=e=>e.tagName+'.'+(e.getAttribute('class')||''),runs=r=>{const out=[],w=r.ownerDocument.createTreeWalker(r,4);for(let n;n=w.nextNode();)if(n.data.trim()&&!/^(STYLE|SCRIPT)$/.test(n.parentNode.tagName))out.push(n);return out};
 const a=runs(old),b=runs(next);if(a.length===b.length)a.forEach((n,i)=>b[i].data=n.data);else{const had=new Map();for(const n of a){const k=key(n.parentNode);if(!had.has(k))had.set(k,[]);had.get(k).push(n.data)}for(const n of b){const l=had.get(key(n.parentNode));if(l&&l.length)n.data=l.shift()}}
 const links=r=>[...(r.matches('img,a')?[r]:[]),...r.querySelectorAll('img,a')],x=links(old),y=links(next);if(x.length===y.length)x.forEach((e,i)=>{if(e.tagName===y[i].tagName)for(const k of['src','alt','href'])if(e.hasAttribute(k))y[i].setAttribute(k,e.getAttribute(k))})}
// Puts a component in a design: in place of an element ('over'), after it ('after'), at the end ('end') or wherever that look of it already is ('all').
function put(text,n,how,part,name,variant){const d=parse(text),from=parse(part),body=from.body.firstElementChild;if(!body)return'';
 const has=new Set((css(d).match(/--[\w-]+(?=\s*:)/g)||[])),style=within(css(from).replace(/\nbody\{margin:0;min-height:0;padding:32px;display:block\}\s*$/,''),name,variant,has);
 const fresh=old=>{const e=d.importNode(body,true);e.setAttribute('data-component',name);e.setAttribute('data-variant',variant);if(old){keepWords(old,e);if(old.id)e.id=old.id}
  for(const x of[e,...e.querySelectorAll('[id]')])if(x.id){const same=d.getElementById(x.id);if(same&&!(old&&old.contains(same)))x.removeAttribute('id')}return e};
 let done=0;const swapIn=o=>{o.replaceWith(fresh(o));done++};
 if(how==='all')[...d.querySelectorAll(twin(name,variant))].forEach(swapIn);
 else{const at=how==='end'?null:nth(d,n);if(how==='over'){if(!at)return'';swapIn(at)}else{const e=fresh(null);if(at)at.after(e);else{const last=[...d.body.children].filter(x=>!/^(SCRIPT|STYLE)$/.test(x.tagName)).pop();last?last.after(e):d.body.prepend(e)}done++}}
 if(!done)return'';
 // One sheet for each look, and none for the ones nobody uses any more.
 d.querySelectorAll('style[data-for]').forEach(s=>{const[a,b]=s.dataset.for.split(' / ');if(a===name&&b===variant||!d.querySelector(twin(a,b||'')))s.remove()});
 if(style){const s=d.createElement('style');s.dataset.for=name+' / '+variant;s.textContent='\n'+style+'\n';d.head.append(s)}
 return whole(d)}

const names={class:'className',for:'htmlFor',tabindex:'tabIndex',readonly:'readOnly',maxlength:'maxLength',minlength:'minLength',colspan:'colSpan',rowspan:'rowSpan',autocomplete:'autoComplete',autofocus:'autoFocus',autoplay:'autoPlay',srcset:'srcSet',crossorigin:'crossOrigin',contenteditable:'contentEditable',enctype:'encType',novalidate:'noValidate',allowfullscreen:'allowFullScreen',playsinline:'playsInline',datetime:'dateTime',spellcheck:'spellCheck',inputmode:'inputMode',enterkeyhint:'enterKeyHint',fetchpriority:'fetchPriority',referrerpolicy:'referrerPolicy',usemap:'useMap',ismap:'isMap',formaction:'formAction',hreflang:'hrefLang',accesskey:'accessKey',autocapitalize:'autoCapitalize',popovertarget:'popoverTarget'};
const flags=new Set(['disabled','checked','multiple','required','hidden','open','controls','muted','loop','autoplay','readonly','autofocus','novalidate','playsinline','allowfullscreen','default','reversed','selected','ismap','inert']);
const counts=new Set(['tabindex','maxlength','minlength','colspan','rowspan','rows','cols','size','span','start']);
const voids=new Set(['area','base','br','col','embed','hr','img','input','link','meta','source','track','wbr']);
const inline=new Set(['a','abbr','b','button','code','em','i','img','input','kbd','label','mark','s','select','small','span','strong','sub','sup','svg','time','u']);
const camel=s=>s.replace(/[-:]([a-z])/g,(m,c)=>c.toUpperCase()),pascal=s=>{const t=s.normalize('NFD').replace(/[\u0300-\u036f]/g,'').replace(/[^A-Za-z0-9]+/g,' ').trim().split(/\s+/).map(w=>w[0]?w[0].toUpperCase()+w.slice(1):'').join('');return/^[A-Za-z]/.test(t)?t:''};
const quote=s=>JSON.stringify(s).replace(/\u2028|\u2029/g,' ');
function styled(text){const probe=document.createElement('i').style,out=[];let own=false;for(const part of text.match(/(?:[^;"'(]|"[^"]*"|'[^']*'|\((?:[^()]|\([^()]*\))*\))+/g)||[]){const i=part.indexOf(':');if(i<1)continue;const k=part.slice(0,i).trim(),v=part.slice(i+1).trim();if(!v)continue;if(k.startsWith('--')){own=true;out.push(`${quote(k)}: ${quote(v)}`)}else{let c=camel(k.replace(/^-ms-/,'ms-'));if(k.startsWith('-webkit-')||k.startsWith('-moz-'))c=c[0].toUpperCase()+c.slice(1);out.push(`${c}: ${quote(v)}`)}}
 return`{{ ${out.join(', ')} }`+(own?' as CSSProperties}':'}')}
function props(e){let out='';const svg=e.namespaceURI!=='http://www.w3.org/1999/xhtml',name=e.tagName.toLowerCase();for(const a of e.attributes){const k=a.name.toLowerCase(),v=a.value;if(k==='data-b')continue;
 if(/^on/.test(k)){const h=k==='ondblclick'?'onDoubleClick':'on'+k[2].toUpperCase()+k.slice(3).replace(/^(ouse|ey|oint)(er)?(down|up|move|enter|leave|over|out|press)$/,(m,x,y,z)=>x+(y||'')+z[0].toUpperCase()+z.slice(1));out+=` ${h}={() => { (0, eval)(${quote(v)}) }}`;continue}
 if(k==='class'&&!v.includes('"')){const c=v.trim().replace(/\s+/g,' ');if(c)out+=` className="${c}"`;continue}
 if(k==='style'){if(v.trim())out+=' style='+styled(v);continue}
 if(flags.has(k)){if(k==='selected')continue;const n=k==='checked'?'defaultChecked':names[k]||k;out+=' '+n;continue}
 if(k==='value'&&/^(input|textarea|select)$/.test(name)&&!/^(radio|checkbox|submit|button|hidden|reset)$/.test(e.type)){out+=` defaultValue=${quote(v)}`;continue}
 if(counts.has(k)&&/^-?\d+$/.test(v)){out+=` ${names[k]||k}={${v}}`;continue}
 let n=names[k]||(k.startsWith('data-')||k.startsWith('aria-')?k:svg?camel(a.name):a.name);if(k==='xmlns'||k.startsWith('xmlns:'))continue;out+=/["\n\\{}]/.test(v)?` ${n}={${quote(v)}}`:` ${n}="${v.replace(/&/g,'&amp;').replace(/</g,'&lt;')}"`}
 if(name==='select'){const o=[...e.querySelectorAll('option')].find(o=>o.hasAttribute('selected'));if(o)out+=` defaultValue=${quote(o.value)}`}return out}
const words=t=>/[{}<>]/.test(t)?`{${quote(t)}}`:t.replace(/&/g,'&amp;').replace(/\u00a0/g,'&nbsp;');
function jsx(e,pad,swapped){const own=swapped&&swapped.get(e);if(own)return`${pad}<${own} />\n`;const t=e.namespaceURI==='http://www.w3.org/1999/xhtml'?e.tagName.toLowerCase():e.tagName,open=`<${t}${props(e)}`;
 if(voids.has(t)||!e.childNodes.length)return`${pad}${open} />\n`;
 if(t==='textarea')return`${pad}${open} defaultValue=${quote(e.textContent)} />\n`.replace(/ defaultValue="" /,' ');
 if(t==='style'||t==='script')return'';
 const kids=[...e.childNodes].filter(c=>c.nodeType===1&&!/^(script|style)$/i.test(c.tagName)||c.nodeType===3),text=kids.some(c=>c.nodeType===3&&c.data.trim());
 if(t==='pre')return`${pad}${open}>${kids.map(c=>c.nodeType===3?`{${quote(c.data)}}`:jsx(c,'',swapped).trim()).join('')}</${t}>\n`;
 if(text)return`${pad}${open}>${kids.map((c,i)=>{if(c.nodeType===1)return jsx(c,'',swapped).trim().replace(/\n\s*/g,m=>m.includes('\n')?' ':m);let s=c.data.replace(/\s+/g,' ');if(i===0)s=s.trimStart();if(i===kids.length-1)s=s.trimEnd();return s===' '?' ':words(s)}).join('')}</${t}>\n`;
 let inner='';kids.forEach((c,i)=>{if(c.nodeType===1)return void(inner+=jsx(c,pad+'  ',swapped));const a=kids[i-1],b=kids[i+1];if(a&&b&&a.nodeType===1&&b.nodeType===1&&inline.has(a.tagName.toLowerCase())&&inline.has(b.tagName.toLowerCase()))inner+=pad+"  {' '}\n"});
 return`${pad}${open}>\n${inner}${pad}</${t}>\n`}
// A file with a component for each section, its styles and its behaviour. It depends only on React.
function tsx(text,title){const d=parse(text),taken=new Set(),style=css(d),code=[...d.querySelectorAll('script')].filter(s=>!s.src&&(!s.type||/javascript|module/.test(s.type))).map(s=>s.textContent.trim()).filter(Boolean).join('\n\n');
 const unique=n=>{let m=n||'Seccion',i=2;while(taken.has(m))m=n+i++;taken.add(m);return m},main=unique(pascal(title||d.title)||'Diseno'),parts=new Map(),list=[];
 const real=e=>[...e.children].filter(c=>!/^(SCRIPT|STYLE|TEMPLATE)$/.test(c.tagName));
 const split=e=>{for(const c of real(e)){const t=c.tagName.toLowerCase();if(t==='main'||(real(e).length===1&&t==='div'&&real(c).length>1)){split(c);continue}
  if(/^(header|nav|section|article|aside|footer|form|dialog)$/.test(t)||(t==='div'&&c.querySelectorAll('*').length>7)){const n=unique(pascal(c.id)||pascal(c.getAttribute('aria-label')||'').slice(0,28)||pascal(c.classList[0]||'')||pascal(t));parts.set(c,n);list.push([c,n])}}};split(d.body);
 if(list.length===1&&real(d.body).length===1){parts.clear();list.length=0}
 const made=list.map(([e,n])=>`export function ${n}() {\n  return (\n${jsx(e,'    ')}  )\n}`).join('\n\n'),wrap=d.body.attributes.length>0,pad=wrap?'        ':'      ';
 let inner=real(d.body).map(e=>jsx(e,pad,parts)).join('');if(wrap)inner=`      <div${props(d.body)}>\n${inner}      </div>\n`;
 const tpl=s=>s.replace(/\\/g,'\\\\').replace(/`/g,'\\`').replace(/\$\{/g,'\\${'),body=made+inner+props(d.body);
 const uses=[code&&'useEffect',body.includes('as CSSProperties')&&'type CSSProperties'].filter(Boolean);
 return(uses.length?`import { ${uses.join(', ')} } from 'react'\n\n`:'')+(style?'const css = `\n'+tpl(style)+'\n`\n\n':'')+(code?'const behaviour = `\n'+tpl(code)+'\n`\n\n':'')+(made?made+'\n\n':'')+`export default function ${main}() {\n`+(code?"  useEffect(() => {\n    const script = document.createElement('script')\n    script.textContent = `(() => {${behaviour}})()`\n    document.body.append(script)\n    return () => script.remove()\n  }, [])\n":'')+`  return (\n    <>\n`+(style?'      <style>{css}</style>\n':'')+inner+'    </>\n  )\n}\n'}
