"""Painel da distribuição local Unified v487 para Windows."""
from __future__ import annotations

import json
import os
import shutil
import socket
import subprocess
import sys
import time
from pathlib import Path

BASE = Path(__file__).resolve().parent
LAB = BASE / "local"
RUN_PY = BASE / "run.py"
SESSIONS = LAB / "sessions"
STORE = LAB / "test-store"
WORLD = STORE / "world.json"
SERVER_DIR = BASE / "server"
CLIENT = BASE / "Cliente" / "DProject_R_ENG_local.exe"
PORTS = {"account": 7029, "character": 7050, "game": 7607}
PROTECTED = Path(r"C:\MoveInteractive")
SECRET_WORDS = ("password", "access_code", "secondary", "token", "email")
NO_WINDOW = 0x08000000 if os.name == "nt" else 0


def port_open(port: int) -> bool:
    try:
        with socket.create_connection(("127.0.0.1", port), timeout=0.3):
            return True
    except OSError:
        return False


def running(image: str) -> bool:
    if os.name != "nt":
        return False
    out = subprocess.run(["tasklist", "/FI", f"IMAGENAME eq {image}", "/NH"],
                         capture_output=True, creationflags=NO_WINDOW, check=True).stdout
    return image.lower().encode("ascii") in out.lower()


def latest_session() -> Path | None:
    if not SESSIONS.exists():
        return None
    runs = [p for p in SESSIONS.iterdir() if p.is_dir()]
    return max(runs, key=lambda p: p.stat().st_mtime) if runs else None


def status() -> dict:
    session = latest_session()
    return {
        "servicos": {role: port_open(port) for role, port in PORTS.items()},
        "cliente_aberto": running("DProject_R_ENG_local.exe"),
        "sessao": session.name if session else None,
        "pronto_as": (session / "ready.txt").read_text().strip() if session and (session / "ready.txt").exists() else None,
        "commit": git_head(),
    }


def git_head() -> str:
    return "Unified bd81896 • portátil"


def clean(line: str) -> str:
    """A log line without anything that looks like a credential."""
    low = line.lower()
    return "" if any(word in low for word in SECRET_WORDS) else line


def log_tail(kind: str = "game-full.log", lines: int = 200, errors_only: bool = False) -> list[str]:
    session = latest_session()
    if not session or not (session / kind).exists():
        return []
    text = (session / kind).read_text(encoding="utf-8", errors="replace").splitlines()
    picked = [clean(l) for l in text if not errors_only or "ERROR" in l or "WARN" in l or "panicked" in l]
    return [l for l in picked if l][-lines:]


