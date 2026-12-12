    # freehand media: authenticated binary body, not the JSON chat body.
    def media_upload(self, sid, ext):
        self.close_connection = True
        if (not self.allowed(changing=False) or self.headers.get('Origin') not in self.own_origin()
                or self.headers.get('Content-Type') != 'application/octet-stream'):
            self.json({'error': 'Upload requires the signed-in Freehand page.'}, 403)
            return
        lengths = self.headers.get_all('Content-Length', [])
        if self.headers.get('Transfer-Encoding') or len(lengths) != 1 or not re.fullmatch(r'[0-9]{1,12}', lengths[0]):
            self.json({'error': 'A fixed upload size is required.'}, 400)
            return
        size = int(lengths[0])
        if not 12 <= size <= 2 * 1024**3:
            self.json({'error': 'Media size must be between 12 bytes and 2 GiB.'}, 413)
            return
        folder = self.hub.controller(sid).dir
        if not MEDIA_LIMIT.acquire(blocking=False):
            self.json({'error': 'Too many simultaneous uploads. Try again shortly.'}, 429)
            return
        try:
            if shutil.disk_usage(folder).free < size + 256 * 1024**2:
                self.json({'error': 'Not enough space to save this attachment.'}, 507)
                return
            self.connection.settimeout(60)
            with subprocess.Popen([BINARY, 'media-ingest', ext, str(size)], cwd=folder,
                                  stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as worker:
                remaining = size
                try:
                    while remaining:
                        chunk = self.rfile.read(min(remaining, 256 * 1024))
                        if not chunk: break
                        worker.stdin.write(chunk)
                        remaining -= len(chunk)
                except BrokenPipeError:
                    pass
                finally:
                    try: worker.stdin.close()
                    except BrokenPipeError: pass
                    worker.stdin = None
                out, err = worker.communicate()
                if worker.returncode or remaining:
                    self.json({'error': err.decode(errors='replace')[:220] or 'Upload incomplete.'}, 400)
                else:
                    self.json(json.loads(out))
        finally:
            MEDIA_LIMIT.release()

    def media_stream(self, sid, name):
        types = {'mp4':'video/mp4','m4v':'video/mp4','mov':'video/quicktime','3gp':'video/3gpp',
                 'mkv':'video/x-matroska','webm':'video/webm','avi':'video/x-msvideo','ogv':'video/ogg',
                 'mp3':'audio/mpeg','m4a':'audio/mp4','wav':'audio/wav','ogg':'audio/ogg','oga':'audio/ogg',
                 'opus':'audio/ogg','flac':'audio/flac','aac':'audio/aac','weba':'audio/webm'}
        ext = name.rsplit('.', 1)[-1]
        if not re.fullmatch(r'[0-9a-f]{32}\.[a-z0-9]{2,4}', name) or ext not in types:
            raise ApiError(404, 'Unknown media.')
        root = self.hub.controller(sid).dir / 'media'
        path = root / name
        if root.is_symlink() or path.is_symlink() or not path.is_file():
            raise ApiError(404, 'Media no longer available.')
        with path.open('rb') as f:
            size = os.fstat(f.fileno()).st_size
            first, last = 0, size - 1
            part = self.headers.get('Range')
            if part:
                match = re.fullmatch(r'bytes=(\d{0,16})-(\d{0,16})', part)
                if match and match[1]:
                    first = int(match[1]); last = min(last, int(match[2] or last))
                elif match and match[2]:
                    first = max(0, size - int(match[2]))
                else:
                    first = size
                if first > last:
                    self.reply(416, b'', 'text/plain', {'Content-Range': f'bytes */{size}'})
                    return
            self.send_response(206 if part else 200)
            if part: self.send_header('Content-Range', f'bytes {first}-{last}/{size}')
            self.send_header('Content-Type', types[ext])
            self.send_header('X-Content-Type-Options', 'nosniff')
            self.send_header('Content-Security-Policy', "default-src 'none'; sandbox")
            self.send_header('Cache-Control', 'private, no-store')
            self.send_header('Accept-Ranges', 'bytes')
            self.send_header('Content-Length', str(last-first+1))
            self.end_headers()
            f.seek(first)
            left = last-first+1
            while left:
                data = f.read(min(left, 256*1024))
                if not data: break
                self.wfile.write(data)
                left -= len(data)

