// Ephemeral UI coordinates only. Content and authority always come from GET.
((lifetime) => {
 const catalogue=document.querySelector('#works[data-catalogue-route]');
 if(!catalogue)return;
 const route=()=>new URL(catalogue.dataset.catalogueRoute,location.href).href;
 const storageKey='volicord:work-list-positions';
 const state=()=>history.state&&typeof history.state==='object'?history.state:{};
 const main=catalogue.closest('main');
 let restoreSequence=0,focusRevision=0;
 lifetime.on(document,'focusin',event=>{
  if(event.target!==main&&event.target!==document.body)focusRevision++;
 });
 const controls=catalogue.querySelector('.catalog-controls');
 if(controls){
  catalogue.dataset.queryEnhanced='true';
  lifetime.on(controls,'input',event=>{
   if(event.target.matches('[data-search-max-bytes]'))checkCatalogueSearch(controls);
  });
  lifetime.on(controls,'change',event=>{
   if(event.target.matches('select[name=sort]'))controls.requestSubmit();
  });
 }
 const shape=value=>value&&typeof value.route==='string'&&value.route.length<4096&&typeof value.id==='string'&&/^row-[0-9a-f]{32}$/.test(value.id)&&Number.isFinite(value.top)&&Math.abs(value.top)<100000&&Number.isFinite(value.y)&&value.y>=0&&value.y<100000000;
 const valid=value=>shape(value)&&value.route===route();
 function positions(){try{const data=JSON.parse(sessionStorage.getItem(storageKey)||'[]');return Array.isArray(data)?data.filter(shape).slice(-24):[];}catch{return [];}}
 function save(row){
  const position={route:route(),id:row.id,top:row.getBoundingClientRect().top,y:scrollY};
  history.replaceState({...state(),workListPosition:position},'');
  try{const saved=positions().filter(p=>p.route!==position.route);saved.push(position);sessionStorage.setItem(storageKey,JSON.stringify(saved.slice(-24)));}catch{}
 }
 lifetime.on(catalogue,'click',event=>{
  const row=event.target.closest('a.work-row');
  if(row&&event.button===0&&!event.metaKey&&!event.ctrlKey&&!event.shiftKey&&!event.altKey)save(row);
 });
 function restore(){
  const sequence=++restoreSequence,href=location.href,revision=focusRevision;
  const own=state().workListPosition;
  const target=location.hash.slice(1);
  const saved=valid(own)&&(!target||target===own.id)?own:positions().find(p=>valid(p)&&p.id===target);
  if(!valid(saved))return;
  const results=catalogue.querySelector('[data-catalogue-results]');
  const row=results&&document.getElementById(saved.id);
  const apply=()=>{
   if(sequence!==restoreSequence||location.href!==href||!valid(saved)||!results?.isConnected||
      results.getAttribute('aria-busy')!=='false')return;
   const active=document.activeElement;
   if(active!==row&&(revision!==focusRevision||active!==document.body&&active!==main))return;
   if(!row){
    const status=results.querySelector('[role=status]');
    if(status){status.tabIndex=-1;status.focus({preventScroll:true});}
    return;
   }
   if(!row.matches('.work-row')||!results.contains(row))return;
   window.scrollTo(0,saved.y);
   window.scrollBy(0,row.getBoundingClientRect().top-saved.top);
   row.focus({preventScroll:true});row.dataset.returnSelected='true';
  };
  Promise.resolve(document.fonts?.ready).then(()=>lifetime.frame(()=>lifetime.frame(apply)));
 }
 restore();
 lifetime.on(window,'pageshow',event=>{
  // Revalidate authority instead of reviving a previous page's cached summaries.
  if(event.persisted){location.reload();return;}
  restore();
 });
 // Fragment history within a restored list keeps its scoped selected row.
 lifetime.on(window,'popstate',restore);
 lifetime.on(document,'viewer:catalogue-results',restore);
})(readerLifetime);
