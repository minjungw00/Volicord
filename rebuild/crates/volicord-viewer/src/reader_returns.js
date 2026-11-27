// Replay exact per-document return positions after native fragment navigation.
function createReaderReturns({lifetime,figures,sourceIsSelected,state,diagramReturns}){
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
      if(sourceReturn?.viewport?.isConnected){if(!figures.restore(sourceReturn.figure,sourceReturn.camera)){sourceReturn.viewport.scrollLeft=sourceReturn.left;sourceReturn.viewport.scrollTop=sourceReturn.top;}}
      // Expansion changes the outer scroll container. Restore it after
      // the scene dimensions, so anchoring cannot retain the selected claim.
      if(sourceReturn?.figure?.isConnected){sourceReturn.figure.scrollLeft=sourceReturn.figureLeft;sourceReturn.figure.scrollTop=sourceReturn.figureTop;}
      destination.focus({preventScroll:true});
      if (offset !== undefined) {window.scrollTo(0, offset);if(sourceReturn.triggerTop!==undefined)window.scrollBy(0,destination.getBoundingClientRect().top-sourceReturn.triggerTop);}
      else destination.scrollIntoView({block:'center'});
    };
    destination.focus({preventScroll:true});
    if (offset !== undefined) window.scrollTo(0, offset);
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
        const figure=activation.trigger.closest('.admitted-diagram');
        const viewport=activation.trigger.closest('.diagram-viewport');
        if(viewport?.isConnected) {
          figures.restore(figure,activation.camera);
          // Revealing a claim can change the available viewport slightly;
          // selection must not turn that layout adjustment into recentering.
          viewport.scrollLeft=activation.left;viewport.scrollTop=activation.top;
        }
        if(figure?.isConnected){figure.scrollLeft=activation.figureLeft;figure.scrollTop=activation.figureTop;}
        window.scrollTo(activation.x||0,activation.y);
        if(!step)window.scrollBy(0,activation.trigger.getBoundingClientRect().top-activation.triggerTop);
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
      if(!figures.restore(figure,prior.camera)){viewport.scrollLeft=prior.left;viewport.scrollTop=prior.top;}
      figure.scrollLeft=prior.figureLeft;figure.scrollTop=prior.figureTop;
      window.scrollTo(0,prior.y);
      const trigger=prior.trigger?.isConnected?prior.trigger:target;
      window.scrollBy(0,trigger.getBoundingClientRect().top-prior.triggerTop);
    } else target.scrollIntoView({block:'center',inline:'center'});
  }

  return {restoreSourceFocus,restoreDiagramClaim,restoreDiagramElement};
}
