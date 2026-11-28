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
    const query=readCatalogueQuery(url.searchParams);
    for(const [name,fallback] of [['q',''],['sort','recent']]){
      const control=form.elements.namedItem(name),value=query[name]||fallback;
      if(control.value!==value)control.value=value;
    }
    let state=form.elements.namedItem('state');
    if(query.state!==null){
      if(!state){state=document.createElement('input');state.type='hidden';state.name='state';form.append(state);}
      state.value=query.state;
    }else state?.remove();
    checkCatalogueSearch(form);
    catalogue.querySelectorAll('.filter-tab').forEach(link=>{
      if(new URL(link.href).searchParams.get('state')===query.state)link.setAttribute('aria-current','true');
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
    const counts=matchReaderControls(filters,next.querySelectorAll(filterSelector),filterKey).map(([link,updated])=>{
      const count=link.querySelector('span'),value=updated.querySelector('span');
      if(!count||!value)throw Error('incomplete catalogue filter');
      return {link,count,value,href:updated.href};
    });
    const updateShell=prepareReaderShellUpdate(parsed);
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
      updateShell();
      total.textContent=nextTotal.textContent;
      for(const {link,count,value,href} of counts){
        link.href=href;
        count.textContent=value.textContent;
      }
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
    writeCatalogueQuery(url.searchParams,{
      ...readCatalogueQuery(url.searchParams),
      q:form.elements.namedItem('q').value,
      sort:form.elements.namedItem('sort').value,
      page:'0',
      basis:null
    });
    return true;
  }
  function languageDestination(value){
    const requested=new URL(location.href);
    const results=forDestination(requested)?.querySelector('[data-catalogue-results]');
    if(results?.getAttribute('aria-busy')!=='true'&&!results?.querySelector('[data-navigation-error]'))return value;
    // The picker still carries the last completed result's links during a read.
    const target=new URL(value,location.href);
    writeCatalogueQuery(target.searchParams,{...readCatalogueQuery(requested.searchParams),basis:null});
    return target.href;
  }

  return {forDestination,begin,prepareMount,prepareFilter,languageDestination};
}
