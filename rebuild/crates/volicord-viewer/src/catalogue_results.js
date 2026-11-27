// The server owns the selected query and results. Retained form nodes own the draft.
function checkCatalogueSearch(form,focus=false){
  const input=form.querySelector('[data-search-max-bytes]');
  if(!input||typeof TextEncoder!=='function')return true;
  const invalid=new TextEncoder().encode(input.value).length>Number(input.dataset.searchMaxBytes);
  const error=form.parentElement.querySelector('[data-catalogue-search-error]');
  error.hidden=!invalid;
  if(invalid){
    input.setAttribute('aria-invalid','true');
    input.setAttribute('aria-errormessage',error.id);
    if(focus)input.focus();
  }else{
    input.removeAttribute('aria-invalid');
    input.removeAttribute('aria-errormessage');
  }
  return !invalid;
}

function createCatalogueResults({getSurface,appendLoading,announce,destination}){
  function forDestination(url){
    const catalogue=getSurface()?.querySelector('#works[data-catalogue-route]');
    if(!catalogue?.querySelector('[data-catalogue-results]'))return null;
    const own=new URL(catalogue.dataset.catalogueRoute,location.href);
    const target=destination(url);
    if(target.view!=='work'||url.searchParams.has('work')||
        target.project!==document.body.dataset.projectId||
        (target.locale??document.documentElement.lang)!==document.documentElement.lang||
        (target.language??'en')!==own.searchParams.get('language'))return null;
    return catalogue;
  }
  function selectQuery(catalogue,url){
    const form=catalogue.querySelector('.catalog-controls');
    for(const [name,fallback] of [['q',''],['sort','recent']]){
      const control=form.elements.namedItem(name),value=url.searchParams.get(name)||fallback;
      if(control.value!==value)control.value=value;
    }
    let state=form.elements.namedItem('state');
    if(url.searchParams.has('state')){
      if(!state){state=document.createElement('input');state.type='hidden';state.name='state';form.append(state);}
      state.value=url.searchParams.get('state');
    }else state?.remove();
    checkCatalogueSearch(form);
    catalogue.querySelectorAll('.filter-tab').forEach(link=>{
      if(new URL(link.href).searchParams.get('state')===url.searchParams.get('state'))link.setAttribute('aria-current','true');
      else link.removeAttribute('aria-current');
    });
  }
  function begin(catalogue,url,{retry,trigger}){
    if(!retry)selectQuery(catalogue,url);
    const restoreFocus=retry&&catalogue.contains(document.activeElement)&&document.activeElement.matches('[data-retry-page]');
    const results=catalogue.querySelector('[data-catalogue-results]');
    const paging=trigger?.matches('.pagination a')&&trigger===document.activeElement&&results.contains(trigger);
    // Retain the form, filters, heading, their DOM identities and input focus.
    // Old rows/counts cannot masquerade as results of the newly selected query.
    results.style.minHeight=Math.ceil(results.getBoundingClientRect().height)+'px';
    results.replaceChildren();results.setAttribute('aria-busy','true');
    const pending=document.createElement('div');pending.className='page-loading';pending.setAttribute('role','status');
    const korean=document.documentElement.lang==='ko';
    appendLoading(pending,'results',korean);results.append(pending);
    if(restoreFocus)catalogue.querySelector('#work-search').focus({preventScroll:true});
    if(paging){
      results.tabIndex=-1;
      results.focus({preventScroll:true});
    }
    document.body.dataset.pageLoading='true';
    announce(korean?'결과를 불러오는 중':'Loading results');
    return paging?results:null;
  }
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
  function matchedRegions(parsed,selector){
    const current=document.querySelector(selector),fresh=parsed.querySelector(selector);
    return current&&fresh?{current,fresh}:null;
  }
  function matchControls(current,fresh,key){
    const targets=new Map([...fresh].map(control=>[key(control),control]));
    if(targets.size!==fresh.length||targets.size!==current.length)throw Error('incomplete catalogue controls');
    return [...current].map(control=>{
      const id=key(control),updated=targets.get(id);
      if(!targets.delete(id))throw Error('unmatched catalogue control');
      return [control,updated];
    });
  }
  function optionKey(option){
    const params=new URL(option.value,location.href).searchParams;
    return JSON.stringify([params.get('locale'),params.get('language')]);
  }
  function requireLinkLabels(regions,linkSelector,labelSelector){
    if(!regions)return;
    for(const region of [regions.current,regions.fresh]){
      for(const link of region.querySelectorAll(':scope > '+linkSelector)){
        if(!link.querySelector(labelSelector))throw Error('incomplete reader navigation');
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
  function prepareMount(catalogue,page,pagingFocus){
    if(!page.catalogue)throw Error('unavailable catalogue response');
    const {parsed}=page,{list:next,results}=page.catalogue;
    const retainedResults=catalogue.querySelector(':scope > [data-catalogue-results]');
    const form=catalogue.querySelector('.catalog-controls');
    const total=catalogue.querySelector('.heading-count > span');
    const nextTotal=next.querySelector('.heading-count > span');
    const filterSelector='a.filter-tab[href]';
    const filters=catalogue.querySelectorAll(filterSelector);
    if(!retainedResults||!form||!total||!nextTotal||!filters.length){
      throw Error('incomplete catalogue response');
    }
    const filterKey=link=>new URL(link.getAttribute('href'),location.href).searchParams.get('state');
    const counts=matchControls(filters,next.querySelectorAll(filterSelector),filterKey).map(([link,updated])=>{
      const count=link.querySelector('span'),value=updated.querySelector('span');
      if(!count||!value)throw Error('incomplete catalogue filter');
      return {link,count,value,href:updated.href};
    });
    const choices=matchedRegions(parsed,'[data-project-choices]');
    const picker=choices?.current.closest('.project-picker');
    if(choices&&!picker)throw Error('incomplete Project picker');
    requireLinkLabels(choices,'[data-project-choice]','[data-project-choice-name]');
    const states=matchedRegions(parsed,'.rail-states');
    requireLinkLabels(states,'[data-state]','.nav-count');
    const navCount=matchedRegions(parsed,'.project-navigation .nav-count');
    const language=matchedRegions(parsed,'select[data-language-picker]');
    const options=language?matchControls(
      language.current.querySelectorAll('option[value]'),
      language.fresh.querySelectorAll('option[value]'),
      optionKey,
    ):[];
    // Update warnings within the detached results so a malformed badge cannot
    // interrupt attachment. The retained controls still own edits and focus.
    refreshFailureReviews(results);
    return ()=>{
      const restorePagingFocus=pagingFocus&&document.activeElement===pagingFocus;
      checkCatalogueSearch(form);
      retainedResults.replaceWith(document.adoptNode(results));
      catalogue.dataset.catalogueRoute=next.dataset.catalogueRoute;
      if(next.hasAttribute('data-catalogue-basis'))catalogue.dataset.catalogueBasis=next.dataset.catalogueBasis;
      else delete catalogue.dataset.catalogueBasis;
      if(choices)refreshProjectChoices(choices,picker);
      for(const field of ['name','mark','revision']){
        const selector=`[data-project-${field}]`;
        const value=parsed.querySelector(selector)?.textContent;
        if(value===undefined)continue;
        for(const label of document.querySelectorAll(selector)){
          if(label.textContent!==value)label.textContent=value;
        }
      }
      total.textContent=nextTotal.textContent;
      for(const {link,count,value,href} of counts){
        link.href=href;
        count.textContent=value.textContent;
      }
      if(navCount)navCount.current.textContent=navCount.fresh.textContent;
      if(states){
        const {current,fresh}=states;
        reconcileLinks(current,fresh,'[data-state]',link=>link.dataset.state,(link,next)=>{
          const count=link.querySelector('.nav-count'),value=next.querySelector('.nav-count').textContent;
          if(count.textContent!==value)count.textContent=value;
        },()=>current.querySelector('a[aria-current]')||current.querySelector('a'));
      }
      for(const [option,updated] of options)option.value=updated.value;
      if(restorePagingFocus){
        const currentPage=results.querySelector('.pagination a[aria-current="page"]');
        if(!currentPage)results.tabIndex=-1;
        (currentPage||results).focus({preventScroll:true});
      }
    };
  }
  function prepareFilter(link,url){
    if(!link.matches('.filter-tab'))return true;
    const catalogue=forDestination(url);
    if(!catalogue)return true;
    const form=catalogue.querySelector('.catalog-controls');
    if(!checkCatalogueSearch(form,true))return false;
    for(const name of ['q','sort'])url.searchParams.set(name,form.elements.namedItem(name).value);
    url.searchParams.delete('basis');
    url.searchParams.set('page','0');
    return true;
  }
  function languageDestination(value){
    const requested=new URL(location.href);
    const results=forDestination(requested)?.querySelector('[data-catalogue-results]');
    if(results?.getAttribute('aria-busy')!=='true'&&!results?.querySelector('[data-navigation-error]'))return value;
    // The picker still carries the last completed result's links during a read.
    const target=new URL(value,location.href);
    for(const name of ['q','sort','state','page']){
      const parameter=requested.searchParams.get(name);
      if(parameter===null)target.searchParams.delete(name);
      else target.searchParams.set(name,parameter);
    }
    target.searchParams.delete('basis');
    return target.href;
  }

  return {forDestination,begin,prepareMount,prepareFilter,languageDestination};
}
