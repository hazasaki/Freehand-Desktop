# freehand-tree: jj workspaces take priority over colocated Git checkouts.
def jj_root(cwd):
    for folder in (cwd, *cwd.parents):
        if (folder / '.jj').exists():
            return folder
        if (folder / '.git').exists():
            break
    return None


def jj(cwd, *args, write=False):
    flags = [] if write else ['--ignore-working-copy']
    return run(cwd, [JJ_BINARY, '--no-pager', '--color', 'never', *flags, *args])


def jj_history(root):
    raw = jj(root, 'op', 'log', '--limit', '25', '--no-graph', '-T', r'json(self) ++ "\n"')
    rows = []
    for line in raw.splitlines():
        item = json.loads(line)
        if set(item['id']) != {'0'}:
            rows.append({'id':item['id'], 'when':item['time']['end'], 'label':item['description'].split('\n')[0][:160]})
    return rows


def jj_historical(root, operation):
    require(isinstance(operation, str) and re.fullmatch('[a-f0-9]{128}', operation)
            and any(row['id'] == operation for row in jj_history(root)), 'Refresh the operation list.', 409)
    target = jj(root, '--at-operation', operation, 'log', '--no-graph', '-r', '@', '-T', 'if(!conflict, commit_id)').strip()
    require(re.fullmatch('[0-9a-f]{40,64}', target), 'No clean workspace snapshot here.', 409)
    return target


def jj_panel(cwd, root, operation=None):
    require(not (root / '.jj').is_symlink(), 'Unexpected Jujutsu metadata symlink.', 409)
    if operation is not None:
        target = jj_historical(root, operation)
        return {'target': target, 'patch': jj(root, 'diff', '--from', '@', '--to', target, '--git', '--context', '2')[:120000]}
    oid, empty, conflict = jj(root, 'log', '--no-graph', '-r', '@', '-T',
                               'commit_id ++ " " ++ empty ++ " " ++ conflict').split()
    return {'jj': True, 'history': jj_history(root), 'root': str(root), 'revision': oid, 'empty': empty == 'true',
            'conflict': conflict == 'true', 'canEdit': root == cwd and session.trust(root) is True,
            'status': jj(root, 'status'), 'patch': jj(root, 'diff', '--git', '--context', '2')[:120000],
            'log': jj(root, 'log', '--limit', '30'), 'spaces': jj(root, 'workspace', 'list')}


def jj_action(cwd, data):
    require(data.get('confirm') is True and session.trust(cwd) is True,
            'Confirm this action in a trusted project first.', 409)
    op = data.get('action')
    if op == 'jj-init':
        require(not jj_root(cwd) and git_root(cwd) == cwd and (cwd / '.git').is_dir()
                and not (cwd / '.git').is_symlink(), 'Open the main Git repository root.', 409)
        require(not git(cwd, 'status', '--porcelain', '--untracked-files=normal')
                and not any((cwd / '.git' / p).exists() for p in ('MERGE_HEAD','REBASE_HEAD','rebase-apply',
                    'rebase-merge','CHERRY_PICK_HEAD','REVERT_HEAD','BISECT_START','index.lock')),
                'Finish the current operation and save all changes before enabling Jujutsu.', 409)
        git(cwd, 'symbolic-ref', 'HEAD')
        git(cwd, 'rev-parse', '--verify', 'HEAD^{commit}')
        jj(cwd, 'git', 'init', '--colocate', write=True)
        return {'ok': True}
    require(jj_root(cwd) == cwd and not (cwd / '.jj').is_symlink(), 'Open the jj workspace root.', 409)
    if op == 'jj-recover':
        import tempfile
        target = jj_historical(cwd, data.get('operation'))
        require(target == data.get('target'), 'Review the selected snapshot again.', 409)
        folder = Path(tempfile.mkdtemp(prefix='fh-recovery-', dir=cwd.parent))
        try:
            jj(cwd, 'workspace', 'add', '--no-colocate', '--name', folder.name, '-r', target, str(folder / 'tree'), write=True)
        except Exception:
            if not any(folder.iterdir()): folder.rmdir()
            raise
        return {'path':str(folder / 'tree')}
    require(op in ('jj-snapshot','jj-commit'), 'Use the Jujutsu workspace actions.', 409)
    if (cwd / '.git').exists():
        require(not git(cwd, 'diff', '--cached', '--name-only'), 'Resolve staged Git files first.', 409)
    status = jj(cwd, 'status', write=True)
    if op == 'jj-commit':
        message = data.get('message')
        require(isinstance(message, str) and 0 < len(message.strip()) <= 4096 and '\x00' not in message,
                'Enter a commit message (1–4096 characters).')
        oid = jj(cwd, 'log', '-r', '@', '--no-graph', '-T', 'if(!empty && !conflict, commit_id)')
        require(oid and oid == data.get('revision') and 'Untracked paths:' not in status,
                'The snapshot changed, has conflicts, or is empty. Refresh and review it again.', 409)
        jj(cwd, 'commit', '-m', message.strip(), write=True)
    return {'ok': True}


