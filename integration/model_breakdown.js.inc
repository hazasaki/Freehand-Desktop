        const missing = found.some(s => s.cost_known === false);
        const byTokens = choice === 'tokens' || (!choice && missing);
        for (const [index,b] of [...metric.children].entries()) {
          const on = byTokens === (index === 0);
          b.classList.toggle('on',on);
          b.setAttribute('aria-pressed',String(on));
        }
        const models = new Map();
        let ringTotal = 0;
        for (const s of found) {
          const m = models.get(s.model) || {cost:0, priced:false, ids:new Set(), tokens:0, partial:false};
          const used = (s.input || 0) + (s.output || 0);
          const amount = byTokens ? used : s.cost || 0;
          m.cost += amount;
          ringTotal += amount;
          m.tokens += used;
          m.ids.add(s.id);
          m.count = m.ids.size;
          m.partial ||= s.cost_known === false;
          m.priced ||= s.cost_known !== false || (s.calls > s.unpriced);
          models.set(s.model, m);
        }
        if (!models.size) return;
        result.append(modelsHeader, modelRing(models, ringTotal, byTokens));
        if (missing) result.append(text('No price is available for some calls. Cost totals and shares cover priced calls only. Tokens include all recorded calls.'));
        if (found.some(s => s.legacy)) result.append(text('Older conversations without a full log use their last saved model and date.'));
