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
