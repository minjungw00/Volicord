// Presentation shared by the first streamed frame and enhanced page reads.
function createPageNavigationSurface(destination) {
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
  return {mainSurface,appendLoading,showLoading,showError,enableNativeReload,enableRecovery,announce,announceOutcome};
}

const navigationControlSelectors = [
  '.project-shell > summary',
  '.project-picker > summary',
  '.project-shell .brand',
  '.rail-close',
  'select[data-language-picker]',
  '[data-project-lookup] input[name=project]',
  '[data-project-lookup] button'
];

function captureNavigationFocus(main) {
  const active=document.activeElement;
  const shell=document.querySelector('.project-shell');
  const picker=shell?.querySelector('details.project-picker');
  const drawerOpen=matchMedia('(max-width:980px)').matches&&shell?.open;
  const chrome=shell?.contains(active) ?? false;
  let focus=null;
  if (main?.contains(active)) {
    const kind=active.matches('[data-native-navigation]')?'reload':
      active.matches('[data-loading-return]')?'breadcrumb':'main';
    focus={kind};
  } else if (chrome) {
    const selector=navigationControlSelectors.find(value=>active.matches(value));
    if (selector) focus={kind:'chrome',selector};
    else for (const field of ['destination','project-choice','state']) {
      const value=active.getAttribute('data-'+field);
      if (value!==null) {
        focus={kind:'chrome',selector:'[data-'+field+']',field,value};
        break;
      }
    }
  }
  return {focus,chrome,drawerOpen,pickerOpen:picker?.open&&chrome};
}

function navigationControl(focus) {
  if (focus?.kind!=='chrome') return null;
  const controls=document.querySelectorAll(focus.selector);
  if (!focus.field) return controls[0];
  return [...controls].find(control=>control.getAttribute('data-'+focus.field)===focus.value);
}

function restoreNavigationDrawer(handoff) {
  if (handoff.pickerOpen) {
    const picker=document.querySelector('.project-shell details.project-picker');
    if (picker) picker.open=true;
  }
  return handoff.drawerOpen?{focus:navigationControl(handoff.focus)}:null;
}

function restoreNavigationFocus(handoff, main, focusMain=false) {
  if (document.activeElement!==document.body) return;
  const focus=handoff.focus;
  if (handoff.chrome) {
    const visible=node=>node?.getClientRects().length;
    const target=navigationControl(focus);
    const fallback=[...document.querySelectorAll('.project-shell > summary,.project-shell .brand')].find(visible);
    (visible(target)?target:fallback)?.focus({preventScroll:true});
    return;
  }
  const target=focus?.kind==='reload'?main?.querySelector('[data-retry-page]'):
    focus?.kind==='breadcrumb'?main?.querySelector('.breadcrumb a'):null;
  if (target||focus||focusMain) (target||main)?.focus({preventScroll:true});
}
