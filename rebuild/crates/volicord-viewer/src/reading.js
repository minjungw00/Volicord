// Presentation and exact same-origin retained citation reads only. No writes.
((lifetime, modal) => {
  document.body.dataset.readerEnhanced='true';
  const diagramReturns = new Map();
  const sourceReturns = new Map();
  let navigationSequence = 0;
  const remember = (map, value) => {
    const token = readerNavigationScope+':'+String(++navigationSequence);
    map.set(token, value);
    if (map.size > 128) map.delete(map.keys().next().value);
    return token;
  };
  let navigatingState = null;
  const state = () => navigatingState || (history.state && typeof history.state === 'object' ? history.state : {});
  function navigate(hash, next = state()) {
    // Native fragment navigation updates :target as well as URL/history.
    // pushState alone leaves CSS targeting a previously selected element.
    // A native fragment setter can dispatch popstate before replaceState.
    // Those handlers need this activation's context, not the previous entry's.
    const previous = navigatingState;
    navigatingState = next;
    try {
      if (location.hash !== hash) location.hash = hash;
      history.replaceState(next,'');
      apply();
    } finally { navigatingState = previous; }
    lifetime.frame(apply);
  }
  const narrow = matchMedia('(max-width:1199px)');
  let lastAppliedHash = null;
  const ko = document.documentElement.lang === 'ko';
  const fragment=()=>resolveReaderFragment(location.hash,evidence.targets);
  function withholdPublication(publication, reason) {
    // A citation failure invalidates all dependent meaning, not just its file.
    // Retain opaque return positions, but no hidden code, prose or alternatives.
    // Return memories contain DOM references; release affected detached nodes
    // as well as the visible regions and the original-code buffers below.
    citations.forgetPublication(publication);
    for(const memory of [diagramReturns,sourceReturns]){
      for(const [token,prior] of memory){
        if(prior.camera?.publication===publication||[prior.trigger,prior.figure,prior.viewport].some(node=>node?.closest?.('[data-reader-publication]')?.dataset.readerPublication===publication))memory.delete(token);
      }
    }
    figures.forgetPublication(publication);
    for(const pane of document.querySelectorAll('.appendix'))if([...pane.querySelectorAll(':scope > [data-reader-publication]')].some(region=>region.dataset.readerPublication===publication))pane.setAttribute('aria-label',ko?'근거를 사용할 수 없습니다':'Evidence unavailable');
    for (const region of document.querySelectorAll('[data-reader-publication]')) {
      if (region.dataset.readerPublication !== publication || !region.isConnected) continue;
      region.classList.remove('diagram-expanded');
      region.removeAttribute('data-citation-binding');
      const ids=[...region.querySelectorAll('[id]')].map(n=>n.id);
      const back=region.matches('.source-point') ? region.querySelector('a.return')?.cloneNode(true) : null;
      const notice=document.createElement('p'); notice.setAttribute('role','status');
      notice.className='publication-unavailable';
      notice.textContent=reason+' '+(ko?'현재 문서를 다시 여세요.':'Reopen the current document.');
      const placeholders=ids.map(id=>{const n=document.createElement('span');n.id=id;n.tabIndex=-1;return n;});
      region.replaceChildren(...(back?[back]:[]),notice,...placeholders);
      for(const attribute of ['aria-label','aria-labelledby','title'])region.removeAttribute(attribute);
      if(region.matches('.source-point'))region.setAttribute('aria-label',ko?'출판물을 이용할 수 없습니다':'Publication unavailable');
      region.dataset.unavailable='true';
    }
    for (const preview of document.querySelectorAll('[data-metadata-preview-publication]')) {
      if (preview.dataset.metadataPreviewPublication === publication) {
        preview.replaceChildren();
        preview.hidden = true;
      }
    }
    outline.updateCue();
  }
  const comparisonTemplate = document.querySelector('template[data-live-comparison-copy]');
  const comparisonCopy = new Map(Array.from(comparisonTemplate?.content.children ?? [], node => [
    node.dataset.comparisonState, {status:node.dataset.status, detail:node.dataset.detail}
  ]));
  function updateComparison(publication, basis) {
    const state = basis?.repository_comparison;
    const copy = comparisonCopy.get(state);
    if (!copy) return;
    for(const point of document.querySelectorAll('.source-point')){
      if(point.dataset.readerPublication!==publication)continue;
      const note=point.querySelector('[data-evidence-comparison]');if(note)note.textContent=copy.detail;
    }
    for (const region of document.querySelectorAll('.applicability')) {
      if (region.dataset.readerPublication !== publication) continue;
      region.dataset.comparisonState = state;
      region.querySelector('[data-comparison-label]').textContent = copy.status;
      const preview = region.closest('.publication-metadata')?.querySelector('[data-preview-comparison]');
      if (preview) preview.textContent = copy.status;
      const metadata = region.closest('.reading-metadata');
      metadata.querySelector('.comparison-detail').textContent = copy.detail;
      const time = metadata.querySelector('[data-comparison-time]');
      if (time) {
        const raw=basis.checked_at_unix_micros;
        const exact=Number.isSafeInteger(raw),date=exact?new Date(Math.floor(raw/1000)):null;
        const valid=date&&Number.isFinite(date.getTime())&&date.getUTCFullYear()>=1&&date.getUTCFullYear()<=9999;
        time.replaceChildren();
        if(valid){
          const value=document.createElement('time');
          value.dateTime=date.toISOString().slice(0,19)+'Z';
          value.dataset.recordedAt=String(raw);
          value.textContent=date.toISOString().slice(0,16).replaceAll('-','.').replace('T',' ')+' UTC';
          time.append(value);
        } else time.textContent=ko?'날짜 확인 불가':'Date unavailable';
      }
    }
  }
  let shell=null;
  const outline=createReaderOutline({lifetime,navigate,closeDrawer:()=>shell?.closeForContents()});
  shell=createReaderShell({lifetime,modal,contents:outline,navigatePage});
  const figures=createReaderFigures({lifetime,modal});
  const sourceSelection=createReaderSourceSelection({narrow,outline,modal,figures,ko,state,sourceReturns});
  const citations=createCitationReader({lifetime,isSelected:point=>sourceSelection.current()===point,
    selectedSource:()=>sourceSelection.current()?.dataset.sourceId,withholdPublication,updateComparison});
  const evidence=createReaderEvidence({lifetime,navigate,state});
  const returns=createReaderReturns({lifetime,figures,sourceIsSelected:()=>!!sourceSelection.current(),state,diagramReturns});
  const fragmentNotice = document.createElement('p');
  fragmentNotice.className = 'fragment-unavailable';
  fragmentNotice.setAttribute('role', 'status');
  fragmentNotice.hidden = true;
  fragmentNotice.textContent = ko ? '이 문단 링크는 현재 문서에서 사용할 수 없습니다. 목차에서 현재 내용을 선택하세요.'
    : 'This section link is unavailable in the current document. Choose a current section from the TOC.';
  document.querySelector('main')?.prepend(fragmentNotice);
  function apply() {
    const {target,origin:diagramOrigin} = fragment();
    const navigationChanged = lastAppliedHash !== location.hash;
    lastAppliedHash = location.hash;
    fragmentNotice.hidden = !location.hash || !!target;
    revealReaderFragment(target,diagramOrigin);
    if (navigationChanged && target?.matches('h2,h3')) {
      target.focus({preventScroll:true});lifetime.frame(()=>target.scrollIntoView({block:'start'}));
    }
    const {point,restoredSource}=sourceSelection.apply(target,diagramOrigin,{
      citations,evidence,restoreSourceFocus:returns.restoreSourceFocus
    });
    if(!point&&!restoredSource&&navigationChanged&&target?.matches('.diagram-claim')){
      returns.restoreDiagramClaim(target);
    }
    if(!point&&target?.matches('.diagram-element'))returns.restoreDiagramElement(target,navigationChanged);
  }
  lifetime.on(window,'popstate',()=>{
    if (!location.hash) {
      const prior=diagramReturns.get(state().diagramBack);
      if(prior?.trigger?.isConnected) {prior.trigger.focus({preventScroll:true});window.scrollTo(0,prior.y);}
    }
  });
  lifetime.on(document,'focusin',event=>{
    const element=event.target.closest?.('a.diagram-element');
    if(element && diagramReturns.get(state().diagramReturn)?.element !== element.id) element.scrollIntoView({block:'nearest',inline:'nearest'});
  });
  function openEvidence(link, trigger=link, activation=null) {
    outline.close();
    const figure=trigger.closest('.admitted-diagram'),viewport=trigger.closest('.diagram-viewport')||figure?.querySelector('.diagram-viewport');
    const token=remember(sourceReturns,{camera:activation?.camera??figures.capture(figure,trigger.matches('.diagram-element')?trigger.id:null),claim:link.dataset.origin,trigger,y:activation?.y??scrollY,triggerTop:activation?.triggerTop??trigger.getBoundingClientRect().top,figure,figureLeft:activation?.figureLeft??figure?.scrollLeft,figureTop:activation?.figureTop??figure?.scrollTop,viewport,left:activation?.left??viewport?.scrollLeft,top:activation?.top??viewport?.scrollTop});
    figures.suspend(figure);
    const next={...state(),sourceReturn:token};
    history.replaceState({...state(),sourceBack:token},'');
    const hash=link.getAttribute('href')+(link.closest('.diagram-claim')?'!'+link.dataset.origin:'');
    const repeated=location.hash===hash;navigate(hash,next);
    // Width reflow must not let scroll anchoring move the reading page behind
    // its evidence window. Restore the captured page position after layout.
    lifetime.frame(()=>{
      const prior=sourceReturns.get(token);
      if(prior&&state().sourceReturn===token&&fragment().target?.matches('.source-point'))window.scrollTo(0,prior.y);
    });
    const selected=sourceSelection.current();
    if(repeated&&selected)citations.read(selected);
  }
  lifetime.on(document,'click', event => {
    // Modified links belong to native navigation (new tab/window/download).
    // They must not select, close, focus or scroll this reading context.
    const plainLink = event.button === 0 && !event.ctrlKey && !event.metaKey && !event.shiftKey && !event.altKey;
    const diagramLink=event.target.closest('a.diagram-element,a.diagram-text-link');
    if (diagramLink) {
      const id=diagramLink.matches('.diagram-element')?diagramLink.id:diagramLink.dataset.element;
      const element=document.getElementById(id);const viewport=element?.closest('.diagram-viewport');
      if (viewport && plainLink) {
        event.preventDefault();
        const figure=viewport.closest('.admitted-diagram');
        const claim=[...figure.querySelectorAll('.diagram-claim')].find(n=>n.getClientRects().length);
        const token=remember(diagramReturns,{camera:figures.capture(figure,id),element:id,trigger:element,x:scrollX,y:scrollY,left:viewport.scrollLeft,top:viewport.scrollTop,
          claim:claim?.id || null,figureLeft:figure.scrollLeft,figureTop:figure.scrollTop,
          triggerTop:element.getBoundingClientRect().top,keepFigure:diagramLink.matches('.diagram-element')||!!diagramLink.dataset.descriptionStep,descriptionStep:diagramLink.dataset.descriptionStep||null});
        const next={...state(),diagramReturn:token};
        // Both the native Back destination and the new selected claim retain
        // this activation, even if a later activation uses the same element.
        history.replaceState({...state(),diagramBack:token},'');
        navigate(diagramLink.getAttribute('href'),next);
      }
    }
    const diagramReturn=event.target.closest('a.diagram-return');
    if (diagramReturn && plainLink) {
      event.preventDefault();
      navigate(diagramReturn.getAttribute('href'));
    }
    const button = event.target.closest('button.citation-read');
    if (button) citations.read(citations.pointFor(button), Number(button.dataset.nextOffset || 0));
    const range=event.target.closest('.point-others a');
    if(range&&plainLink){
      event.preventDefault();range.closest('.range-selector')?.removeAttribute('open');
      const claim=fragment().origin;const scope=claim&&document.getElementById(claim);
      const bound=scope&&[...scope.querySelectorAll('a.evidence-link')].find(a=>document.getElementById(a.hash.slice(1))?.dataset.selectedPoint===range.hash.slice(1)||a.getAttribute('href')===range.getAttribute('href'));
      navigate((bound?bound.getAttribute('href'):range.getAttribute('href'))+(bound?'!'+claim:''));
    }
    const codeReturn=event.target.closest('.source-point a.return');
    if (codeReturn && plainLink) {
      event.preventDefault();navigate(codeReturn.getAttribute('href'));
    }
    const link = event.target.closest('a.evidence-link');
    if (link && plainLink) {
      event.preventDefault();
      const claim=link.closest('.diagram-claim');
      const element=claim&&document.getElementById(claim.dataset.element);
      const prior=element&&diagramReturns.get(state().diagramReturn);
      // Source inspection is explicit after local explanation selection. Keep
      // the exact diagram origin/camera as the return even across range changes.
      if(element?.closest('.admitted-diagram')===claim?.closest('.admitted-diagram')&&element){
        openEvidence(link,element,prior?.element===element.id?prior:null);
      } else openEvidence(link);
    }
  });
  lifetime.on(document,'keydown',event=>{
    const selected=sourceSelection.current();
    if(!event.defaultPrevented&&event.key==='Escape'&&selected){event.preventDefault();selected.querySelector('a.return')?.click();}
  });
  lifetime.on(window,'hashchange', apply);
  lifetime.on(document,'viewer:catalogue-results', apply);
  lifetime.on(window,'popstate', () => {apply();lifetime.frame(()=>{if(fragment().target?.matches('.diagram-element')) apply();});});
  lifetime.on(narrow,'change', apply);
  const evidenceBackdrop=document.createElement('button');evidenceBackdrop.className='evidence-backdrop';evidenceBackdrop.type='button';evidenceBackdrop.tabIndex=-1;evidenceBackdrop.hidden=true;evidenceBackdrop.setAttribute('aria-label',ko?'근거 닫기':'Close evidence');document.body.append(evidenceBackdrop);
  lifetime.on(evidenceBackdrop,'click',()=>sourceSelection.current()?.querySelector('a.return')?.click());
  lifetime.on(window,'pagehide',event=>{citations.cancel();if(!event.persisted)lifetime.dispose();});
  lifetime.on(window,'pageshow',event=>{if(event.persisted){citations.expire();sourceSelection.invalidateFocus();apply();}});
  lifetime.cleanup(()=>{
    const nativeHash=location.hash.split('!')[0];
    if(!navigatePage&&fragment().target&&nativeHash!==location.hash)location.replace(nativeHash);
    diagramReturns.clear();sourceReturns.clear();evidenceBackdrop.remove();fragmentNotice.remove();
    document.querySelectorAll('.source-point > .evidence-original').forEach(n=>{n.hidden=false;});
    document.querySelectorAll('.source-point > .evidence-selection-context').forEach(n=>{n.hidden=true;n.textContent='';});
    delete document.body.dataset.readerEnhanced;delete document.body.dataset.sourceOpen;
    document.querySelectorAll('.source-point[data-selected],.appendix[data-open],.cited-code[data-open],.source-metadata[data-open],.diagram-claim[data-active]').forEach(node=>{delete node.dataset.selected;delete node.dataset.open;delete node.dataset.active;});
  });
  apply();
})(readerLifetime, readerModal);
