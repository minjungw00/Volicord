// Adopt the first streamed document before starting enhanced navigation.
function prepareInitialNavigation({bundleNode,destination,surface,mount}){
  const lifetime=createReaderLifetime();
  const {mainSurface,showLoading,showError,enableNativeReload,enableRecovery,announceOutcome}=surface;
  lifetime.on(document,'click',handleNativeReload);
  const url=new URL(location.href),title=document.title;
  const recovery=mainSurface()?.querySelector('.initial-recovery');
  const picker=document.querySelector('.project-picker > :is(summary,.identity-project) [data-project-name]');
  const context={
    project:picker?.textContent.trim()||null,
    count:null,
    title:null,
    returnUrl:document.querySelector('[data-initial-return]')?.dataset.initialReturn
  };
  showLoading(url,context,!captureNavigationFocus(mainSurface()).chrome);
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
    mount(restoreNavigationDrawer(handoff));
    restoreNavigationFocus(handoff,mainSurface());
  };
  if(document.readyState==='loading')lifetime.on(document,'DOMContentLoaded',finish,{once:true});
  else finish();
}
