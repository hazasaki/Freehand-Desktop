"""Install the version-pinned native Freehand Web adapter, preserving original package files."""
import json
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
from swarm_icons import marks

HERE = Path(__file__).resolve().parent
cli = Path(shutil.which('freehand')).resolve()
if subprocess.check_output([cli, '--version'], text=True).strip() != 'freehand 0.1.5':
    raise SystemExit('Adapter targets freehand 0.1.5; refusing to modify another release.')
python = cli.parent / 'python'
root = Path(subprocess.check_output([python, '-c','import freehand;print(freehand.__path__[0])'],text=True).strip())
binpath = str(Path(shutil.which('freehand-tree')).resolve())

def edit(text, old, new):
    if text.count(old) != 1: raise SystemExit('Unexpected Freehand source; refused to patch.')
    return text.replace(old, new)

server = (root/'server.py').read_text()
if '# freehand-tree native adapter v1' not in server:
    mark='    def get(self, path: str, query: dict[str, str]) -> None:'
    code='''    # freehand-tree native adapter v1. Called only from authenticated GET/POST routes.
    def swarm_data(self, sid, action, data):
        folder = self.hub.controller(sid).dir
        body = json.dumps(data, ensure_ascii=False).encode()
        if len(body) > 4096:
            raise ApiError(413, "Swarm settings are too large.")
        def invoke():
            return subprocess.run([BINARY, action], input=body, cwd=folder, capture_output=True, timeout=8)
        if action == "native-route":
            with self.hub.lock:
                result = invoke()
        else:
            result = invoke()
        if result.returncode:
            raise ApiError(400, result.stderr.decode(errors="replace")[:400] or "Swarm data unavailable.")
        return json.loads(result.stdout)

'''.replace('BINARY',repr(binpath))
    server=edit(server,mark,code+mark)
    mark='        if parts == ["api", "ticket"]:'
    server=edit(server,mark,'''        if len(parts) == 4 and parts[:2] == ["api", "sessions"] and parts[3] == "swarm":
            self.json(self.swarm_data(parts[2], "native-state", {"run": query.get("run", "")}))
            return
'''+mark)
    mark='        if parts == ["api", "model-icons"]:'
    server=edit(server,mark,'''        if len(parts) == 4 and parts[:2] == ["api", "sessions"] and parts[3] == "swarm":
            return self.swarm_data(parts[2], "native-route", data)
'''+mark)
compile(server, 'server.py', 'exec')
index=(root/'web/index.html').read_text();panels=(root/'web/panels.js').read_text()
if '/swarm.js' not in index:
    index=edit(index,'</head>','<link rel="stylesheet" href="/swarm.css">\n</head>')
    index=edit(index,'</body>','<script src="/swarm.js"></script>\n</body>')
if 'window.freehandSwarm' not in panels:
    panels=edit(panels,'["preview", "Preview", "预览"]];','["preview", "Preview", "预览"], ["swarm", "Swarm", "Swarm"]];')
    panels=edit(panels,'    keep("freehand.panelTab", key);','    keep("freehand.panelTab", key);\n    if (key === "swarm") return window.freehandSwarm.open();')
    panels=edit(panels,'const shows = { changes:','const shows = { swarm: Boolean(sid), changes:')
app=(root/'web/app.js').read_text()
if '# freehand media: authenticated binary' not in server:
    mark='    def do_POST(self) -> None:'
    code=(HERE/'media_handler.py.inc').read_text().replace('BINARY',repr(binpath))
    server=edit(server,mark,code+mark)
    server=edit(server,'WEB = Path(__file__)', 'MEDIA_LIMIT = threading.BoundedSemaphore(4)\nWEB = Path(__file__)')
    mark='        if not self.allowed(changing=True):'
    server=edit(server,mark,'''        upload = re.fullmatch(r"/api/sessions/([a-zA-Z0-9_-]+)/media/([a-z0-9]{2,4})", urllib.parse.urlsplit(self.path).path)
        if upload:
            try:
                self.media_upload(*upload.groups())
            except ApiError as exc:
                self.json(exc.payload, exc.status)
            except (BrokenPipeError, ConnectionResetError, TimeoutError):
                self.close_connection = True
            except Exception as exc:
                self.json(unexpected(exc), 500)
            return
'''+mark)
    mark='        if parts == ["api", "ticket"]:'
    server=edit(server,mark,'''        if len(parts) == 5 and parts[:2] == ["api", "sessions"] and parts[3] == "media":
            self.media_stream(parts[2], parts[4])
            return
'''+mark)
    # A short-lived playback ticket grants exactly one file, never all uploads.
    server=edit(server,'        if scope == "/api/workbench/bootstrap.js":', '''        if "/media/" in scope:
            return path == scope
        if scope == "/api/workbench/bootstrap.js":''')
    server=edit(server,'            if not (scope == "/api/workbench/bootstrap.js"', '''            if not (re.fullmatch(r"/api/sessions/[a-zA-Z0-9_-]+/media/[0-9a-f]{32}\\.[a-z0-9]{2,4}", scope)
                    or scope == "/api/workbench/bootstrap.js"''')
