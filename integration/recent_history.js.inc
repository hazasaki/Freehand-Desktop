  drawHistory(data.history, atWork(data.state));
  if (data.earlier?.length) {
    // Preserve composer history, including queued prompts. Branch/rewind use the original turn numbers.
    view.sent = data.earlier.concat(view.sent);
    const first = data.history[0].n;
    const more = el("button", "link", "Show earlier messages");
    more.type = "button";
    more.style.display = "block";
    more.onclick = guard(async () => {
      if (!current()) return;
      more.disabled = true;
      try { await openSession(id, false, first); }
      finally { more.disabled = false; }
    });
    log.prepend(more);
    toBottom();
  } else if (Number.isSafeInteger(beforeTurn)) {
    // Stay near the reading boundary rather than jumping back to the newest answer.
    const boundary = log.querySelector(`.you[data-n="${beforeTurn}"]`);
    if (boundary) {
      view.stuck = false;
      log.scrollTop += boundary.getBoundingClientRect().top - log.getBoundingClientRect().top - log.clientHeight * .7;
      lastScrollTop = log.scrollTop;
      syncLatest();
    }
  }
