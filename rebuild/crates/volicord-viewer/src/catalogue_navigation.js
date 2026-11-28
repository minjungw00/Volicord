// Ephemeral UI coordinates only. Content and authority always come from GET.
((lifetime) => {
 const catalogue=document.querySelector('#works[data-catalogue-route]');
 if(!catalogue)return;
 const route=()=>new URL(catalogue.dataset.catalogueRoute,location.href).href;
 const storageKey='volicord:work-list-positions';
 const state=()=>history.state&&typeof history.state==='object'?history.state:{};
 const main=catalogue.closest('main');
 let restoreSequence=0,focusRevision=0,markedRow=null;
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
 const rowId=/^row-[0-9a-f]{32}$/;
 const shape=value=>value&&typeof value.route==='string'&&value.route.length<4096&&typeof value.id==='string'&&rowId.test(value.id)&&Number.isFinite(value.top)&&Math.abs(value.top)<100000&&Number.isFinite(value.y)&&value.y>=0&&value.y<100000000;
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
  const sequence=++restoreSequence,href=location.href,revision=focusRevision,appliedRoute=route();
  const own=state().workListPosition;
  const target=location.hash.slice(1);
  const exactTarget=rowId.test(target)?target:null;
  const valid=value=>shape(value)&&value.route===appliedRoute;
  const saved=valid(own)&&(!target||target===own.id)?own:positions().find(p=>valid(p)&&p.id===exactTarget);
  const id=exactTarget||saved?.id;
  const results=catalogue.querySelector('[data-catalogue-results]');
  const apply=()=>{
   if(sequence!==restoreSequence||location.href!==href||route()!==appliedRoute||!results?.isConnected||
      results.getAttribute('aria-busy')!=='false')return;
   const candidate=id&&document.getElementById(id);
   const row=candidate?.matches('a.work-row')&&results.contains(candidate)?candidate:null;
   if(markedRow&&markedRow!==row)delete markedRow.dataset.returnSelected;
   markedRow=row;
   if(row)row.dataset.returnSelected='true';
   if(!id)return;
   const active=document.activeElement;
   if(active!==row&&(revision!==focusRevision||active!==document.body&&active!==main))return;
   if(!row){
    const status=results.querySelector('[role=status]');
    if(status){status.tabIndex=-1;status.focus({preventScroll:true});}
    return;
   }
   if(saved){
    window.scrollTo(0,saved.y);
    window.scrollBy(0,row.getBoundingClientRect().top-saved.top);
   }else if(active!==row)row.scrollIntoView({block:'start'});
   row.focus({preventScroll:true});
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
 lifetime.on(window,'hashchange',restore);
 lifetime.on(document,'viewer:catalogue-results',restore);
})(readerLifetime);