if '/media.js' not in index:
    index=edit(index,'<script src="/app.js">','<script src="/media.js"></script>\n<script src="/app.js">')
    app=edit(app,'function attach(files, asPaths = false) {','function attachReady(files, asPaths = false) {')
    app=edit(app,'    const image = /^image\\/(png|jpeg|gif|webp)$/.test(file.type);','''    if (!path && isSwarmMedia(file)) { uploadMedia(file,key,texts); continue; }
    const image = /^image\\/(png|jpeg|gif|webp)$/.test(file.type);''')
    app=edit(app,'read.error || "Reading contents…"','read.error || read.progress || "Reading contents…"')
    app=edit(app,'      read.cancelled = true;', '      read.cancelled = true; read.abort?.();')
    app=edit(app,'    chip.append(remove);\n    box.append(chip);\n  }\n}', '    read.label = chip.querySelector("small");\n    chip.append(remove);\n    box.append(chip);\n  }\n}')
    app=edit(app,'  caption.append(type, info, remove);','''  if (file.media) {
    meta.firstChild.textContent='Uploaded';
    const play=el('button','chip','Play');play.type='button';
    play.onclick=()=>playMedia(view.session,file.media).catch(e=>toast(e.message));
    caption.append(type, info,play,remove);
  } else caption.append(type, info, remove);''')
    app=edit(app,'function previewFile(sid, path) {\n  if (sid !== view.session) return;', '''function previewFile(sid, path) {
  if (sid !== view.session) return;
  const media=path.match(/\\/media\\/([a-f0-9]{32}\\.[a-z0-9]{2,4})$/);
  if(media && path.includes('/'+sid+'/media/')) {playMedia(sid,media[1]).catch(e=>toast(e.message));return;}''')
    app=edit(app, 'only images and text files go with a message here.', 'this format is not supported here.')
    app=edit(app, '  if (view.sending) return;                           // prevent duplicate turns', '  if (view.sending || preparingMedia) return;         // prevent duplicate turns')
    index=edit(index, 'Add images or files (or paste, or drop them here)', 'Add video, audio, images or text (or drop files here)')
