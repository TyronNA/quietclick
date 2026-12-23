#!/usr/bin/env node
// Renders the README illustration cards to docs/images/card-<name>-<theme>.png.
// GitHub strips CSS and SVG from READMEs, so the cards ship as PNGs; this file is their source.
// Usage: node docs/cards/build.js [name...]   (needs Google Chrome or Edge, and python3 with Pillow for trimming)
const fs=require('node:fs');const path=require('node:path');const os=require('node:os');const {execFileSync}=require('node:child_process');

const CSS=`
:root{--bg:#ffffff;--card:#f6f8fa;--soft:#ffffff;--line:#d8dee4;--text:#1f2328;--muted:#59636e;--faint:#8c959f;
 --teal:#0f9d7a;--teal-soft:#e3f6f0;--blue:#2f6fdd;--blue-soft:#e8f0fc;--violet:#6a4ce2;--violet-soft:#efebfc;
 --amber:#b97c00;--amber-soft:#fdf3dc;--red:#cf3b3b;--red-soft:#fdeaea;--green:#1a7f37;--green-soft:#e6f4e8;--arrow:#8c959f}
:root.dark{--bg:#0d1117;--card:#161b22;--soft:#0d1117;--line:#30363d;--text:#e6edf3;--muted:#9198a1;--faint:#6e7681;
 --teal:#3fc8a4;--teal-soft:#0f2a24;--blue:#58a6ff;--blue-soft:#132339;--violet:#a28ff2;--violet-soft:#221d3a;
 --amber:#e3a521;--amber-soft:#2e2510;--red:#f07171;--red-soft:#3a1c1c;--green:#3fb950;--green-soft:#132a17;--arrow:#6e7681}
*{box-sizing:border-box}
body{margin:0;background:var(--bg);color:var(--text);font:15px/1.5 -apple-system,BlinkMacSystemFont,"Segoe UI",Inter,Roboto,sans-serif;width:960px;padding:8px}
section{background:var(--card);border:1px solid var(--line);border-radius:16px;padding:22px 24px}
h1{font-size:34px;line-height:1.1;margin:0 0 6px;letter-spacing:-.025em}
h3{font-size:16px;margin:0 0 2px}
.note{font-size:13px;color:var(--muted)}
.sec-h{display:flex;align-items:center;gap:12px;margin-bottom:16px}
.ico{width:40px;height:40px;border-radius:12px;display:grid;place-items:center;flex:none}
.ico svg,.ic svg{width:22px;height:22px}
.grid{display:grid;gap:12px}.g2{grid-template-columns:repeat(2,1fr)}.g3{grid-template-columns:repeat(3,1fr)}.g4{grid-template-columns:repeat(4,1fr)}
.sc{border:1px solid var(--line);border-radius:14px;padding:16px;background:var(--soft);position:relative}
.sc .num{position:absolute;top:12px;right:14px;font-size:12px;font-weight:750;color:var(--faint)}
.sc .ic{width:40px;height:40px;border-radius:12px;display:grid;place-items:center;margin-bottom:10px}
.sc h3{font-size:15px}
.sc ul{margin:6px 0 0;padding-left:16px;font-size:13px;color:var(--muted)}.sc li{margin:3px 0}
.sc.you{border-style:dashed;border-width:1.5px}
.stat{border:1px solid var(--line);border-radius:14px;padding:14px 16px;background:var(--soft)}
.stat .v{font-size:28px;font-weight:800;letter-spacing:-.03em;line-height:1}
.stat .l{font-size:12.5px;color:var(--muted);margin-top:6px}
kbd,code{font:12px ui-monospace,SFMono-Regular,Menlo,monospace;background:var(--card);border:1px solid var(--line);border-radius:6px;padding:1px 5px;color:var(--text)}
svg.ill{width:100%;height:auto;display:block}
svg text{font-family:inherit}
.t1{fill:var(--text);font-size:14px;font-weight:700}.t2{fill:var(--muted);font-size:12px}.t3{fill:var(--faint);font-size:11px;font-weight:700;letter-spacing:.08em}
.mono{font-family:ui-monospace,SFMono-Regular,Menlo,monospace;font-size:11.5px}
.warn{display:flex;gap:10px;align-items:flex-start;margin-top:14px;border:1px solid var(--amber);background:var(--amber-soft);border-radius:12px;padding:10px 14px;font-size:13px}
`;

