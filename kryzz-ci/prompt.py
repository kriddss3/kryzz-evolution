"""Local-only mock based on packages/cli/test/run/process.test.ts."""
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from pathlib import Path
import json,os,sys,threading,subprocess,tempfile,time
done=threading.Event()
stop=threading.Event()
class Handler(BaseHTTPRequestHandler):
    def log_message(self,*args): pass
    def reply(self,d):
        b=json.dumps(d).encode()
        self.send_response(200)
        self.send_header('Content-Type','application/json')
        self.send_header('Content-Length',str(len(b)))
        self.end_headers()
        self.wfile.write(b)
    def do_GET(self):
        route=self.path.split('?')[0]
        if route=='/api/info': return self.reply(dict(version='test',pid=0,urls=[],paths=dict(tmp=root)))
        if route=='/api/location': return self.reply(dict(directory=root,project=dict(id='project',directory=root,canonical=root)))
        if route=='/api/event':
            self.send_response(200)
            self.send_header('Content-Type','text/event-stream')
            self.end_headers()
            self.wfile.write(b'data: {"id":"evt_connected","type":"server.connected","data":{}}\n\n')
            self.wfile.flush()
            stop.wait(60)
            return
        return self.reply(dict(data=[]))
    def do_POST(self):
        route=self.path.split('?')[0]
        data=json.loads(self.rfile.read(int(self.headers.get('Content-Length','0'))) or b'{}')
        if route=='/api/session':
            return self.reply(dict(data=dict(id='ses_1',projectID='project',location=dict(directory=root),cost=0,tokens=dict(input=0,output=0,reasoning=0,cache=dict(read=0,write=0)),time=dict(created=1,updated=1))))
        if route=='/api/session/ses_1/prompt':
            if data.get("text")==msg: done.set()
            return self.reply(dict(data=dict(id=data['id'],sessionID='ses_1',type='user',time=dict(created=1),payload={},delivery='steer')))
        if route.endswith('/wait'):
            stop.wait(60)
        self.send_error(404)
if __name__=='__main__':
    if os.getenv('RUNNER_ENVIRONMENT')!='github-hosted': raise RuntimeError('Hosted VM only')
    with tempfile.TemporaryDirectory(prefix='Kryzz project ') as root,ThreadingHTTPServer(('127.0.0.1',0),Handler) as server:
        threading.Thread(target=server.serve_forever,daemon=True).start()
        msg='local "quoted" prompt'
        env=dict(os.environ,OPENCODE_CONFIG_CONTENT='{}',OPENCODE_CONFIG_DIR=root,OPENCODE_DISABLE_MODELS_FETCH='1',OPENCODE_DISABLE_AUTOUPDATE='1',OPENCODE_TEST_HOME=root,NO_PROXY='127.0.0.1,localhost')
        proc=subprocess.Popen([sys.argv[1],'run','--server',f'http://127.0.0.1:{server.server_port}',msg],cwd=root,env=env,stdin=subprocess.DEVNULL,stdout=subprocess.DEVNULL)
        try:
            if not done.wait(45): raise RuntimeError('No exact quoted prompt on loopback')
            print('Verified typed prompt and working folder via loopback mock')
        finally:
            if proc.poll() is None:
                subprocess.run(['taskkill.exe','/PID',str(proc.pid),'/T','/F'],check=False)
            proc.wait(timeout=10)
            stop.set()
            server.shutdown()