# Upgrade both clean and previously patched FreeHand 0.1.5 installations.
if '# Desktop linked files:' not in server:
    mark = 'def linked_file_info(path: Path)'
    server = edit(server, mark, (HERE/'local_files.py.inc').read_text() + '\n\n' + mark)
    mark = '    target = browser_url if action == "browser" else str(path)'
    server = edit(server, mark, mark + '''
    if action in ('open', 'reveal', 'browser') and sys.platform == 'linux' and os.environ.get('WSL_DISTRO_NAME'):
        try:
            return windows_file_action(path, action, target)
        except (OSError, subprocess.TimeoutExpired):
            raise ApiError(409, 'Windows is unavailable. Use Preview in sidebar, Download or Copy path.') from None''')
    mark = '    image = path.suffix.lower() in {".png", ".jpg", ".jpeg", ".gif", ".webp"}'
    server = edit(server,mark,'''    mime = MEDIA_TYPES.get(path.suffix[1:].lower())
    if mime:
        return {**info, 'kind': 'media', 'mime': mime, 'size': path.stat().st_size}
'''+mark)
    server = edit(server,'                if info["kind"] == "html":','''                if info["kind"] == "media":
                    info["scope"] = playback_scope(parts[2], path)
                if info["kind"] == "html":''')
    start = server.index('    def media_stream(self, sid, name):')
    stop = server.index('    def do_POST(self)',start)
    handler = (HERE/'media_handler.py.inc').read_text()
    server = server[:start] + handler[handler.index('    def media_stream(self, sid, name):'):] + server[stop:]
    server = edit(server,'        if "/media/" in scope:', '        if "/media/" in scope or "/playback/" in scope:')
    mark='        if parts == ["api", "ticket"]:'
    server = edit(server,mark,'''        if len(parts) == 5 and parts[:2] == ['api','sessions'] and parts[3] == 'playback':
            self.stream_content(playback_path(hub.controller(parts[2]), parts[2], parts[4]))
            return
'''+mark)
    mark='                    or scope == "/api/workbench/bootstrap.js"'
    server = edit(server,mark,'''                    or re.fullmatch(r'/api/sessions/[a-zA-Z0-9_-]+/playback/[a-zA-Z0-9_-]{1,8192}', scope)
'''+mark)
if 'mountFileMedia(tab)' not in app:
    mark='    } else if (tab.data.kind === "pdf") {'
    app = edit(app, mark, '''    } else if (tab.data.kind === "media") {
      panel.classList.add("media-document");
'''+mark)
    mark='  openDrawer("files", "File preview", [tabs], [toolbar, host]);'
    app=edit(app, mark, mark + '''
  if (tab.data?.kind === "media" && !tab.loading) mountFileMedia(tab);''')
# Desktop provides native toasts; explicit preferences (including Off) win over its default.
if '/usage.js' not in index:
    index=edit(index, '</head>', '<link rel="stylesheet" href="/usage.css">\n</head>')
    index=edit(index, '</body>', '<script src="/usage.js"></script>\n</body>')
    app=edit(app, 'function paintService() {', 'function paintService() {\n  window.paintComposerUsage?.();')
    app=edit(app, '/* the name stays; a ring that cannot be read is not drawn */',
        'if (name === serviceLimits.name) { serviceLimits.item = null; serviceLimits.at = Date.now(); paintService(); }')
    app=edit(app, 'function ended(id, title, body) {', '''function notifyReady(value) {
  return value === "system" || (value == null && Boolean(desktop?.notify));
}
function ended(id, title, body) {''')
    app=edit(app, 'if (view.notify !== "system") return;', 'if (!notifyReady(view.notify)) return;')
    app=edit(app, '    if (id !== view.session) {\n      toast(`“${title || "a session"}” is done`',
        '    if (id === view.session && desktop?.notify && body === "The model is done.") toast("Reply ready", null, "done");\n    if (id !== view.session) {\n      toast(`“${title || "a session"}” is done`')
    app=edit(app, 'toggle(v.notify === "system", async (on) => {','toggle(notifyReady(v.notify), async (on) => {')
    app=edit(app, '} else if (v.notify === "system") set("notify", null);',
        '} else if (!web) set("notify", "off"); else if (v.notify === "system") set("notify", null);')

# Under WSL, npm's Windows shell shim tries to load a non-existent Linux package.
limits=(root/'limits.py').read_text()
if 'codex-win32-x64' not in limits:
    limits=edit(limits, '    found = shutil.which("codex")\n    if found:\n        return found', '''    found = shutil.which("codex")
    if found:
        folder = Path(found).parent
        if folder.parts[:2] == ("/", "mnt") and folder.name.lower() == "npm":
            binary = folder / "node_modules/@openai/codex/node_modules/@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/bin/codex.exe"
            if binary.is_file() and os.access(binary, os.X_OK):
                return str(binary)
        return found''')
    compile(limits,'limits.py','exec')
# Tool invocations follow a completed model request. Send only the new token count.
control=(root/'control.py').read_text()
if '"type": "tool_start", "context_tokens":' not in control:
    control=edit(control, '{"type": "tool_start", "name": data["name"]',
        '{"type": "tool_start", "context_tokens": self.agent.meta.get("last_context_tokens"), "name": data["name"]')
    compile(control,'control.py','exec')
