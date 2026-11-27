// Owns the contents disclosure and the current section cue.
function createReaderOutline({lifetime,navigate,closeDrawer}) {
  const ko=document.documentElement.lang==='ko',outlineScroll=new WeakMap();
  function updateCue() {
    document.querySelectorAll('.document-nav').forEach(toc => {
      const links=[...toc.querySelectorAll('.toc-caption a,.toc-primary a,.toc-records a')];
      if(!toc.getClientRects().length)return;
      const clearance=toc.getBoundingClientRect().bottom+32;
      let current=links[0];
      // Closed disclosures have a zero rectangle, not a position at page top.
      // They must not replace the section the reader is actually passing.
      for(const link of links){const node=document.getElementById(link.hash.slice(1));if(node?.getClientRects().length&&node.getBoundingClientRect().top<=clearance)current=link;}
      for(const link of links){if(link===current)link.setAttribute('aria-current','location');else link.removeAttribute('aria-current');}
      const cue=toc.querySelector('.toc-cue');
      if(cue)cue.textContent=current?.querySelector('span:last-child')?.textContent?.trim()||current?.textContent?.trim()||(ko?'이 문서의 내용':'On this page');
      const count=toc.querySelector('.toc-position');if(count)count.textContent=links.length?`${links.indexOf(current)+1} / ${links.length}`:'';
    });
  }
  lifetime.on(document,'click',event=>{
    document.querySelectorAll('.document-nav[open]').forEach(toc=>{if(!toc.contains(event.target))toc.open=false;});
    const plainLink=event.button===0&&!event.ctrlKey&&!event.metaKey&&!event.shiftKey&&!event.altKey;
    const outlineTrigger = event.target.closest('.document-nav > summary');
    if (outlineTrigger) {
      const toc = outlineTrigger.parentElement;
      if (!toc.open) outlineScroll.set(toc, scrollY);
      else {
        const offset = outlineScroll.get(toc);
        lifetime.frame(() => { if (offset !== undefined) window.scrollTo(0, offset); });
      }
    }
    const outlineLink = event.target.closest('.document-nav a');
    if (outlineLink && plainLink) {
      const toc = outlineLink.closest('.document-nav');
      toc.open = false;
      event.preventDefault();navigate(outlineLink.hash);
      const target=document.getElementById(outlineLink.hash.slice(1));
      lifetime.frame(()=>{if(target){target.focus({preventScroll:true});target.scrollIntoView({block:'start'});}});
    }
  });
  lifetime.on(document,'keydown', event => {
    if(event.defaultPrevented)return;
    const toc=event.target.closest('.document-nav[open]');
    if(event.key==='Escape'&&toc){event.preventDefault();toc.open=false;toc.querySelector('summary').focus({preventScroll:true});const offset=outlineScroll.get(toc);if(offset!==undefined)window.scrollTo(0,offset);}
  });
  let scheduled = false;
  lifetime.on(window,'scroll', () => {
    if (!scheduled) { scheduled = true; lifetime.frame(() => { scheduled = false; updateCue(); }); }
  }, {passive:true});
  for(const toc of document.querySelectorAll('.document-nav')){
    lifetime.on(toc,'toggle',()=>{if(toc.open)closeDrawer();});
  }
  lifetime.on(document,'toggle',()=>lifetime.frame(updateCue),{capture:true});
  lifetime.on(window,'resize',()=>lifetime.frame(updateCue));
  return {updateCue,close(){document.querySelectorAll('.document-nav[open]').forEach(n=>n.open=false);}};
}
