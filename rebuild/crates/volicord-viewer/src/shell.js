// The project drawer receives contents and modal coordination from the reader.
function createReaderShell({lifetime,modal,closeContents,navigatePage,initialDrawer}) {
 const shell=document.querySelector('.project-shell');if(!shell)return;
 const rail=shell.querySelector('.project-rail'),trigger=shell.querySelector(':scope > summary');
 const backdrop=document.querySelector('.nav-backdrop');
 const mobile=matchMedia('(max-width:980px)');
 let previousFocus=null,updating=false;
 const languagePicker=rail.querySelector('select[data-language-picker]');
 if(languagePicker){
  languagePicker.disabled=false;
  if(!navigatePage)lifetime.on(languagePicker,'change',()=>{if(languagePicker.value)location.assign(languagePicker.value);});
 }
 function sync(restore=false,focus=null){
  if(updating)return;updating=true;
  const open=mobile.matches&&shell.open;
  document.body.dataset.navOpen=String(open);backdrop.hidden=!open;
  const closeControl=rail.querySelector('.rail-close');closeControl.hidden=!mobile.matches;
  if(open){
   closeContents();previousFocus=previousFocus||document.activeElement;
   modal.set('drawer',rail,()=>close());
   trigger.setAttribute('aria-expanded','true');
   if(!rail.contains(document.activeElement)){
    const next=focus&&rail.contains(focus)&&focus.getClientRects().length?focus:closeControl;
    next.focus({preventScroll:true});
   }
  }else{
   modal.set('drawer',null);
   trigger.setAttribute('aria-expanded','false');
   if(restore&&previousFocus?.isConnected){(mobile.matches?trigger:rail.querySelector('.brand')).focus({preventScroll:true});}
   previousFocus=null;
  }
  updating=false;
 }
 function close(restore=true){shell.open=!mobile.matches;sync(restore);}
 shell.open=!mobile.matches||!!initialDrawer;
 if(mobile.matches&&initialDrawer)previousFocus=trigger;
 sync(false,initialDrawer?.focus);
 lifetime.on(shell,'toggle',()=>sync());
 lifetime.on(trigger,'click',e=>{if(!shell.open)previousFocus=trigger;});
 lifetime.on(rail.querySelector('.rail-close'),'click',()=>close());
 lifetime.on(backdrop,'click',()=>close());
 lifetime.on(shell,'click',e=>{const a=e.target.closest('a[href]');if(a&&isUnmodifiedPrimaryInput(e)&&mobile.matches)close(false);});
 lifetime.on(mobile,'change',()=>close(true));
 lifetime.cleanup(()=>{shell.open=!mobile.matches;delete document.body.dataset.navOpen;backdrop.hidden=true;});
 return {closeForContents(){if(mobile.matches&&shell.open)close(false);}};
}
function matchReaderControls(current,fresh,key){
  const targets=new Map([...fresh].map(control=>[key(control),control]));
  if(targets.size!==fresh.length||targets.size!==current.length)throw Error('incomplete catalogue controls');
  return [...current].map(control=>{
    const id=key(control),updated=targets.get(id);
    if(!targets.delete(id))throw Error('unmatched catalogue control');
    return [control,updated];
  });
}

