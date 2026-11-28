// Progressive live-page navigation over the existing authoritative GET reader.
// Content is never cached or generated here; native links remain the fallback.
function createPageNavigation({startReader,initialDrawer=null}) {
  if(document.body.dataset.viewerMode!=='live'||typeof fetch!=='function'||typeof DOMParser!=='function'){startReader(null,initialDrawer);return;}
  const lifetime=createReaderLifetime();
  const bundleNode=document.querySelector('script[data-viewer-reading]');
  const bundle=bundleNode?.textContent;
  const defaults=document.head.querySelector('meta[name="volicord-navigation-defaults"]')?.dataset;
  const {destination,documentReturn,requestedLanguageDestination}=createReaderRoutes(defaults);
  const route=url=>url.pathname+url.search;
  let currentRoute=route(location),sequence=0,pending=null,disposeReader=null,readState='mounted';
  const state=()=>history.state&&typeof history.state==='object'?history.state:{};
  function eligible(url){return url.origin===location.origin&&url.pathname==='/'&&!url.searchParams.has('guarded');}
  function announce(text){
    let node=document.getElementById('page-navigation-status');
    if(!node){node=document.createElement('p');node.id='page-navigation-status';node.className='sr-only';node.setAttribute('role','status');node.setAttribute('aria-live','polite');document.body.append(node);}
    node.textContent=text;
  }
  function announceOutcome(url,outcome){
    const {name,ko}=labels(url);
    announce(outcome.message?.trim()||(outcome.kind==='loaded'
      ?name+' · '+(ko?'불러왔습니다':'Loaded')
      :ko?'요청을 완료하지 못했습니다':'Could not complete the request'));
  }
  function labels(url){
    const target=destination(url);
    const ko=(target.locale||document.documentElement.lang)==='ko';
    const view=target.view||document.body.dataset.view||'overview';
    const page=view==='overview'?'overview':view==='work'?(target.work?'work':'catalogue'):'repository';
    const template=document.head.querySelector(`template[data-navigation-page-template="${page}"][lang="${ko?'ko':'en'}"]`);
    return {ko,name:template.dataset.pageLabel,view,template};
  }
  function saveScroll(){
    if(readState!=='loading'&&route(location)===currentRoute)history.replaceState({...state(),viewerPageScroll:{x:scrollX,y:scrollY}},'');
  }
  function loadingContext(url,trigger){
    // During popstate the URL already names the destination, while the DOM
    // still belongs to the last delivered document.
    const {projectId,requestedLanguage,view,initialRead}=document.body.dataset;
    const target=destination(url);
    const sameProject=target.project===projectId;
    const sameLanguage=target.language===requestedLanguage&&target.locale===document.documentElement.lang;
    const picker=document.querySelector('.project-picker > :is(summary,.identity-project) [data-project-name]');
    const projectLink=trigger?.closest('.project-picker nav a');
    const project=(projectLink?.querySelector('[data-project-choice-name]')||
      (sameProject||initialRead==='pending'?picker:null))?.textContent.trim()||null;
    const count=sameProject?document.querySelector('.project-navigation [data-destination=work] .nav-count')?.textContent:null;
    const {view:nextView,work}=target;
    let title=null;
    if(readState!=='loading'&&sameProject&&sameLanguage){
      const publishedTitle='[data-title-basis="generated-interpretation"]';
      if(nextView==='work'&&work&&trigger?.dataset.workLink===work){
        title=trigger.querySelector('h3'+publishedTitle)||
          trigger.closest('.continue-card')?.querySelector('h2'+publishedTitle);
      }
      const article=document.querySelector('#viewer-content .doc');
      if(nextView===view&&((work&&article?.dataset.workId===work)||(view==='repository'&&!work))){
        title=article?.querySelector('.doc-head h1'+publishedTitle)||title;
      }
    }
    const initialReturn=initialRead==='pending'
      ?document.querySelector('[data-initial-return]')?.dataset.initialReturn:null;
    const returnUrl=initialReturn||((work||nextView==='repository')?documentReturn(url,trigger):null);
    return {project,count,title,returnUrl};
  }
  function fillLoadingHeader(section,url,context){
    const title=section.querySelector('[data-loading-title]');
    const mark=section.querySelector('[data-loading-project-mark]');
    const project=section.querySelector('[data-loading-project-name]');
    const count=section.querySelector('[data-loading-work-count]');
    if(project)project.textContent=context.project||'';
    if(count){if(context.count)count.textContent=context.count;else count.remove();}
    if(mark)mark.textContent=context.project?Array.from(context.project)[0]:'';
    const label=mark?context.project:context.title?.textContent;
    if(title&&label){
      title.textContent=label;
      title.removeAttribute('aria-label');
      if(context.title?.hasAttribute('lang'))title.setAttribute('lang',context.title.lang);
    }
    const back=section.querySelector('[data-loading-return]');
    if(back){
      const work=url.searchParams.get('work');
      if(work)section.querySelector('[data-loading-work-id]').textContent=work;
      if(context.returnUrl)back.href=context.returnUrl;
    }
    return section.querySelector('[data-loading-content]')||section;
  }
  const mainSurface=()=>document.getElementById(document.body.dataset.initialRead==='pending'?'viewer-pending-content':'viewer-content');
  const catalogueResults=createCatalogueResults({getSurface:mainSurface,appendLoading,announce,destination});
  function appendLoading(content,kind,ko){
    const language=ko?'ko':'en';
    const template=document.head.querySelector(`template[data-navigation-loading-template="${kind}"][lang="${language}"]`);
    content.append(template.content.cloneNode(true));
  }
  function showLoading(url,context,focus=true){
    const {ko,name,view,template}=labels(url),main=mainSurface();
    if(!main)throw Error('missing reader surface');
    document.body.dataset.pageLoading='true';document.body.dataset.view=view;
    document.querySelectorAll('.project-navigation a').forEach(a=>{if(a.dataset.destination===view)a.setAttribute('aria-current','page');else a.removeAttribute('aria-current');});
    const mobile=document.querySelector('.mobile-location');if(mobile)mobile.textContent=name;
    main.replaceChildren();main.setAttribute('aria-busy','true');main.tabIndex=-1;
    const section=template.content.firstElementChild.cloneNode(true);
    const content=fillLoadingHeader(section,url,context);
    appendLoading(content,'page',ko);main.append(section);window.scrollTo(0,0);
    if(focus)main.focus({preventScroll:true});
    document.title=name+' · Volicord';announce(name+' · '+(ko?'불러오는 중':'Loading'));
  }
  function enableNativeReload(container,url){
    container.querySelector('[data-native-navigation]').href=url.href;
    const note=container.querySelector('[data-native-reload-note]');
    if(note)note.hidden=true;
  }
  function enableRecovery(section,url){
    section.querySelector('[data-retry-page]').hidden=false;
    enableNativeReload(section,url);
  }
  function plainClick(event){
    return !event.defaultPrevented&&event.button===0&&!event.metaKey&&!event.ctrlKey&&!event.shiftKey&&!event.altKey;
  }
  lifetime.on(document,'click',event=>{
    if(!plainClick(event))return;
    const reload=event.target.closest('a[data-native-navigation][href]');
    if(reload?.href===location.href){
      event.preventDefault();
      location.reload();
    }
  });
  function showError(url,{surface=null,focusRetry=false,focusPage=true}={}){
    const main=surface||mainSurface(),{ko}=labels(url);if(!main)return;
    main.replaceChildren();main.setAttribute('aria-busy','false');delete document.body.dataset.pageLoading;
    const kind=surface?'results':'page',language=ko?'ko':'en';
    const template=document.head.querySelector(`template[data-navigation-error-template="${kind}"][lang="${language}"]`);
    const section=template.content.firstElementChild.cloneNode(true);
    enableRecovery(section,url);
    document.getElementById('page-navigation-status')?.remove();
    main.append(section);
    if(focusRetry)section.querySelector('[data-retry-page]').focus({preventScroll:true});
    else if(!surface&&focusPage)main.focus({preventScroll:true});
  }
  function initialFocus(){
    const active=document.activeElement;
    if(mainSurface()?.contains(active)){
      if(active.matches('[data-native-navigation]'))return {kind:'reload'};
      if(active.matches('[data-loading-return]'))return {kind:'breadcrumb'};
      return {kind:'main'};
    }
    if(active?.matches('.project-shell > summary'))return {kind:'chrome',selector:'.project-shell > summary'};
    if(active?.matches('.project-picker > summary'))return {kind:'chrome',selector:'.project-picker > summary'};
    if(active?.matches('.project-shell .brand'))return {kind:'chrome',selector:'.project-shell .brand'};
    if(active?.matches('.project-navigation a[data-destination]'))return {kind:'chrome',destination:active.dataset.destination};
    return null;
  }
  function initialChromeControl(focus){
    if(focus?.kind!=='chrome')return null;
    return focus.selector?document.querySelector(focus.selector):
      [...document.querySelectorAll('.project-navigation a[data-destination]')]
        .find(link=>link.dataset.destination===focus.destination);
  }
  function restoreInitialFocus(focus){
    if(!focus||document.activeElement!==document.body)return;
    const main=mainSurface();
    const visible=node=>node?.getClientRects().length;
    if(focus.kind==='chrome'){
      const target=initialChromeControl(focus);
      const fallback=[...document.querySelectorAll('.project-shell > summary,.project-shell .brand')].find(visible);
      (visible(target)?target:fallback)?.focus({preventScroll:true});
      return;
    }
    const target=focus.kind==='reload'?main?.querySelector('[data-retry-page]'):
      focus.kind==='breadcrumb'?main?.querySelector('.breadcrumb a'):null;
    (target||main)?.focus({preventScroll:true});
  }
  function paintLoadingFrame(){
    // Let the pending frame paint before expensive DOM parsing/mounting. Motion
    // uses compositor transforms so it does not require a JS animation loop.
    return new Promise(resolve=>{if(document.hidden)setTimeout(resolve,0);else requestAnimationFrame(()=>setTimeout(resolve,0));});
  }
  async function go(href,{pop=false,retry=false,trigger=null}={}){
    const url=new URL(href,location.href);if(!eligible(url)){location.assign(url.href);return;}
    const context=loadingContext(url,trigger);
    const catalogue=catalogueResults.forDestination(url);
    const token=++sequence;pending?.abort();pending=new AbortController();const controller=pending;
    const saved=pop?state().viewerPageScroll:null;
    if(!pop&&!retry)saveScroll();
    if(!catalogue){disposeReader?.();disposeReader=null;}
    if(!pop&&!retry)history.pushState({},'',url.href);
    currentRoute=route(url);readState='loading';
    let pagingFocus=null;
    try {
      if(catalogue)pagingFocus=catalogueResults.begin(catalogue,url,{retry,trigger});else showLoading(url,context);
      const response=await fetch(url.href,{credentials:'same-origin',cache:'no-store',redirect:'error',signal:controller.signal});
      const html=await response.text();
      if(token!==sequence||controller.signal.aborted)return;
      await paintLoadingFrame();
      if(token!==sequence||controller.signal.aborted)return;
      const page=readPageDocument(html,response,destination(url),bundle);
      if(!page){location.replace(url.href);return;}
      await paintLoadingFrame();
      if(token!==sequence||controller.signal.aborted)return;
      const applyCatalogue=catalogue?catalogueResults.prepareMount(catalogue,page,pagingFocus):null;
      attachPageDocument(page.parsed,bundleNode,applyCatalogue);
      readState='mounted';pending=null;
      if(!url.hash&&!catalogue)window.scrollTo(0,0);
      if(!catalogue)disposeReader=startReader(go);
      if(pop&&saved&&Number.isFinite(saved.x)&&Number.isFinite(saved.y)&&saved.x>=0&&saved.y>=0&&saved.y<100000000)window.scrollTo(saved.x,saved.y);
      if(!url.hash&&!catalogue){const main=mainSurface();main.focus({preventScroll:true});}
      announceOutcome(url,page.outcome);
      if(catalogue)document.dispatchEvent(new Event('viewer:catalogue-results'));
      document.dispatchEvent(new CustomEvent('viewer:navigated',{detail:{url:url.href}}));
    } catch(error){
      if(token!==sequence||controller.signal.aborted)return;
      readState='failed';pending=null;
      showError(url,{surface:catalogue?.querySelector('[data-catalogue-results]'),focusRetry:pagingFocus&&document.activeElement===pagingFocus});
    }
  }
  if(document.body.dataset.initialRead==='pending'){
    const url=new URL(location.href),title=document.title;
    const recovery=mainSurface()?.querySelector('.initial-recovery');
    showLoading(url,loadingContext(url,null),initialFocus()?.kind!=='chrome');
    if(recovery){
      enableNativeReload(recovery,url);
      mainSurface().append(recovery);
    }
    document.body.dataset.initialEnhanced='true';
    const finish=()=>{
      const focus=initialFocus();
      const drawerOpen=matchMedia('(max-width:980px)').matches&&document.querySelector('.project-shell')?.open;
      const outcome=attachInitialDocument(bundleNode,destination(url));
      if(outcome){
        const recovery=document.getElementById('viewer-content')?.querySelector('[data-navigation-error]');
        if(recovery){
          enableRecovery(recovery,url);
          // The existing live region announces the same error heading.
          recovery.removeAttribute('role');
        }
        announceOutcome(url,outcome);
      }else{
        const pending=mainSurface();if(pending)pending.id='viewer-content';
        document.body.append(bundleNode);
      }
      delete document.body.dataset.initialRead;delete document.body.dataset.initialEnhanced;delete document.body.dataset.pageLoading;
      if(!outcome)showError(url,{focusRetry:focus?.kind==='reload',focusPage:focus?.kind!=='chrome'});
      document.getElementById('viewer-content')?.removeAttribute('aria-busy');document.title=title;lifetime.dispose();
      const initialDrawer=drawerOpen?{focus:initialChromeControl(focus)}:null;
      createPageNavigation({startReader,initialDrawer});
      restoreInitialFocus(focus);
    };
    if(document.readyState==='loading')lifetime.on(document,'DOMContentLoaded',finish,{once:true});
    else finish();
    return;
  }
  lifetime.on(document,'click',event=>{
    if(!plainClick(event))return;
    if(event.target.closest('button[data-retry-page]')){go(location.href,{retry:true});return;}
    const link=event.target.closest('a[href]');
    if(!link||link.hasAttribute('data-native-navigation')||link.hasAttribute('download')||link.target&&link.target!=='_self')return;
    const url=new URL(link.href,location.href);
    if(!eligible(url)||(route(url)===route(location)&&url.hash))return;
    event.preventDefault();
    if(catalogueResults.prepareFilter(link,url))go(url.href,{trigger:link});
  });
  lifetime.on(document,'submit',event=>{
    const form=event.target;if(event.defaultPrevented||form.method.toLowerCase()!=='get'||form.target&&form.target!=='_self')return;
    const url=new URL(form.action,location.href);if(!eligible(url))return;
    const values=new FormData(form);if(event.submitter?.name)values.append(event.submitter.name,event.submitter.value);
    if([...values.values()].some(value=>typeof value!=='string'))return;
    event.preventDefault();
    if(!checkCatalogueSearch(form,true))return;
    url.search=new URLSearchParams(values).toString();go(url.href);
  });
  lifetime.on(document,'change',event=>{
    const select=event.target.closest('select[data-language-picker]');
    if(!select?.value)return;
    const address=readState==='mounted'?select.value:requestedLanguageDestination(location.href,select.value);
    go(address);
  });
  lifetime.on(window,'popstate',()=>{if(route(location)!==currentRoute)go(location.href,{pop:true});});
  let scrollFrame=null;
  lifetime.on(window,'scroll',()=>{if(scrollFrame===null)scrollFrame=lifetime.frame(()=>{scrollFrame=null;saveScroll();});},{passive:true});
  lifetime.on(window,'pagehide',event=>{pending?.abort();disposeReader?.();disposeReader=null;if(!event.persisted)lifetime.dispose();});
  lifetime.on(window,'pageshow',event=>{if(event.persisted)location.reload();});
  disposeReader=startReader(go,initialDrawer);
}
