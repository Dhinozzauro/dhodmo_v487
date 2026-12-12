from contextlib import ExitStack
from pathlib import Path
import argparse, os, re, socket, subprocess, threading, time
root = Path(__file__).resolve().parent
parser = argparse.ArgumentParser(description="Servidor Unified v487 em loopback")
parser.add_argument('--run',default=time.strftime('%Y%m%d-%H%M%S'))
parser.add_argument('--minutes',type=int,default=45,help='Stop the services after this many minutes')
args=parser.parse_args()
if not re.fullmatch(r'[\w-]+',args.run): parser.error('Invalid run label')
repo = root / 'server'
lab = root / 'local'
here=lab/'sessions'/args.run
here.mkdir(parents=True,exist_ok=False)
ports={'account':7029,'character':7050,'game':7607}
stop=here/'stop.signal'
if stop.exists():
    raise SystemExit('Previous run closed: choose a new run directory')
def monitor(child,role):
    for line in child.stdout:
        text=re.sub(r'\x1b\[[;\d]*m','',line)
        if any(field in text.lower() for field in ('password', 'access_code', 'secondary', 'token', 'email', 'ticket=')):
            continue
        with (here/f'{role}-full.log').open('a',encoding='utf-8',errors='replace') as full:
            full.write(time.strftime('%H:%M:%S ')+text if text.endswith('\n') else time.strftime('%H:%M:%S ')+text+'\n')
        loot = re.search(r'ground pickup requested=(\d+) resolved=(\d+) result=(missing|owner|full|distance|bits|item)\b', text)
        if role == 'game' and loot:
            with (here/'ground-pickup.log').open('a',encoding='ascii') as log:
                print(time.strftime('%H:%M:%S'), *loot.groups(), file=log)
        skill = re.search(r'partner skill slot=(\d+) attacker=(\d+) target=(\d+)\b', text)
        if role == 'game' and skill:
            with (here/'partner-skill.log').open('a',encoding='ascii') as log:
                print(time.strftime('%H:%M:%S'), *skill.groups(), file=log)
        if role=='game' and 'odmo_v487' in text:
            with (here/'v487-trace.log').open('a',encoding='utf-8') as log:
                print(time.strftime('%H:%M:%S'),text.strip()[-400:],file=log)
        match=re.search(r'opcode[ =]+(-?\d+)',text)
        if 'accepted character connection' in text or 'accepted game connection' in text:
            with (here/'connections.log').open('a',encoding='ascii') as log:
                print(time.strftime('%H:%M:%S'),role,'accepted',file=log)
        sent=re.search(r'Game response sent packet=(-?\d+).*?wire_len[= ]+(\d+)',text,re.I)
        if role=='game' and 'Sending GameInitialInfoPacket (1003)' in text:
            coordinates=[re.search(r'\b'+key+r'=(-?\d+)',text) for key in ('map_id','x','y','partner_x','partner_y')]
            if all(coordinates):
                with (here/'spawn.log').open('a',encoding='ascii') as log:
                    print(time.strftime('%H:%M:%S'),*(field[1] for field in coordinates),file=log)
        if sent:
            with (here/'outbound.log').open('a',encoding='ascii') as log:
                print(time.strftime('%H:%M:%S'),role,sent[1],sent[2],file=log)
        if match:
            size=re.search(r'payload_(?:len|bytes)=(\d+)',text)
            print(role,match[1],size[1] if size else '-',flush=True)
            with (here/'opcodes.log').open('a',encoding='ascii') as output:
                print(time.strftime('%H:%M:%S'),role,match[1],size[1] if size else '-',file=output)
def close(child):
    if child.poll() is None: child.terminate()
    child.wait(timeout=15)
with ExitStack() as stack:
    for port in ports.values():
        with socket.socket() as sock: sock.bind(('127.0.0.1',port))
    work=lab/'test-store'
    work.mkdir(exist_ok=True)
    if not (work / 'world.json').is_file():
        raise SystemExit('Crie uma conta local pelo Iniciar.cmd')
    env={k:v for k,v in os.environ.items() if not k.upper().startswith('ODMO_')}
    env.update(
        ODMO_ACCOUNT_V487='1',
        ODMO_CHARACTER_V487='1',
        ODMO_GAME_V487='1',
        ODMO_DEV_MODE='1',
        ODMO_REPOSITORY_PATH=str(work / 'world.json'),
        ODMO_PORTAL_STATE_DIR=str(work / 'portal'),
        ODMO_CHARACTER_HOST='127.0.0.1',
        ODMO_GAME_HOST='127.0.0.1',
        ODMO_GAME_ADDRESS='127.0.0.1',
        ODMO_CHARACTER_PORT=str(ports['character']),
        ODMO_GAME_PORT=str(ports['game']),
        RUST_LOG='info',
    )
    for role,port in ports.items(): env['ODMO_'+role.upper()+'_BIND']=f'127.0.0.1:{port}'
    config = root / 'config'
    env.update(
        ODMO_ASSET_ROOT=str(repo),
        ODMO_V487_EVO_UNITS='47',
        ODMO_V487_BASE_STATS=str(config / 'v487-base-stats-unified.json'),
        ODMO_V487_ACCESSORIES=str(config / 'v487-accessories.json'),
        ODMO_V487_EVOLUTIONS=str(config / 'v487-evolutions-unified.json'),
        ODMO_V487_OPEN_ALL_MAPS='1',
        ODMO_JSON_BACKGROUND_WRITES='1',
        ODMO_MAPPORTAL_JSON=str(config / 'mapportal-catalog-bancada.json'),
    )
    children=[]
    for role,port in ports.items():
        child=subprocess.Popen([repo/'target/release'/f'odmo-{role}-service.exe'],env=env,cwd=repo,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,errors='replace')
        children.append(child)
        stack.callback(close,child)
        threading.Thread(target=monitor,args=(child,role),daemon=True).start()
        for i in range(100):
            if child.poll() is not None: raise RuntimeError(role+' exited')
            try:
                with socket.create_connection(('127.0.0.1',port),timeout=.2): break
            except OSError: time.sleep(.1)
        else: raise TimeoutError(role)
    print('Ready',flush=True)
    (here/'ready.txt').write_text(time.strftime('%H:%M:%S'))
    until=time.monotonic()+60*args.minutes
    try:
        while time.monotonic() < until and not stop.exists() and all(p.poll() is None for p in children):
            time.sleep(.25)
    finally:
        stop.touch()
