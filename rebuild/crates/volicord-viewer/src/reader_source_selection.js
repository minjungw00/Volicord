// An exact fragment selects one Source panel. The citation reader owns bytes.
function createReaderSourceSelection({narrow,outline,modal,figures,ko,state,sourceReturns}){
  let selected=null,selectedReturnToken=null,focusedHash=null;
  function apply(target,diagramOrigin,{citations,evidence,restoreSourceFocus}){
    let restoredSource=false;
    const point = target?.closest('.source-point');
    document.body.dataset.sourceOpen=point?'true':'false';
    document.querySelectorAll('.source-point[data-selected],.appendix[data-open],.cited-code[data-open],.source-metadata[data-open],.diagram-claim[data-active]').forEach(n=>{delete n.dataset.selected;delete n.dataset.open;delete n.dataset.active;});
    if (point) {
      point.dataset.selected='true';point.closest('.appendix').dataset.open='true';
      for(const id of [point.dataset.citedCode,point.dataset.sourceMetadata]){
        const region=document.getElementById(id);
        if(region&&region.dataset.readerPublication===point.dataset.readerPublication&&region.dataset.sourceId===point.dataset.sourceId)region.dataset.open='true';
      }
      const returnId=diagramOrigin || point.dataset.origin;
      point.querySelector('a.return').setAttribute('href','#'+returnId);
      const claim=document.getElementById(returnId);
      if (claim?.matches('.diagram-claim')) claim.dataset.active='true';
    }
    if(!point&&target?.matches('.diagram-claim'))target.dataset.active='true';
    outline.updateCue();
    const expanded=document.querySelector('.diagram-expanded');
    modal.set('figure',!point?expanded:null,()=>figures.closeExpansion(expanded));
    modal.set('evidence',point&&narrow.matches?point.closest('.appendix'):null,()=>point?.querySelector('a.return')?.click());
    const backdrop=document.querySelector('.evidence-backdrop');if(backdrop)backdrop.hidden=!(point&&narrow.matches);
    document.querySelectorAll('.diagram-element[data-selected]').forEach(n=>delete n.dataset.selected);
    if(diagramOrigin){const element=document.getElementById(document.getElementById(diagramOrigin)?.dataset.element);if(element)element.dataset.selected='true';}
    if (selected && selected !== point) {
      citations.cancel();
    }
    if (point) {
      const changed = focusedHash !== location.hash;
      selected = point;
      selectedReturnToken = state().sourceReturn || null;
      focusedHash = location.hash;
      if (narrow.matches) point.closest('.appendix').setAttribute('aria-label',point.querySelector('.source-path')?.textContent || (ko?'근거를 사용할 수 없습니다':'Evidence unavailable'));
      const origin = document.getElementById(diagramOrigin || point.dataset.origin);
      const title=point.querySelector(':scope > .evidence-claim');
      const context=point.querySelector(':scope > .evidence-selection-context');
      const wording=origin?.querySelector('.diagram-selected-label')?.textContent;
      if(title){
        const format=point.querySelector(':scope > template.claim-format');
        if(wording)title.textContent=wording;
        else if(format)title.replaceChildren(format.content.cloneNode(true));
        else title.textContent=point.querySelector('.claim-quote')?.textContent||'';
      }
      const original=point.querySelector(':scope > .evidence-original');
      if(original){original.hidden=!wording||wording.replace(/\s+/g,' ').trim()===point.querySelector('.claim-quote')?.textContent.replace(/\s+/g,' ').trim();original.querySelector('summary').textContent=ko?'연결된 본문':'Connected explanation';}

      if(context){
        const heading = wording && origin.querySelector('.diagram-claim-header > :is(h3,h5)');
        context.textContent = heading?.textContent ?? '';
        context.hidden = !heading;
      }
      if (changed) {evidence.show(point,diagramOrigin);citations.read(point);}
      if (changed && !narrow.matches && !state().sourceReturn) origin?.scrollIntoView({block:'center'});
      if (!point.contains(document.activeElement)) (point.querySelector('a.return')||point).focus({preventScroll:true});
    } else if (selected) {
      restoredSource = true;
      citations.cancel();
      selected = null;
      focusedHash = null;
      if (target) {
        const sourceReturn = sourceReturns.get(selectedReturnToken || state().sourceBack || state().sourceReturn);
        selectedReturnToken = null;
        restoreSourceFocus(target,sourceReturn);
      }
    }
    return {point,restoredSource};
  }

  return {
    apply,
    current:()=>selected,
    invalidateFocus:()=>{focusedHash=null;}
  };
}
