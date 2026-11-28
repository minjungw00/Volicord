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
function prepareReaderShellUpdate(parsed,languageRoute){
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
  function requireNavigationLinks(regions,attribute,labelSelector,destinationFor,required=[]){
    for(const region of [regions.current,regions.fresh]){
      const identities=new Set();
      for(const link of region.querySelectorAll(':scope > ['+attribute+']')){
        const identity=link.getAttribute(attribute);
        if(!identity||identities.has(identity)||!link.matches('a[href]')||!link.querySelector(labelSelector)){
          throw Error('invalid reader navigation link: '+attribute);
        }
        if(!matchesCatalogueControlDestination(link.getAttribute('href'),destinationFor(identity))){
          throw Error('unexpected reader navigation destination: '+attribute);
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
  const {projectId,requestedLanguage}=parsed.body.dataset;
  const scope={project:projectId,locale:parsed.documentElement.lang,language:requestedLanguage,from:null};
  requireNavigationLinks(choices,'data-project-choice','[data-project-choice-name]',
    project=>({...scope,view:'overview',project}));
  const states=requiredRegions('.rail-states');
  const requiredStates=states.current.dataset.requiredStates;
  if(!requiredStates||states.fresh.dataset.requiredStates!==requiredStates)throw Error('incomplete required Work states');
  requireNavigationLinks(states,'data-state','.nav-count',
    state=>({...scope,view:'work',query:{q:'',page:0,sort:'recent',state,basis:null}}),requiredStates.split(' '));
  const navCount=requiredRegions('.project-navigation [data-destination=work] .nav-count');
  const language=requiredRegions('select[data-language-picker]');
  const options=matchReaderControls(
    language.current.querySelectorAll('option[value]'),
    language.fresh.querySelectorAll('option[value]'),
    optionKey,
  );
  for(const [,updated] of options){
    const option=readerDestination(new URL(updated.value,location.href));
    if(!matchesCatalogueControlDestination(updated.value,{
      ...languageRoute,locale:option.locale,language:option.language,query:{...languageRoute.query,basis:null}
    })){
      throw Error('unexpected catalogue language destination');
    }
  }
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