def start_services(minutes: int = 720) -> str:
    if any(status()["servicos"].values()):
        return "Portas em uso. Confira se há outra bancada em execução."
    if not WORLD.exists():
        return "Configure a conta pelo Iniciar.cmd."
    for role in PORTS:
        if not (SERVER_DIR / "target/release" / f"odmo-{role}-service.exe").is_file():
            return f"Falta o serviço {role}. Confira a extração de Unified-Iniciar.zip."
    name = "painel-" + time.strftime("%Y%m%d-%H%M%S")
    process = subprocess.Popen([sys.executable, str(RUN_PY), "--run", name,
                      "--minutes", str(minutes)],
                     cwd=str(LAB), creationflags=NO_WINDOW,
                     stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    for _ in range(150):
        if process.poll() is not None:
            return f"Falha ao iniciar. Confira local/sessions/{name} e as portas do servidor."
        if (SESSIONS / name / "ready.txt").is_file() and all(port_open(p) for p in PORTS.values()):
            return f"Serviços no ar (sessão {name})."
        time.sleep(0.2)
    return f"Iniciado (sessão {name}), mas as portas ainda não responderam. Veja os logs."


def stop_services() -> str:
    """Pede a parada pelo stop.signal que o run.py vigia; espera as portas fecharem."""
    if running("DProject_R_ENG_local.exe"):
        return "Feche o cliente antes de parar os serviços."
    session = latest_session()
    if session:
        (session / "stop.signal").write_text(time.strftime("%H:%M:%S"))
    for _ in range(100):
        if not any(port_open(p) for p in PORTS.values()):
            return "Serviços parados."
        time.sleep(0.2)
    return "As portas continuam abertas. O serviço pode ter sido iniciado fora do painel."


def build_server() -> str:
    if not shutil.which("cargo"):
        return "Para recompilar instale Rust e as ferramentas de compilação do Visual Studio. A versão pronta já inclui os três serviços."
    if any(status()["servicos"].values()):
        return "Pare os serviços antes de compilar (o run.py usa os .exe de target/release)."
    out = subprocess.run(["cargo", "build", "--release", "--locked", "-q"], cwd=str(SERVER_DIR), capture_output=True,
                         text=True, creationflags=NO_WINDOW)
    return "Compilado." if out.returncode == 0 else "Falhou:\n" + out.stderr[-2000:]


def open_client() -> str:
    if not CLIENT.is_file():
        return "Extraia Unified-Cliente.7z.001 na pasta Cliente, conforme o README."
    if PROTECTED in CLIENT.resolve().parents:
        return "Recusado: o painel não abre nada em C:\\MoveInteractive."
    active = latest_session()
    if not active or not (active / "ready.txt").is_file() or (active / "stop.signal").exists():
        return "Inicie os serviços por este painel."
    if not all(status()["servicos"].values()):
        return "Inicie os serviços antes do cliente."
    if running("DProject_R_ENG_local.exe"):
        return "O cliente de testes já está aberto."
    subprocess.Popen([str(CLIENT)], cwd=str(CLIENT.parent))
    return "Cliente de testes aberto. Faça o login na janela do jogo."


def backups() -> list[Path]:
    return sorted(STORE.glob("world.*.json"), key=lambda p: p.stat().st_mtime, reverse=True)


def make_backup(tag: str = "painel") -> Path:
    target = STORE / f"world.{tag}-{time.strftime('%Y%m%d-%H%M%S')}.json"
    shutil.copy2(WORLD, target)
    return target


def restore_backup(source: Path) -> str:
    if any(status()["servicos"].values()):
        return "Pare os serviços antes de restaurar: o servidor regrava o save."
    if source.parent != STORE or not source.name.startswith("world."):
        return "Escolha um arquivo world.*.json do test-store."
    keep = make_backup("antes-de-restaurar")
    shutil.copy2(source, WORLD)
    return f"Restaurado de {source.name}. O save anterior ficou em {keep.name}."


def accounts() -> list[str]:
    """Contas e Tamers do save, sem senha, hash nem e-mail."""
    data = json.loads(WORLD.read_text(encoding="utf-8"))
    rows = []
    for key, account in data.get("accounts", {}).items():
        chars = data.get("characters_by_account", {}).get(str(account.get("id")), [])
        tamers = ", ".join(f"{c.get('name', '?')} (nv {c.get('level', '?')}, mapa {c.get('map_id', '?')})" for c in chars)
        rows.append(f"{account.get('username', key)} · id {account.get('id')} · nível de acesso {account.get('access_level')} · {tamers or 'sem Tamer'}")
    return rows


def gui() -> None:
    import tkinter as tk
    from tkinter import ttk, messagebox

    root = tk.Tk()
    root.title("Unified v487 · Servidor e jogo local")
    root.geometry("1120x620")
    top = ttk.Frame(root, padding=8)
    top.pack(fill="x")
    state = tk.StringVar(value="…")
    ttk.Label(top, textvariable=state, font=("Segoe UI", 10)).pack(anchor="w")

    buttons = ttk.Frame(root, padding=(8, 0))
    buttons.pack(fill="x")
    out = tk.Text(root, wrap="none", font=("Consolas", 9))
    out.pack(fill="both", expand=True, padx=8, pady=8)

    def show(text: str) -> None:
        out.delete("1.0", "end")
        out.insert("end", text)

    def refresh() -> None:
        s = status()
        svc = "  ".join(f"{k}: {'no ar' if v else 'parado'}" for k, v in s["servicos"].items())
        state.set(f"Serviços → {svc}   |   Cliente: {'aberto' if s['cliente_aberto'] else 'fechado'}   |   "
                  f"Sessão: {s['sessao']} (pronto {s['pronto_as']})   |   Servidor: {s['commit']}")
        root.after(3000, refresh)

    def run(fn, *args) -> None:
        root.config(cursor="watch")
        root.update()
        try:
            show(str(fn(*args)))
        finally:
            root.config(cursor="")

    def do_restore() -> None:
        items = backups()
        if not items:
            show("Nenhum backup.")
            return
        win = tk.Toplevel(root)
        win.title("Restaurar save")
        box = tk.Listbox(win, width=70, height=20)
        for p in items:
            box.insert("end", f"{p.name}   {time.strftime('%d/%m %H:%M', time.localtime(p.stat().st_mtime))}")
        box.pack(padx=8, pady=8)

        def go() -> None:
            sel = box.curselection()
            if sel and messagebox.askyesno("Restaurar", f"Trocar o save atual por {items[sel[0]].name}?\nO atual vira backup antes."):
                run(restore_backup, items[sel[0]])
                win.destroy()
        ttk.Button(win, text="Restaurar", command=go).pack(pady=(0, 8))

    for label, cmd in [
        ("Iniciar serviços", lambda: run(start_services)),
        ("Parar serviços", lambda: run(stop_services)),
        ("Compilar servidor", lambda: run(build_server)),
        ("Abrir cliente de testes", lambda: run(open_client)),
        ("Erros do jogo", lambda: show("\n".join(log_tail(errors_only=True)) or "Sem erros na sessão atual.")),
        ("Log do jogo", lambda: show("\n".join(log_tail()))),
        ("Opcodes", lambda: show("\n".join(log_tail("opcodes.log", 300)))),
        ("Contas", lambda: show("\n".join(accounts()))),
        ("Backup do save", lambda: show(f"Backup criado: {make_backup().name}")),
        ("Restaurar save", do_restore),
    ]:
        ttk.Button(buttons, text=label, command=cmd).pack(side="left", padx=2, pady=2)

    show("Inicie os serviços e aguarde as três portas. Depois clique em Abrir cliente de testes.\n"
         "Ao terminar, feche o jogo e clique em Parar serviços. Os dados ficam em local/test-store.")
    refresh()
    root.mainloop()


if __name__ == "__main__":
    if "--status" in sys.argv:
        print(json.dumps(status(), ensure_ascii=False, indent=1))
        if WORLD.exists():
            print("\n".join(accounts()))
        print(f"{len(backups())} backups; últimas linhas de erro: {len(log_tail(errors_only=True))}")
    else:
        from preparar import preparar
        preparar()
        gui()
