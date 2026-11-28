// Progressive live-page navigation over the existing authoritative GET reader.
// Content is never cached or generated here; native links remain the fallback.
function createPageNavigation({startReader,initialDrawer=null}) {
  if(document.body.dataset.viewerMode!=='live'||typeof fetch!=='function'||typeof DOMParser!=='function'){startReader(null,initialDrawer);return;}
  const lifetime=createReaderLifetime();
  const bundleNode=document.querySelector('script[data-viewer-reading]');
  const bundle=bundleNode?.textContent;
  const defaults=document.head.querySelector('meta[name="volicord-navigation-defaults"]')?.dataset;
  const {destination,documentReturn,requestedLanguageDestination}=createReaderRoutes(defaults);
  const {mainSurface,appendLoading,showLoading,showError,enableNativeReload,enableRecovery,announce,announceOutcome}=
    createPageNavigationSurface(destination);
  const route=url=>url.pathname+url.search;
  let currentRoute=route(location),sequence=0,pending=null,reader=null,readState='mounted';
  const state=()=>history.state&&typeof history.state==='object'?history.state:{};
  function eligible(url){return url.origin===location.origin&&url.pathname==='/'&&!url.searchParams.has('guarded');}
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
  const catalogueResults=createCatalogueResults({getSurface:mainSurface,appendLoading,announce,destination});
  lifetime.on(document,'click',event=>{
    if(event.defaultPrevented||!isUnmodifiedPrimaryInput(event))return;
    const reload=event.target.closest('a[data-native-navigation][href]');
    if(reload?.href===location.href){
      event.preventDefault();
      location.reload();
    }
  });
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
    if(!catalogue)reader?.disposeContent();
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
      const handoff=catalogue?null:captureNavigationFocus(mainSurface());
      if(!catalogue)reader?.dispose();
      attachPageDocument(page.parsed,bundleNode,applyCatalogue);
      readState='mounted';pending=null;
      if(!url.hash&&!catalogue)window.scrollTo(0,0);
      if(!catalogue)reader=startReader(go,restoreNavigationDrawer(handoff));
      if(pop&&saved&&Number.isFinite(saved.x)&&Number.isFinite(saved.y)&&saved.x>=0&&saved.y>=0&&saved.y<100000000)window.scrollTo(saved.x,saved.y);
      if(!catalogue)restoreNavigationFocus(handoff,mainSurface(),!url.hash);
      announceOutcome(url,page.outcome);
      if(catalogue)document.dispatchEvent(new Event('viewer:catalogue-results'));
      document.dispatchEvent(new CustomEvent('viewer:navigated',{detail:{url:url.href}}));
    } catch(error){
      if(token!==sequence||controller.signal.aborted)return;
      readState='failed';pending=null;
      showError(url,{
        surface:catalogue?.querySelector('[data-catalogue-results]'),
        focusRetry:pagingFocus&&document.activeElement===pagingFocus,
        focusPage:!captureNavigationFocus(mainSurface()).chrome
      });
    }
  }
  if(document.body.dataset.initialRead==='pending'){
    const url=new URL(location.href),title=document.title;
    const recovery=mainSurface()?.querySelector('.initial-recovery');
    showLoading(url,loadingContext(url,null),!captureNavigationFocus(mainSurface()).chrome);
    if(recovery){
      enableNativeReload(recovery,url);
      mainSurface().append(recovery);
    }
    document.body.dataset.initialEnhanced='true';
    const finish=()=>{
      const handoff=captureNavigationFocus(mainSurface());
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
      if(!outcome)showError(url,{focusRetry:handoff.focus?.kind==='reload',focusPage:!handoff.chrome});
      document.getElementById('viewer-content')?.removeAttribute('aria-busy');document.title=title;lifetime.dispose();
      createPageNavigation({startReader,initialDrawer:restoreNavigationDrawer(handoff)});
      restoreNavigationFocus(handoff,mainSurface());
    };
    if(document.readyState==='loading')lifetime.on(document,'DOMContentLoaded',finish,{once:true});
    else finish();
    return;
  }
  lifetime.on(document,'click',event=>{
    if(event.defaultPrevented||!isUnmodifiedPrimaryInput(event))return;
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
  lifetime.on(window,'pagehide',event=>{pending?.abort();reader?.dispose();reader=null;if(!event.persisted)lifetime.dispose();});
  lifetime.on(window,'pageshow',event=>{if(event.persisted)location.reload();});
  reader=startReader(go,initialDrawer);
}
