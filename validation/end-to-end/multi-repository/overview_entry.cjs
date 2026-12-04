// Technical entry observation, never a substitute for the frozen comprehension
// questions or an isolated/human reading. Call only after the initial screenshot.
async function observeOverview(figure, diagram, {revealed=false}={}) {
  const nodes=(diagram.meaning.nodes||diagram.meaning.participants).map(n=>n.id);
  return figure.evaluate((figure,{nodes,revealed})=>{
    const errors=[];
    const actions=window.__overviewEntryInteractions?.get(figure)||[];
    const initialInteractions=actions.slice(revealed&&actions[0]==='graphical disclosure'?1:0);
    if(initialInteractions.length)errors.push('orientation was assisted before its initial observation');
    const visible=n=>{
      if(!n)return false;
      for(let p=n;p&&p!==figure.parentElement;p=p.parentElement){
        const s=getComputedStyle(p);
        if(s.display==='none'||s.visibility==='hidden'||Number(s.opacity)<.5)return false;
        if(p.tagName==='DETAILS'&&!p.open&&!p.querySelector(':scope > summary')?.contains(n))return false;
      }
      const b=n.getBoundingClientRect();return b.width>0&&b.height>0;
    };
    const svg=figure.querySelector(':scope > .diagram-full-view svg.connected-overview');const viewport=svg?.closest('.diagram-viewport');
    const caption=figure.querySelector('figcaption');
    if(!visible(caption)||!caption.textContent.trim())errors.push('entry purpose absent');
    const narrow=innerWidth<=560;
    if(narrow&&!revealed){
      const reading=figure.querySelector(':scope > .diagram-narrow-reading');
      const visual=figure.querySelector(':scope > .diagram-full-view');
      const disclosure=figure.querySelector(':scope > .diagram-visibility [data-diagram-visibility]');
      if(!visible(reading)||!reading.textContent.trim()||!visual||
        !(reading.compareDocumentPosition(visual)&Node.DOCUMENT_POSITION_FOLLOWING))errors.push('linear diagram reading absent or out of order');
      if(!visible(disclosure)||disclosure.disabled||disclosure.tabIndex<0||disclosure.getAttribute('aria-controls')!==visual?.id)errors.push('keyboard graphical disclosure absent');
      if(!svg)errors.push('connected map absent');
      if(visible(svg)||disclosure?.checked)errors.push('graphical diagram open before disclosure');
      return {errors,initialInteractions,presentation:'linear'};
    }
    if(!visible(svg))errors.push('connected map hidden or absent');
    const travel={horizontal:!!viewport&&viewport.scrollWidth>viewport.clientWidth+1,vertical:!!viewport&&viewport.scrollHeight>viewport.clientHeight+1};
    // Travel is observed, not a reading failure or a substitute for comprehension.
    if((travel.horizontal||travel.vertical)&&!(viewport?.getAttribute('aria-label')?.trim()&&viewport.tabIndex>=0))errors.push('navigation missing for spatial reading');
    const bounds=viewport?.getBoundingClientRect();
    const inViewport=n=>{if(!visible(n))return false;const b=n.getBoundingClientRect();return !bounds||(b.right>bounds.left&&b.left<bounds.right&&b.bottom>bounds.top&&b.top<bounds.bottom);};
    if(!nodes.some(id=>[...document.getElementById(figure.id+'-'+id)?.querySelectorAll('text')||[]].some(inViewport))&&!visible(figure.querySelector('a[data-diagram-start]')))errors.push('readable starting element absent');
    const labelsOutsideEntry=[];
    const widthFitEntry=svg?.classList.contains('spatial-world')&&window.innerWidth>760&&bounds;
    for(const id of nodes){
      const anchor=document.getElementById(figure.id+'-'+id);
      if(!anchor||![...anchor.querySelectorAll('text')].some(visible))errors.push('node not in visible map: '+id);
      if(widthFitEntry){
        const label=anchor?.querySelector('.diagram-node-label');
        const b=label?.getBoundingClientRect();
        if(!visible(label)||b.left<bounds.left-1||b.right>bounds.left+viewport.clientWidth+1)labelsOutsideEntry.push(id);
      }
    }
    if(labelsOutsideEntry.length)errors.push('node labels cut off horizontally at entry: '+labelsOutsideEntry.join(', '));
    const glyphs=[...svg?.querySelectorAll('text tspan')||[]].filter(visible);
    // getScreenCTM accounts for CSS/SVG transforms, including miniature maps.
    let belowReadingSize=0;
    for(const g of glyphs){const m=g.getScreenCTM();const size=parseFloat(getComputedStyle(g).fontSize)*Math.hypot(m.a,m.b);if(size<(g.closest('.diagram-node-kind,.diagram-label-support')?11.9:g.closest('.relation-wording,.diagram-condition,.world-support,.world-identifier')?12.9:15.9))belowReadingSize++;}
    const native=figure.querySelector('.native-diagram-controls');
    const nativeFit=visible(native)&&native.querySelector('[data-native-scale=auto]')?.checked&&['read','full'].every(scale=>{const input=native.querySelector('[data-native-scale='+scale+']');return input&&!input.disabled&&visible(input.closest('label'));});
    const fitOrientation=svg?.classList.contains('spatial-world')&&((visible(figure.querySelector('[data-diagram-action=reset]'))&&visible(figure.querySelector('[data-diagram-action=in]')))||nativeFit);
    if(belowReadingSize&&!fitOrientation)errors.push('essential text scaled below native reading size');
    if(!glyphs.length)errors.push('no rendered labels');
    const controls=figure.querySelector('.diagram-controls');
    const claims=[...figure.querySelectorAll('.diagram-claim')].filter(visible);
    if(claims.length)errors.push('detail selected before orientation');
    const b=svg?.getBoundingClientRect();
    if(svg&&controls&&visible(controls)){
      const c=controls.getBoundingClientRect();
      // The camera can scroll blank world bounds beneath its controls. Check
      // actual rendered wording/cards rather than the SVG canvas rectangle.
      const covered=[...svg.querySelectorAll('text,.participant-box,.edge-key,.message-label')].filter(inViewport).some(n=>{
        const r=n.getBoundingClientRect();return Math.min(c.right,r.right,bounds?.right??Infinity)-Math.max(c.left,r.left,bounds?.left??-Infinity)>1&&Math.min(c.bottom,r.bottom,bounds?.bottom??Infinity)-Math.max(c.top,r.top,bounds?.top??-Infinity)>1;
      });
      if(covered)errors.push('figure controls obscure the map');
    }
    return {errors,presentation:'graphical',readable_entry:belowReadingSize===0,belowReadingSize,fit_orientation:!!fitOrientation,labelsOutsideEntry,initialInteractions,travel,nodes:nodes.length,renderedGlyphRuns:glyphs.length,canvas:b?{width:b.width,height:b.height}:null,scroll:{pageY:scrollY,left:viewport?.scrollLeft,top:viewport?.scrollTop},classification:'technical supporting observation; comprehension assessment remains separate'};
  },{nodes,revealed});
}