// 24x24 stroke icons, drawn for these cards.
const P={
  window:'<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M3 9h18M8 9v11"/>',
  folder:'<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
  chat:'<path d="M4 5h16v11H9l-5 4z"/>',
  phone:'<rect x="7" y="2.5" width="10" height="19" rx="2.5"/><path d="M11 18h2"/>',
  term:'<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M7 9l3 3-3 3M12 15h5"/>',
  image:'<rect x="3" y="4" width="18" height="16" rx="2"/><circle cx="9" cy="10" r="1.8"/><path d="M21 16l-5-5-9 9"/>',
  shield:'<path d="M12 3l8 3v6c0 4.5-3.4 8-8 9-4.6-1-8-4.5-8-9V6z"/><path d="M8.5 12l2.5 2.5 4.5-5"/>',
  gauge:'<path d="M4 17a8 8 0 1 1 16 0"/><path d="M12 17l4-5"/>',
  plug:'<path d="M9 3v5M15 3v5M6 8h12v3a6 6 0 0 1-12 0zM12 17v4"/>',
  download:'<path d="M12 4v11M7 10l5 5 5-5M5 20h14"/>',
  puzzle:'<path d="M5 8h3a2 2 0 1 1 4 0h3v3a2 2 0 1 1 0 4v3H5z"/>',
  rocket:'<path d="M12 3c3 2 5 5 5 9l-2 4H9l-2-4c0-4 2-7 5-9z"/><circle cx="12" cy="10" r="1.6"/><path d="M9 16l-2 4M15 16l2 4"/>',
  send:'<path d="M4 12l16-8-6 16-3-6z"/>',
  lock:'<rect x="5" y="10" width="14" height="10" rx="2"/><path d="M8 10V7a4 4 0 0 1 8 0v3"/>',
  queue:'<path d="M5 6h14M5 12h14M5 18h9"/>',
  key:'<circle cx="8" cy="14" r="4"/><path d="M11 11l8-8M16 6l3 3"/>',
  chip:'<rect x="6" y="6" width="12" height="12" rx="2"/><path d="M9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4"/>',
};
const DEFS='<svg width="0" height="0" style="position:absolute"><defs>'+Object.entries(P).map(([k,v])=>`<symbol id="i-${k}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${v}</symbol>`).join('')
  +'<marker id="arr" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse"><path d="M0,0 L10,5 L0,10 z" fill="var(--arrow)"/></marker></defs></svg>';
const ic=(name,c)=>`<div class="ic" style="background:var(--${c}-soft);color:var(--${c})"><svg><use href="#i-${name}"/></svg></div>`;
const head=(name,c,title,note)=>`<div class="sec-h"><div class="ico" style="background:var(--${c}-soft);color:var(--${c})"><svg><use href="#i-${name}"/></svg></div><div><h3>${title}</h3><div class="note">${note}</div></div></div>`;
const use=(name,x,y,s,c)=>`<use href="#i-${name}" x="${x}" y="${y}" width="${s}" height="${s}" style="color:var(--${c})"/>`;
const box=(x,y,w,h,fill,stroke)=>`<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="12" fill="var(--${fill})" stroke="var(--${stroke})"/>`;
const arrow=(x1,y1,x2,y2)=>`<path d="M${x1},${y1} L${x2},${y2}" stroke="var(--arrow)" stroke-width="2" marker-end="url(#arr)"/>`;

