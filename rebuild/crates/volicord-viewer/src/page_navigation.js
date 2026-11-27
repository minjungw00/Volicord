// Progressive live-page navigation over the existing authoritative GET reader.
// Content is never cached or generated here; native links remain the fallback.
function createPageNavigation({startReader}) {
  if(document.body.dataset.viewerMode!=='live'||typeof fetch!=='function'||typeof DOMParser!=='function'){startReader(null);return;}
  const lifetime=createReaderLifetime();
  const bundleNode=document.querySelector('script[data-viewer-reading]');
  const bundle=bundleNode?.textContent;
  const defaults=document.head.querySelector('meta[name="volicord-navigation-defaults"]')?.dataset;
  function destination(url){
    const param=name=>url.searchParams.get(name)??defaults?.[name];
    return {project:param('project')?.toLowerCase(),locale:param('locale'),language:param('language'),view:param('view'),work:url.searchParams.get('work')?.toLowerCase()};
  }
  const route=url=>url.pathname+url.search;
  let currentRoute=route(location),sequence=0,pending=null,disposeReader=null,loading=false;
  const state=()=>history.state&&typeof history.state==='object'?history.state:{};
  function eligible(url){return url.origin===location.origin&&url.pathname==='/'&&!url.searchParams.has('guarded');}
  function announce(text){
    let node=document.getElementById('page-navigation-status');
    if(!node){node=document.createElement('p');node.id='page-navigation-status';node.className='sr-only';node.setAttribute('role','status');node.setAttribute('aria-live','polite');document.body.append(node);}
    node.textContent=text;
  }
  function labels(url){
    const target=destination(url);
    const ko=(target.locale||document.documentElement.lang)==='ko';
    const view=target.view||document.body.dataset.view||'overview';
    const name=view==='overview'?(ko?'개요':'Overview'):view==='repository'?(ko?'저장소 설명':'Repository explanation'):(ko?'작업':'Work');
    return {ko,name,view};
  }
  function saveScroll(){
    if(!loading&&route(location)===currentRoute)history.replaceState({...state(),viewerPageScroll:{x:scrollX,y:scrollY}},'');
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
    if(!loading&&sameProject&&sameLanguage){
      if(nextView==='work'&&work&&trigger?.dataset.workLink===work)title=trigger.querySelector('h3')?.textContent||trigger.closest('.continue-card')?.querySelector('h2')?.textContent;
      const article=document.querySelector('#viewer-content .doc');
      if(nextView===view&&((work&&article?.dataset.workId===work)||(view==='repository'&&!work))){
        title=article?.querySelector('.doc-head h1')?.textContent||title;
      }
    }
    return {project,count,title};
  }
  function loadingHeader(section,url,context){
    const {ko,view}=labels(url),work=url.searchParams.get('work');
    const node=(tag,className,text)=>{const n=document.createElement(tag);n.className=className;if(text)n.textContent=text;return n;};
    const heading=(text,className='')=>{const h=node('h1',className,text);if(!text){h.append(node('span','loading-title-placeholder'));h.setAttribute('aria-label',ko?'제목을 불러오는 중':'Loading title');}return h;};
    if(view==='overview'){
      section.classList.add('overview-page');
      const header=node('header','page-header'),title=node('div','project-title'),body=node('div','');
      const emblem=node('span','project-emblem',context.project?Array.from(context.project)[0]:'');emblem.setAttribute('aria-hidden','true');
      body.append(heading(context.project),node('p','project-meta',ko?'로컬 프로젝트 · 보존된 기록':'Local Project · retained records'));
      title.append(emblem,body);header.append(node('p','eyebrow','PROJECT OVERVIEW'),title);section.append(header);return section;
    }
    if(view==='work'&&!work){
      section.classList.add('catalogue-page');
      const header=node('header','page-header'),title=node('div','heading-count');
      title.append(heading(ko?'작업':'Work','index-title'));if(context.count)title.append(node('span','',context.count));
      header.append(node('p','eyebrow',context.project),title,node('p','overview-lead',ko?'진행 중인 일부터 지난 조사까지, 목표와 결과를 함께 찾아 읽습니다.':'Find and read recorded goals, progress and investigations.'));
      section.append(header);return section;
    }
    const article=node('article','doc');article.dataset.readingLayout='grouped';
    const toc=node('details','document-nav');toc.dataset.overflow='true';toc.inert=true;toc.setAttribute('aria-hidden','true');
    const summary=node('summary','');summary.append(node('span','toc-label',ko?'목차':'Contents'),node('span','toc-cue',work?(ko?'작업 설명':'Work explanation'):(ko?'저장소 설명':'Repository explanation')),node('span','toc-position'),node('span','','⌄'));toc.append(summary);
    const breadcrumb=node('p','breadcrumb'),back=node('a','',work?(ko?'← 작업':'← Work'):(ko?'← 개요':'← Overview'));
    const backUrl=new URL(url);for(const key of ['work','from'])backUrl.searchParams.delete(key);backUrl.searchParams.set('view',work?'work':'overview');breadcrumb.append(back);back.href=backUrl.href;
    const group=node('section','work-reading-group'),header=node('header','doc-head');
    header.append(heading(context.title));
    if(work){const id=node('p','work-identifier');id.append(node('span','',ko?'작업 ID':'Work ID'),node('code','',work));header.append(id);}
    group.append(header);article.append(toc,breadcrumb,group);section.append(article);return group;
  }
  const mainSurface=()=>document.getElementById(document.body.dataset.initialRead==='pending'?'viewer-pending-content':'viewer-content');
  const catalogueResults=createCatalogueResults({getSurface:mainSurface,appendLoading,announce,destination});
  function appendLoading(content,kind,ko){
    const language=ko?'ko':'en';
    const template=document.head.querySelector(`template[data-navigation-loading-template="${kind}"][lang="${language}"]`);
    content.append(template.content.cloneNode(true));
  }
  function showLoading(url,context){
    const {ko,name,view}=labels(url),main=mainSurface();
    if(!main)throw Error('missing reader surface');
    document.body.dataset.pageLoading='true';document.body.dataset.view=view;
    document.querySelectorAll('.project-navigation a').forEach(a=>{if(a.dataset.destination===view)a.setAttribute('aria-current','page');else a.removeAttribute('aria-current');});
    const mobile=document.querySelector('.mobile-location');if(mobile)mobile.textContent=name;
    main.replaceChildren();main.setAttribute('aria-busy','true');main.tabIndex=-1;
    const section=document.createElement('section');section.className='snapshot-page page-loading';section.lang=ko?'ko':'en';
    const content=loadingHeader(section,url,context);
    appendLoading(content,'page',ko);main.append(section);window.scrollTo(0,0);main.focus({preventScroll:true});
    document.title=name+' · Volicord';announce(name+' · '+(ko?'불러오는 중':'Loading'));
  }
  function enableRecovery(section,url){
    section.querySelector('[data-retry-page]').hidden=false;
    section.querySelector('[data-native-navigation]').href=url.href;
  }
  function showError(url,surface=null,focusRetry=false){
    const main=surface||mainSurface(),{ko}=labels(url);if(!main)return;
    main.replaceChildren();main.setAttribute('aria-busy','false');delete document.body.dataset.pageLoading;
    const kind=surface?'results':'page',language=ko?'ko':'en';
    const template=document.head.querySelector(`template[data-navigation-error-template="${kind}"][lang="${language}"]`);
    const section=template.content.firstElementChild.cloneNode(true);
    enableRecovery(section,url);
    document.getElementById('page-navigation-status')?.remove();
    main.append(section);
    if(focusRetry)section.querySelector('[data-retry-page]').focus({preventScroll:true});
    else if(!surface)main.focus({preventScroll:true});
  }
  function paintLoadingFrame(){
    // Let the pending frame paint before expensive DOM parsing/mounting. Motion
    // uses compositor transforms so it does not require a JS animation loop.
    return new Promise(resolve=>{if(document.hidden)setTimeout(resolve,0);else requestAnimationFrame(()=>setTimeout(resolve,0));});
  }
  async function go(destination,{pop=false,retry=false,trigger=null}={}){
    const url=new URL(destination,location.href);if(!eligible(url)){location.assign(url.href);return;}
    const context=loadingContext(url,trigger);
    const catalogue=catalogueResults.forDestination(url);
    const token=++sequence;pending?.abort();pending=new AbortController();const controller=pending;
    const saved=pop?state().viewerPageScroll:null;
    if(!pop&&!retry)saveScroll();
    if(!catalogue){disposeReader?.();disposeReader=null;}
    if(!pop&&!retry)history.pushState({},'',url.href);
    currentRoute=route(url);loading=true;
    let pagingFocus=null;
    try {
      if(catalogue)pagingFocus=catalogueResults.begin(catalogue,url,{retry,trigger});else showLoading(url,context);
      const response=await fetch(url.href,{credentials:'same-origin',cache:'no-store',redirect:'error',signal:controller.signal});
      const html=await response.text();
      if(token!==sequence||controller.signal.aborted)return;
      await paintLoadingFrame();
      if(token!==sequence||controller.signal.aborted)return;
      const page=readPageDocument(html,response,destination(url).project,bundle);
      if(!page){location.replace(url.href);return;}
      await paintLoadingFrame();
      if(token!==sequence||controller.signal.aborted)return;
      const applyCatalogue=catalogue?catalogueResults.prepareMount(catalogue,page,pagingFocus):null;
      attachPageDocument(page.parsed,bundleNode,applyCatalogue);
      loading=false;pending=null;
      if(!url.hash&&!catalogue)window.scrollTo(0,0);
      if(!catalogue)disposeReader=startReader(go);
      if(pop&&saved&&Number.isFinite(saved.x)&&Number.isFinite(saved.y)&&saved.x>=0&&saved.y>=0&&saved.y<100000000)window.scrollTo(saved.x,saved.y);
      if(!url.hash&&!catalogue){const main=mainSurface();main.focus({preventScroll:true});}
      announce(labels(url).name+' · '+(labels(url).ko?'불러왔습니다':'Loaded'));
      if(catalogue)document.dispatchEvent(new Event('viewer:catalogue-results'));
      document.dispatchEvent(new CustomEvent('viewer:navigated',{detail:{url:url.href}}));
    } catch(error){
      if(token!==sequence||controller.signal.aborted)return;
      loading=false;pending=null;
      showError(url,catalogue?.querySelector('[data-catalogue-results]'),pagingFocus&&document.activeElement===pagingFocus);
    }
  }
  if(document.body.dataset.initialRead==='pending'){
    const url=new URL(location.href),title=document.title;
    showLoading(url,loadingContext(url,null));
    document.body.dataset.initialEnhanced='true';
    const finish=()=>{
      const delivered=attachInitialDocument(bundleNode);
      if(delivered){
        const recovery=document.getElementById('viewer-content')?.querySelector('[data-navigation-error]');
        if(recovery)enableRecovery(recovery,url);
      }else{
        const pending=mainSurface();if(pending)pending.id='viewer-content';
        document.body.append(bundleNode);
      }
      delete document.body.dataset.initialRead;delete document.body.dataset.initialEnhanced;delete document.body.dataset.pageLoading;
      if(!delivered)showError(url);
      document.getElementById('viewer-content')?.removeAttribute('aria-busy');document.title=title;lifetime.dispose();
      createPageNavigation({startReader});
    };
    if(document.readyState==='loading')lifetime.on(document,'DOMContentLoaded',finish,{once:true});
    else finish();
    return;
  }
  lifetime.on(document,'click',event=>{
    if(event.defaultPrevented||event.button!==0||event.metaKey||event.ctrlKey||event.shiftKey||event.altKey)return;
    if(event.target.closest('button[data-retry-page]')){go(location.href,{retry:true});return;}
    const link=event.target.closest('a[href]');
    if(!link||link.hasAttribute('download')||link.target&&link.target!=='_self')return;
    const url=new URL(link.href,location.href);
    if(link.dataset.nativeNavigation){
      // Following the current fragment can scroll the existing error document.
      // A browser reload reads the document again with the same destination.
      if(url.hash&&url.href===location.href){
        event.preventDefault();location.reload();
      }
      return;
    }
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
    if(select?.value)go(catalogueResults.languageDestination(select.value));
  });
  lifetime.on(window,'popstate',()=>{if(route(location)!==currentRoute)go(location.href,{pop:true});});
  let scrollFrame=null;
  lifetime.on(window,'scroll',()=>{if(scrollFrame===null)scrollFrame=lifetime.frame(()=>{scrollFrame=null;saveScroll();});},{passive:true});
  lifetime.on(window,'pagehide',event=>{pending?.abort();disposeReader?.();disposeReader=null;if(!event.persisted)lifetime.dispose();});
  lifetime.on(window,'pageshow',event=>{if(event.persisted)location.reload();});
  disposeReader=startReader(go);
}
