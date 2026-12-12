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
  if (view.session !== sid) return;
  const scope = `/api/sessions/${encodeURIComponent(sid)}/media/${name}`;
  const audio = /\.(?:mp3|m4a|wav|flac|ogg|oga|opus|aac|weba)$/i.test(name);
  const box = el('div','media-document');
  openDrawer('media','Media',[],[box]);
  mountPlayer(box,scope,audio,'Attached media');
}
function mountFileMedia(tab){
  if (tab.panel.querySelector('.fh-media-player')) return;
  const {scope, mime, name, size} = tab.data;
  mountPlayer(tab.panel,scope,mime.startsWith('audio/'),name,fileSize(size));
}
function mountPlayer(box,scope,audio,name,size){
  const player = el(audio?'audio':'video','fh-media-player');
  player.controls = true;
  player.playsInline = true;
  player.preload = 'metadata';
  player.setAttribute('aria-label',name);
  const info = el('p','lede',size ? `${name} · ${size}` : name);
  const error = el('p','preview-error');
  error.setAttribute('role','status');
  box.replaceChildren(player,info,error);
  let held = '', timer;
  const active = () => player.isConnected && !box.hidden && !$('drawer').hidden;
  const observer = new MutationObserver(() => {
    if (active()) return;
    observer.disconnect();
    clearTimeout(timer);
    player.onerror = null;
    player.pause();
    player.removeAttribute('src');
    player.load();
    player.remove();
  });
  observer.observe($('drawer'),{attributes:true,attributeFilter:['hidden'],childList:true,subtree:true});
  player.onerror = () => {
    error.textContent = player.error?.code === 2 ? 'Could not read the file. Refresh the preview to try again.' :
      'Cannot play this format here. Try MP4 (H.264/AAC) or WebM, or open the original in another player.';
  };
  // Keep the same URL valid for later seeks. Never send the main session token to a media element.
  async function refresh(){
    try {
      const grant = await api('/api/ticket?'+new URLSearchParams({scope,held}));
      if (!active()) return;
      if (held !== grant.ticket) {
        held = grant.ticket;
        player.src = withTicket(scope,held);
      }
      timer = setTimeout(refresh, grant.expires_in*500);
    } catch(err) {
      if (!active()) return;
      if (held) timer = setTimeout(refresh,30000);
      else error.textContent = err.message;
    }
  }
  void refresh();
}