if 'Number.isFinite(ev.context_tokens)' not in app:
    app=edit(app, '    case "tool_start":', '    case "tool_start":\n      if (!view.replaying && view.state && Number.isFinite(ev.context_tokens)) {\n        view.state.context_tokens = ev.context_tokens;\n        window.paintComposerUsage?.();\n      }')
# drawHistory already scrolls once after replay. Reading scrollHeight per event
# forces Chromium to lay out the growing chat thousands of times.
if 'if (view.replaying) return; // batch history' not in app:
    app=edit(app, '  view.unseenContent = false;\n  log.scrollTop = log.scrollHeight;',
             '  view.unseenContent = false;\n  if (view.replaying) return; // batch history\n  log.scrollTop = log.scrollHeight;')
if 'node.isConnected && !selected.isCollapsed' not in app:
    app=edit(app, 'if (!selected.isCollapsed && node.contains(selected.anchorNode))',
             'if (node.isConnected && !selected.isCollapsed && node.contains(selected.anchorNode))')
# Restore the stock splash on upgrades from the fast-start build.
splash=(root/'web/splash.js').read_text().replace('  if (window.freehandDesktop) return;\n', '')

# Match images to the raw journal before rewinds without parsing the journal twice.
export=(root/'export.py').read_text()
if 'def timeline(d: Path, *, events=' not in export:
    export=edit(export,'def timeline(d: Path) ->', 'def timeline(d: Path, *, events=None) ->')
    export=edit(export,'    for e in _timeline(d):',
                '    for e in _timeline(d, journal(d) if events is None else events):')
    export=edit(export,'def _timeline(d: Path) ->', 'def _timeline(d: Path, events) ->')
    export=edit(export,'    for ev in journal(d):', '    for ev in events:')
# A non-BMP character otherwise expands the whole journal into a 4-byte string.
# Decode records separately. Only old truncated records need transcript recovery.
if 'lines = (d / "log" / "journal.jsonl").read_bytes()' not in export:
    export=edit(export, 'lines = (d / "log" / "journal.jsonl").read_text(encoding="utf-8").splitlines()',
                'lines = (d / "log" / "journal.jsonl").read_bytes().splitlines()')
    export=edit(export, '    known = _known_calls(d)\n    for ev in events:\n        kind = ev.get("kind")','''    known = None
    for ev in events:
        kind = ev.get("kind")
        if known is None and ((kind == "assistant" and len(str(ev.get("text", ""))) == OLD_TEXT_CUT)
                              or (kind == "tool_call" and len(str(ev.get("args") or "")) == 3000)):
            known = _known_calls(d)''')
if 'def events_with_pictures()' not in control:
    control=edit(control,'''    for ev in export.journal(d):
        if ev.get("kind") == "user" and int(ev.get("images") or 0):
            pictures[ev.get("ts")] = [p.name for p in (next(stored, None) for _ in range(int(ev["images"]))) if p]
    for e in export.timeline(d):''','''
    def events_with_pictures():
        for ev in export.journal(d):
            if ev.get("kind") == "user" and int(ev.get("images") or 0):
                pictures[ev.get("ts")] = [p.name for p in (next(stored, None) for _ in range(int(ev["images"]))) if p]
            yield ev

    for e in export.timeline(d, events=events_with_pictures()):''')
# Start at a complete user turn, after applying rewinds but before reading tool files.
# Original default history is still used for export, rewind and explicit full views.
if 'earlier: list[str]' not in control:
    control=edit(control,'def history(d: Path) ->', 'def history(d: Path, *, earlier: list[str] | None = None) ->')
    control=edit(control, '    for e in export.timeline(d, events=events_with_pictures()):',
                 (HERE/'recent_history.py.inc').read_text().rstrip())
if 'earlier=earlier' not in server:
    server=edit(server,'            self.json({"state": c.state(), "history": history(c.dir),','''            earlier = [] if query.get("recent") == "1" else None
            self.json({"state": c.state(), "history": history(c.dir, earlier=earlier),
                       **({"earlier": earlier} if earlier else {}),''')