async function revealGraphicalDiagram(figure) {
  const toggle=figure.locator(':scope > .diagram-visibility [data-diagram-visibility]');
  if(!await toggle.isVisible()||await toggle.isChecked())return;
  await toggle.focus();
  await toggle.press('Space');
  await figure.locator(':scope > .diagram-full-view svg.connected-overview').waitFor({state:'visible'});
}

async function observeFigureEntry(figure,diagram) {
  const entry=await observeOverview(figure,diagram);
  if(entry.errors.length||entry.presentation==='graphical')return entry;
  await revealGraphicalDiagram(figure);
  const graphical=await observeOverview(figure,diagram,{revealed:true});
  return {...entry,graphical,errors:graphical.errors};
}
module.exports={observeOverview,observeFigureEntry,revealGraphicalDiagram};

function entryObserver() {
    // Reinstalling observation must never erase an earlier disclosure/selection.
    if (window.__overviewEntryObserverInstalled) return;
    window.__overviewEntryObserverInstalled=true;
    const interactions=new WeakMap();
    window.__overviewEntryInteractions=interactions;
    const record=(figure,action)=>interactions.set(figure,[...(interactions.get(figure)||[]),action]);
    document.addEventListener('click',event=>{
      const figure=event.target.closest('.admitted-diagram');
      if(!figure)return;
      if(event.target.matches('[data-diagram-visibility]'))record(figure,'graphical disclosure');
      else if(event.target.closest('a,button,summary,.native-diagram-controls label'))record(figure,'figure selection/control');
    },{capture:true});
    new MutationObserver(records=>{
      for(const mutation of records){const n=mutation.target;
        const figure=n.closest('.admitted-diagram');
        if(figure&&((n.matches('details')&&mutation.attributeName==='open')||
           (n===figure&&n.classList.contains('diagram-expanded')&&mutation.attributeName==='class')))record(figure,'figure disclosure/geometry changed');
      }
    }).observe(document,{subtree:true,attributes:true,attributeFilter:['open','class']});
}
async function installEntryObserver(page) {
  // Register before navigation so ordinary page scripts cannot perform the
  // missing orientation step before the test starts watching. evaluate also
  // supports the current document and native no-script diagnostic inspection.
  await page.addInitScript(entryObserver);
  await page.evaluate(entryObserver);
}
module.exports.installEntryObserver=installEntryObserver;