// Partial catalogue reads also carry authoritative Project navigation.
function prepareReaderShellUpdate(parsed){
  function reconcileLinks(current,fresh,selector,key,update,fallbackFocus){
    const focused=current.contains(document.activeElement)?document.activeElement:null;
    const existing=new Map([...current.querySelectorAll(':scope > '+selector)].map(link=>[key(link),link]));
    let cursor=current.querySelector(':scope > '+selector);
    for(const next of fresh.querySelectorAll(':scope > '+selector)){
      const id=key(next),old=existing.get(id),link=old||document.importNode(next,true);
      if(old){
        existing.delete(id);
        link.setAttribute('href',next.getAttribute('href'));
        if(next.hasAttribute('aria-current'))link.setAttribute('aria-current',next.getAttribute('aria-current'));
        else link.removeAttribute('aria-current');
        update(link,next);
      }
      if(link!==cursor)current.insertBefore(link,cursor);
      cursor=link.nextElementSibling;
    }
    for(const link of existing.values())link.remove();
    if(focused&&document.activeElement!==focused){
      (focused.isConnected?focused:fallbackFocus())?.focus({preventScroll:true});
    }
  }
  function requiredRegions(selector){
    const current=document.querySelector(selector),fresh=parsed.querySelector(selector);
    if(!current||!fresh)throw Error('missing reader navigation region: '+selector);
    return {current,fresh};
  }
  function optionKey(option){
    const params=new URL(option.value,location.href).searchParams;
    return JSON.stringify([params.get('locale'),params.get('language')]);
  }
  function requireNavigationLinks(regions,attribute,labelSelector,required=[]){
    for(const region of [regions.current,regions.fresh]){
      const identities=new Set();
      for(const link of region.querySelectorAll(':scope > ['+attribute+']')){
        const identity=link.getAttribute(attribute);
        if(!identity||identities.has(identity)||!link.matches('a[href]')||!link.querySelector(labelSelector)){
          throw Error('invalid reader navigation link: '+attribute);
        }
        identities.add(identity);
      }
      if(!identities.size||required.some(identity=>!identities.has(identity))){
        throw Error('incomplete reader navigation links: '+attribute);
      }
    }
  }
  function refreshProjectChoices({current,fresh},picker){
    const summary=()=>picker.querySelector('summary');
    reconcileLinks(current,fresh,'[data-project-choice]',link=>link.dataset.projectChoice,(link,next)=>{
      const label=link.querySelector('[data-project-choice-name]');
      const updated=next.querySelector('[data-project-choice-name]');
      label.toggleAttribute('data-project-name',updated.hasAttribute('data-project-name'));
      if(label.textContent!==updated.textContent)label.textContent=updated.textContent;
    },summary);
    const lookup=picker.querySelector('[data-project-lookup]');
    const nextLookup=fresh.parentElement.querySelector('[data-project-lookup]');
    if(!lookup&&nextLookup)picker.append(document.importNode(nextLookup,true));
    else if(lookup&&!nextLookup){
      const focused=lookup.contains(document.activeElement);
      lookup.remove();
      if(focused)summary()?.focus({preventScroll:true});
    }
  }
  const choices=requiredRegions('[data-project-choices]');
  const picker=choices.current.closest('.project-picker');
  if(!picker||!choices.fresh.closest('.project-picker'))throw Error('incomplete Project picker');
  requireNavigationLinks(choices,'data-project-choice','[data-project-choice-name]');
  const states=requiredRegions('.rail-states');
  const requiredStates=states.current.dataset.requiredStates;
  if(!requiredStates||states.fresh.dataset.requiredStates!==requiredStates)throw Error('incomplete required Work states');
  requireNavigationLinks(states,'data-state','.nav-count',requiredStates.split(' '));
  const navCount=requiredRegions('.project-navigation [data-destination=work] .nav-count');
  const language=requiredRegions('select[data-language-picker]');
  const options=matchReaderControls(
    language.current.querySelectorAll('option[value]'),
    language.fresh.querySelectorAll('option[value]'),
    optionKey,
  );
  return ()=>{
    refreshProjectChoices(choices,picker);
    for(const field of ['name','mark','revision']){
      const selector=`[data-project-${field}]`;
      const value=parsed.querySelector(selector)?.textContent;
      if(value===undefined)continue;
      for(const label of document.querySelectorAll(selector)){
        if(label.textContent!==value)label.textContent=value;
      }
    }
    navCount.current.textContent=navCount.fresh.textContent;
    const {current,fresh}=states;
    reconcileLinks(current,fresh,'[data-state]',link=>link.dataset.state,(link,next)=>{
      const count=link.querySelector('.nav-count'),value=next.querySelector('.nav-count').textContent;
      if(count.textContent!==value)count.textContent=value;
    },()=>current.querySelector('a[aria-current]')||current.querySelector('a'));
    for(const [option,updated] of options)option.value=updated.value;
  };
}