const TREE=(x,y,rows)=>rows.map(([a,b,hot],i)=>`${hot?`<rect x="${x-8}" y="${y+i*25-16}" width="282" height="23" rx="6" fill="var(--teal-soft)"/>`:''}<text class="mono" x="${x}" y="${y+i*25}" style="fill:var(--${hot?'teal':'faint'});font-weight:700">${a}</text><text class="mono" x="${x+32}" y="${y+i*25}" style="fill:var(--text)">${b}</text>`).join('');
const CARDS={
// Numbers: tests/bench.py on an M1 Pro (set + observe), size of the stripped release binary.
hero:()=>`<section style="background:linear-gradient(135deg,var(--teal-soft),var(--blue-soft))">
  <h1>quietclick</h1>
  <div style="font-size:17px;color:var(--muted);margin-bottom:16px">Let an AI agent use your Mac apps in the background, while you keep the mouse and keyboard.</div>
  <svg class="ill" viewBox="0 0 910 200" role="img">
    <text class="t3" x="0" y="14">THE AGENT READS TEXT, NOT PIXELS</text>
    ${box(0,28,300,164,'soft','line')}${TREE(18,58,[['e0','Window "Untitled"'],['e1','Button "Bold"'],['e2','Button "Share"'],['e3','TextArea [ ]',1],['e4','Button "Save"']])}
    ${arrow(306,110,346,110)}
    <text class="t3" x="354" y="14">SEVERAL STEPS PER CALL</text>
    ${[['focus','e3','blue'],['type','"Hello"','blue'],['press','e4','blue']].map(([a,b,c],i)=>`${box(354,28+i*58,220,48,'soft','line')}<text class="mono" x="370" y="${57+i*58}" style="fill:var(--${c});font-size:13px;font-weight:700">${a}</text><text class="mono" x="430" y="${57+i*58}" style="fill:var(--text);font-size:13px">${b}</text>`).join('')}
    ${arrow(580,110,620,110)}
    <text class="t3" x="628" y="14">YOU KEEP WORKING</text>
    <g opacity=".55">${box(690,28,212,100,'card','line')}<path d="M690,52 h212" stroke="var(--line)"/><text class="t2" x="704" y="45">Untitled</text><text x="790" y="100" style="fill:var(--teal);font-size:15px;font-weight:700">Hello</text></g>
    ${box(628,74,226,118,'soft','teal')}<path d="M628,100 h226" stroke="var(--line)"/><text class="t1" x="644" y="93" style="font-size:12.5px">Your window, in front</text>
    <text class="t2" x="644" y="128">keyboard focus stays here</text><text class="t2" x="644" y="150">the mouse does not move</text>
    <path d="M806,142 l0,24 l6,-6 l5,11 l5,-2 l-5,-11 l9,0 z" fill="var(--text)" stroke="var(--soft)" stroke-width="1.5"/>
  </svg>
  <div class="grid g4" style="margin-top:14px">
    <div class="stat"><div class="v" style="color:var(--teal)">72 ms</div><div class="l">to fill a field and read the window back (M1 Pro, sample app)</div></div>
    <div class="stat"><div class="v">0.6 MB</div><div class="l">one Rust binary, no runtime to install</div></div>
    <div class="stat"><div class="v">0</div><div class="l">network requests made by quietclick</div></div>
    <div class="stat"><div class="v" style="color:var(--violet)">MCP</div><div class="l">works with any client that starts stdio servers</div></div>
  </div>
</section>`,

features:()=>{const f=[
  ['window','teal','Works in the background',['Press, type, paste, click, scroll','The app does not come to the front','Web pages in Chrome too']],
  ['queue','blue','Many steps, one call',['Fill, press, wait for text, continue','Returns the new tree at the end','<code>wait_for</code> instead of guessing delays']],
  ['chat','violet','Checks what it typed',['Reads the field back after typing','Says so when it cannot tell','Refuses to type when the target is unclear']],
  ['shield','red','Stops for a human',['Captcha and verification screens','Sends you a notification','Never tries to get past them']],
  ['gauge','amber','Slow where it matters',['Paced on sites that lock accounts','At most 40 steps a minute there','Full speed everywhere else']],
  ['image','green','Pictures when needed',['<code>frame</code>: live JPEG of one window','<code>shot</code>: PNG, even if covered','For games and canvas apps']],
];return `<section>
  ${head('puzzle','teal','What you get','')}
  <div class="grid g3">${f.map(([i,c,t,rows])=>`<div class="sc">${ic(i,c)}<h3>${t}</h3><ul>${rows.map(r=>`<li>${r}</li>`).join('')}</ul></div>`).join('')}</div>
</section>`;},

install:()=>`<section>
  ${head('rocket','teal','Set up in 3 steps','Apple silicon Mac.')}
  <div class="grid g3">
    <div class="sc"><span class="num">1</span>${ic('download','blue')}<h3>Get the binary</h3><ul><li>Download the zip from <b>Releases</b></li><li>or build it: <code>cargo install --path .</code></li></ul></div>
    <div class="sc"><span class="num">2</span>${ic('plug','violet')}<h3>Add it to your client</h3><ul><li>Claude Code: <code>claude mcp add</code></li><li>Others: a stdio server, no arguments</li></ul></div>
    <div class="sc you"><span class="num">3</span>${ic('key','amber')}<h3>Allow it</h3><ul><li>Privacy &amp; Security → <b>Accessibility</b></li><li>for the app that starts quietclick</li></ul></div>
  </div>
</section>`,

how:()=>`<section>
  ${head('chip','blue','How a step reaches the app','It tries the quietest way first and only moves the real mouse when asked to.')}
  <svg class="ill" viewBox="0 0 910 216" role="img">
    ${box(0,60,190,96,'soft','line')}${use('chat',14,74,24,'violet')}<text class="t1" x="46" y="92">MCP client</text><text class="t2" x="14" y="120">act: list of steps</text><text class="t2" x="14" y="140">ids from observe</text>
    ${arrow(190,108,232,108)}
    ${box(236,60,190,96,'teal-soft','teal')}${use('shield',250,74,24,'teal')}<text class="t1" x="282" y="92">quietclick</text><text class="t2" x="250" y="120">same element as before?</text><text class="t2" x="250" y="140">captcha on screen? stop</text>
    <path d="M426,108 H456 M456,34 V182" stroke="var(--arrow)" stroke-width="2" fill="none"/>
    ${arrow(456,34,486,34)}${arrow(456,108,486,108)}${arrow(456,182,486,182)}
    ${box(490,2,420,64,'soft','line')}<text class="t1" x="506" y="28">Accessibility action</text><text class="t2" x="506" y="49">buttons, menus, fields, rows. Background.</text>
    ${box(490,76,420,64,'soft','line')}<text class="t1" x="506" y="102">Events sent to the window</text><text class="t2" x="506" y="123">keys and clicks for web pages and custom views. Background.</text>
    ${box(490,150,420,64,'amber-soft','amber')}<text class="t1" x="506" y="176">Real mouse and keyboard</text><text class="t2" x="506" y="197">only with global:true, and only if the app is in front</text>
  </svg>
</section>`,
};

