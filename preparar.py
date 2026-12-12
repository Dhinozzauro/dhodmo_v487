"""Instala a cópia local Unified a partir das partes da release privada."""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
from getpass import getpass

BASE = Path(__file__).resolve().parent
CLIENTE = BASE / "Cliente"
MUNDO = BASE / "local/test-store/world.json"
CONFIG = BASE / "config"


def conferir(arquivo, esperado):
    with arquivo.open("rb") as entrada:
        obtido = hashlib.file_digest(entrada, "sha256").hexdigest()
    if obtido != esperado:
        raise ValueError(f"Arquivo diferente da versão publicada: {arquivo.name}")


def instalar_cliente():
    manifesto = json.loads((CONFIG / "cliente.json").read_bytes())
    if not CLIENTE.exists():
        volumes = manifesto["volumes"]
        primeiro = next(iter(volumes))
        pasta = next((p for p in (BASE, BASE.parent) if (p / primeiro).is_file()), BASE)
        ausentes = [nome for nome in volumes if not (pasta / nome).is_file()]
        if ausentes:
            raise FileNotFoundError("Coloque as partes junto ao Iniciar.cmd. Faltam " + ", ".join(ausentes))
        sete_zip = shutil.which("7z.exe") or str(Path(os.environ["ProgramFiles"]) / "7-Zip/7z.exe")
        if not Path(sete_zip).is_file():
            raise FileNotFoundError("Instale o 7-Zip para Windows e abra Iniciar.cmd novamente.")
        if shutil.disk_usage(BASE).free < 18_500_000_000:
            raise OSError("Libere pelo menos 18,5 GB para extrair o cliente.")
        print("Conferindo os oito volumes do cliente…", flush=True)
        for nome, sha in volumes.items():
            conferir(pasta / nome, sha)
        with tempfile.TemporaryDirectory(dir=BASE) as temporario:
            destino = Path(temporario) / "Cliente"
            subprocess.run([sete_zip, "x", str(pasta / primeiro), "-o" + str(destino), "-bsp1"], check=True)
            print("Verificando executável, bibliotecas e pacotes…", flush=True)
            for nome, (_, sha) in manifesto["files"].items():
                conferir(destino / nome, sha)
            destino.rename(CLIENTE)
    for nome, (tamanho, _) in manifesto["files"].items():
        arquivo = CLIENTE / nome
        if not arquivo.is_file() or arquivo.stat().st_size != tamanho:
            raise ValueError(f"Confira a instalação em Cliente. Arquivo ausente ou incompleto: {nome}")
    for nome in ("Log", "logs", "ScreenShot", "UserData"):
        (CLIENTE / nome).mkdir(exist_ok=True)
    ini = CLIENTE / "dmo.ini"
    if not ini.exists():
        ini.write_text("[DEBUG]\nFilePack=1\n", encoding="ascii")


def criar_mundo(usuario, senha):
    if not re.fullmatch("[A-Za-z0-9]{4,12}", usuario):
        raise ValueError("Use de 4 a 12 letras sem acentos ou números no nome da conta.")
    if not re.fullmatch("[A-Za-z0-9]{6,12}", senha):
        raise ValueError("Use de 6 a 12 letras sem acentos ou números na senha local.")
    dados = json.loads((CONFIG / "world.seed.json").read_bytes())
    dados["accounts"][usuario] = {
        "id": 4, "username": usuario, "password_hash": senha,
        "access_level": "Player", "email": "", "secondary_password": None, "suspension": None,
    }
    dados["characters_by_account"]["4"] = []
    MUNDO.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=MUNDO.parent) as temporario:
        arquivo = Path(temporario) / "world.json"
        arquivo.write_text(json.dumps(dados, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
        # No Windows, rename recusa substituir um mundo criado por outra sessão.
        arquivo.rename(MUNDO)


def preparar():
    instalar_cliente()
    while not MUNDO.exists():
        print("Primeiro acesso. Crie uma conta só para esta bancada local.")
        print("O save de teste guarda a senha em texto. Escolha uma senha exclusiva e descartável.")
        usuario = input("Usuário local (4 a 12 letras ou números): ").strip()
        senha = getpass("Senha local (6 a 12 letras ou números): ")
        if senha != getpass("Confirme a senha: "):
            print("As senhas estão diferentes.")
            continue
        try:
            criar_mundo(usuario, senha)
        except ValueError as erro:
            print(erro)
