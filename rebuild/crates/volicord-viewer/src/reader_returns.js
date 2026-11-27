// Replay exact per-document return positions after native fragment navigation.
function createReaderReturns({lifetime,figures,sourceIsSelected,state,diagramReturns}){
  function capture(trigger,{element=null,prior=null}={}){
    const figure=trigger.closest('.admitted-diagram');
    const viewport=trigger.closest('.diagram-viewport')||figure?.querySelector('.diagram-viewport');
    return {
      trigger,figure,viewport,camera:prior?.camera??figures.capture(figure,element),
      x:prior?.x??scrollX,y:prior?.y??scrollY,triggerTop:prior?.triggerTop??trigger.getBoundingClientRect().top,
      left:prior?.left??viewport?.scrollLeft,top:prior?.top??viewport?.scrollTop,
      figureLeft:prior?.figureLeft??figure?.scrollLeft,figureTop:prior?.figureTop??figure?.scrollTop
    };
  }

  function restoreFigure(position,{figure=position?.figure,viewport=position?.viewport,keepViewport=false}={}){
    if(viewport?.isConnected){
      const restored=figures.restore(figure,position.camera);
      if(keepViewport||!restored){
        viewport.scrollLeft=position.left;
        viewport.scrollTop=position.top;
      }
    }
    // Expansion changes the outer scroll container. Restore it after sizing
    // the scene, so anchoring cannot retain the selected claim.
    if(figure?.isConnected){
      figure.scrollLeft=position.figureLeft;
      figure.scrollTop=position.figureTop;
    }
  }

  function restorePage(position,anchor=null,x=0){
    window.scrollTo(x,position.y);
    if(anchor&&position.triggerTop!==undefined)window.scrollBy(0,anchor.getBoundingClientRect().top-position.triggerTop);
  }

  function restoreSourceFocus(target,sourceReturn){
    const trigger = sourceReturn?.claim === target.id ? sourceReturn.trigger : null;
    const element=target.matches('.diagram-claim')?document.getElementById(target.dataset.element):null;
    const destination = trigger?.isConnected ? trigger : element||target;
    const offset = sourceReturn?.claim === target.id ? sourceReturn.y : undefined;
    const hash = location.hash;
    const restore = () => {
      if (sourceIsSelected() || location.hash !== hash || !destination.isConnected) return;
      const active = document.activeElement;
      // Native fragment navigation may focus the paragraph after this
      // event. Restore the activating Source button once more after that
      // navigation, without taking focus from another user-selected control.
      if (active !== target && active !== destination && active !== document.body) return;
      restoreFigure(sourceReturn);
      destination.focus({preventScroll:true});
      if(offset!==undefined)restorePage(sourceReturn,destination);
      else destination.scrollIntoView({block:'center'});
    };
    destination.focus({preventScroll:true});
    if (offset !== undefined) restorePage(sourceReturn);
    else destination.scrollIntoView({block:'center'});
    lifetime.frame(()=>lifetime.frame(restore));
  }

  function restoreDiagramClaim(target){
    target.dataset.active='true';
    const candidate=diagramReturns.get(state().diagramReturn);
    const activation=candidate?.element===target.dataset.element?candidate:null;
    const step=activation?.descriptionStep;
    const stepControl=step && target.querySelector('[data-description-step="'+step+'"]');
    const destination=stepControl || (step && target.querySelector('[data-description-step]')) || target;
    destination.focus({preventScroll:true});
    if(activation?.keepFigure && activation.element===target.dataset.element) {
      // Ordinary element selection reveals its local explanation without
      // replacing the visible graph with a fragment's top-aligned paragraph.
      // Explicit explanation links and direct deep links still navigate there.
      const hash=location.hash;
      const restore=()=>{
        if(sourceIsSelected() || location.hash!==hash || !activation.trigger?.isConnected)return;
        const active=document.activeElement;
        if(active!==target && active!==destination && active!==activation.trigger && active!==document.body)return;
        // Native fragment targeting can focus the section after activation.
        // Continue keyboard stepping at the corresponding new control too.
        if(step)destination.focus({preventScroll:true});
        // Revealing a claim can change the available viewport slightly;
        // selection must not turn that layout adjustment into recentering.
        restoreFigure(activation,{keepViewport:true});
        restorePage(activation,step?null:activation.trigger,activation.x||0);
      };
      restore();lifetime.frame(()=>lifetime.frame(restore));
    } else target.scrollIntoView({block:'nearest'});
  }

  function restoreDiagramElement(target,navigationChanged){
    const candidate=diagramReturns.get(state().diagramReturn);
    const prior=candidate?.element===target.id?candidate:null;
    if (!navigationChanged && document.activeElement !== target && document.activeElement !== prior?.trigger) return;
    (prior?.trigger?.isConnected?prior.trigger:target).focus({preventScroll:true});
    if (prior) {
      const viewport=target.closest('.diagram-viewport');
      const figure=target.closest('.admitted-diagram');
      const claim=document.getElementById(prior.claim);
      if (claim?.matches('.diagram-claim') && claim.closest('.admitted-diagram')===figure) claim.dataset.active='true';
      restoreFigure(prior,{figure,viewport});
      restorePage(prior,prior.trigger?.isConnected?prior.trigger:target);
    } else target.scrollIntoView({block:'center',inline:'center'});
  }

  return {capture,restorePage,restoreSourceFocus,restoreDiagramClaim,restoreDiagramElement};
}
