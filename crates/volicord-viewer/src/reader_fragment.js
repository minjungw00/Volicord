// A deep Source fragment carries its exact originating diagram claim. The
// native href remains script-free; only JS adds this bounded return selector.
function resolveReaderFragment(hash, targetsForClaim) {
  const [id, encodedOrigin, extra] = hash.slice(1).split('!');
  let origin=encodedOrigin;
  let target = document.getElementById(id);
  if(target?.matches('.cited-code,.source-metadata')){
    const point=document.getElementById(target.dataset.defaultPoint||target.dataset.sourceContext);
    if(!point?.matches('.source-point')||point.closest('.appendix')!==target.closest('.appendix')||point.dataset.readerPublication!==target.dataset.readerPublication||point.dataset.sourceId!==target.dataset.sourceId)return {target:null};
    target=point;
  }
  if(target?.matches('.shared-source-target,.source-origin-target')){
    const nativeOrigin=target.dataset.origin;
    const selectedPoint=document.getElementById(target.dataset.selectedPoint);
    if(!selectedPoint?.matches('.source-point')||selectedPoint.dataset.readerPublication!==target.closest('.source-point')?.dataset.readerPublication)return {target:null};
    if(nativeOrigin){if(origin&&origin!==nativeOrigin)return {target:null};origin=nativeOrigin;}
    target=selectedPoint;
  }
  if (extra !== undefined) return {target:null};
  if (origin !== undefined) {
    const claim = document.getElementById(origin);
    if (!target?.matches('.source-point') || !claim?.matches('.diagram-claim') ||
        !targetsForClaim(claim).some(href=>href==='#'+id||href+'-shared-code'==='#'+id)) return {target:null};
  }
  return {target, origin};
}

function revealReaderFragment(target,diagramOrigin){
  if (target) {
    if (target.matches('details')) target.open = true;
    for (let parent = target.parentElement; parent; parent = parent.parentElement) {
      if (parent.matches('details')) parent.open = true;
    }
  }
  // A deep evidence/claim link can originate in the disclosed timeline. The
  // claim lives beside both scenes, so reveal the exact mapped visual origin
  // before focus or return; no name-based or publication-wide fallback.
  const originClaim=diagramOrigin?document.getElementById(diagramOrigin):target?.matches('.diagram-claim')?target:null;
  const visualOrigin=originClaim&&document.getElementById(originClaim.dataset.element);
  if(visualOrigin?.closest('.admitted-diagram')===originClaim?.closest('.admitted-diagram')){
    for(let parent=visualOrigin?.parentElement;parent;parent=parent.parentElement){if(parent.matches('details'))parent.open=true;}
  }
}