function chrome(){
  for(const c of ['/Applications/Google Chrome.app/Contents/MacOS/Google Chrome','/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge','/usr/bin/google-chrome','/usr/bin/chromium'])if(fs.existsSync(c))return c;
  throw new Error('Google Chrome or Edge is required');
}
const TRIM=`import sys
from PIL import Image
im=Image.open(sys.argv[1]).convert("RGB");w,h=im.size;px=im.load();bg=px[w-2,h-2]
b=h
while b>1 and all(px[x,b-1]==bg for x in range(0,w,5)):b-=1
im.crop((0,0,w,min(h,b+16))).save(sys.argv[1],optimize=True)`;

const root=path.join(__dirname,'..','..');const out=path.join(root,'docs','images');
const tmp=fs.mkdtempSync(path.join(os.tmpdir(),'quietclick-cards-'));const exe=chrome();
for(const name of (process.argv.slice(2).length?process.argv.slice(2):Object.keys(CARDS)))for(const theme of ['light','dark']){
  const html=path.join(tmp,`${name}-${theme}.html`);
  fs.writeFileSync(html,`<!doctype html><html${theme==='dark'?' class="dark"':''}><head><meta charset="utf-8"><style>${CSS}</style></head><body>${DEFS}${CARDS[name]()}</body></html>`);
  const png=path.join(out,`card-${name}-${theme}.png`);
  execFileSync(exe,['--headless=new','--disable-gpu','--hide-scrollbars','--force-device-scale-factor=2','--window-size=976,1400','--screenshot='+png,'file://'+html],{stdio:'ignore',timeout:60000});
  execFileSync('python3',['-c',TRIM,png]);console.log(path.relative(root,png));
}
fs.rmSync(tmp,{recursive:true,force:true});
