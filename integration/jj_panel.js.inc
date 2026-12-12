      if (data.jj) {
        const tools = row(), content = el('div','git-content');
        const act = async (action, extra = {}) => {
          if (!active(body) || view.session !== sid) return;
          await post('git', {action, confirm:true, ...extra}, sid);
          if (active(body)) await open('git');
        };
        const show = (label, value) => {
          content.replaceChildren(el('pre','git-patch diff',value || 'No recorded changes.'));
          for (const tab of tools.children) tab.classList.toggle('on',tab.textContent === label);
        };
        const views = {'Snapshot':data.status, 'Diff':data.patch, 'Log':data.log, 'Workspaces':data.spaces};
        tools.classList.add('wb-tabs');
        for (const [label,value] of Object.entries(views)) tools.append(button(label,()=>show(label,value)));
        const machine = button('Time Machine',()=>{
          for (const tab of tools.children) tab.classList.toggle('on',tab===machine);
          const list = el('div','fh-history');
          content.replaceChildren(text('Compare a recorded snapshot with @. Recovery creates a separate workspace.'),list);
          for(const item of data.history){
            const detail=el('div');
            list.append(button(`${new Date(item.when).toLocaleString()} · ${item.label}`,async()=>{
              if(!detail.isConnected || view.session!==sid)return;
              if(detail.childNodes.length){detail.replaceChildren();return;}
              const {target,patch}=await request('git',{operation:item.id},sid);
              if(!detail.isConnected || view.session!==sid)return;
              detail.append(el('code','',target.slice(0,12)),el('pre','git-patch diff',patch||'Identical files.'));
              if(data.canEdit)detail.append(button('Recover a copy…',async()=>{
                if(!await confirmDialog('Recover this snapshot?',`Create a new workspace beside ${data.root} at ${target.slice(0,12)}. Your current files will not be replaced.`, 'Recover copy'))return;
                if(!detail.isConnected || view.session!==sid)return;
                const result=await post('git',{action:'jj-recover',confirm:true,operation:item.id,target},sid);
                detail.replaceChildren(text('Recovered workspace'),el('code','',result.path),button('Copy path',()=>copy(result.path)));
              }));
            }),detail);
          }
        });
        tools.append(machine);
        const head = row(el('b','', 'Jujutsu'), el('code','', '@ ' + data.revision.slice(0,12)));
        head.classList.add('git-heading');
        if (data.canEdit) {
          head.append(button('Snapshot files',()=>act('jj-snapshot')));
          if (!data.conflict && !data.empty) head.append(button('Commit…',async()=>{
            const message = await askText('Commit with Jujutsu', 'Commit the entire reviewed @ snapshot, then start a new change.');
            if(message?.trim()) await act('jj-commit',{message,revision:data.revision});
          }));
        }
        body.replaceChildren(head, text(data.canEdit ? 'Recorded state only. Snapshot files to include recent disk edits.' : 'Read only. Open the trusted workspace root to update it.'), tools,content);
        show('Snapshot',data.status);
        return;
      }
