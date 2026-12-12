      const modelsHeader = el('div', 'fh-model-header');
      const stamp = el('span', 'fh-model-stamp');
      const metric = seg([['tokens','Tokens'],['cost','Cost']], 'tokens', key => { choice = key; draw(); });
      metric.setAttribute('aria-label','Model breakdown');
      metric.setAttribute('role','group');
      let choice = null, fetching = false;
      const updated = () => { stamp.textContent = 'Updated ' + new Date().toLocaleTimeString(); };
      const refresh = async () => {
        if (fetching || !active(result)) return;
        fetching = true;
        try {
          const next = await request('usage');
          if (!active(result)) return;
          const today = new Date().toDateString();
          if (day !== today || JSON.stringify(data.items) !== JSON.stringify(next.items)) {
            day = today;
            data.items = next.items;
            const picker = filter.querySelector('select');
            for (const {service: name} of data.items) {
              if (name && !services.includes(name)) {
                services.push(name);
                picker.add(new Option(name,name));
              }
            }
            filter.hidden = !services.length;
            draw();
          }
          updated();
        } catch {
          stamp.textContent = 'Refresh failed · showing previous data';
        } finally { fetching = false; }
      };
      let day = new Date().toDateString();
      const controls = el('div','fh-usage-refresh');
      controls.append(stamp, button('Refresh', refresh));
      controls.title = 'Local usage updates every 10 seconds while visible';
      modelsHeader.append(el('h3','','By model'),metric);
      updated();
      result.before(controls);
      const timer = setInterval(() => {
        if (!active(result)) { clearInterval(timer); return; }
        if (!document.hidden) void refresh();
      },10000);
      draw();
