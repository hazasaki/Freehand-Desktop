// The composer uses the same service snapshot as the sidebar, never a token-based quota estimate.
(() => {
  const bar = el('div', 'fh-usage');
  const context = el('button', 'fh-context');
  const track = el('span', 'fh-track');
  const fill = el('span');
  const count = el('b'), share = el('span', 'fh-share');
  track.append(fill);
  track.setAttribute('aria-hidden', 'true');
  context.append('Context', track, count, share);
  context.onclick = () => showContext();
  const quota = el('button', 'fh-quota');
  quota.onclick = () => openSettings('defaults');
  bar.append(context, quota);
  $('composer').after(bar);

  function paint() {
    const st = view.state, used = st?.context_tokens, size = st?.context_window;
    const known = Number.isFinite(used) && used >= 0;
    const total = Number.isFinite(size) && size > 0;
    const pct = known && total ? Math.min(100, 100 * used / size) : null;
    context.disabled = !st;
    track.hidden = pct === null;
    fill.style.width = `${pct ?? 0}%`;
    count.textContent = (known ? tokens(used) : '—') + (total ? ` / ${tokens(size)}` : '');
    share.textContent = pct === null ? '' : `${Number(pct.toFixed(1))}%`;
    context.title = known ? `Last request: ${used.toLocaleString()}${total ? ` / ${size.toLocaleString()}` : ''} tokens in context` : 'Context usage is available after a request';
    context.setAttribute('aria-label', context.title);

    const { item, name, at } = serviceLimits;
    const windows = item?.state === 'ok' && item.service === name ? item.windows.filter(w => Number.isFinite(w.used_percent)) : [];
    const remaining = w => Math.max(0, Math.min(100, Math.round(100 - w.used_percent)));
    const label = w => w.minutes === 10080 ? '7d' : !w.minutes ? 'Plan' : w.minutes % 1440 === 0 ? `${w.minutes / 1440}d` : w.minutes % 60 === 0 ? `${w.minutes / 60}h` : `${w.minutes}m`;
    quota.replaceChildren('Quota');
    const details = [name, item?.plan, item?.source].filter(Boolean);
    if (windows.length) {
      for (const w of windows) {
        const left = remaining(w);
        const value = el('span', 'fh-limit');
        value.append(label(w) + ' ', el('b', left <= 10 ? 'fh-low' : '', `${left}%`));
        quota.append(value);
        details.push(`${label(w)}: ${left}% left` + (w.resets_at ? ` · ${resetsIn(w.resets_at)} (${new Date(w.resets_at * 1000).toLocaleString()})` : ''));
      }
      quota.append('left');
    } else {
      const reason = { missing: 'Install Codex', signed_out: 'Sign in', error: 'Unavailable' }[item?.state];
      quota.append(el('b', '', reason || (name === 'ChatGPT plan' && !at ? '…' : '—')));
      details.push(reason || 'No subscription limit reported');
    }
    quota.title = details.join('\n') + '\nOpen plan settings';
    quota.setAttribute('aria-label', 'Quota: ' + quota.title);
  }
  window.paintComposerUsage = paint;
  window.onFreehandNoticeUnavailable = () => toast('Check Windows Settings → System → Notifications for Freehand Desktop.');
  // Reuse FreeHand's one-minute cache, including its in-flight request guard.
  function refresh() {
    if (!document.hidden && serviceLimits.name === 'ChatGPT plan') drawService(serviceLimits.name, true);
  }
  setInterval(refresh, 65000);
  document.addEventListener('visibilitychange', refresh);
  paint();
})();