if 'let sessionFetch' not in app:
    app=edit(app,'async function api(path, body) {','async function api(path, body, signal) {')
    app=edit(app,'    response = await fetch(path, options);','    response = await fetch(path, { ...options, signal });')
    app=edit(app,'let sessionLoad = 0;', 'let sessionFetch;\nlet sessionLoad = 0;')
    app=edit(app,'function stopListening() {', 'function stopListening() {\n  sessionFetch?.abort();')
    app=edit(app, 'async function openSession(id, carry = false) {',
             'async function openSession(id, carry = false, beforeTurn = null) {')
    app=edit(app,'    data = await api(`/api/sessions/${id}`);','''    sessionFetch = new AbortController();
    const recent = desktop && beforeTurn === null ? "?recent=1" : "";
    data = await api(`/api/sessions/${id}${recent}`, undefined, sessionFetch.signal);''')
    app=edit(app, '  drawHistory(data.history, atWork(data.state));',
             (HERE/'recent_history.js.inc').read_text().rstrip())
    app=edit(app,'  log.classList.add("arriving");', '  if (!desktop) log.classList.add("arriving");')
compile(control,'control.py','exec')
compile(export,'export.py','exec')
if '/studio.js' not in index:
    index=edit(index,'</body>','<script src="/studio.js"></script>\n</body>')
    panels=edit(panels,'["swarm", "Swarm", "Swarm"]', '["swarm", "Swarm", "Swarm"], ["studio", "Studio", "Studio"]')
    panels=edit(panels,'    if (key === "swarm")', '    if (key === "studio") return window.freehandStudio();\n    if (key === "swarm")')
    panels=edit(panels,'{ swarm: Boolean(sid)', '{ studio: Boolean(sid), swarm: Boolean(sid)')
if '"model-inputs"' not in server:
    mark='        if parts == ["api", "model-icons"]:'
    server=edit(server,mark,'''        if parts == ["api", "model-inputs"]:
            from . import modelmetadata
            model = data.get("model")
            if not isinstance(model, str) or not 0 < len(model) <= 160:
                raise ApiError(400, "Invalid model ID")
            return {"inputs": modelmetadata.lookup(model).get("input_modalities", [])}
'''+mark)
    mark='        if parts == ["api", "ticket"]:'
    server=edit(server,mark,'''        if len(parts) == 4 and parts[:2] == ["api", "sessions"] and parts[3] == "artifacts":
            root = hub.controller(parts[2]).dir / "media"
            files = []
            if root.is_dir() and not root.is_symlink():
                for path in root.iterdir():
                    if (re.fullmatch(r"[a-f0-9]{32}[.][a-z0-9]{2,4}", path.name)
                            and path.suffix[1:] in MEDIA_TYPES and not path.is_symlink() and path.is_file()):
                        stat = path.stat()
                        files.append({"path":str(path), "bytes":stat.st_size, "mtime":stat.st_mtime})
            self.json({"files":sorted(files,key=lambda f:f["mtime"],reverse=True)[:500]})
            return
'''+mark)
compile(server,'server.py','exec')
changes={'control.py':control,'limits.py':limits,'server.py':server,'web/app.js':app,'web/index.html':index,'web/panels.js':panels}
changes.update({'web/splash.js':splash, 'export.py':export})
wb=(root/'workbench.py').read_text()
ui=(root/'web/workbench.js').read_text()
jjbin=shutil.which('jj')
if not jjbin: raise SystemExit('Install jj in WSL first.')
if 'def jj_root(' not in wb:
    mark='def git_root(cwd: Path) -> Path:'
    wb=edit(wb,mark,(HERE/'jj_workbench.py.inc').read_text().replace('JJ_BINARY',repr(jjbin))+mark)
    mark='            return gitflow.summary(cwd, pr=data.get("pr") != "0")'
    wb=edit(wb,mark,'            if jj_root(cwd): return {"repo": False, "jj": True}\n'+mark)
    wb=edit(wb,'            return git_status(cwd)','            root = jj_root(cwd)\n            return jj_panel(cwd, root) if root else git_status(cwd)')
    mark='            self.idle_folder(cwd)\n            root = git_root(cwd)'
    wb=edit(wb,mark,'''            self.idle_folder(cwd)
            if jj_root(cwd) or data.get('action') == 'jj-init':
                return jj_action(cwd, data)
            root = git_root(cwd)''')
    wb=edit(wb,'if path.name == ".git" or not','if path.name in (".git", ".jj") or not')
    compile(wb,'workbench.py','exec')
