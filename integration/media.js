// Session-owned uploads use the same attachment cards, draft and message paths as desktop files.
const isSwarmMedia = f => /\.(mp4|m4v|mov|3gp|webm|mkv|avi|ogv|mp3|m4a|wav|flac|ogg|oga|opus|aac|weba)$/i.test(f.name);
let preparingMedia = false;
function attach(files, asPaths=false) {
  if (view.session || !files.some(f => isSwarmMedia(f) && !pathOf(f))) return attachReady(files, asPaths);
  if (preparingMedia || view.sending) { toast('Wait for the current conversation to open.'); return; }
  preparingMedia = true;
  const key = draftKey();
  const pending = {key, name:'Media', progress:'Opening conversation…'};
  attachmentReads.push(pending); drawThumbs();
  ensureSession().then(ok => { if (ok && !pending.cancelled) attachReady(files,asPaths); })
    .catch(err=>toast(err.message)).finally(()=>{
      preparingMedia=false;
      const i=attachmentReads.indexOf(pending); if(i>=0) attachmentReads.splice(i,1);
      drawThumbs();
    });
}
function uploadMedia(file,key,files){
  const sid=view.session, ext=file.name.split('.').pop().toLowerCase();
  const read={key,name:file.name,progress:'Uploading…'};attachmentReads.push(read);
  if(!sid || file.size<12 || file.size>2147483648){read.error='Select a media file up to 2 GiB.';return;}
  const req=new XMLHttpRequest();read.abort=()=>req.abort();
  req.open('POST',`/api/sessions/${encodeURIComponent(sid)}/media/${ext}`);
  for(const [k,v] of Object.entries(window.freehandAuthHeaders()))req.setRequestHeader(k,v);
  req.setRequestHeader('Content-Type','application/octet-stream');req.responseType='json';
  req.upload.onprogress=e=>{if(!read.cancelled && e.lengthComputable){read.progress=`Uploading · ${Math.round(e.loaded/e.total*100)}%`;if(read.label)read.label.textContent=read.progress;}};
  req.onloadend=()=>{
    if(read.cancelled)return;
    const data=req.response;
    if(req.status!==200 || !data?.path || data.size!==file.size){read.error=data?.error||'Upload failed. Remove the file and try again.';}
    else {
      files.push({path:data.path,name:file.name,size:file.size,media:data.filename});
      draftFiles[key]=files;const i=attachmentReads.indexOf(read);if(i>=0)attachmentReads.splice(i,1);
    }
    saveDrafts();if(draftKey()===key)drawThumbs();
  };
  req.send(file);
}
async function playMedia(sid,name){
  const url=`/api/sessions/${encodeURIComponent(sid)}/media/${name}`;
  const ticket=await api('/api/ticket?scope='+encodeURIComponent(url));
  if(view.session!==sid)return;
  const audio=/\.(?:mp3|m4a|wav|flac|ogg|oga|opus|aac|weba)$/.test(name);
  const player=el(audio?'audio':'video','fh-media-player');player.controls=true;player.preload='metadata';
  player.setAttribute('aria-label','Attached media');player.src=withTicket(url,ticket.ticket);
  const info=el('p','',audio?'Audio attachment':'Video attachment');
  player.onerror=()=>{info.textContent='This browser cannot play the file. The agent can still access the stored copy.';};
  openDrawer('media','Media',[],[player,info]);
  const observer=new MutationObserver(()=>{if(view.drawer!=='media'||!player.isConnected){player.pause();player.removeAttribute('src');player.load();observer.disconnect();}});
  observer.observe($('drawer'),{attributes:true,childList:true,subtree:true});
}