if 'Commit with Jujutsu' not in ui:
    mark='      const content = el("div", "git-content"), tabs = el("div", "wb-tabs");'
    ui=edit(ui,mark,(HERE/'jj_panel.js.inc').read_text()+mark)
    mark='        [tr("Open in editor", "在编辑器中打开"), () => guard(() => editor(".", 1, sid))()],'
    ui=edit(ui,mark,'''        ["Use Jujutsu…", guard(async () => {
          if (await confirmDialog('Use Jujutsu?', 'Initialize jj in this clean, trusted repository. Git history and .git are retained. No push.', 'Use Jujutsu')) {
            await post('git',{action:'jj-init',confirm:true},sid);
            if(active(body)) { await open('git'); window.freehandPanels.refresh(); }
          }
        })],
'''+mark)
if 'summary?.jj' not in panels:
    panels=edit(panels,'    panelToggle.disabled = false;', '''    panelToggle.disabled = false;
    const vcsTab = document.querySelector('.drawer-tabs [data-panel="git"]');
    if (vcsTab) vcsTab.textContent = summary?.jj ? 'Jujutsu' : 'Git';''')
    panels=edit(panels,'git: Boolean(summary?.repo)', 'git: Boolean(summary?.jj || summary?.repo)')
if 'def model_usage_rows(' not in wb:
    mark = 'class WorkbenchError(ValueError):'
    wb=edit(wb,mark,(HERE/'model_usage.py.inc').read_text()+'\n\n'+mark)
    mark='                c = self.hub.controllers.get(s["id"])'
    wb=edit(wb,mark,'''                if action == "usage":
                    rows.extend(model_usage_rows(s, row))
                    continue
'''+mark)
    compile(wb,'workbench.py','exec')
if 'fh-model-header' not in ui:
    def replace_section(source, start, end, body):
        i=source.index(start); j=source.index(end,i)
        return source[:i]+body+source[j:]
    ui=edit(ui,'function modelRing(models, cost) {','''function modelRing(models, cost, byTokens) {
    const amount = n => byTokens ? n.toLocaleString() : money(n);''')
    ui=edit(ui,'centre(money(cost), tr(`','centre(byTokens ? new Intl.NumberFormat(undefined,{notation:"compact",maximumFractionDigits:2}).format(cost) : money(cost), tr(`')
    ui=edit(ui,'m.cost > 0 || m.priced ? money(m.cost)', 'byTokens || m.cost > 0 || m.priced ? amount(m.cost)')
    ui=edit(ui,'      line.title = name || "";', '''      const detail = `${m.tokens.toLocaleString()} tokens`;
      if (!byTokens) what.lastChild.textContent += " · " + detail;
      if (m.partial) what.lastChild.textContent += m.priced ? " · Partial price" : " · No price";
      line.title = [name, detail].filter(Boolean).join(" · ");''')
    ui=edit(ui,'d.getDate() - 7 * (back + 1)', 'd.getDate() - 7 * (back + 1) + 1')
    ui=edit(ui,'const cost = found.reduce((n, s)', 'const conversations = new Set(found.map(s => s.id)).size;\n        const cost = found.reduce((n, s)')
    ui=edit(ui,'found.length.toLocaleString()', 'conversations.toLocaleString()')
    ui=edit(ui,'found.length ? money(cost / found.length)', 'conversations ? money(cost / conversations)')
    ui=edit(ui,'"usage-empty", onPlan() ?', '"usage-empty", found.some(s => s.cost_known === false) ? "No price reported for these calls. See tokens below." : onPlan() ?')
    ui=replace_section(ui,'        const models = new Map();\n        for (const s of found)', '      };\n      // asked apart', (HERE/'model_breakdown.js.inc').read_text())
    ui=replace_section(ui,'        text(tr("A conversation counts in the period','    },\n    async trash(body)', '''        text("Calls are grouped by their recorded model and date. A conversation can use more than one model.", "lede fine-print"));
'''+(HERE/'model_usage.js.inc').read_text())
# Replace only our own delimited jj block when upgrading a previously patched 0.1.5.
start=wb.index('# freehand-tree: jj workspaces'); end=wb.index('def git_root(cwd:',start)
wb=wb[:start]+(HERE/'jj_workbench.py.inc').read_text().replace('JJ_BINARY',repr(jjbin))+wb[end:]
wb=wb.replace('return jj_panel(cwd, root) if root', 'return jj_panel(cwd, root, data.get("operation")) if root')
start=ui.index('      if (data.jj) {',ui.index('    async git(body, sid)'))
end=ui.index('      const content = el("div", "git-content"), tabs',start)
ui=ui[:start]+(HERE/'jj_panel.js.inc').read_text()+ui[end:]
ui=ui.replace('Click the floating Freehand icon to return to chat. Right-click to pause movement.',
              'Stroke Inky or drag to move. Double-click to return to chat. Right-click to stay or roam.')
if 'desktop?.togglePet' not in ui:
    mark='      if (desktop?.checkUpdates) help.push('
    ui=edit(ui,mark,'''      if (desktop?.togglePet) {
        const pet=button('',()=>{ desktop.togglePet(); sync(); });
        const auto=button('',()=>{ desktop.toggleUpdates(); sync(); });
        const sync=()=>{
          pet.textContent=desktop.petEnabled()?'Hide companion':'Show companion';
          auto.textContent=desktop.autoUpdates()?'Disable automatic checks':'Enable automatic checks';
        };
        sync();
        help.push(card('Desktop companion','Stroke Inky or drag to move. Double-click to return to chat. Right-click to stay or roam.',pet));
        help.push(card('Desktop releases','Check GitHub for stable releases at startup. Installation always requires confirmation.',auto));
      }
'''+mark)
compile(wb,'workbench.py','exec')
changes.update({'workbench.py' :wb, 'web/workbench.js':ui, 'web/panels.js':panels})
for name in ['studio.js','swarm.js','swarm.css','media.js','usage.js','usage.css']:
    path=root/'web'/name
    if path.exists() and name=='swarm.js' and 'window.freehandSwarm' not in path.read_text():raise SystemExit('Conflicting installed swarm.js')
    changes['web/'+name]=(HERE/name).read_text()
for name, icon in marks(root/'web/favicon.svg'):
    path = root/'web'/name
    if path.exists() and '<title>Freehand Swarm · ' not in path.read_text():
        raise SystemExit(f'Conflicting installed {name}')
    changes['web/'+name] = icon
changes={k:v for k,v in changes.items() if not (root/k).exists() or (root/k).read_text()!=v}
# Setup carries hashes of the patched JS validated by Node on the build machine.
manifest = HERE / 'js.sha256.json'
checked = json.loads(manifest.read_text()) if manifest.is_file() else None
for key, text in changes.items():
    if not key.endswith('.js'):
        continue
    if checked is None:
        subprocess.run(['node', '--check'], input=text, text=True, check=True)
    elif checked.get(key) != hashlib.sha256(text.encode()).hexdigest():
        raise SystemExit(f'Unexpected JavaScript in {key}; refusing to install.')
if not changes:print('Native adapter already installed.');raise SystemExit()
base=Path.home()/'.local/state/freehand-tree-backups';base.mkdir(parents=True,exist_ok=True)
backup=Path(tempfile.mkdtemp(dir=base)); added=[]
for rel in changes:
    path=root/rel
    if path.exists():
        target=backup/rel;target.parent.mkdir(exist_ok=True,parents=True);shutil.copy2(path,target)
    else:added.append(rel)
(backup/'manifest.json').write_text(json.dumps(dict(root=str(root),created=added,changed=list(changes))))
written=[]
try:
    for rel,text in changes.items():
        p=root/rel
        with tempfile.NamedTemporaryFile(dir=p.parent,delete=False) as f:f.write(text.encode())
        os.chmod(f.name,0o644);os.replace(f.name,p);written.append(rel)  # never edit uv hardlinks in-place
except BaseException:
    for rel in reversed(written):
        if rel in added:(root/rel).unlink()
        else:os.replace(backup/rel,root/rel)
    raise
print('Installed native panel. Backup:',backup)
